//! Resolve public track covers separately from both playback and Discord IPC.
use super::*;
use std::{collections::VecDeque, sync::Condvar};

#[derive(Default)]
struct State {
    wanted: Option<String>,
    pending: Option<String>,
    image: Option<String>,
    retry_at: Option<Instant>,
    stop: bool,
}

pub(super) struct CoverResolver {
    shared: Arc<(Mutex<State>, Condvar)>,
}

impl CoverResolver {
    pub(super) fn new() -> Self {
        Self::with_lookup(lookup)
    }

    fn with_lookup(lookup: impl Fn(&str) -> Option<String> + Send + 'static) -> Self {
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let worker = shared.clone();
        // The bounded HTTP lookup may still finish during shutdown. Dropping its
        // handle keeps closing the player independent of network timeouts.
        let _ = std::thread::Builder::new()
            .name("shard-discord-artwork".into())
            .spawn(move || {
                let mut cache = VecDeque::<(String, Option<String>, Instant)>::new();
                loop {
                    let (lock, wake) = &*worker;
                    let source = {
                        let mut state = lock.lock().unwrap();
                        while state.pending.is_none() && !state.stop {
                            state = wake.wait(state).unwrap();
                        }
                        if state.stop {
                            return;
                        }
                        state.pending.take().unwrap()
                    };
                    let cached = cache.iter().position(|(key, image, at)| {
                        key == &source
                            && at.elapsed()
                                < Duration::from_secs(if image.is_some() { 7200 } else { 60 })
                    });
                    let image = if let Some(index) = cached {
                        let entry = cache.remove(index).unwrap();
                        let image = entry.1.clone();
                        cache.push_back(entry);
                        image
                    } else {
                        let image = lookup(&source).and_then(|image| public_image_url(&image));
                        cache.retain(|(key, _, _)| key != &source);
                        cache.push_back((source.clone(), image.clone(), Instant::now()));
                        while cache.len() > 128 {
                            cache.pop_front();
                        }
                        image
                    };
                    let mut state = lock.lock().unwrap();
                    if !state.stop && state.wanted.as_ref() == Some(&source) {
                        state.retry_at = image
                            .is_none()
                            .then(|| Instant::now() + Duration::from_secs(60));
                        state.image = image;
                    }
                }
            });
        Self { shared }
    }

    pub(super) fn resolve(&self, track: Option<&Track>, provided: Option<&str>) -> Option<String> {
        if let Some(image) = provided.and_then(public_image_url) {
            self.clear();
            return Some(image);
        }
        let source = track
            .and_then(|track| track.source_url.as_deref())
            .and_then(track_source);
        let (lock, wake) = &*self.shared;
        let mut state = lock.lock().unwrap();
        if state.wanted != source
            || (source.is_some() && state.retry_at.is_some_and(|retry| Instant::now() >= retry))
        {
            state.wanted = source.clone();
            state.pending = source;
            state.image = None;
            state.retry_at = None;
            wake.notify_one();
        }
        state.image.clone()
    }

    pub(super) fn clear(&self) {
        let mut state = self.shared.0.lock().unwrap();
        state.wanted = None;
        state.pending = None;
        state.image = None;
        state.retry_at = None;
    }

    pub(super) fn shutdown(&self) {
        self.shared.0.lock().unwrap().stop = true;
        self.shared.1.notify_one();
    }
}

impl Drop for CoverResolver {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Discord fetches this URL remotely. Local paths, LAN URLs and credentials
/// cannot be used as activity images.
pub(super) fn public_image_url(input: &str) -> Option<String> {
    let url = url::Url::parse(input).ok()?;
    let public_host = matches!(url.host(), Some(url::Host::Domain(host))
        if host.contains('.') && !host.ends_with(".local") && !host.ends_with(".localhost"));
    (url.scheme() == "https"
        && public_host
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && input.len() <= 2048)
        .then(|| url.to_string())
}

fn track_source(input: &str) -> Option<String> {
    if let Ok(url) = crate::spotify::validate_spotify_url(input) {
        return url.path().starts_with("/track/").then(|| url.to_string());
    }
    if let Ok(url) = crate::yandex::validate_yandex_url(input) {
        return url.path().contains("/track/").then(|| url.to_string());
    }
    let mut url = crate::services::validate_youtube_url(input).ok()?;
    youtube_image(&url)?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn youtube_image(url: &url::Url) -> Option<String> {
    let id = if url.host_str() == Some("youtu.be") {
        url.path().trim_matches('/').to_owned()
    } else if url.path() == "/watch" {
        url.query_pairs()
            .find(|(key, _)| key == "v")?
            .1
            .into_owned()
    } else {
        let mut parts = url.path().trim_matches('/').split('/');
        if !matches!(parts.next()?, "shorts" | "embed" | "live") {
            return None;
        }
        let id = parts.next()?.to_owned();
        if parts.next().is_some() {
            return None;
        }
        id
    };
    (!id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'))
    .then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

fn lookup(source: &str) -> Option<String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .new_agent();
    let get = |endpoint: &str| -> Result<String> {
        Ok(agent
            .get(endpoint)
            .call()?
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_string()?)
    };
    lookup_with_get(source, get)
}

fn lookup_with_get(source: &str, get: impl Fn(&str) -> Result<String>) -> Option<String> {
    let url = url::Url::parse(source).ok()?;
    if url.host_str() == Some("open.spotify.com") {
        let mut endpoint = url::Url::parse("https://open.spotify.com/oembed").ok()?;
        endpoint.query_pairs_mut().append_pair("url", source);
        if let Some(image) = get(endpoint.as_str())
            .ok()
            .and_then(|body| serde_json::from_str::<Value>(&body).ok())
            .and_then(|body| body["thumbnail_url"].as_str().map(str::to_owned))
            .and_then(|image| public_image_url(&image))
        {
            return Some(image);
        }
        let html = get(&format!("https://open.spotify.com/embed{}", url.path())).ok()?;
        let collection = crate::spotify::parse_embed(&html, &url).ok()?;
        return collection.artwork_url.or_else(|| {
            collection
                .tracks
                .into_iter()
                .find_map(|track| track.artwork_url)
        });
    }
    if url.host_str().is_some_and(crate::yandex::is_host) {
        let id = url.path_segments()?.next_back()?;
        let body = get(&format!("https://api.music.yandex.net/tracks/{id}")).ok()?;
        let data: Value = serde_json::from_str(&body).ok()?;
        return crate::yandex::yandex_artwork(data.pointer("/result/0")?);
    }
    youtube_image(&url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn only_public_images_and_actual_track_sources_are_accepted() {
        for source in [
            "file:///C:/cover.png",
            "C:/cover.png",
            "http://cdn.example.com/a.jpg",
            "https://localhost/a",
            "https://127.0.0.1/a",
            "https://192.168.1.2/a",
            "https://music.local/a",
            "https://user:secret@cdn.example.com/a",
        ] {
            assert!(public_image_url(source).is_none(), "{source}");
        }
        assert!(public_image_url("https://i.scdn.co/image/cover").is_some());
        assert!(track_source("https://open.spotify.com/playlist/4uLU6hMCjMI75M1A2tKUQC").is_none());
        assert!(track_source("https://music.yandex.ru/album/123").is_none());
        assert!(track_source("https://youtube.com/playlist?list=123").is_none());
        for source in [
            "https://youtu.be/abcdefghijk",
            "https://music.youtube.com/watch?v=abcdefghijk",
            "https://youtube.com/shorts/abcdefghijk",
            "https://youtube.com/embed/abcdefghijk",
        ] {
            let url = url::Url::parse(&track_source(source).unwrap()).unwrap();
            assert_eq!(
                youtube_image(&url).unwrap(),
                "https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg"
            );
        }
    }

    #[test]
    fn metadata_uses_track_images_with_a_spotify_embed_fallback() {
        let source = "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC";
        assert_eq!(
            lookup_with_get(source, |endpoint| {
                assert!(endpoint.starts_with("https://open.spotify.com/oembed?url="));
                Ok(json!({"thumbnail_url":"https://i.scdn.co/image/oembed"}).to_string())
            }),
            Some("https://i.scdn.co/image/oembed".into())
        );
        let data = json!({"props":{"pageProps":{"state":{"data":{"entity":{
            "uri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC", "title":"Track", "subtitle":"Artist",
            "coverArt":{"sources":[{"url":"https://i.scdn.co/image/embed"}]}
        }}}}}});
        assert_eq!(
            lookup_with_get(source, |endpoint| {
                if endpoint.contains("/oembed?") {
                    bail!("Temporary oEmbed failure");
                }
                Ok(format!("<script id=\"__NEXT_DATA__\">{data}</script>"))
            }),
            Some("https://i.scdn.co/image/embed".into())
        );
        assert_eq!(
            lookup_with_get("https://music.yandex.ru/album/10/track/20", |endpoint| {
                assert_eq!(endpoint, "https://api.music.yandex.net/tracks/20");
                Ok(
                    json!({"result":[{"coverUri":"avatars.yandex.net/get-music/album/%%"}]})
                        .to_string(),
                )
            }),
            Some("https://avatars.yandex.net/get-music/album/600x600".into())
        );
        assert_eq!(
            lookup_with_get("https://youtu.be/abcdefghijk", |_| {
                panic!("YouTube image URLs do not need an HTTP request")
            }),
            Some("https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg".into())
        );
    }

    #[test]
    fn slow_lookup_does_not_block_track_switches_or_leak_an_old_cover() {
        let (started, starts) = mpsc::channel();
        let (release, releases) = mpsc::channel();
        let resolver = CoverResolver::with_lookup(move |source| {
            started.send(source.to_owned()).unwrap();
            releases.recv_timeout(Duration::from_secs(5)).unwrap();
            Some(format!(
                "https://cdn.example.com/{}.jpg",
                source.rsplit('/').next().unwrap()
            ))
        });
        let mut a = super::super::tests::snapshot().track.unwrap();
        a.source_url = Some("https://music.yandex.ru/track/1".into());
        let mut b = a.clone();
        b.source_url = Some("https://music.yandex.ru/track/2".into());
        assert!(resolver.resolve(Some(&a), None).is_none());
        starts.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(resolver.resolve(Some(&b), None).is_none());
        release.send(()).unwrap();
        assert!(
            starts
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .ends_with("/2")
        );
        assert!(resolver.resolve(Some(&b), None).is_none());
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(image) = resolver.resolve(Some(&b), None) {
                assert_eq!(image, "https://cdn.example.com/2.jpg");
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        resolver.clear();
        assert!(resolver.shared.0.lock().unwrap().image.is_none());
        // A result fetched for an earlier track is reused without another lookup.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(image) = resolver.resolve(Some(&a), None) {
                assert_eq!(image, "https://cdn.example.com/1.jpg");
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(starts.try_recv().is_err());
        assert_eq!(
            resolver.resolve(Some(&a), Some("https://cdn.example.com/preview.jpg")),
            Some("https://cdn.example.com/preview.jpg".into())
        );
    }
}
