use super::*;

/// Icons keep their existing call sites and become monospace tokens in Terminal.
/// This also covers less frequently opened forms and dropdowns.
#[derive(IntoElement)]
pub(super) struct SkinIcon {
    icon: gpui::Svg,
    path: SharedString,
}

pub(super) fn svg() -> SkinIcon {
    SkinIcon {
        icon: gpui::svg(),
        path: "".into(),
    }
}

impl SkinIcon {
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = path.into();
        self.icon = self.icon.path(self.path.clone());
        self
    }
    pub fn with_transformation(mut self, transformation: Transformation) -> Self {
        self.icon = self.icon.with_transformation(transformation);
        self
    }
}
impl Styled for SkinIcon {
    fn style(&mut self) -> &mut StyleRefinement {
        self.icon.style()
    }
}
impl RenderOnce for SkinIcon {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if !cx
            .try_global::<UiTheme>()
            .is_some_and(|t| t.palette().style == VisualStyle::Terminal)
        {
            return self.icon.into_any_element();
        }
        let name = self.path.rsplit('/').next().unwrap_or("");
        let token = match name {
            "play.svg" => ">",
            "pause.svg" => "||",
            "stop.svg" => "#",
            "previous.svg" | "chevron-left.svg" => "<",
            "next.svg" | "chevron-right.svg" => ">",
            "heart.svg" => "*",
            "heart-outline.svg" => "+",
            "close.svg" => "x",
            "check.svg" => "x",
            "plus.svg" => "+",
            "minus.svg" => "-",
            "more.svg" => ":",
            "search.svg" => "/",
            "folder.svg" | "library.svg" => "~",
            "playlist.svg" => "=",
            "globe.svg" => "@",
            "filter.svg" => "f",
            "edit.svg" => "e",
            "trash.svg" => "d",
            "ban.svg" => "!",
            "refresh-cw.svg" => "r",
            "download.svg" => "v",
            "upload.svg" => "^",
            "volume.svg" => "v",
            "external-link.svg" => "^",
            "settings.svg" => ":",
            "shuffle.svg" => "s",
            "order.svg" => "o",
            "autoplay-star.svg" => "a",
            "hard-drive.svg" => "d",
            "smartphone.svg" => "p",
            "statistics.svg" => "%",
            "palette.svg" => "c",
            "gauge.svg" => "p",
            "music.svg" => "~",
            "winter-branch.svg" => "",
            _ => ":",
        };
        let style = self.icon.style().clone();
        let mut text = div();
        *text.style() = style;
        text.flex()
            .items_center()
            .justify_center()
            .font_family("Consolas")
            .text_size(px(11.))
            .child(token)
            .into_any_element()
    }
}
