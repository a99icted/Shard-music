//! Best-effort public Spotify covers, shared by imports and Discord.
use super::*;
use crate::music_metadata::CollectionTrack;
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// Only artwork is resolved: a match never changes the audio source or tags.
/// Call from a worker, since a cache miss performs bounded HTTP requests.
pub fn track_artwork(
    source: Option<&str>,
    title: &str,
    artist: &str,
    duration_ms: Option<i64>,
) -> Option<String> {
    #[derive(Clone, PartialEq, Eq)]
    struct Key(Option<String>, String, String, Option<i64>);
    type Entry = (Key, Option<String>, Instant);
    static CACHE: OnceLock<Mutex<VecDeque<Entry>>> = OnceLock::new();
    let source = source
        .and_then(|source| validate_spotify_url(source).ok())
        .filter(|url| url.path().starts_with("/track/"));
    let key = Key(
        source.as_ref().map(ToString::to_string),
        title.into(),
        artist.into(),
        duration_ms,
    );
    let cache = CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    {
        let mut cache = cache.lock().unwrap();
        if let Some(index) = cache.iter().position(|(entry, image, at)| {
            entry == &key
                && at.elapsed() < Duration::from_secs(if image.is_some() { 7200 } else { 60 })
        }) {
            let entry = cache.remove(index).unwrap();
            let image = entry.1.clone();
            cache.push_back(entry);
            return image;
        }
    }
    let image = if let Some(source) = source {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(8)))
            .build()
            .new_agent();
        direct_with_get(&source, |endpoint| {
            Ok(agent
                .get(endpoint)
                .call()?
                .body_mut()
                .with_config()
                .limit(4 * 1024 * 1024)
                .read_to_string()?)
        })
    } else {
        let (title, artist) = search_metadata(title, artist)?;
        let tracks = super::web::search_tracks(&format!("{title} {artist}")).ok();
        tracks.and_then(|tracks| select_cover(&title, &artist, duration_ms, &tracks))
    };
    let mut cache = cache.lock().unwrap();
    cache.retain(|(entry, _, _)| entry != &key);
    cache.push_back((key, image.clone(), Instant::now()));
    while cache.len() > 256 {
        cache.pop_front();
    }
    image
}

pub(crate) fn direct_with_get(
    url: &url::Url,
    get: impl Fn(&str) -> Result<String>,
) -> Option<String> {
    let mut endpoint = url::Url::parse("https://open.spotify.com/oembed").ok()?;
    endpoint.query_pairs_mut().append_pair("url", url.as_str());
    if let Some(image) = get(endpoint.as_str())
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .and_then(|body| body["thumbnail_url"].as_str().map(str::to_owned))
        .filter(|image| crate::artwork::is_spotify_image(image))
    {
        return Some(image);
    }
    let html = get(&format!("https://open.spotify.com/embed{}", url.path())).ok()?;
    let collection = parse_embed(&html, url).ok()?;
    collection
        .tracks
        .into_iter()
        .find_map(|track| track.artwork_url)
        .or(collection.artwork_url)
        .filter(|image| crate::artwork::is_spotify_image(image))
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clean_title(title: &str) -> String {
    let mut title = title.to_owned();
    // Remove only video decoration; keep remix/live/acoustic/version labels so
    // a different recording cannot silently win a match.
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some((start, end)) =
            title
                .char_indices()
                .filter(|(_, c)| *c == open)
                .find_map(|(start, _)| {
                    let end = title[start..].find(close)? + start;
                    matches!(
                        normalized(&title[start + 1..end]).as_str(),
                        "official video"
                            | "official music video"
                            | "official audio"
                            | "audio"
                            | "music video"
                            | "lyrics"
                            | "lyric video"
                            | "official lyric video"
                            | "hd"
                            | "4k"
                    )
                    .then_some((start, end + 1))
                })
        {
            title.replace_range(start..end, " ");
        }
    }
    title.trim().to_owned()
}

fn search_metadata(title: &str, artist: &str) -> Option<(String, String)> {
    let title = clean_title(title);
    let artist = artist
        .trim()
        .trim_end_matches(" - Topic")
        .trim_end_matches("VEVO")
        .trim();
    // YouTube video titles often carry more useful artist metadata than the channel.
    let (title, artist) = title
        .split_once(" - ")
        .or_else(|| title.split_once(" – "))
        .filter(|(artist, title)| !artist.trim().is_empty() && !title.trim().is_empty())
        .filter(|(prefix, _)| {
            artist.is_empty()
                || normalized(prefix).replace(' ', "") == normalized(artist).replace(' ', "")
        })
        .map(|(artist, title)| (title.trim().to_owned(), artist.trim().to_owned()))
        .unwrap_or((title, artist.to_owned()));
    (!normalized(&title).is_empty() && !normalized(&artist).is_empty()).then_some((title, artist))
}

fn select_cover(
    title: &str,
    artist: &str,
    duration: Option<i64>,
    tracks: &[CollectionTrack],
) -> Option<String> {
    let title = normalized(title);
    let artist = normalized(artist);
    tracks
        .iter()
        .filter(|track| {
            normalized(&track.title) == title
                && (normalized(&track.artist) == artist
                    || track
                        .artist
                        .split(", ")
                        .any(|name| normalized(name) == artist))
                && match (duration.filter(|ms| *ms > 0), track.duration_ms) {
                    (Some(expected), Some(actual)) => (expected as u64).abs_diff(actual) <= 10_000,
                    _ => true,
                }
                && track
                    .artwork_url
                    .as_deref()
                    .is_some_and(crate::artwork::is_spotify_image)
        })
        .min_by_key(
            |track| match (duration.filter(|ms| *ms > 0), track.duration_ms) {
                (Some(expected), Some(actual)) => (expected as u64).abs_diff(actual),
                _ => u64::MAX,
            },
        )
        .and_then(|track| track.artwork_url.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_artist_title_and_recording_without_accepting_the_first_search_result() {
        let track = |title: &str, artist: &str, duration| CollectionTrack {
            title: title.into(),
            artist: artist.into(),
            duration_ms: Some(duration),
            artwork_url: Some(format!("https://i.scdn.co/image/{duration}")),
            url: validate_spotify_url("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC")
                .unwrap(),
        };
        let tracks = vec![
            track("Song", "Cover band", 180000),
            track("Song (Live)", "Artist", 180000),
            track("Song", "Artist", 240000),
            track("Song", "Artist", 181000),
        ];
        assert_eq!(
            select_cover("SONG", "artist", Some(180000), &tracks).as_deref(),
            Some("https://i.scdn.co/image/181000")
        );
        assert!(select_cover("Other", "Artist", None, &tracks).is_none());
        assert!(select_cover("Song", "Other", None, &tracks).is_none());
        assert!(select_cover("Song", "Artist", Some(100000), &tracks).is_none());
        assert!(select_cover("Song (Remix)", "Artist", None, &tracks).is_none());
    }

    #[test]
    fn understands_youtube_decorations_but_keeps_recording_labels_and_unicode() {
        assert_eq!(
            search_metadata(
                "Rick Astley - Never Gonna Give You Up (Official Music Video)",
                "RickAstleyVEVO"
            ),
            Some(("Never Gonna Give You Up".into(), "Rick Astley".into()))
        );
        assert_eq!(
            search_metadata("Песня [Official Audio]", "Исполнитель - Topic"),
            Some(("Песня".into(), "Исполнитель".into()))
        );
        assert_eq!(clean_title("Song (Live) [Lyrics]"), "Song (Live)");
        assert_eq!(
            search_metadata("Song - Remix", "Artist"),
            Some(("Song - Remix".into(), "Artist".into()))
        );
        assert!(search_metadata("Song", "").is_none());
    }

    #[test]
    #[ignore = "requires public Spotify metadata and image access"]
    fn live_spotify_search_resolves_and_decodes_a_cover() {
        let image = track_artwork(None, "Never Gonna Give You Up", "Rick Astley", Some(213000))
            .expect("Spotify search cover");
        assert!(crate::artwork::is_spotify_image(&image));
        let bytes = crate::artwork::download(&image).unwrap();
        assert!(image::load_from_memory(&bytes).is_ok());
        println!("Spotify search cover downloaded and decoded: {image}");
        let direct = track_artwork(
            Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"),
            "Never Gonna Give You Up",
            "Rick Astley",
            Some(213000),
        )
        .expect("Spotify link cover");
        assert!(crate::artwork::is_spotify_image(&direct));
        assert!(image::load_from_memory(&crate::artwork::download(&direct).unwrap()).is_ok());
        println!("Spotify link cover downloaded and decoded: {direct}");
    }
}
