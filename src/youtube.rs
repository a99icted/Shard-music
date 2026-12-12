use crate::{download_tools::DownloadTools, models::Track, services::validate_youtube_url};
use crate::{i18n::tr, localized_format};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[path = "youtube/search.rs"]
pub mod search;

#[derive(Debug, Clone)]
pub struct YoutubeProgress {
    pub completed: usize,
    pub total: usize,
    pub current_title: Option<String>,
}

impl YoutubeProgress {
    pub fn message(&self) -> String {
        if self.total == 0 {
            return tr("Получаем список треков…").into();
        }
        match &self.current_title {
            Some(title) => localized_format!(
                "Скачиваем {} из {}: {}",
                "Downloading {} of {}: {}",
                self.completed + 1,
                self.total,
                title
            ),
            None => localized_format!(
                "Обработано треков: {} из {}",
                "Tracks processed: {} of {}",
                self.completed,
                self.total
            ),
        }
    }
}

#[derive(Debug)]
pub struct YoutubeFailure {
    pub title: String,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct YoutubeDownloadReport {
    pub tracks: Vec<Track>,
    /// Successful entries, including reused duplicates, with original batch indices.
    pub resolved_tracks: Vec<(usize, Track)>,
    pub reused: usize,
    pub failures: Vec<YoutubeFailure>,
    pub total: usize,
    pub playlist_id: Option<i64>,
    pub cancelled: bool,
}

impl YoutubeDownloadReport {
    pub fn message(&self) -> String {
        localized_format!(
            "{}Добавлено треков: {} из {}. Без новых копий: {}. Ошибок: {}.",
            "{}Tracks added: {} of {}. Reused: {}. Errors: {}.",
            if self.cancelled {
                tr("Загрузка остановлена. ")
            } else {
                ""
            },
            self.tracks.len(),
            self.total,
            self.reused,
            self.failures.len()
        )
    }
    pub fn error_details(&self) -> Option<String> {
        (!self.failures.is_empty()).then(|| {
            self.failures
                .iter()
                .map(|error| format!("{}: {}", error.title, error.message))
                .collect::<Vec<_>>()
                .join("\n\n")
        })
    }
}

#[derive(Default, Deserialize)]
pub(crate) struct DownloadInfo {
    pub thumbnail: Option<String>,
    #[serde(skip)]
    pub thumbnail_fallback: Option<String>,
    pub title: Option<String>,
    pub track: Option<String>,
    pub artist: Option<String>,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
}

#[derive(Clone, Default)]
pub(crate) struct YoutubeEntry {
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<i64>,
    pub url: Option<url::Url>,
}
pub(crate) struct YoutubePlaylist {
    pub title: String,
    pub entries: Vec<YoutubeEntry>,
}
pub(crate) struct DownloadedAudio {
    pub path: PathBuf,
    pub info: DownloadInfo,
}

pub(crate) trait YoutubeSource {
    fn artwork_url(&self) -> Option<&str> {
        None
    }
    fn playlist(&self, url: &url::Url, cancel: &AtomicBool) -> Result<YoutubePlaylist>;
    fn entry(&self, url: &url::Url, _: &AtomicBool) -> Result<YoutubeEntry> {
        Ok(YoutubeEntry {
            title: tr("Трек YouTube").into(),
            url: Some(url.clone()),
            ..Default::default()
        })
    }
    fn track(&self, url: &url::Url, staging: &Path, cancel: &AtomicBool)
    -> Result<DownloadedAudio>;
}

pub(crate) struct YoutubeClient {
    tools: DownloadTools,
    cookies: Option<crate::download_tools::DownloadCookies>,
    // yt-dlp saves cookie jars on exit. Each client owns a writable snapshot so
    // parallel downloads never rewrite the selected export or each other's jar.
    _cookie_file: Option<tempfile::NamedTempFile>,
}

impl YoutubeClient {
    pub(crate) fn search_candidates(
        &self,
        title: &str,
        artist: &str,
        duration_ms: Option<u64>,
        cancel: &AtomicBool,
    ) -> Result<Vec<url::Url>> {
        let mut command = self.command();
        command
            .args([
                "--flat-playlist",
                "--dump-single-json",
                "--skip-download",
                "--",
            ])
            .arg(format!("ytsearch5:{artist} {title} audio"));
        let output = run_command(command, cancel, Duration::from_secs(120))?;
        ensure!(output.success, "yt-dlp: {}", output.error());
        select_search_results(&output.stdout, title, artist, duration_ms)
    }

    pub fn new(data_directory: &Path) -> Result<Self> {
        Self::with_cookies(data_directory, None)
    }

    pub(crate) fn with_cookies(
        data_directory: &Path,
        cookies: Option<crate::download_tools::DownloadCookies>,
    ) -> Result<Self> {
        let cookie_file = match &cookies {
            Some(crate::download_tools::DownloadCookies::File(path)) => Some(cookie_snapshot(path)?),
            _ => None,
        };
        let cookies = cookie_file.as_ref().map_or(cookies, |file| {
            Some(crate::download_tools::DownloadCookies::File(file.path().into()))
        });
        Ok(Self {
            tools: DownloadTools::discover(data_directory)?,
            cookies,
            _cookie_file: cookie_file,
        })
    }
    fn command(&self) -> Command {
        let mut command = self.tools.command();
        command.args([
            "--ignore-config",
            "--no-colors",
            "--no-progress",
            "--socket-timeout",
            "30",
            "--retries",
            "2",
        ]);
        if let Some(cookies) = &self.cookies {
            cookies.apply(&mut command);
        }
        command
    }
}

fn cookie_snapshot(path: &Path) -> Result<tempfile::NamedTempFile> {
    use std::io::Write;
    let file = fs::File::open(path).with_context(|| localized_format!(
        "Не удалось открыть файл cookies: {}. Выберите доступный cookies.txt или выключите cookies.",
        "Could not open cookies file: {}. Choose an accessible cookies.txt or turn cookies off.",
        path.display()
    ))?;
    ensure!(
        file.metadata()?.is_file(),
        localized_format!(
            "Выберите файл cookies.txt, а не папку.",
            "Choose a cookies.txt file, not a directory."
        )
    );
    let mut bytes = Vec::new();
    file.take(16 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 16 * 1024 * 1024,
        "cookies.txt exceeds 16 MiB"
    );
    validate_cookie_export(&bytes)?;
    let mut snapshot = tempfile::Builder::new()
        .prefix("shard-cookies-")
        .suffix(".txt")
        .tempfile()?;
    snapshot.write_all(&bytes)?;
    snapshot.flush()?;
    Ok(snapshot)
}

fn validate_cookie_export(bytes: &[u8]) -> Result<()> {
    let invalid = || {
        localized_format!(
            "Нужен экспортированный cookies.txt в формате Netscape, как для spotDL --cookie-file. База Cookies браузера и JSON не подходят.",
            "Choose an exported Netscape cookies.txt, as for spotDL --cookie-file. A browser Cookies database or JSON is not supported."
        )
    };
    let text = std::str::from_utf8(bytes).map_err(|_| anyhow::anyhow!(invalid()))?;
    ensure!(
        text.lines().next().is_some_and(|line| {
            line.starts_with("# Netscape HTTP Cookie File")
                || line.starts_with("# HTTP Cookie File")
        }),
        "{}",
        invalid()
    );
    let mut count = 0;
    for line in text.lines().skip(1) {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        ensure!(
            fields.len() == 7
                && !fields[0].is_empty()
                && matches!(fields[1], "TRUE" | "FALSE")
                && matches!(fields[3], "TRUE" | "FALSE")
                && (fields[4].is_empty() || fields[4].parse::<u64>().is_ok()),
            "{}",
            invalid()
        );
        count += 1;
    }
    ensure!(
        count > 0,
        "{}",
        localized_format!(
            "Файл cookies.txt пуст. Экспортируйте cookies после входа в YouTube и выберите файл заново.",
            "The cookies.txt file is empty. Export cookies after signing into YouTube and select the file again."
        )
    );
    Ok(())
}

fn normalized(input: &str) -> Vec<String> {
    input
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn select_search_results(
    json: &[u8],
    title: &str,
    artist: &str,
    duration_ms: Option<u64>,
) -> Result<Vec<url::Url>> {
    let data: serde_json::Value = serde_json::from_slice(json)?;
    let entries = data["entries"]
        .as_array()
        .context(tr("YouTube не вернул результаты поиска"))?;
    let title_words = normalized(title);
    let artist_words = normalized(artist);
    let mut candidates = Vec::new();
    for entry in entries {
        let name = entry["title"].as_str().unwrap_or_default();
        let words = normalized(&format!(
            "{name} {} {}",
            entry["uploader"].as_str().unwrap_or_default(),
            entry["channel"].as_str().unwrap_or_default()
        ));
        let coverage = |needle: &[String]| {
            needle.iter().filter(|w| words.contains(w)).count() as f64 / needle.len().max(1) as f64
        };
        let title_score = coverage(&title_words);
        let artist_score = coverage(&artist_words);
        if title_score < 0.6 || artist_score < 0.3 {
            continue;
        }
        let mut score = title_score * 6. + artist_score * 4.;
        if let (Some(expected), Some(actual)) = (duration_ms, entry["duration"].as_f64()) {
            let difference = (expected as f64 / 1000. - actual).abs();
            if difference > 30_f64.max(expected as f64 / 1000. * 0.2) {
                continue;
            }
            score += 3. * (1. - difference / 30.).max(0.);
        }
        let requested = normalized(&format!("{title} {artist}"));
        for variant in ["cover", "remix", "live", "karaoke", "sped", "slowed"] {
            if words.iter().any(|w| w == variant) && !requested.iter().any(|w| w == variant) {
                score -= 4.;
            }
        }
        if let Some(id) = entry["id"].as_str().filter(|id| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) {
            candidates.push((score, format!("https://www.youtube.com/watch?v={id}")));
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut urls = Vec::new();
    for (_, candidate) in candidates.into_iter().filter(|c| c.0 >= 7.) {
        let url = url::Url::parse(&candidate)?;
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    ensure!(
        !urls.is_empty(),
        tr("На YouTube не найдено подходящего совпадения")
    );
    Ok(urls)
}

impl YoutubeSource for YoutubeClient {
    fn entry(&self, url: &url::Url, cancel: &AtomicBool) -> Result<YoutubeEntry> {
        let mut command = self.command();
        command
            .args([
                "--no-playlist",
                "--dump-single-json",
                "--skip-download",
                "--",
            ])
            .arg(url.as_str());
        let output = run_command(command, cancel, Duration::from_secs(120))?;
        ensure!(output.success, "yt-dlp: {}", output.error());
        let info: DownloadInfo = serde_json::from_slice(&output.stdout)?;
        Ok(YoutubeEntry {
            title: info
                .track
                .or(info.title)
                .unwrap_or_else(|| tr("Трек YouTube").into()),
            artist: info.artist.or(info.uploader).unwrap_or_default(),
            duration_ms: info
                .duration
                .filter(|v| v.is_finite() && *v >= 0.)
                .map(|v| (v * 1000.) as i64),
            url: Some(url.clone()),
        })
    }
    fn playlist(&self, url: &url::Url, cancel: &AtomicBool) -> Result<YoutubePlaylist> {
        let mut command = self.command();
        command
            .args([
                "--yes-playlist",
                "--flat-playlist",
                "--dump-single-json",
                "--skip-download",
                "--ignore-errors",
                "--",
            ])
            .arg(url.as_str());
        let output = run_command(command, cancel, Duration::from_secs(180))?;
        match parse_playlist(&output.stdout) {
            Ok(playlist) => Ok(playlist),
            Err(_) if !output.success => bail!("yt-dlp: {}", output.error()),
            Err(error) => Err(error),
        }
    }

    fn track(
        &self,
        url: &url::Url,
        staging: &Path,
        cancel: &AtomicBool,
    ) -> Result<DownloadedAudio> {
        let mut command = self.command();
        command
            .args([
                "--no-playlist",
                "--no-overwrites",
                "--write-info-json",
                "--extract-audio",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
                "--output",
            ])
            .arg(staging.join("track.%(ext)s"))
            .arg("--")
            .arg(url.as_str());
        let output = run_command(command, cancel, Duration::from_secs(600))?;
        ensure!(output.success, "yt-dlp: {}", output.error());
        let info = serde_json::from_slice(&fs::read(staging.join("track.info.json"))?)
            .context(tr("Не удалось прочитать метаданные загрузки"))?;
        Ok(DownloadedAudio {
            path: staging.join("track.mp3"),
            info,
        })
    }
}

/// A video URL carrying `list` means the entire playlist, including when it is a youtu.be link.
pub(crate) fn playlist_url(url: &url::Url) -> Option<url::Url> {
    let list = url.query_pairs().find_map(|(key, value)| {
        (key == "list" && !value.trim().is_empty()).then(|| value.into_owned())
    })?;
    let mut playlist = url::Url::parse("https://www.youtube.com/playlist").expect("static URL");
    playlist.query_pairs_mut().append_pair("list", &list);
    Some(playlist)
}

#[derive(Deserialize)]
struct FlatPlaylist {
    title: Option<String>,
    entries: Vec<Option<FlatEntry>>,
}
#[derive(Deserialize)]
struct FlatEntry {
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
    webpage_url: Option<String>,
    track: Option<String>,
    artist: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
}

fn parse_playlist(json: &[u8]) -> Result<YoutubePlaylist> {
    let flat: FlatPlaylist =
        serde_json::from_slice(json).context(tr("Не удалось прочитать список треков YouTube"))?;
    ensure!(
        !flat.entries.is_empty(),
        tr("В плейлисте нет доступных для просмотра треков")
    );
    let entries = flat
        .entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let Some(entry) = entry else {
                return YoutubeEntry {
                    title: localized_format!(
                        "Недоступный трек №{}",
                        "Unavailable track #{}",
                        index + 1
                    ),
                    url: None,
                    ..Default::default()
                };
            };
            let url = entry
                .id
                .filter(|id| {
                    !id.is_empty()
                        && id.len() <= 64
                        && id
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                })
                .and_then(|id| {
                    url::Url::parse(&format!("https://www.youtube.com/watch?v={id}")).ok()
                })
                .or_else(|| {
                    entry
                        .webpage_url
                        .or(entry.url)
                        .and_then(|url| validate_youtube_url(&url).ok())
                        .filter(|url| playlist_url(url).is_none())
                });
            YoutubeEntry {
                title: entry
                    .track
                    .or(entry.title)
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| localized_format!("Трек №{}", "Track #{}", index + 1)),
                url,
                artist: entry.artist.or(entry.uploader).unwrap_or_default(),
                duration_ms: entry
                    .duration
                    .filter(|v| v.is_finite() && *v >= 0.)
                    .map(|v| (v * 1000.) as i64),
            }
        })
        .collect();
    Ok(YoutubePlaylist {
        title: flat
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(tr("Плейлист YouTube").into()),
        entries,
    })
}

#[derive(Debug)]
struct ProcessOutput {
    success: bool,
    exit_code: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
}
impl ProcessOutput {
    fn error(&self) -> String {
        let reason = if self.stderr.trim().is_empty() {
            tr("Загрузчик завершился с ошибкой")
        } else {
            self.stderr.trim()
        };
        let reason = match self.exit_code {
            Some(code) => format!("{reason}\nExit code: {code}"),
            None => reason.to_owned(),
        };
        let lower = self.stderr.to_ascii_lowercase();
        if lower.contains("cookie") && ["database", "dpapi", "decrypt", "permission denied"].iter().any(|part| lower.contains(part)) {
            format!("ERROR: {}\n\n{reason}", localized_format!(
                "Не удалось прочитать cookies браузера. Это база cookies Chrome, а не музыкальная библиотека Shard. Выберите экспортированный cookies.txt в формате Netscape (как spotDL --cookie-file). Если база занята, полностью закройте Chrome. Защищённые cookies Windows могут требовать экспорта из браузера.",
                "Could not read browser cookies. This is Chrome's cookie database, separate from the Shard music library. Select an exported Netscape cookies.txt (as with spotDL --cookie-file). If the database is locked, fully close Chrome. Windows-protected cookies may require exporting from the browser."
            ))
        } else {
            reason
        }
    }
}

fn run_command(
    mut command: Command,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<ProcessOutput> {
    ensure!(!cancel.load(Ordering::Relaxed), tr("Загрузка остановлена"));
    // File-backed output avoids pipe deadlocks for large playlists and downloader logs.
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    command
        .stdout(Stdio::from(stdout.try_clone()?))
        .stderr(Stdio::from(stderr.try_clone()?));
    let mut process =
        crate::process_tree::DownloadProcess::spawn(&mut command).with_context(|| {
            localized_format!(
                "Не удалось запустить загрузчик {}",
                "Could not start downloader {}",
                command.get_program().to_string_lossy()
            )
        })?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
            process.stop();
            if cancel.load(Ordering::Relaxed) {
                bail!(tr("Загрузка остановлена"));
            }
            bail!(
                "{}",
                localized_format!(
                    "Превышено время ожидания YouTube ({} мин)",
                    "YouTube timed out ({} min)",
                    timeout.as_secs() / 60
                )
            );
        }
        if let Some(status) = process.child.try_wait()? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    // Release the whole tree even after success: helpers must not remain idle in the background.
    drop(process);
    stdout.seek(SeekFrom::Start(0))?;
    stderr.seek(SeekFrom::Start(0))?;
    let mut output = Vec::new();
    stdout.take(128 * 1024 * 1024).read_to_end(&mut output)?;
    let mut errors = Vec::new();
    stderr.take(32_768).read_to_end(&mut errors)?;
    Ok(ProcessOutput {
        success: status.success(),
        exit_code: status.code(),
        stdout: output,
        stderr: String::from_utf8_lossy(&errors).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cookie_modes_reach_every_youtube_command_without_shell_interpolation() {
        use crate::download_tools::DownloadCookies;
        let root = tempfile::tempdir().unwrap();
        let tools = root.path().join("tools");
        fs::create_dir(&tools).unwrap();
        for name in ["yt-dlp", "ffmpeg"] {
            fs::write(
                tools.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
                b"fixture",
            )
            .unwrap();
        }
        let path = root.path().join("cookies с пробелами & $.txt");
        let export = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tfixture\n";
        fs::write(&path, export).unwrap();
        for (cookies, expected) in [
            (None, vec![]),
            (
                Some(DownloadCookies::Chrome),
                vec!["--cookies-from-browser".into(), "chrome".into()],
            ),
            (
                Some(DownloadCookies::File(path.clone())),
                vec![
                    std::ffi::OsString::from("--cookies"),
                    path.clone().into_os_string(),
                ],
            ),
        ] {
            let client = YoutubeClient::with_cookies(root.path(), cookies).unwrap();
            let command = client.command();
            let args: Vec<_> = command.get_args().map(ToOwned::to_owned).collect();
            if expected.is_empty() {
                assert!(
                    !args
                        .iter()
                        .any(|arg| arg.to_string_lossy().starts_with("--cookies"))
                );
            } else if expected[0] == "--cookies" {
                assert_eq!(args[args.len() - 2], "--cookies");
                let snapshot = Path::new(&args[args.len() - 1]);
                assert_ne!(snapshot, path);
                assert_eq!(fs::read_to_string(snapshot).unwrap(), export);
                let second = YoutubeClient::with_cookies(
                    root.path(),
                    Some(DownloadCookies::File(path.clone())),
                )
                .unwrap();
                assert_ne!(snapshot, second._cookie_file.as_ref().unwrap().path());
                fs::write(snapshot, "updated jar").unwrap();
                assert_eq!(fs::read_to_string(&path).unwrap(), export);
                let snapshot = snapshot.to_path_buf();
                drop(client);
                assert!(!snapshot.exists());
            } else {
                assert_eq!(&args[args.len() - 2..], expected.as_slice());
            }
        }
        assert!(
            YoutubeClient::with_cookies(
                root.path(),
                Some(DownloadCookies::File(root.path().join("missing.txt")))
            )
            .is_err()
        );
        assert!(
            YoutubeClient::with_cookies(
                root.path(),
                Some(DownloadCookies::File(root.path().into()))
            )
            .is_err()
        );
    }

    #[test]
    fn cookie_exports_reject_browser_databases_json_empty_and_malformed_files() {
        for invalid in [
            b"SQLite format 3\0".as_slice(),
            br#"[{"name":"SID","value":"test"}]"#,
            b"# Netscape HTTP Cookie File\n",
            b"# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\tbad\tSID\tvalue\n",
            b"# Netscape HTTP Cookie File\nwrong row\n",
        ] {
            assert!(validate_cookie_export(invalid).is_err());
        }
        assert!(
            validate_cookie_export(
                b"# HTTP Cookie File\r\n#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t\tSID\tfixture\r\n"
            )
            .is_ok()
        );
    }

    #[test]
    fn browser_cookie_errors_explain_the_source_and_keep_original_diagnostics() {
        for message in [
            "ERROR: could not find chrome cookies database",
            "ERROR: Could not copy Chrome cookie database: database is locked",
            "ERROR: Failed to decrypt cookies with DPAPI",
        ] {
            let output = ProcessOutput {
                success: false,
                exit_code: Some(1),
                stdout: vec![],
                stderr: message.into(),
            };
            let error = output.error();
            assert!(error.starts_with("ERROR: "));
            assert!(error.contains("cookies.txt"));
            assert!(error.contains("spotDL --cookie-file"));
            assert!(error.contains(message));
        }
    }

    #[test]
    fn downloader_error_retains_exit_code_and_original_reason() {
        let output = ProcessOutput {
            success: false,
            exit_code: Some(1),
            stdout: vec![],
            stderr: "ERROR: HTTP Error 403: Forbidden".into(),
        };
        assert_eq!(output.error(), "ERROR: HTTP Error 403: Forbidden\nExit code: 1");
    }

    #[test]
    fn search_prefers_original_and_checks_artist_and_duration() {
        let data = br#"{"entries":[{"id":"aaaaaaaaaaa","title":"Artist Song live","duration":212},{"id":"bbbbbbbbbbb","title":"Artist Song official audio","duration":210},{"id":"ccccccccccc","title":"Someone Song","duration":210},{"id":"ddddddddddd","title":"Artist Song full album","duration":3600}]}"#;
        let candidates = select_search_results(data, "Song", "Artist", Some(210000)).unwrap();
        assert_eq!(candidates.len(), 2);
        assert!(candidates[0].as_str().ends_with("bbbbbbbbbbb"));
        assert!(candidates[1].as_str().ends_with("aaaaaaaaaaa"));
        assert!(select_search_results(data, "Different", "Other", None).is_err());
    }
    #[test]
    fn recognizes_playlist_links_and_strips_video_context() {
        for input in [
            "https://www.youtube.com/playlist?list=PL123",
            "https://youtube.com/watch?v=video&list=PL123&index=4",
            "https://youtu.be/video?list=PL123",
            "https://music.youtube.com/playlist?list=PL123",
        ] {
            assert_eq!(
                playlist_url(&validate_youtube_url(input).unwrap())
                    .unwrap()
                    .as_str(),
                "https://www.youtube.com/playlist?list=PL123"
            );
        }
        assert!(playlist_url(&validate_youtube_url("https://youtu.be/video").unwrap()).is_none());
        assert!(
            playlist_url(&validate_youtube_url("https://youtube.com/watch?v=video&list=").unwrap())
                .is_none()
        );
    }
    #[test]
    fn playlist_parser_preserves_order_duplicates_and_unavailable_entries() {
        let playlist = parse_playlist(br#"{"title":"Collection","entries":[{"id":"first","title":"One"},null,{"id":"second","title":"Two"},{"id":"first","title":"Again"},{"url":"https://evil.test/payload"}]}"#).unwrap();
        assert_eq!(playlist.title, "Collection");
        assert_eq!(playlist.entries.len(), 5);
        assert!(playlist.entries[1].url.is_none());
        assert_eq!(
            playlist.entries[2].url.as_ref().unwrap().query(),
            Some("v=second")
        );
        assert_eq!(playlist.entries[0].url, playlist.entries[3].url);
        assert!(playlist.entries[4].url.is_none());
        assert!(parse_playlist(br#"{"entries":[]}"#).is_err());
        assert!(parse_playlist(b"invalid").is_err());
    }

    #[test]
    fn playlist_parser_preserves_metadata_for_duplicate_detection() {
        let playlist = parse_playlist(br#"{"entries":[{"id":"first","title":"Video title","track":"Song","artist":"Artist","duration":180.25},{"id":"second","title":"Fallback","uploader":"Channel"}]}"#).unwrap();
        assert_eq!(playlist.entries[0].title, "Song");
        assert_eq!(playlist.entries[0].artist, "Artist");
        assert_eq!(playlist.entries[0].duration_ms, Some(180250));
        assert_eq!(playlist.entries[1].artist, "Channel");
        assert_eq!(playlist.entries[1].duration_ms, None);
    }

    #[cfg(windows)]
    #[test]
    fn cancelling_interrupts_a_running_downloader_process() {
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let signal = cancel.clone();
        let trigger = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            signal.store(true, Ordering::Relaxed);
        });
        let mut command = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe"),
        );
        command.args(["-n", "30", "127.0.0.1"]);
        let started = Instant::now();
        let error = run_command(command, &cancel, Duration::from_secs(60)).unwrap_err();
        trigger.join().unwrap();
        assert!(error.to_string().contains("остановлена"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
