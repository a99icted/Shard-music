//! Discord Rich Presence over local desktop IPC. No account tokens or network API.
use crate::{models::Track, preferences::DiscordPreferences};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
mod artwork;
use std::{
    io::{Read, Write},
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Disabled,
    MissingApplicationId,
    WaitingForDiscord,
    Connecting,
    Ready,
    Sharing,
    Unsupported,
    Error(String),
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub settings: DiscordPreferences,
    pub track: Option<Track>,
    pub artwork_url: Option<String>,
    pub paused: bool,
    pub position_ms: u64,
}

struct Shared {
    snapshot: Snapshot,
    status: Status,
    stop: bool,
}

/// The UI replaces a single latest snapshot; IPC never blocks the UI/audio thread.
pub struct DiscordPresence {
    artwork: artwork::CoverResolver,
    shared: Arc<Mutex<Shared>>,
    worker: Option<JoinHandle<()>>,
}

impl Default for DiscordPresence {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordPresence {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            snapshot: Snapshot::default(),
            status: Status::Disabled,
            stop: false,
        }));
        let state = shared.clone();
        let worker = std::thread::Builder::new()
            .name("shard-discord".into())
            .spawn(move || run(state, Connection::connect));
        let worker = match worker {
            Ok(worker) => Some(worker),
            Err(error) => {
                shared.lock().unwrap().status = Status::Error(error.to_string());
                None
            }
        };
        Self {
            shared,
            worker,
            artwork: artwork::CoverResolver::new(),
        }
    }

    pub fn update(&self, mut snapshot: Snapshot) {
        snapshot.artwork_url = if snapshot.settings.enabled
            && snapshot.settings.show_artwork
            && (!snapshot.paused || snapshot.settings.show_paused)
        {
            self.artwork
                .resolve(snapshot.track.as_ref(), snapshot.artwork_url.as_deref())
        } else {
            self.artwork.clear();
            None
        };
        self.shared.lock().unwrap().snapshot = snapshot;
    }

    pub fn status(&self) -> Status {
        self.shared.lock().unwrap().status.clone()
    }

    pub fn shutdown(&mut self) {
        self.artwork.shutdown();
        self.shared.lock().unwrap().stop = true;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for DiscordPresence {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn valid_application_id(id: &str) -> bool {
    (17..=20).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.parse::<u64>().is_ok_and(|id| id != 0)
}

/// Only an actual Spotify track URL is reused; local/YouTube tracks use search.
pub fn spotify_url(track: &Track) -> String {
    if let Some(source) = &track.source_url
        && let Ok(url) = crate::spotify::validate_spotify_url(source)
        && url.path().starts_with("/track/")
    {
        return url.to_string();
    }
    let query =
        text(&format!("{} {}", track.title, track.artist)).unwrap_or_else(|| "SHARD".into());
    // WHATWG path encoding leaves [, ], | and ^ literal, but Discord checks
    // buttons using stricter URI rules. Encode metadata as an RFC 3986 component.
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut url = String::from("https://open.spotify.com/search/");
    for byte in query.trim().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            url.push(byte as char);
        } else {
            url.push('%');
            url.push(HEX[(byte >> 4) as usize] as char);
            url.push(HEX[(byte & 15) as usize] as char);
        }
    }
    url
}

fn text(value: &str) -> Option<String> {
    // Discord limits these fields in UTF-8 bytes; never split a multibyte title.
    let mut value_text = String::new();
    for character in value.chars().filter(|c| !c.is_control()) {
        if value_text.len() + character.len_utf8() > 128 {
            break;
        }
        value_text.push(character);
    }
    let value = value_text;
    let value = value.trim();
    (!value.is_empty()).then(|| {
        // Discord requires at least two characters in details/state.
        if value.chars().count() == 1 {
            format!("{value}\u{200b}")
        } else {
            value.into()
        }
    })
}

#[derive(Default)]
struct Timeline {
    track: Option<i64>,
    start: u64,
}

fn activity(snapshot: &Snapshot, now: u64, timeline: &mut Timeline) -> Value {
    let Some(track) = &snapshot.track else {
        timeline.track = None;
        return Value::Null;
    };
    let settings = &snapshot.settings;
    if !settings.enabled || (snapshot.paused && !settings.show_paused) {
        timeline.track = None;
        return Value::Null;
    }
    let position = snapshot.position_ms / 1000;
    let start = now.saturating_sub(position);
    if timeline.track != Some(track.id) || timeline.start.abs_diff(start) > 2 {
        timeline.track = Some(track.id);
        timeline.start = start;
    }
    let mut value = json!({"type":2, "instance":false});
    if settings.show_artwork
        && let Some(image) = snapshot
            .artwork_url
            .as_deref()
            .and_then(artwork::public_image_url)
    {
        value["assets"] = json!({"large_image": image});
    }
    if settings.show_title
        && let Some(title) = text(&track.title)
    {
        value["details"] = title.into();
    }
    if settings.show_artist
        && let Some(artist) = text(&track.artist)
    {
        value["state"] = artist.into();
    }
    if snapshot.paused {
        // A paused activity has no running timestamp; optionally show a frozen position.
        let paused = if crate::i18n::is_english() {
            "Paused"
        } else {
            "Пауза"
        };
        let label = if settings.show_time {
            if let Some(duration) = track.duration_ms.filter(|duration| *duration > 0) {
                let duration = duration as u64 / 1000;
                format!(
                    "{paused} · {}:{:02} / {}:{:02}",
                    position / 60,
                    position % 60,
                    duration / 60,
                    duration % 60
                )
            } else {
                format!("{paused} · {}:{:02}", position / 60, position % 60)
            }
        } else {
            paused.into()
        };
        let state = value
            .get("state")
            .and_then(Value::as_str)
            .map(|artist| format!("{artist} · {label}"))
            .unwrap_or(label);
        value["state"] = text(&state).unwrap().into();
    } else if settings.show_time {
        value["timestamps"] = json!({"start":timeline.start});
        if let Some(duration) = track.duration_ms.filter(|duration| *duration > 0) {
            value["timestamps"]["end"] = json!(timeline.start + (duration as u64).div_ceil(1000));
        }
    }
    if settings.show_button {
        value["buttons"] = json!([{"label":"Слушать SHARD", "url":spotify_url(track)}]);
    }
    value
}

const MAX_FRAME: usize = 64 * 1024;

fn frame(opcode: u32, payload: &[u8]) -> Result<Vec<u8>> {
    ensure!(payload.len() <= MAX_FRAME, "Discord IPC frame too large");
    let mut bytes = Vec::with_capacity(8 + payload.len());
    bytes.extend_from_slice(&opcode.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(payload);
    Ok(bytes)
}

fn take_frame(buffer: &mut Vec<u8>) -> Result<Option<(u32, Vec<u8>)>> {
    if buffer.len() < 8 {
        return Ok(None);
    }
    let opcode = u32::from_le_bytes(buffer[..4].try_into().unwrap());
    let size = u32::from_le_bytes(buffer[4..8].try_into().unwrap()) as usize;
    ensure!(size <= MAX_FRAME, "Discord IPC frame too large");
    if buffer.len() < size + 8 {
        return Ok(None);
    }
    let payload = buffer[8..8 + size].to_vec();
    buffer.drain(..8 + size);
    Ok(Some((opcode, payload)))
}

struct Connection {
    pipe: std::fs::File,
    buffer: Vec<u8>,
    ready: bool,
    started: Instant,
    last_sent: Option<Value>,
    pending: Option<(String, Instant, bool)>,
    last_write: Instant,
}

impl Connection {
    fn connect(id: &str) -> Result<Self> {
        #[cfg(windows)]
        {
            for index in 0..10 {
                if let Ok(connection) =
                    Self::connect_path(&format!(r"\\.\pipe\discord-ipc-{index}"), id)
                {
                    return Ok(connection);
                }
            }
        }
        let _ = id;
        bail!("Discord desktop IPC is unavailable")
    }

    #[cfg(windows)]
    fn connect_path(path: &str, id: &str) -> Result<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Pipes::{
            PIPE_NOWAIT, PIPE_READMODE_BYTE, SetNamedPipeHandleState,
        };
        let pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)?;
        let mode = PIPE_NOWAIT | PIPE_READMODE_BYTE;
        ensure!(
            unsafe {
                SetNamedPipeHandleState(
                    pipe.as_raw_handle(),
                    &mode,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            } != 0,
            "Could not set nonblocking Discord IPC"
        );
        let mut connection = Self {
            pipe,
            buffer: vec![],
            ready: false,
            started: Instant::now(),
            last_sent: None,
            pending: None,
            last_write: Instant::now() - Duration::from_secs(2),
        };
        connection.send(0, &serde_json::to_vec(&json!({"v":1,"client_id":id}))?)?;
        Ok(connection)
    }

    fn send(&mut self, opcode: u32, payload: &[u8]) -> Result<()> {
        self.pipe
            .write_all(&frame(opcode, payload)?)
            .context("Discord IPC write failed")
    }

    fn poll(&mut self) -> Result<Option<Status>> {
        let mut status = None;
        let mut bytes = [0; 8192];
        for _ in 0..8 {
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawHandle;
                use windows_sys::Win32::System::Pipes::PeekNamedPipe;
                let mut available = 0;
                if unsafe {
                    PeekNamedPipe(
                        self.pipe.as_raw_handle(),
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                        &mut available,
                        std::ptr::null_mut(),
                    )
                } == 0
                {
                    return Err(std::io::Error::last_os_error().into());
                }
                // A nonblocking Windows byte pipe can return a successful zero
                // byte read when still connected but empty. Peek distinguishes
                // that state from a disconnected peer before asking std::File.
                if available == 0 {
                    break;
                }
            }
            match self.pipe.read(&mut bytes) {
                Ok(0) => bail!("Discord closed IPC"),
                Ok(count) => self.buffer.extend_from_slice(&bytes[..count]),
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.raw_os_error() == Some(232) =>
                {
                    break;
                }
                Err(error) => return Err(error.into()),
            }
            while let Some((opcode, payload)) = take_frame(&mut self.buffer)? {
                match opcode {
                    1 => {
                        let data: Value = serde_json::from_slice(&payload)?;
                        if data["evt"] == "ERROR" {
                            bail!(
                                "{}",
                                data["data"]["message"]
                                    .as_str()
                                    .unwrap_or("Discord rejected the activity")
                            );
                        }
                        if data["evt"] == "READY" {
                            self.ready = true;
                            status = Some(Status::Ready);
                        } else if let Some((nonce, _, sharing)) = &self.pending
                            && data["nonce"].as_str() == Some(nonce)
                            && data["cmd"] == "SET_ACTIVITY"
                        {
                            status = Some(if *sharing {
                                Status::Sharing
                            } else {
                                Status::Ready
                            });
                            self.pending = None;
                        }
                    }
                    2 => bail!("Discord closed IPC"),
                    3 => self.send(4, &payload)?, // Reply to heartbeat without retaining user data.
                    4 => {}
                    _ => bail!("Unknown Discord IPC opcode"),
                }
            }
        }
        ensure!(
            self.ready || self.started.elapsed() < Duration::from_secs(10),
            "Discord handshake timed out"
        );
        ensure!(
            self.pending
                .as_ref()
                .is_none_or(|(_, at, _)| at.elapsed() < Duration::from_secs(10)),
            "Discord did not acknowledge the activity"
        );
        Ok(status)
    }

    fn publish(&mut self, activity: Value) -> Result<()> {
        let nonce = uuid::Uuid::new_v4().to_string();
        self.send(1, &serde_json::to_vec(&json!({"cmd":"SET_ACTIVITY", "args":{"pid":std::process::id(), "activity":activity}, "nonce":nonce}))?)?;
        self.pending = Some((nonce, Instant::now(), !activity.is_null()));
        self.last_sent = Some(activity);
        self.last_write = Instant::now();
        Ok(())
    }
}

fn run(shared: Arc<Mutex<Shared>>, connect: impl Fn(&str) -> Result<Connection>) {
    let mut connection: Option<Connection> = None;
    let mut client_id = String::new();
    let mut timeline = Timeline::default();
    let mut retry = Instant::now();
    loop {
        let (snapshot, stop) = {
            let state = shared.lock().unwrap();
            (state.snapshot.clone(), state.stop)
        };
        let set_status = |status| {
            shared.lock().unwrap().status = status;
        };
        if stop || !snapshot.settings.enabled || client_id != snapshot.settings.application_id {
            if let Some(mut old) = connection.take() {
                let _ = old.publish(Value::Null);
            }
            timeline = Timeline::default();
            retry = Instant::now();
            client_id = snapshot.settings.application_id.clone();
        }
        if stop {
            break;
        }
        if !snapshot.settings.enabled {
            set_status(Status::Disabled);
        } else if !valid_application_id(&client_id) {
            set_status(Status::MissingApplicationId);
        } else if !cfg!(windows) {
            set_status(Status::Unsupported);
        } else {
            if connection.is_none() && Instant::now() >= retry {
                match connect(&client_id) {
                    Ok(client) => {
                        connection = Some(client);
                        set_status(Status::Connecting);
                    }
                    Err(_) => {
                        retry = Instant::now() + Duration::from_secs(5);
                        set_status(Status::WaitingForDiscord);
                    }
                }
            }
            if let Some(client) = connection.as_mut() {
                let result = (|| -> Result<()> {
                    if let Some(status) = client.poll()? {
                        set_status(status);
                    }
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    let next = activity(&snapshot, now, &mut timeline);
                    if client.ready
                        && client.pending.is_none()
                        && client.last_sent.as_ref() != Some(&next)
                        && (next.is_null() || client.last_write.elapsed() >= Duration::from_secs(1))
                    {
                        client.publish(next)?;
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    connection = None;
                    retry = Instant::now() + Duration::from_secs(5);
                    set_status(Status::Error(error.to_string().chars().take(240).collect()));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn snapshot() -> Snapshot {
        Snapshot {
            settings: DiscordPreferences {
                enabled: true,
                ..Default::default()
            },
            track: Some(Track {
                id: 1,
                title: "Трек / Track".into(),
                artist: "Автор".into(),
                source_url: Some(
                    "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=test".into(),
                ),
                file_path: "private/music.wav".into(),
                duration_ms: Some(180000),
                created_at: String::new(),
            }),
            paused: false,
            artwork_url: None,
            position_ms: 30000,
        }
    }
    #[test]
    fn artwork_follows_visibility_pause_and_track_changes_without_exposing_hidden_text() {
        let mut snapshot = snapshot();
        let mut clock = Timeline::default();
        snapshot.artwork_url = Some("https://i.scdn.co/image/cover-a".into());
        let full = activity(&snapshot, 1000, &mut clock);
        assert_eq!(
            full["assets"]["large_image"],
            "https://i.scdn.co/image/cover-a"
        );
        assert!(full["assets"].get("large_text").is_none());
        snapshot.settings.show_artwork = false;
        assert!(
            activity(&snapshot, 1000, &mut clock)
                .get("assets")
                .is_none()
        );
        snapshot.settings.show_artwork = true;
        snapshot.settings.show_title = false;
        snapshot.settings.show_artist = false;
        assert!(
            activity(&snapshot, 1000, &mut clock)["assets"]
                .get("large_text")
                .is_none()
        );
        snapshot.paused = true;
        assert!(activity(&snapshot, 1000, &mut clock).is_null());
        snapshot.settings.show_paused = true;
        assert_eq!(
            activity(&snapshot, 1000, &mut clock)["assets"]["large_image"],
            full["assets"]["large_image"]
        );
        snapshot.track.as_mut().unwrap().id = 2;
        snapshot.artwork_url = None;
        assert!(
            activity(&snapshot, 1000, &mut clock)
                .get("assets")
                .is_none()
        );
        snapshot.artwork_url = Some("file:///private/cover.png".into());
        assert!(
            activity(&snapshot, 1000, &mut clock)
                .get("assets")
                .is_none()
        );
    }

    #[test]
    fn activity_respects_visibility_pause_seek_and_spotify_button() {
        let mut snapshot = snapshot();
        let mut clock = Timeline::default();
        let full = activity(&snapshot, 1000, &mut clock);
        assert!(full.get("assets").is_none());
        assert_eq!(full["type"], 2);
        assert_eq!(full["details"], "Трек / Track");
        assert_eq!(full["state"], "Автор");
        assert_eq!(full["timestamps"], json!({"start":970,"end":1150}));
        assert_eq!(
            full["buttons"][0],
            json!({"label":"Слушать SHARD","url":"https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"})
        );
        for field in ["details", "state", "timestamps", "buttons"] {
            snapshot.settings.show_title = field != "details";
            snapshot.settings.show_artist = field != "state";
            snapshot.settings.show_time = field != "timestamps";
            snapshot.settings.show_button = field != "buttons";
            let selective = activity(&snapshot, 1000, &mut clock);
            assert!(selective.get(field).is_none());
            for other in ["details", "state", "timestamps", "buttons"] {
                if other != field {
                    assert_eq!(selective[other], full[other]);
                }
            }
        }
        snapshot.settings = DiscordPreferences {
            enabled: true,
            ..Default::default()
        };
        snapshot.position_ms += 1000;
        assert_eq!(activity(&snapshot, 1001, &mut clock), full);
        snapshot.position_ms = 90000;
        assert_eq!(
            activity(&snapshot, 1001, &mut clock)["timestamps"]["start"],
            911
        );
        snapshot.paused = true;
        assert!(activity(&snapshot, 1002, &mut clock).is_null());
        snapshot.settings.show_paused = true;
        let paused = activity(&snapshot, 1002, &mut clock);
        assert!(paused.get("assets").is_none());
        assert!(paused.get("timestamps").is_none());
        assert!(paused["state"].as_str().unwrap().contains("1:30 / 3:00"));
        snapshot.paused = false;
        snapshot.settings.show_title = false;
        snapshot.settings.show_artist = false;
        snapshot.settings.show_time = false;
        snapshot.settings.show_button = false;
        let hidden = activity(&snapshot, 1003, &mut clock);
        for key in ["details", "state", "timestamps", "buttons"] {
            assert!(hidden.get(key).is_none());
        }
        assert!(!hidden.to_string().contains("private"));
        snapshot.track = None;
        assert!(activity(&snapshot, 1004, &mut clock).is_null());
    }
    #[test]
    fn search_button_encodes_reserved_metadata_for_discord_uri_validation() {
        let mut snapshot = snapshot();
        let track = snapshot.track.as_mut().unwrap();
        track.source_url = None;
        track.title = "[Live] | ^".into();
        track.artist = "A / B".into();
        let payload = activity(&snapshot, 1000, &mut Timeline::default());
        assert_eq!(payload["buttons"][0]["url"],
            "https://open.spotify.com/search/%5BLive%5D%20%7C%20%5E%20A%20%2F%20B");
    }

    #[test]
    fn search_button_preserves_unicode_and_literal_punctuation_in_one_uri_component() {
        let mut track = snapshot().track.unwrap();
        track.source_url = None;
        for title in [
            "Песня [live] 🎵 / remix #1?",
            "A+B 100% \\\"<>`{}|^[]",
            "First\nsecond\tpart",
            &"🎵".repeat(1000),
        ] {
            track.title = title.into();
            let url = spotify_url(&track);
            assert!(url.len() < 512);
            let component = url.strip_prefix("https://open.spotify.com/search/").unwrap();
            assert!(component.bytes().all(|b| b.is_ascii_alphanumeric()
                || matches!(b, b'-' | b'.' | b'_' | b'~' | b'%')));
            let encoded_query = format!("q={component}");
            let decoded: Vec<_> = url::form_urlencoded::parse(encoded_query.as_bytes()).collect();
            assert_eq!(decoded.len(), 1);
            assert_eq!(decoded[0].1, text(&format!("{} {}", track.title, track.artist)).unwrap());
        }
    }

    #[test]
    fn local_sources_use_encoded_spotify_search_and_frames_handle_fragmentation() {
        let mut track = snapshot().track.unwrap();
        track.source_url = Some("https://example.org/music".into());
        let link = url::Url::parse(&spotify_url(&track)).unwrap();
        assert_eq!(link.host_str(), Some("open.spotify.com"));
        assert!(link.path().starts_with("/search/"));
        assert!(link.query().is_none());
        track.title = "🎵".repeat(1000);
        track.artist = "Автор".repeat(1000);
        assert!(spotify_url(&track).len() < 512);
        let bounded = text(&track.title).unwrap();
        assert!(bounded.len() <= 128);
        assert!(bounded.chars().all(|c| c == '🎵'));
        let data = frame(3, b"heartbeat").unwrap();
        let mut received = vec![];
        for byte in &data[..data.len() - 1] {
            received.push(*byte);
            assert!(take_frame(&mut received).unwrap().is_none());
        }
        received.push(*data.last().unwrap());
        assert_eq!(
            take_frame(&mut received).unwrap(),
            Some((3, b"heartbeat".to_vec()))
        );
        assert!(received.is_empty());
        received.extend_from_slice(&1u32.to_le_bytes());
        received.extend_from_slice(&((MAX_FRAME + 1) as u32).to_le_bytes());
        assert!(take_frame(&mut received).is_err());
        assert!(valid_application_id("123456789012345678"));
        for id in ["", "123", "token.secret.value", "18446744073709551616"] {
            assert!(!valid_application_id(id));
        }
    }

    #[cfg(windows)]
    mod ipc {
        use super::*;
        use std::{
            fs::File,
            os::windows::io::{AsRawHandle, FromRawHandle},
            sync::mpsc,
        };
        use windows_sys::Win32::{
            Foundation::{ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
            Storage::FileSystem::PIPE_ACCESS_DUPLEX,
            System::Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
            },
        };

        fn server() -> (String, File) {
            let path = format!(r"\\.\pipe\shard-discord-test-{}", uuid::Uuid::new_v4());
            let wide: Vec<_> = path.encode_utf16().chain(Some(0)).collect();
            let handle = unsafe {
                CreateNamedPipeW(
                    wide.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    65536,
                    65536,
                    0,
                    std::ptr::null(),
                )
            };
            assert_ne!(handle, INVALID_HANDLE_VALUE);
            (path, unsafe { File::from_raw_handle(handle) })
        }
        fn accept(pipe: &File) {
            let ok = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) };
            assert!(ok != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED);
        }
        fn read_frame(pipe: &mut File) -> (u32, Value) {
            let mut header = [0; 8];
            pipe.read_exact(&mut header).unwrap();
            let op = u32::from_le_bytes(header[..4].try_into().unwrap());
            let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
            assert!(size <= MAX_FRAME);
            let mut bytes = vec![0; size];
            pipe.read_exact(&mut bytes).unwrap();
            (op, serde_json::from_slice(&bytes).unwrap())
        }
        fn send(pipe: &mut File, op: u32, value: Value) {
            pipe.write_all(&frame(op, &serde_json::to_vec(&value).unwrap()).unwrap())
                .unwrap();
        }
        fn until(mut ready: impl FnMut() -> bool) {
            let deadline = Instant::now() + Duration::from_secs(8);
            while !ready() {
                assert!(Instant::now() < deadline, "Discord IPC test timed out");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        #[test]
        fn handshake_fragmented_ready_ping_activity_ack_and_clear() {
            let (path, mut pipe) = server();
            let (seen, received) = mpsc::channel();
            let (release, done) = mpsc::channel();
            let server = std::thread::spawn(move || {
                accept(&pipe);
                let (op, data) = read_frame(&mut pipe);
                assert_eq!(op, 0);
                assert_eq!(data, json!({"v":1,"client_id":"1575139799688286309"}));
                let ready = frame(
                    1,
                    br#"{"evt":"READY","data":{"ignored_user":"must not be retained"}}"#,
                )
                .unwrap();
                send(&mut pipe, 3, json!({"ping":1}));
                pipe.write_all(&ready[..5]).unwrap();
                std::thread::sleep(Duration::from_millis(40));
                pipe.write_all(&ready[5..]).unwrap();
                let (op, pong) = read_frame(&mut pipe);
                assert_eq!(op, 4);
                assert_eq!(pong, json!({"ping":1}));
                for sharing in [true, false] {
                    let (op, command) = read_frame(&mut pipe);
                    assert_eq!(op, 1);
                    assert_eq!(command["cmd"], "SET_ACTIVITY");
                    assert_eq!(command["args"]["activity"].is_null(), !sharing);
                    if sharing {
                        let activity = &command["args"]["activity"];
                        assert_eq!(
                            activity["assets"]["large_image"],
                            "https://i.scdn.co/image/test-cover"
                        );
                        assert_eq!(
                            activity["buttons"][0],
                            json!({
                                "label":"Слушать SHARD",
                                "url":"https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"
                            })
                        );
                    }
                    send(
                        &mut pipe,
                        1,
                        json!({"cmd":"SET_ACTIVITY","nonce":command["nonce"],"data":{}}),
                    );
                    seen.send(sharing).unwrap();
                }
                done.recv_timeout(Duration::from_secs(8)).unwrap();
            });
            let mut client = Connection::connect_path(&path, "1575139799688286309").unwrap();
            until(|| {
                client.poll().unwrap();
                client.ready
            });
            let mut snapshot = snapshot();
            snapshot.artwork_url = Some("https://i.scdn.co/image/test-cover".into());
            client
                .publish(activity(&snapshot, 1000, &mut Timeline::default()))
                .unwrap();
            assert!(received.recv_timeout(Duration::from_secs(8)).unwrap());
            until(|| client.poll().unwrap() == Some(Status::Sharing));
            client.publish(Value::Null).unwrap();
            assert!(!received.recv_timeout(Duration::from_secs(8)).unwrap());
            until(|| client.poll().unwrap() == Some(Status::Ready));
            release.send(()).unwrap();
            server.join().unwrap();
            until(|| client.poll().is_err());
        }

        #[test]
        fn worker_reconnects_and_clears_on_disable_without_contacting_real_discord() {
            let (path, mut pipe) = server();
            let (seen, received) = mpsc::channel();
            let server = std::thread::spawn(move || {
                accept(&pipe);
                read_frame(&mut pipe);
                send(&mut pipe, 1, json!({"evt":"READY"}));
                let (_, command) = read_frame(&mut pipe);
                assert!(!command["args"]["activity"].is_null());
                send(
                    &mut pipe,
                    1,
                    json!({"cmd":"SET_ACTIVITY","nonce":command["nonce"]}),
                );
                seen.send(()).unwrap();
                let (_, command) = read_frame(&mut pipe);
                assert!(command["args"]["activity"].is_null());
            });
            let shared = Arc::new(Mutex::new(Shared {
                snapshot: snapshot(),
                status: Status::Disabled,
                stop: false,
            }));
            let mut desired = snapshot();
            desired.settings.application_id = "1575139799688286309".into();
            shared.lock().unwrap().snapshot = desired;
            let state = shared.clone();
            let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let count = attempts.clone();
            let worker = std::thread::spawn(move || {
                run(state, move |id| {
                    if count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 {
                        bail!("Mock Discord starts later");
                    }
                    Connection::connect_path(&path, id)
                })
            });
            received.recv_timeout(Duration::from_secs(8)).unwrap();
            until(|| shared.lock().unwrap().status == Status::Sharing);
            shared.lock().unwrap().snapshot.settings.enabled = false;
            until(|| shared.lock().unwrap().status == Status::Disabled);
            shared.lock().unwrap().stop = true;
            worker.join().unwrap();
            server.join().unwrap();
            assert!(attempts.load(std::sync::atomic::Ordering::Relaxed) >= 2);
        }

        #[test]
        #[ignore = "requires the local Discord desktop client; handshake only, publishes no activity"]
        fn local_discord_accepts_shard_application_id() {
            let mut client = Connection::connect("1575139799688286309").unwrap();
            until(|| {
                client.poll().unwrap();
                client.ready
            });
        }
    }
}
