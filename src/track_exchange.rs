//! Portable track metadata. Parsing is offline and never starts a download.
use crate::{i18n::tr, localized_format, models::Track, services::validate_music_url};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

pub const MAX_JSON_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_TRACKS: usize = 50_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    pub source_url: Option<String>,
    pub duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub ignored: bool,
}

impl From<&Track> for TrackMetadata {
    fn from(track: &Track) -> Self {
        Self {
            title: track.title.clone(),
            artist: track.artist.clone(),
            source_url: track.source_url.clone(),
            duration_ms: track.duration_ms,
            created_at: Some(track.created_at.clone()),
            favorite: false,
            ignored: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub playlists: Vec<PlaylistMetadata>,
    pub tracks: Vec<TrackMetadata>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaylistMetadata {
    pub name: String,
    /// Indices into the shared, deduplicated tracks array, in playlist order.
    pub tracks: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct RemoteTrackList {
    pub document: Document,
    pub unavailable: usize,
}

/// Save a complete metadata document without modifying an existing file on failure.
pub fn write(document: &Document, path: &Path) -> Result<usize> {
    document.validate()?;
    let bytes = serde_json::to_vec_pretty(document)?;
    ensure!(
        bytes.len() as u64 <= MAX_JSON_BYTES,
        tr("JSON-файл больше 32 МБ. Экспортируйте отдельные плейлисты.")
    );
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(document.tracks.len())
}

impl Document {
    pub fn new(playlist: Option<String>, tracks: Vec<TrackMetadata>) -> Self {
        let playlists = playlist
            .into_iter()
            .map(|name| PlaylistMetadata {
                name,
                tracks: (0..tracks.len()).collect(),
            })
            .collect();
        Self {
            format: "shard".into(),
            version: 1,
            playlists,
            tracks,
        }
    }

    pub fn downloadable_count(&self) -> usize {
        self.tracks
            .iter()
            .filter(|t| t.source_url.is_some())
            .count()
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "shard" && self.version == 1,
            tr("Неподдерживаемая версия JSON Shard")
        );
        ensure!(
            self.tracks.len() <= MAX_TRACKS,
            tr("В JSON слишком много треков")
        );
        ensure!(
            self.playlists.len() <= 1000,
            tr("В JSON слишком много плейлистов")
        );
        let mut memberships = 0usize;
        for playlist in &self.playlists {
            ensure!(
                !playlist.name.trim().is_empty() && playlist.name.chars().count() <= 100,
                tr("Название плейлиста должно содержать от 1 до 100 символов")
            );
            memberships = memberships.saturating_add(playlist.tracks.len());
            ensure!(
                memberships <= 1_000_000,
                tr("В JSON слишком много записей плейлистов")
            );
            ensure!(
                playlist
                    .tracks
                    .iter()
                    .all(|&index| index < self.tracks.len()),
                tr("В плейлисте JSON указан отсутствующий трек")
            );
        }
        for (index, track) in self.tracks.iter().enumerate() {
            let check = || -> Result<()> {
                ensure!(
                    !track.title.trim().is_empty() && track.title.len() <= 16_384,
                    tr("Некорректное название трека")
                );
                ensure!(
                    track.artist.len() <= 16_384,
                    tr("Слишком длинное имя исполнителя")
                );
                ensure!(
                    track.duration_ms.is_none_or(|v| v >= 0),
                    tr("Некорректная длительность трека")
                );
                ensure!(
                    !track.favorite || !track.ignored,
                    tr("Игнорируемый трек не может быть избранным")
                );
                if let Some(date) = &track.created_at {
                    ensure!(date.len() <= 128, tr("Некорректная дата добавления трека"));
                }
                if let Some(link) = &track.source_url {
                    track_url(link)?;
                }
                Ok(())
            };
            check().with_context(|| localized_format!("Трек №{}", "Track #{}", index + 1))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonFormat {
    Shard,
    Spotify,
    Youtube,
}
impl JsonFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shard => "Shard JSON",
            Self::Spotify => "Spotify JSON",
            Self::Youtube => "YouTube / yt-dlp JSON",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImportPreview {
    pub format: JsonFormat,
    pub document: Document,
    /// Removed videos, episodes and other unavailable entries in external exports.
    pub unavailable: usize,
    pub partial: bool,
}

/// Restrict entries to individual tracks, so one entry cannot expand into a playlist.
pub(crate) fn track_url(input: &str) -> Result<url::Url> {
    let url = validate_music_url(input)?;
    let parts = url.path().trim_matches('/').split('/').collect::<Vec<_>>();
    let valid = match url.host_str().unwrap_or_default() {
        "open.spotify.com" => parts.first() == Some(&"track"),
        host if crate::yandex::is_host(host) => {
            matches!(parts.as_slice(), ["track", _] | ["album", _, "track", _])
        }
        "youtu.be" => parts.len() == 1 && !parts[0].is_empty(),
        _ => {
            matches!(parts.as_slice(), ["shorts" | "embed" | "live", id] if !id.is_empty())
                || (url.path() == "/watch"
                    && url
                        .query_pairs()
                        .any(|(key, value)| key == "v" && !value.is_empty()))
        }
    };
    ensure!(
        valid,
        tr("В JSON нужна ссылка на отдельный трек, а не на плейлист или альбом")
    );
    Ok(url)
}

pub fn read(path: &Path) -> Result<ImportPreview> {
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json")),
        tr("Выберите файл с расширением .json")
    );
    let file = File::open(path).context(tr("Не удалось открыть JSON-файл"))?;
    ensure!(file.metadata()?.is_file(), tr("Выберите JSON-файл"));
    let mut bytes = Vec::new();
    file.take(MAX_JSON_BYTES + 1).read_to_end(&mut bytes)?;
    parse(&bytes)
}

pub fn parse(bytes: &[u8]) -> Result<ImportPreview> {
    ensure!(
        bytes.len() as u64 <= MAX_JSON_BYTES,
        tr("JSON-файл больше 32 МБ")
    );
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let value: Value = serde_json::from_slice(bytes).context(tr("Некорректный JSON-файл"))?;
    let mut preview = if value.get("format").is_some() {
        ImportPreview {
            format: JsonFormat::Shard,
            document: serde_json::from_value(value)
                .context(tr("Некорректная структура JSON Shard"))?,
            unavailable: 0,
            partial: false,
        }
    } else if value.get("entries").is_some()
        || value.get("extractor").is_some()
        || value.get("extractor_key").is_some()
    {
        parse_youtube(&value)?
    } else {
        parse_spotify(&value)?
    };
    for track in &mut preview.document.tracks {
        track.title = track.title.trim().to_owned();
        track.artist = track.artist.trim().to_owned();
        if let Some(link) = &mut track.source_url {
            *link = track_url(link)?.to_string();
        }
    }
    preview.document.validate()?;
    ensure!(
        preview.document.tracks.len() + preview.unavailable <= MAX_TRACKS,
        tr("В JSON слишком много треков")
    );
    Ok(preview)
}

fn text<'a>(value: &'a Value, fields: &[&str]) -> Option<&'a str> {
    fields
        .iter()
        .find_map(|key| value.get(*key)?.as_str().filter(|s| !s.trim().is_empty()))
}

fn playlist_name(value: &Value, fields: &[&str]) -> Option<String> {
    text(value, fields).map(|s| s.chars().take(100).collect())
}

fn empty_track(
    title: String,
    artist: String,
    source_url: Option<String>,
    duration_ms: Option<i64>,
) -> TrackMetadata {
    TrackMetadata {
        title,
        artist,
        source_url,
        duration_ms,
        created_at: None,
        favorite: false,
        ignored: false,
    }
}

fn parse_spotify(value: &Value) -> Result<ImportPreview> {
    // Spotify account exports (playlist/YourLibrary) and Web API playlist/saved-track responses.
    if let Some(playlists) = value.get("playlists") {
        let playlists = playlists
            .as_array()
            .context(tr("Некорректный список плейлистов Spotify"))?;
        ensure!(
            playlists.len() <= 1000,
            tr("В JSON слишком много плейлистов")
        );
        let mut result = ImportPreview {
            format: JsonFormat::Spotify,
            document: Document::new(None, vec![]),
            unavailable: 0,
            partial: false,
        };
        for playlist in playlists {
            ensure!(
                playlist.get("playlists").is_none(),
                tr("Некорректная структура JSON Spotify")
            );
            let parsed = parse_spotify(playlist)?;
            let start = result.document.tracks.len();
            result.document.playlists.push(PlaylistMetadata {
                name: playlist_name(playlist, &["name"])
                    .context(tr("Отсутствует название плейлиста Spotify"))?,
                tracks: (start..start + parsed.document.tracks.len()).collect(),
            });
            result.document.tracks.extend(parsed.document.tracks);
            result.unavailable += parsed.unavailable;
            result.partial |= parsed.partial;
            ensure!(
                result.document.tracks.len() + result.unavailable <= MAX_TRACKS,
                tr("В JSON слишком много треков")
            );
        }
        return Ok(result);
    }
    let container = value.get("tracks").unwrap_or(value);
    let items = container
        .get("items")
        .or_else(|| value.get("items"))
        .or_else(|| container.as_array().map(|_| container))
        .and_then(Value::as_array);
    let Some(items) = items else {
        bail!(tr(
            "Неизвестный формат JSON. Поддерживаются Shard, Spotify и YouTube / yt-dlp"
        ));
    };
    ensure!(items.len() <= MAX_TRACKS, tr("В JSON слишком много треков"));
    // Avoid treating an arbitrary {items: [...]} document as a Spotify export.
    ensure!(
        (items.is_empty() && value.get("tracks").is_some())
            || text(value, &["name"]).is_some()
            || text(container, &["href"])
                .is_some_and(|s| s.starts_with("https://api.spotify.com/"))
            || items.iter().any(|item| {
                let track = spotify_track(item);
                text(track, &["uri", "trackUri"]).is_some_and(|s| s.starts_with("spotify:"))
                    || track.pointer("/external_urls/spotify").is_some()
            }),
        tr("Неизвестная структура JSON Spotify")
    );
    let mut tracks = Vec::new();
    let mut unavailable = 0;
    for item in items {
        let track = spotify_track(item);
        if track.is_null()
            || track.get("is_local").and_then(Value::as_bool) == Some(true)
            || track
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|v| v != "track")
        {
            unavailable += 1;
            continue;
        }
        let title = text(track, &["name", "trackName", "track"])
            .context(tr("В JSON Spotify отсутствует название трека"))?;
        let artist = track
            .get("artists")
            .and_then(Value::as_array)
            .map(|artists| {
                artists
                    .iter()
                    .filter_map(|a| text(a, &["name"]))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| {
                text(track, &["artistName", "artist"])
                    .unwrap_or_default()
                    .to_owned()
            });
        let uri = text(track, &["uri", "trackUri"]);
        let link = track
            .pointer("/external_urls/spotify")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                uri.and_then(|s| s.strip_prefix("spotify:track:"))
                    .map(|id| format!("https://open.spotify.com/track/{id}"))
            });
        if link.is_none() {
            unavailable += 1;
            continue;
        }
        let link = link
            .map(|link| crate::spotify::validate_spotify_url(&link).map(|url| url.to_string()))
            .transpose()?;
        let duration = track
            .get("duration_ms")
            .filter(|v| !v.is_null())
            .map(|v| v.as_i64().context(tr("Некорректная длительность Spotify")))
            .transpose()?;
        tracks.push(empty_track(title.into(), artist, link, duration));
    }
    let total = container.get("total").and_then(Value::as_u64);
    let partial = container.get("next").is_some_and(|v| !v.is_null())
        || total.is_some_and(|total| total > items.len() as u64)
        || container
            .get("offset")
            .and_then(Value::as_u64)
            .is_some_and(|offset| offset > 0);
    Ok(ImportPreview {
        format: JsonFormat::Spotify,
        document: Document::new(playlist_name(value, &["name"]), tracks),
        unavailable,
        partial,
    })
}

fn spotify_track(item: &Value) -> &Value {
    item.get("track")
        .filter(|v| v.is_object() || v.is_null())
        .unwrap_or(item)
}

fn parse_youtube(value: &Value) -> Result<ImportPreview> {
    if let Some(extractor) = text(value, &["extractor", "extractor_key"]) {
        ensure!(
            extractor.to_ascii_lowercase().starts_with("youtube"),
            tr("JSON загрузчика относится к другому сервису, а не к YouTube")
        );
    }
    let single;
    let items = if let Some(entries) = value.get("entries") {
        entries
            .as_array()
            .context(tr("В JSON YouTube entries должен быть массивом"))?
    } else {
        single = vec![value.clone()];
        &single
    };
    ensure!(items.len() <= MAX_TRACKS, tr("В JSON слишком много треков"));
    let mut tracks = Vec::new();
    let mut unavailable = 0;
    for item in items {
        if item.is_null()
            || text(item, &["title"])
                .is_some_and(|v| matches!(v, "[Deleted video]" | "[Private video]"))
        {
            unavailable += 1;
            continue;
        }
        let title = text(item, &["track", "title"])
            .context(tr("В JSON YouTube отсутствует название трека"))?;
        let link = text(item, &["webpage_url", "original_url"])
            .map(str::to_owned)
            .or_else(|| {
                text(item, &["url"])
                    .filter(|s| s.starts_with("https://"))
                    .map(str::to_owned)
            })
            .or_else(|| {
                text(item, &["id", "url"])
                    .filter(|id| {
                        id.len() == 11
                            && id
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    })
                    .map(|id| format!("https://www.youtube.com/watch?v={id}"))
            });
        let Some(link) = link else {
            unavailable += 1;
            continue;
        };
        let url = track_url(&link)?;
        ensure!(
            url.host_str()
                .is_some_and(|host| host == "youtu.be" || host.ends_with("youtube.com")),
            tr("В JSON YouTube обнаружена ссылка другого сервиса")
        );
        let duration = item
            .get("duration")
            .filter(|v| !v.is_null())
            .map(|v| -> Result<i64> {
                let seconds = v
                    .as_f64()
                    .context(tr("Некорректная длительность YouTube"))?;
                ensure!(
                    seconds.is_finite() && seconds >= 0. && seconds < i64::MAX as f64 / 1000.,
                    tr("Некорректная длительность YouTube")
                );
                Ok((seconds * 1000.).round() as i64)
            })
            .transpose()?;
        tracks.push(empty_track(
            title.into(),
            text(item, &["artist", "uploader", "channel"])
                .unwrap_or_default()
                .into(),
            Some(link),
            duration,
        ));
    }
    Ok(ImportPreview {
        format: JsonFormat::Youtube,
        document: Document::new(
            value
                .get("entries")
                .and_then(|_| playlist_name(value, &["title", "playlist_title"])),
            tracks,
        ),
        unavailable,
        partial: value
            .get("playlist_count")
            .and_then(Value::as_u64)
            .is_some_and(|v| v > items.len() as u64),
    })
}
