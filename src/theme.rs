use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Forest,
    Onyx,
    PickMe,
    Cosmic,
    Minimal,
}

/// A visual treatment, independent of the user's color theme and media backgrounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualStyle {
    #[default]
    Classic,
    Glassmorphism,
    FrutigerAero,
    Winamp,
    Terminal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AeroTheme {
    #[default]
    Sky,
    Ocean,
    Aurora,
}

impl AeroTheme {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sky => "Bliss / Windows 98",
            Self::Ocean => "Seafoam / Webcore",
            Self::Aurora => "Lilac / Dreamcore",
        }
    }

    pub fn palette(self) -> Palette {
        let mut palette = Theme::Forest.palette();
        palette.style = VisualStyle::FrutigerAero;
        palette.aero_theme = self;
        palette.panel = 0xc0c0c0;
        palette.border = 0x808080;
        palette.button = 0xc0c0c0;
        palette.button_hover = 0xd4d0c8;
        palette.input = 0xffffff;
        match self {
            Self::Sky => {
                palette.bg = 0x92d6f5;
                palette.text = 0x161616;
                palette.muted = 0x444444;
                palette.accent = 0x000080;
                palette.active = 0xb9bad8;
                palette.hero = 0xd4d0c8;
                palette.hover_border = 0x000080;
            }
            Self::Ocean => {
                palette.bg = 0x7ed7d7;
                palette.text = 0x112522;
                palette.muted = 0x354942;
                palette.accent = 0x00534b;
                palette.active = 0xb4cfc1;
                palette.hero = 0xc5d2c4;
                palette.hover_border = 0x00534b;
            }
            Self::Aurora => {
                palette.bg = 0xb0d8f6;
                palette.text = 0x251638;
                palette.muted = 0x4a3b59;
                palette.accent = 0x4e197b;
                palette.active = 0xc4b3df;
                palette.hero = 0xd4c9de;
                palette.hover_border = 0x4e197b;
            }
        }
        palette
    }
}

/// Winamp's chrome is independent of the other styles' saved palettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinampTheme {
    #[default]
    Modern,
    Classic,
}

impl WinampTheme {
    pub fn palette(self) -> Palette {
        let mut palette = VisualStyle::Winamp.palette(Theme::Forest);
        if self == Self::Classic {
            palette.winamp_theme = self;
            palette.bg = 0xc0c0c0;
            palette.panel = 0xc0c0c0;
            palette.border = 0x808080;
            palette.text = 0x000000;
            palette.muted = 0x505050;
            palette.accent = 0x000080;
            palette.active = 0xa6a6a6;
            palette.hover_border = 0x000000;
            palette.button = 0xc0c0c0;
            palette.button_hover = 0xd4d4d4;
            palette.hero = 0xc0c0c0;
            palette.input = 0xffffff;
        }
        palette
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalColors {
    pub background: u32,
    pub accent: u32,
}

impl Default for TerminalColors {
    fn default() -> Self { Self { background: 0x090e0c, accent: 0x83f5a5 } }
}

impl TerminalColors {
    pub fn normalized(self) -> Self {
        Self { background: self.background & 0xffffff, accent: self.accent & 0xffffff }
    }

    pub fn palette(self) -> Palette {
        let custom = self.normalized();
        let mut palette = VisualStyle::Terminal.palette(Theme::Forest);
        if custom == Self::default() { return palette; }
        let blend = |a: u32, b: u32, amount: f32| -> u32 {
            [16, 8, 0].into_iter().fold(0, |color, shift| {
                let channel = ((a >> shift) & 255) as f32 * (1. - amount) + ((b >> shift) & 255) as f32 * amount;
                color | ((channel.round() as u32) << shift)
            })
        };
        let luminance: f32 = [(16, 0.2126), (8, 0.7152), (0, 0.0722)].into_iter().map(|(shift, weight)| {
            let c = ((custom.background >> shift) & 255) as f32 / 255.;
            weight * if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        }).sum();
        let foreground = if luminance > 0.179 { 0x151b18 } else { 0xe5ede8 };
        palette.bg = custom.background;
        palette.panel = custom.background;
        palette.input = custom.background;
        palette.accent = custom.accent;
        palette.text = blend(foreground, custom.accent, 0.08);
        palette.muted = blend(custom.background, palette.text, 0.7);
        palette.border = blend(custom.background, custom.accent, 0.45);
        palette.active = blend(custom.background, custom.accent, 0.18);
        palette.button = palette.active;
        palette.button_hover = blend(custom.background, custom.accent, 0.25);
        palette.hover_border = custom.accent;
        palette.hero = palette.active;
        palette
    }
}

/// Stored separately from Classic so switching styles restores each selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassTheme {
    #[default]
    Neutral,
    Minimal,
    Frost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct GlassSettings {
    pub blur: u8,
    pub transparency: u8,
    pub shading: u8,
    pub highlights: u8,
}

impl Default for GlassSettings {
    fn default() -> Self {
        Self { blur: 24, transparency: 75, shading: 0, highlights: 5 }
    }
}

impl<'de> Deserialize<'de> for GlassSettings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize, Default)]
        struct Stored {
            blur: Option<u8>, frosted: Option<bool>, transparency: Option<u8>,
            shading: Option<u8>, highlights: Option<u8>,
        }
        let stored = Stored::deserialize(deserializer)?;
        let defaults = Self::default();
        Ok(Self {
            blur: stored.blur.unwrap_or(if stored.frosted == Some(false) { 0 } else { defaults.blur }),
            transparency: stored.transparency.unwrap_or(defaults.transparency),
            shading: stored.shading.unwrap_or(defaults.shading),
            highlights: stored.highlights.unwrap_or(defaults.highlights),
        }.normalized())
    }
}

impl GlassSettings {
    pub fn normalized(self) -> Self {
        Self {
            blur: self.blur.min(40),
            transparency: self.transparency.min(100),
            shading: self.shading.min(100),
            highlights: self.highlights.min(100),
        }
    }
}

impl GlassTheme {
    pub fn name(self) -> &'static str {
        match self {
            Self::Neutral => tr("Нейтральная"),
            Self::Minimal => tr("Минимализм"),
            Self::Frost => tr("Иней"),
        }
    }

    pub fn palette(self, settings: GlassSettings) -> Palette {
        let mut palette = match self {
            Self::Neutral => VisualStyle::Glassmorphism.palette(Theme::Forest),
            Self::Minimal => Palette::minimal(true),
            Self::Frost => Palette {
                bg: 0x141e29, panel: 0x344756, border: 0x9eabb7,
                text: 0xf1f6fa, muted: 0xa7b7c7, accent: 0xc4dced,
                active: 0x587086, hover_border: 0xcbdfe9,
                button: 0x819db0, button_hover: 0xa4c0d2,
                hero: 0x354c60, input: 0x1b2a37,
                ..VisualStyle::Glassmorphism.palette(Theme::Forest)
            },
        };
        palette.glass_settings = settings.normalized();
        palette
    }
}

impl VisualStyle {
    pub fn is_retro(self) -> bool {
        matches!(self, Self::Winamp | Self::Terminal)
    }

    pub fn palette(self, theme: Theme) -> Palette {
        if self == Self::FrutigerAero { return AeroTheme::default().palette(); }
        if self.is_retro() {
            let terminal = self == Self::Terminal;
            return Palette {
                style: self,
                glass: false, glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
                bg: if terminal { 0x090e0c } else { 0x20202b },
                panel: if terminal { 0x090e0c } else { 0x363646 },
                border: if terminal { 0x2c5541 } else { 0x171720 },
                text: if terminal { 0xb9d9c4 } else { 0xd7d7df },
                muted: if terminal { 0x6b9279 } else { 0x9999ab },
                accent: if terminal { 0x83f5a5 } else { 0xb8f55c },
                active: if terminal { 0x183b28 } else { 0x46465b },
                hover_border: if terminal { 0x83f5a5 } else { 0xa3a3b8 },
                button: if terminal { 0x10251a } else { 0x68687c },
                button_hover: if terminal { 0x20452e } else { 0x7e7e93 },
                hero: if terminal { 0x10251a } else { 0x343449 },
                input: 0x080e09,
            };
        }
        if self == Self::Classic {
            return theme.palette();
        }
        Palette {
            style: self,
            glass: true,
            glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
            bg: 0x181a1d,
            panel: 0x43464a,
            border: 0xbbc1c7,
            text: 0xf4f5f6,
            muted: 0xbfc4ca,
            accent: 0xdce0e4,
            active: 0x777d84,
            hover_border: 0xe4e8eb,
            button: 0xa7adb4,
            button_hover: 0xc3cad1,
            hero: 0x4b5056,
            input: 0x202326,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub style: VisualStyle,
    pub aero_theme: AeroTheme,
    pub winamp_theme: WinampTheme,
    pub glass: bool,
    pub glass_settings: GlassSettings,
    pub bg: u32,
    pub panel: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub active: u32,
    pub hover_border: u32,
    pub button: u32,
    pub button_hover: u32,
    pub hero: u32,
    pub input: u32,
}

impl Palette {
    pub fn error(self) -> u32 {
        if self.is_aero() || self.winamp_classic() { 0xb00020 } else { 0xf29a9a }
    }

    pub fn is_aero(self) -> bool { self.style == VisualStyle::FrutigerAero }

    pub fn aero_water(self) -> u32 {
        match self.aero_theme { AeroTheme::Sky => 0x16afe0, AeroTheme::Ocean => 0x0caaa9, AeroTheme::Aurora => 0x58a8e5 }
    }

    pub fn aero_secondary(self) -> u32 {
        match self.aero_theme { AeroTheme::Sky => 0x79c83c, AeroTheme::Ocean => 0x44d7b5, AeroTheme::Aurora => 0xc798dc }
    }

    pub fn winamp_classic(self) -> bool {
        self.style == VisualStyle::Winamp && self.winamp_theme == WinampTheme::Classic
    }

    pub fn retro_font(self) -> &'static str {
        if self.winamp_classic() { "Tahoma" } else { "Consolas" }
    }

    pub fn bevel_colors(self) -> (u32, u32) {
        if self.winamp_classic() || self.is_aero() { (0xffffff, 0x404040) } else { (0x85859a, 0x14141c) }
    }

    pub fn display_background(self) -> u32 {
        if self.winamp_classic() { 0x000000 } else { self.input }
    }

    pub fn display_foreground(self) -> u32 {
        if self.winamp_classic() { 0x00ff00 } else { self.accent }
    }

    pub fn radius(self, regular: f32) -> f32 {
        if self.style.is_retro() || self.is_aero() { 0. }
        else { regular }
    }
    pub fn spacing(self, regular: f32) -> f32 {
        if self.style.is_retro() && regular > 0. { (regular * 0.45).clamp(2., 8.) } else { regular }
    }
    pub fn font_size(self, regular: f32) -> f32 {
        if self.style.is_retro() { regular.clamp(11., 14.) }
        else if self.is_aero() { regular.clamp(11., 16.) } else { regular }
    }

    /// Exactly three base colors. Alpha supplies interaction states, not extra hues.
    fn minimal(glass: bool) -> Self {
        let background = 0x181a1d;
        let secondary = 0x92979e;
        let foreground = 0xf4f5f6;
        Self {
            style: if glass { VisualStyle::Glassmorphism } else { VisualStyle::Classic },
            glass, glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
            bg: background, panel: background, input: background,
            border: secondary, muted: secondary, active: secondary,
            button: background, button_hover: secondary, hero: background,
            text: foreground, accent: foreground, hover_border: foreground,
        }
    }
}

impl Theme {
    pub fn logo_path(self) -> &'static str {
        match self {
            Self::Forest => "shard/forest.svg",
            Self::Onyx => "shard/onyx.svg",
            Self::PickMe => "shard/pick_me.svg",
            Self::Cosmic => "shard/cosmic.svg",
            Self::Minimal => "shard/onyx.svg",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Forest => tr("Лес"),
            Self::Onyx => tr("Оникс"),
            Self::PickMe => tr("Пикми"),
            Self::Cosmic => tr("Космос"),
            Self::Minimal => tr("Минимализм"),
        }
    }
    pub fn palette(self) -> Palette {
        match self {
            Self::Forest => Palette {
                style: VisualStyle::Classic,
                glass: false,
                glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
                bg: 0x101412,
                panel: 0x151a17,
                border: 0x29322c,
                text: 0xeaf0e9,
                muted: 0x88958b,
                accent: 0xb5ed80,
                active: 0x19221b,
                hover_border: 0x435448,
                button: 0x242e26,
                button_hover: 0x303d32,
                hero: 0x243522,
                input: 0x191e1c,
            },
            Self::Onyx => Palette {
                style: VisualStyle::Classic,
                glass: false,
                glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
                bg: 0x090a0c,
                panel: 0x111215,
                border: 0x282a30,
                text: 0xe9e9ee,
                muted: 0x9596a2,
                accent: 0xced0e0,
                active: 0x191b21,
                hover_border: 0x4a4d5b,
                button: 0x212329,
                button_hover: 0x30333c,
                hero: 0x22252f,
                input: 0x191a20,
            },
            Self::PickMe => Palette {
                style: VisualStyle::Classic,
                glass: false,
                glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
                bg: 0x20141d,
                panel: 0x2b1c27,
                border: 0x513246,
                text: 0xffedf6,
                muted: 0xb995a9,
                accent: 0xf2a8ce,
                active: 0x342231,
                hover_border: 0x86536f,
                button: 0x452c3e,
                button_hover: 0x58364d,
                hero: 0x56314c,
                input: 0x34222f,
            },
            Self::Cosmic => Palette {
                style: VisualStyle::Classic,
                glass: false,
                glass_settings: GlassSettings::default(), winamp_theme: WinampTheme::Modern, aero_theme: AeroTheme::Sky,
                bg: 0x0c0e20,
                panel: 0x14162d,
                border: 0x303454,
                text: 0xeeeaff,
                muted: 0x989ac0,
                accent: 0xb3a2ff,
                active: 0x20223d,
                hover_border: 0x646594,
                button: 0x292b49,
                button_hover: 0x383b60,
                hero: 0x302b59,
                input: 0x1d2039,
            },
            Self::Minimal => Palette::minimal(false),
        }
    }
}

#[cfg(feature = "desktop")]
impl Palette {
    /// Alpha belongs to surface roles, never to text or artwork.
    pub fn surface(self, color: u32) -> gpui::Hsla {
        if !self.glass {
            return gpui::rgb(color).into();
        }
        let alpha = if color == self.bg {
            ((100 - self.glass_settings.transparency.min(100)) as u32 * 255 + 50) / 100
        } else if color == self.input {
            0x18
        } else if color == self.accent {
            0xe8
        } else if color == self.button_hover || color == self.active {
            0x28
        } else {
            0x22
        };
        gpui::rgba((color << 8) | alpha).into()
    }

    /// Region transparency is a role, even when a three-color palette shares RGB values.
    pub fn panel_surface(self) -> gpui::Hsla {
        if self.glass { gpui::rgba(0).into() } else { gpui::rgb(self.panel).into() }
    }

    /// Popovers and dialogs need their own contrast above the shared glass.
    pub fn elevated_surface(self) -> gpui::Hsla {
        if self.glass {
            gpui::rgba((self.bg << 8) | 0xf2).into()
        } else {
            gpui::rgb(self.panel).into()
        }
    }

    pub fn stroke(self) -> gpui::Hsla {
        if self.glass {
            gpui::rgba(0xffffff16).into()
        } else {
            gpui::rgb(self.border).into()
        }
    }

    pub fn icon(self, path: &'static str) -> &'static str {
        if !self.glass {
            return path;
        }
        match path {
            "icons/play.svg" => "glass/play.svg",
            "icons/pause.svg" => "glass/pause.svg",
            "icons/previous.svg" => "glass/previous.svg",
            "icons/next.svg" => "glass/next.svg",
            "icons/stop.svg" => "glass/stop.svg",
            "icons/heart.svg" => "glass/heart.svg",
            "icons/heart-outline.svg" => "glass/heart-outline.svg",
            "icons/search.svg" => "glass/search.svg",
            "icons/settings.svg" => "glass/settings.svg",
            "icons/library.svg" | "icons/library-cover.svg" => "glass/library.svg",
            "icons/playlist.svg" => "glass/playlist.svg",
            "icons/music.svg" => "glass/music.svg",
            "icons/volume.svg" => "glass/volume.svg",
            "icons/close.svg" => "glass/close.svg",
            "icons/more.svg" => "glass/more.svg",
            "icons/edit.svg" => "glass/edit.svg",
            "icons/download.svg" => "glass/download.svg",
            "icons/folder.svg" => "glass/folder.svg",
            "icons/globe.svg" => "glass/globe.svg",
            "icons/palette.svg" => "glass/palette.svg",
            "icons/order.svg" => "glass/order.svg",
            "icons/shuffle.svg" => "glass/shuffle.svg",
            "icons/shuffle-infinity.svg" => "glass/shuffle-infinity.svg",
            "icons/autoplay-star.svg" => "glass/autoplay-star.svg",
            "icons/ban.svg" => "glass/ban.svg",
            "icons/copy.svg" => "glass/copy.svg",
            "icons/external-link.svg" => "glass/external-link.svg",
            "icons/favorites-cover.svg" => "glass/favorites-cover.svg",
            "icons/daily-mix-1.svg" => "glass/daily-mix-1.svg",
            "icons/daily-mix-2.svg" => "glass/daily-mix-2.svg",
            "icons/daily-mix-3.svg" => "glass/daily-mix-3.svg",
            "icons/daily-mix-4.svg" => "glass/daily-mix-4.svg",
            "icons/gauge.svg" => "glass/gauge.svg",
            "icons/hard-drive.svg" => "glass/hard-drive.svg",
            "icons/image.svg" => "glass/image.svg",
            "icons/list-filter.svg" => "glass/list-filter.svg",
            "icons/loader.svg" => "glass/loader.svg",
            "icons/mouse-pointer.svg" => "glass/mouse-pointer.svg",
            "icons/panel-collapse.svg" => "glass/panel-collapse.svg",
            "icons/panel-expand.svg" => "glass/panel-expand.svg",
            "icons/paw-print.svg" => "glass/paw-print.svg",
            "icons/refresh-cw.svg" => "glass/refresh-cw.svg",
            "icons/smartphone.svg" => "glass/smartphone.svg",
            "icons/trash.svg" => "glass/trash.svg",
            _ => path,
        }
    }
}

#[cfg(test)]
mod style_tests {
    use super::*;

    #[test]
    fn minimal_palettes_have_exactly_three_base_colors() {
        for palette in [Theme::Minimal.palette(), GlassTheme::Minimal.palette(GlassSettings::default())] {
            let colors = [palette.bg, palette.panel, palette.border, palette.text,
                palette.muted, palette.accent, palette.active, palette.hover_border,
                palette.button, palette.button_hover, palette.hero, palette.input];
            assert_eq!(colors.into_iter().collect::<std::collections::HashSet<_>>().len(), 3);
        }
    }

    #[test]
    #[cfg(feature = "desktop")]
    fn transparency_changes_base_without_changing_text_or_panel_coverage() {
        let opaque = GlassTheme::Minimal.palette(GlassSettings { transparency: 0, ..Default::default() });
        let clear = GlassTheme::Minimal.palette(GlassSettings { transparency: 100, ..Default::default() });
        assert_eq!(opaque.surface(opaque.bg).a, 1.);
        assert_eq!(clear.surface(clear.bg).a, 0.);
        assert_eq!(opaque.text, clear.text);
        assert_eq!(opaque.panel_surface().a, 0.);
        assert_eq!(clear.panel_surface().a, 0.);
    }

    #[test]
    #[cfg(feature = "desktop")]
    fn glass_uses_one_translucent_base_and_readable_popovers() {
        let palette = VisualStyle::Glassmorphism.palette(Theme::Forest);
        let base = palette.surface(palette.bg);
        let region = palette.panel_surface();
        assert!(base.a > 0. && base.a < 1.);
        assert_eq!(
            region.a, 0.,
            "layout regions must reveal the shared window material"
        );
        assert!(
            palette.elevated_surface().a > 0.9,
            "popovers need contrast over content"
        );
        let classic = VisualStyle::Classic.palette(Theme::Forest);
        assert_eq!(classic.panel_surface().a, 1.);
    }

    #[test]
    fn glass_palette_is_independent_of_the_saved_theme() {
        let glass = VisualStyle::Glassmorphism;
        for theme in [Theme::Forest, Theme::Onyx, Theme::PickMe, Theme::Cosmic] {
            let colors = glass.palette(theme);
            assert!(colors.glass);
            assert_eq!(colors, glass.palette(Theme::Forest));
            assert!(!VisualStyle::Classic.palette(theme).glass);
            assert_eq!(
                VisualStyle::Classic.palette(theme).accent,
                theme.palette().accent
            );
        }
    }
}
