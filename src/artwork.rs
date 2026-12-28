//! Local, bounded artwork cache. Missing artwork never prevents importing audio.
use anyhow::{Result, ensure};
use image::{ImageReader, imageops::FilterType};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn track_path(root: &Path, track: &crate::models::Track) -> PathBuf {
    let stem = Path::new(&track.file_path).file_stem().unwrap_or_default();
    root.join("artwork").join(stem).with_extension("png")
}

pub(crate) fn is_spotify_image(input: &str) -> bool {
    url::Url::parse(input).is_ok_and(|url| {
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| host == "i.scdn.co" || host.ends_with(".spotifycdn.com"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && url.path().starts_with("/image/")
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CoverSource {
    title: String,
    artist: String,
    source_url: Option<String>,
    image_url: String,
}

/// Remember successful Spotify covers so refreshing an existing library can
/// upgrade YouTube pictures once, without downloading covers on every refresh.
pub(crate) fn remember_spotify_cover(root: &Path, track: &crate::models::Track, image_url: &str) {
    if !is_spotify_image(image_url) {
        return;
    }
    let path = track_path(root, track).with_extension("source.json");
    let source = CoverSource {
        title: track.title.clone(),
        artist: track.artist.clone(),
        source_url: track.source_url.clone(),
        image_url: image_url.into(),
    };
    let _ = (|| -> Result<()> {
        let mut staged = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(staged.as_file_mut(), &source)?;
        staged.persist(path)?;
        Ok(())
    })();
}

pub(crate) fn spotify_cover_url(root: &Path, track: &crate::models::Track) -> Option<String> {
    let path = track_path(root, track);
    if !path.is_file() {
        return None;
    }
    let source: CoverSource =
        serde_json::from_slice(&std::fs::read(path.with_extension("source.json")).ok()?).ok()?;
    (source.title == track.title
        && source.artist == track.artist
        && source.source_url == track.source_url
        && is_spotify_image(&source.image_url))
    .then_some(source.image_url)
}

pub(crate) fn upgrade_spotify_cover_with(
    root: &Path,
    track: &crate::models::Track,
    cancel: &std::sync::atomic::AtomicBool,
    lookup: impl FnOnce() -> Option<String>,
    fetch: impl FnOnce(&str) -> Result<Vec<u8>>,
) -> bool {
    use std::sync::atomic::Ordering;
    if cancel.load(Ordering::Relaxed) || spotify_cover_url(root, track).is_some() {
        return false;
    }
    let Some(url) = lookup().filter(|url| is_spotify_image(url)) else {
        return false;
    };
    if cancel.load(Ordering::Relaxed) {
        return false;
    }
    let Ok(bytes) = fetch(&url) else {
        return false;
    };
    if cancel.load(Ordering::Relaxed) || save(&track_path(root, track), &bytes).is_err() {
        return false;
    }
    remember_spotify_cover(root, track, &url);
    true
}

/// Small controls use a separate 96px file; the 640px original stays available.
pub fn thumbnail_path(original: &Path) -> PathBuf {
    original
        .parent()
        .unwrap_or(Path::new("."))
        .join("thumbnails")
        .join(original.file_name().unwrap_or_default())
        .with_extension("png")
}

pub fn ensure_thumbnail(original: &Path) -> Result<()> {
    let destination = thumbnail_path(original);
    let source = std::fs::metadata(original)?;
    if std::fs::metadata(&destination)
        .is_ok_and(|cached| cached.modified().ok() >= source.modified().ok())
    {
        return Ok(());
    }
    let image = ImageReader::open(original)?
        .with_guessed_format()?
        .decode()?
        .resize_to_fill(96, 96, FilterType::Triangle);
    std::fs::create_dir_all(destination.parent().unwrap())?;
    let mut staged = tempfile::NamedTempFile::new_in(destination.parent().unwrap())?;
    image.write_to(staged.as_file_mut(), image::ImageFormat::Png)?;
    staged.persist(destination)?;
    Ok(())
}

/// Inspect files without decoding images. Library metadata must be available
/// before the potentially slow thumbnail migration starts.
#[derive(Default)]
pub struct PreviewPlan {
    pub ready: std::collections::HashSet<PathBuf>,
    pub pending: Vec<PathBuf>,
}

impl PreviewPlan {
    pub fn inspect(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut plan = Self::default();
        let mut seen = std::collections::HashSet::new();
        for path in paths {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Ok(source) = std::fs::metadata(&path) else {
                continue;
            };
            let cached = std::fs::metadata(thumbnail_path(&path)).ok();
            if cached.as_ref().is_some_and(|file| file.is_file()) {
                plan.ready.insert(path.clone());
            }
            if !cached.is_some_and(|file| {
                file.is_file()
                    && matches!((file.modified(), source.modified()), (Ok(cached), Ok(source)) if cached >= source)
            }) {
                plan.pending.push(path);
            }
        }
        plan
    }
}

pub(crate) fn download(url: &str) -> Result<Vec<u8>> {
    let url = url::Url::parse(url)?;
    ensure!(url.scheme() == "https", "Artwork requires HTTPS");
    Ok(ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .new_agent()
        .get(url.as_str())
        .call()?
        .body_mut()
        .with_config()
        .limit(10 * 1024 * 1024)
        .read_to_vec()?)
}

pub(crate) fn save(destination: &Path, bytes: &[u8]) -> Result<()> {
    save_cover(destination, bytes, false)
}

pub(crate) fn save_downloaded(destination: &Path, bytes: &[u8], source: &str) -> Result<()> {
    let youtube_thumbnail = url::Url::parse(source).is_ok_and(|url| {
        url.host_str()
            .is_some_and(|host| host == "ytimg.com" || host.ends_with(".ytimg.com") || host == "img.youtube.com")
    });
    save_cover(destination, bytes, youtube_thumbnail)
}

fn trim_youtube_letterbox(image: image::DynamicImage) -> image::DynamicImage {
    use image::GenericImageView;
    let (width, height) = image.dimensions();
    if width <= height {
        return image;
    }
    // YouTube's 4:3 thumbnails often pad a wider video with black bands.
    // Remove only nearly black, symmetric bands before choosing the square.
    let is_black_row = |y| {
        (0..width).all(|x| image.get_pixel(x, y).0[..3].iter().all(|&channel| channel <= 16))
    };
    let limit = height / 4;
    let top = (0..limit).find(|&y| !is_black_row(y));
    let bottom = (0..limit).find(|&y| !is_black_row(height - y - 1));
    if let (Some(top), Some(bottom)) = (top, bottom)
        && top.min(bottom) >= 2
        && top.abs_diff(bottom) <= 2
    {
        return image.crop_imm(0, top, width, height - top - bottom);
    }
    image
}

fn save_cover(destination: &Path, bytes: &[u8], youtube_thumbnail: bool) -> Result<()> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let (w, h) = reader.into_dimensions()?;
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 40_000_000,
        "Artwork is too large"
    );
    let image = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()?;
    let image = if youtube_thumbnail {
        let image = trim_youtube_letterbox(image);
        let side = image.width().min(image.height());
        image.crop_imm((image.width() - side) / 2, (image.height() - side) / 2, side, side)
    } else {
        image
    };
    let image = image.resize_to_fill(640, 640, FilterType::Lanczos3);
    let parent = destination.parent().unwrap();
    std::fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    image.write_to(staged.as_file_mut(), image::ImageFormat::Png)?;
    staged.persist(destination)?;
    ensure_thumbnail(destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloaded_youtube_cover_crops_to_a_square_without_letterbox() {
        let root = tempfile::tempdir().unwrap();
        let input = image::RgbImage::from_fn(160, 120, |x, y| {
            let pixel = if !(15..105).contains(&y) {
                [0, 0, 0]
            } else if (35..125).contains(&x) {
                [80, 160, 240]
            } else {
                [220, 100, 50]
            };
            image::Rgb(pixel)
        });
        let mut bytes = Cursor::new(Vec::new());
        input.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let path = root.path().join("youtube.png");
        save_downloaded(&path, bytes.get_ref(), "https://i.ytimg.com/vi/example/hqdefault.jpg").unwrap();
        let cover = image::open(&path).unwrap().to_rgb8();
        assert_eq!(cover.dimensions(), (640, 640));
        assert_eq!(cover.get_pixel(320, 0).0, [80, 160, 240]);
        assert_eq!(cover.get_pixel(320, 639).0, [80, 160, 240]);
        assert_eq!(cover.get_pixel(0, 320).0, [80, 160, 240]);

        save_downloaded(&path, bytes.get_ref(), "https://i.scdn.co/image/example").unwrap();
        let other = image::open(&path).unwrap().to_rgb8();
        assert_eq!(other.get_pixel(320, 0).0, [0, 0, 0]);
    }
    #[test]
    fn accepts_current_spotify_image_cdns_without_accepting_similar_or_private_urls() {
        for url in [
            "https://i.scdn.co/image/cover",
            "https://image-cdn-fa.spotifycdn.com/image/cover",
            "https://image-cdn-ak.spotifycdn.com/image/cover",
        ] {
            assert!(is_spotify_image(url), "{url}");
        }
        for url in [
            "https://spotifycdn.com.evil.test/image/cover",
            "https://evilspotifycdn.com/image/cover",
            "https://user:secret@i.scdn.co/image/cover",
            "http://i.scdn.co/image/cover",
            "https://localhost/image/cover",
            "https://i.scdn.co:123/image/cover",
        ] {
            assert!(!is_spotify_image(url), "{url}");
        }
    }
    #[test]
    fn upgrades_existing_covers_once_and_preserves_them_on_failure_or_cancellation() {
        use std::sync::atomic::AtomicBool;
        let root = tempfile::tempdir().unwrap();
        let mut track = crate::models::Track {
            id: 1,
            title: "Song".into(),
            artist: "Artist".into(),
            source_url: Some("https://youtu.be/video".into()),
            file_path: "audio/song.mp3".into(),
            duration_ms: Some(180000),
            created_at: String::new(),
        };
        let cover = track_path(root.path(), &track);
        std::fs::create_dir_all(cover.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 0]))
            .save(&cover)
            .unwrap();
        let old = std::fs::read(&cover).unwrap();
        let lookup = || Some("https://i.scdn.co/image/spotify-cover".into());
        let cancel = AtomicBool::new(false);
        assert!(!upgrade_spotify_cover_with(
            root.path(),
            &track,
            &cancel,
            lookup,
            |_| Ok(b"broken image".to_vec())
        ));
        assert_eq!(std::fs::read(&cover).unwrap(), old);
        assert!(!upgrade_spotify_cover_with(
            root.path(),
            &track,
            &cancel,
            || None,
            |_| panic!("no match")
        ));
        assert_eq!(std::fs::read(&cover).unwrap(), old);
        assert!(!upgrade_spotify_cover_with(
            root.path(),
            &track,
            &AtomicBool::new(true),
            || panic!("cancelled"),
            |_| unreachable!()
        ));
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb([0, 255, 0]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        assert!(upgrade_spotify_cover_with(
            root.path(),
            &track,
            &cancel,
            lookup,
            |_| Ok(bytes.into_inner())
        ));
        assert_eq!(
            image::image_dimensions(thumbnail_path(&cover)).unwrap(),
            (96, 96)
        );
        assert_eq!(
            spotify_cover_url(root.path(), &track).as_deref(),
            Some("https://i.scdn.co/image/spotify-cover")
        );
        assert!(!upgrade_spotify_cover_with(
            root.path(),
            &track,
            &cancel,
            || panic!("already upgraded"),
            |_| unreachable!()
        ));
        track.artist = "Other artist".into();
        assert!(spotify_cover_url(root.path(), &track).is_none());
    }

    #[test]
    fn inspecting_previews_never_decodes_or_delays_library_metadata() {
        let root = tempfile::tempdir().unwrap();
        let cover = root.path().join("cover.png");
        image::RgbImage::new(640, 640).save(&cover).unwrap();
        let broken = root.path().join("broken.png");
        std::fs::write(&broken, b"invalid image").unwrap();
        let missing = root.path().join("missing.png");
        let plan = PreviewPlan::inspect([cover.clone(), broken.clone(), cover.clone(), missing]);
        assert!(plan.ready.is_empty());
        assert_eq!(plan.pending, [cover.clone(), broken]);
        assert!(!thumbnail_path(&cover).exists());
        ensure_thumbnail(&cover).unwrap();
        let plan = PreviewPlan::inspect([cover.clone()]);
        assert!(plan.pending.is_empty());
        assert!(plan.ready.contains(&cover));
    }
    #[test]
    fn previews_keep_the_full_cover_and_upgrade_existing_files() {
        let root = tempfile::tempdir().unwrap();
        let full = root.path().join("cover.png");
        image::RgbImage::new(640, 640).save(&full).unwrap();
        ensure_thumbnail(&full).unwrap();
        let preview = thumbnail_path(&full);
        assert_eq!(image::image_dimensions(&full).unwrap(), (640, 640));
        assert_eq!(image::image_dimensions(&preview).unwrap(), (96, 96));
        let modified = std::fs::metadata(&preview).unwrap().modified().unwrap();
        ensure_thumbnail(&full).unwrap();
        assert_eq!(
            std::fs::metadata(&preview).unwrap().modified().unwrap(),
            modified
        );
        std::fs::remove_file(&preview).unwrap();
        ensure_thumbnail(&full).unwrap();
        assert_eq!(image::image_dimensions(&preview).unwrap(), (96, 96));
    }
}
