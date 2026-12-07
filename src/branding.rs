use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "aero/landscape.svg" => include_bytes!("../assets/aero-landscape.svg"),
            "icons/daily-mix-1.svg" | "glass/daily-mix-1.svg" => {
                include_bytes!("../assets/daily-mix-1.svg")
            }
            "icons/daily-mix-2.svg" | "glass/daily-mix-2.svg" => {
                include_bytes!("../assets/daily-mix-2.svg")
            }
            "icons/daily-mix-3.svg" | "glass/daily-mix-3.svg" => {
                include_bytes!("../assets/daily-mix-3.svg")
            }
            "icons/daily-mix-4.svg" | "glass/daily-mix-4.svg" => {
                include_bytes!("../assets/daily-mix-4.svg")
            }
            "icons/statistics.svg" | "glass/statistics.svg" => {
                include_bytes!("../assets/statistics.svg")
            }
            "decoration/winter-branch.svg" => include_bytes!("../assets/winter-branch.svg"),
            "glass/trash.svg" => include_bytes!("../assets/glass/trash.svg"),
            "glass/smartphone.svg" => include_bytes!("../assets/glass/smartphone.svg"),
            "glass/refresh-cw.svg" => include_bytes!("../assets/glass/refresh-cw.svg"),
            "glass/paw-print.svg" => include_bytes!("../assets/glass/paw-print.svg"),
            "glass/panel-expand.svg" => include_bytes!("../assets/glass/panel-expand.svg"),
            "glass/panel-collapse.svg" => include_bytes!("../assets/glass/panel-collapse.svg"),
            "glass/mouse-pointer.svg" => include_bytes!("../assets/glass/mouse-pointer.svg"),
            "glass/loader.svg" => include_bytes!("../assets/glass/loader.svg"),
            "glass/list-filter.svg" => include_bytes!("../assets/glass/list-filter.svg"),
            "glass/library-cover.svg" => include_bytes!("../assets/glass/library-cover.svg"),
            "glass/image.svg" => include_bytes!("../assets/glass/image.svg"),
            "glass/hard-drive.svg" => include_bytes!("../assets/glass/hard-drive.svg"),
            "glass/gauge.svg" => include_bytes!("../assets/glass/gauge.svg"),
            "glass/favorites-cover.svg" => include_bytes!("../assets/glass/favorites-cover.svg"),
            "glass/external-link.svg" => include_bytes!("../assets/glass/external-link.svg"),
            "glass/copy.svg" => include_bytes!("../assets/glass/copy.svg"),
            "glass/ban.svg" => include_bytes!("../assets/glass/ban.svg"),
            "glass/autoplay-star.svg" => include_bytes!("../assets/glass/autoplay-star.svg"),
            "glass/play.svg" => include_bytes!("../assets/glass/play.svg"),
            "glass/pause.svg" => include_bytes!("../assets/glass/pause.svg"),
            "glass/previous.svg" => include_bytes!("../assets/glass/previous.svg"),
            "glass/next.svg" => include_bytes!("../assets/glass/next.svg"),
            "glass/stop.svg" => include_bytes!("../assets/glass/stop.svg"),
            "glass/heart.svg" => include_bytes!("../assets/glass/heart.svg"),
            "glass/heart-outline.svg" => include_bytes!("../assets/glass/heart-outline.svg"),
            "glass/search.svg" => include_bytes!("../assets/glass/search.svg"),
            "glass/settings.svg" => include_bytes!("../assets/glass/settings.svg"),
            "glass/library.svg" => include_bytes!("../assets/glass/library.svg"),
            "glass/playlist.svg" => include_bytes!("../assets/glass/playlist.svg"),
            "glass/music.svg" => include_bytes!("../assets/glass/music.svg"),
            "glass/volume.svg" => include_bytes!("../assets/glass/volume.svg"),
            "glass/close.svg" => include_bytes!("../assets/glass/close.svg"),
            "glass/more.svg" => include_bytes!("../assets/glass/more.svg"),
            "glass/edit.svg" => include_bytes!("../assets/glass/edit.svg"),
            "glass/download.svg" => include_bytes!("../assets/glass/download.svg"),
            "glass/folder.svg" => include_bytes!("../assets/glass/folder.svg"),
            "glass/globe.svg" => include_bytes!("../assets/glass/globe.svg"),
            "glass/palette.svg" => include_bytes!("../assets/glass/palette.svg"),
            "glass/order.svg" => include_bytes!("../assets/glass/order.svg"),
            "glass/shuffle.svg" => include_bytes!("../assets/glass/shuffle.svg"),
            "glass/shuffle-infinity.svg" => include_bytes!("../assets/glass/shuffle-infinity.svg"),
            "window/minimize.svg" => include_bytes!("../assets/window/minimize.svg"),
            "window/pin.svg" => include_bytes!("../assets/window/pin.svg"),
            "window/maximize.svg" => include_bytes!("../assets/window/maximize.svg"),
            "window/restore.svg" => include_bytes!("../assets/window/restore.svg"),
            "window/close.svg" => include_bytes!("../assets/window/close.svg"),

            "icons/ban.svg" => include_bytes!("../assets/ban.svg"),
            "icons/trash.svg" => include_bytes!("../assets/trash.svg"),
            "icons/autoplay-star.svg" => include_bytes!("../assets/autoplay-star.svg"),
            "icons/favorites-cover.svg" => include_bytes!("../assets/favorites-cover.svg"),
            "icons/library.svg" => include_bytes!("../assets/library.svg"),
            "icons/order.svg" => include_bytes!("../assets/order.svg"),
            "icons/shuffle-infinity.svg" => include_bytes!("../assets/shuffle-infinity.svg"),
            "icons/library-cover.svg" => include_bytes!("../assets/library-cover.svg"),
            "icons/playlist.svg" => include_bytes!("../assets/playlist.svg"),
            "icons/brand.svg" => include_bytes!("../assets/brand.svg"),
            "icons/palette.svg" => include_bytes!("../assets/palette.svg"),
            "icons/gauge.svg" => include_bytes!("../assets/gauge.svg"),
            "icons/volume.svg" => include_bytes!("../assets/volume.svg"),
            "icons/hard-drive.svg" => include_bytes!("../assets/hard-drive.svg"),
            "icons/refresh-cw.svg" => include_bytes!("../assets/refresh-cw.svg"),
            "icons/smartphone.svg" => include_bytes!("../assets/smartphone.svg"),
            "icons/image.svg" => include_bytes!("../assets/image.svg"),
            "icons/paw-print.svg" => include_bytes!("../assets/paw-print.svg"),
            "icons/mouse-pointer.svg" => include_bytes!("../assets/mouse-pointer.svg"),
            "icons/settings.svg" => include_bytes!("../assets/settings.svg"),
            "icons/music.svg" => include_bytes!("../assets/music.svg"),
            "icons/play.svg" => include_bytes!("../assets/play.svg"),
            "icons/pause.svg" => include_bytes!("../assets/pause.svg"),
            "icons/next.svg" => include_bytes!("../assets/next.svg"),
            "icons/previous.svg" => include_bytes!("../assets/previous.svg"),
            "icons/close.svg" => include_bytes!("../assets/close.svg"),
            "icons/more.svg" => include_bytes!("../assets/more.svg"),
            "icons/edit.svg" => include_bytes!("../assets/edit.svg"),
            "icons/folder.svg" => include_bytes!("../assets/folder.svg"),
            "icons/globe.svg" => include_bytes!("../assets/globe.svg"),
            "icons/loader.svg" => include_bytes!("../assets/loader.svg"),
            "icons/search.svg" => include_bytes!("../assets/search.svg"),
            "icons/list-filter.svg" => include_bytes!("../assets/list-filter.svg"),
            "icons/external-link.svg" => include_bytes!("../assets/external-link.svg"),
            "icons/download.svg" => include_bytes!("../assets/download.svg"),
            "icons/shuffle.svg" => include_bytes!("../assets/shuffle.svg"),
            "icons/stop.svg" => include_bytes!("../assets/stop.svg"),

            "icons/panel-collapse.svg" => include_bytes!("../assets/panel-collapse.svg"),
            "icons/panel-expand.svg" => include_bytes!("../assets/panel-expand.svg"),
            "icons/copy.svg" => include_bytes!("../assets/copy.svg"),
            "icons/heart.svg" => include_bytes!("../assets/heart.svg"),
            "icons/heart-outline.svg" => include_bytes!("../assets/heart-outline.svg"),
            "shard/forest.svg" => include_bytes!(concat!(env!("OUT_DIR"), "/shard-forest.svg")),
            "shard/onyx.svg" => include_bytes!(concat!(env!("OUT_DIR"), "/shard-onyx.svg")),
            "shard/pick_me.svg" => include_bytes!(concat!(env!("OUT_DIR"), "/shard-pick_me.svg")),
            "shard/cosmic.svg" => include_bytes!(concat!(env!("OUT_DIR"), "/shard-cosmic.svg")),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible_pixels(bytes: &[u8]) -> usize {
        let tree = resvg::usvg::Tree::from_data(bytes, &Default::default()).unwrap();
        let mut pixels = resvg::tiny_skia::Pixmap::new(48, 48).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(
                48. / tree.size().width(),
                48. / tree.size().height(),
            ),
            &mut pixels.as_mut(),
        );
        pixels.pixels().iter().filter(|p| p.alpha() > 0).count()
    }

    #[test]
    fn bundled_icons_and_theme_marks_have_visible_pixels() {
        let assets = Assets;
        for name in [
            "autoplay-star",
            "favorites-cover",
            "daily-mix-1",
            "daily-mix-2",
            "daily-mix-3",
            "daily-mix-4",
            "library",
            "library-cover",
            "playlist",
            "brand",
            "copy",
            "order",
            "shuffle",
            "shuffle-infinity",
            "palette",
            "gauge",
            "volume",
            "hard-drive",
            "refresh-cw",
            "smartphone",
            "image",
            "paw-print",
            "mouse-pointer",
            "settings",
            "music",
            "play",
            "pause",
            "next",
            "previous",
            "close",
            "more",
            "edit",
            "folder",
            "search",
            "list-filter",
            "loader",
            "globe",
            "external-link",
            "download",
            "stop",
            "panel-collapse",
            "panel-expand",
            "heart",
            "heart-outline",
        ] {
            let path = format!("icons/{name}.svg");
            let bytes = assets.load(&path).unwrap().unwrap();
            assert!(visible_pixels(&bytes) > 8, "Invisible asset: {path}");
            if name != "brand" {
                let path = format!("glass/{name}.svg");
                let bytes = assets.load(&path).unwrap().unwrap();
                assert!(visible_pixels(&bytes) > 8, "Invisible glass asset: {path}");
            }
        }
        for name in ["minimize", "maximize", "restore", "close"] {
            let path = format!("window/{name}.svg");
            let bytes = assets.load(&path).unwrap().unwrap();
            assert!(
                visible_pixels(&bytes) > 8,
                "Invisible window control: {path}"
            );
        }
        for theme in [
            crate::theme::Theme::Forest,
            crate::theme::Theme::Onyx,
            crate::theme::Theme::PickMe,
            crate::theme::Theme::Cosmic,
        ] {
            let bytes = assets.load(theme.logo_path()).unwrap().unwrap();
            assert!(visible_pixels(&bytes) > 8);
        }
    }
}
