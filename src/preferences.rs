use crate::localized_format;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordPreferences {
    pub enabled: bool,
    pub application_id: String,
    pub show_title: bool,
    pub show_artist: bool,
    pub show_artwork: bool,
    pub show_time: bool,
    pub show_button: bool,
    pub show_paused: bool,
}

impl Default for DiscordPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            application_id: option_env!("SHARD_DISCORD_APPLICATION_ID")
                .unwrap_or("1575139799688286309")
                .into(),
            show_title: true,
            show_artist: true,
            show_artwork: true,
            show_time: true,
            show_button: true,
            show_paused: false,
        }
    }
}

enum WriteCommand {
    Save(Preferences),
    Flush(std::sync::mpsc::Sender<()>),
}

/// One ordered writer keeps fsync and atomic replacement away from input handlers.
#[derive(Clone)]
pub struct PreferencesWriter {
    sender: std::sync::mpsc::Sender<WriteCommand>,
    error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}
impl PreferencesWriter {
    pub fn new(root: std::path::PathBuf) -> Self {
        let (sender, receiver) = std::sync::mpsc::channel();
        let error = std::sync::Arc::new(std::sync::Mutex::new(None));
        let failures = error.clone();
        std::thread::Builder::new()
            .name("shard-preferences".into())
            .spawn(move || {
                let mut pending = None;
                while let Some(command) = pending.take().or_else(|| receiver.recv().ok()) {
                    match command {
                        WriteCommand::Save(mut preferences) => {
                            // Rapid slider/wheel input only needs the latest value on disk.
                            // A flush remains a barrier and must not be overtaken by a save.
                            while let Ok(next) = receiver.try_recv() {
                                match next {
                                    WriteCommand::Save(latest) => preferences = latest,
                                    flush => {
                                        pending = Some(flush);
                                        break;
                                    }
                                }
                            }
                            if let Err(error) = preferences.save(&root) {
                                *failures.lock().unwrap() = Some(localized_format!(
                                    "Не удалось сохранить настройки: {error:#}",
                                    "Could not save settings: {error:#}"
                                ));
                            }
                        }
                        WriteCommand::Flush(reply) => {
                            let _ = reply.send(());
                        }
                    }
                }
            })
            .expect("preferences worker");
        Self { sender, error }
    }
    pub fn save(&self, preferences: Preferences) {
        let _ = self.sender.send(WriteCommand::Save(preferences));
    }
    pub fn flush_and_wait(&self) {
        let (sender, receiver) = std::sync::mpsc::channel();
        if self.sender.send(WriteCommand::Flush(sender)).is_ok() {
            let _ = receiver.recv_timeout(std::time::Duration::from_secs(5));
        }
    }
    pub fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap().take()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub discord: DiscordPreferences,
    pub sidebar_collapsed: bool,
    pub update_notifications: bool,
    pub sync_warn_duplicates: bool,
    pub sync_ignore_duplicates: bool,
    pub download_warn_duplicates: bool,
    pub download_ignore_duplicates: bool,
    pub download_use_cookies: bool,
    pub download_cookie_file: Option<std::path::PathBuf>,
    pub sync_enabled: bool,
    pub sync_device_id: String,
    pub sync_device_name: String,
    pub language: crate::i18n::Language,
    pub volume: f32,
    pub balance: f32,
    pub audio_output: Option<String>,
    pub audio_monitoring: bool,
    pub obs_stream: bool,
    pub refresh_inactive: bool,
    pub show_fps: bool,
    pub progress_pet: crate::pets::ProgressPet,
    pub cat_color: crate::pets::PetColor,
    pub bird_color: crate::pets::PetColor,
    pub dancing_cats_color: crate::pets::PetColor,
    pub frog_variant: crate::pets::PetColor,
    pub pig_variant: crate::pets::PetColor,
    pub cursor_pet: crate::pets::CursorPet,
    pub cursor_pet_speed: u16,
    pub shuffle: bool,
    pub queue_visible: bool,
    pub autoplay: bool,
    pub theme: crate::theme::Theme,
    pub visual_style: crate::theme::VisualStyle,
    pub aero_theme: crate::theme::AeroTheme,
    pub winamp_theme: crate::theme::WinampTheme,
    pub glass_theme: crate::theme::GlassTheme,
    pub glass_settings: crate::theme::GlassSettings,
    pub terminal_colors: crate::theme::TerminalColors,
    pub repeat: crate::queue::RepeatMode,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            discord: DiscordPreferences::default(),
            sidebar_collapsed: false,
            update_notifications: true,
            sync_warn_duplicates: true,
            sync_ignore_duplicates: false,
            download_warn_duplicates: true,
            download_ignore_duplicates: false,
            download_use_cookies: false,
            download_cookie_file: None,
            sync_enabled: false,
            sync_device_id: uuid::Uuid::new_v4().to_string(),
            sync_device_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Shard".into()),
            language: crate::i18n::Language::Russian,
            volume: 0.7,
            balance: 0.,
            audio_output: None,
            audio_monitoring: true,
            obs_stream: false,
            refresh_inactive: false,
            show_fps: false,
            progress_pet: Default::default(),
            cat_color: Default::default(),
            bird_color: Default::default(),
            dancing_cats_color: Default::default(),
            frog_variant: Default::default(),
            pig_variant: Default::default(),
            cursor_pet: Default::default(),
            cursor_pet_speed: 50,
            shuffle: false,
            queue_visible: true,
            autoplay: false,
            theme: crate::theme::Theme::Forest,
            visual_style: crate::theme::VisualStyle::Classic,
            aero_theme: Default::default(),
            winamp_theme: Default::default(),
            glass_theme: Default::default(),
            glass_settings: Default::default(),
            terminal_colors: Default::default(),
            repeat: crate::queue::RepeatMode::Off,
        }
    }
}

impl Preferences {
    pub fn download_cookies(&self) -> Option<crate::download_tools::DownloadCookies> {
        self.download_use_cookies.then(|| {
            self.download_cookie_file.clone().map_or(
                crate::download_tools::DownloadCookies::Chrome,
                crate::download_tools::DownloadCookies::File,
            )
        })
    }

    pub fn active_progress_pet(&self) -> crate::pets::ProgressPet {
        if self.progress_pet.available_in(self.visual_style) {
            self.progress_pet
        } else {
            crate::pets::ProgressPet::None
        }
    }

    #[cfg(feature = "desktop")]
    pub fn window_background_appearance(&self) -> gpui::WindowBackgroundAppearance {
        use gpui::WindowBackgroundAppearance;
        match self.visual_style {
            crate::theme::VisualStyle::Classic | crate::theme::VisualStyle::Winamp
                | crate::theme::VisualStyle::Terminal | crate::theme::VisualStyle::FrutigerAero => WindowBackgroundAppearance::Opaque,
            crate::theme::VisualStyle::Glassmorphism => WindowBackgroundAppearance::Transparent,
        }
    }

    pub fn palette(&self) -> crate::theme::Palette {
        match self.visual_style {
            crate::theme::VisualStyle::Classic => self.theme.palette(),
            crate::theme::VisualStyle::FrutigerAero => self.aero_theme.palette(),
            crate::theme::VisualStyle::Glassmorphism => self.glass_theme.palette(self.glass_settings),
            crate::theme::VisualStyle::Terminal => self.terminal_colors.palette(),
            crate::theme::VisualStyle::Winamp => self.winamp_theme.palette(),
        }
    }

    pub fn load(root: &Path) -> Self {
        let mut preferences: Self = fs::read(root.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if preferences.autoplay {
            preferences.shuffle = true;
        }
        preferences.volume = if preferences.volume.is_finite() {
            preferences.volume.clamp(0., 1.)
        } else {
            0.7
        };
        preferences.cursor_pet_speed = preferences.cursor_pet_speed.clamp(20, 150);
        preferences.balance = if preferences.balance.is_finite() { preferences.balance.clamp(-1., 1.) } else { 0. };
        preferences.glass_settings = preferences.glass_settings.normalized();
        preferences.terminal_colors = preferences.terminal_colors.normalized();
        preferences
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(file.as_file_mut(), self)?;
        file.as_file().sync_all()?;
        file.persist(root.join("settings.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabling_cookies_keeps_the_source_and_old_settings_default_to_anonymous() {
        use crate::download_tools::DownloadCookies;
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("settings.json"), r#"{"volume":0.5}"#).unwrap();
        let mut preferences = Preferences::load(root.path());
        assert!(preferences.download_cookies().is_none());
        preferences.download_use_cookies = true;
        assert_eq!(preferences.download_cookies(), Some(DownloadCookies::Chrome));
        let file = root.path().join("cookies.txt");
        preferences.download_cookie_file = Some(file.clone());
        let queued = preferences.download_cookies();
        preferences.download_use_cookies = false;
        preferences.save(root.path()).unwrap();
        let reopened = Preferences::load(root.path());
        assert!(reopened.download_cookies().is_none());
        assert_eq!(reopened.download_cookie_file, Some(file.clone()));
        assert_eq!(queued, Some(DownloadCookies::File(file)));
    }
    #[test]
    fn nnka_is_exclusive_to_webcore_and_can_be_disabled() {
        use crate::{pets::ProgressPet, theme::VisualStyle};
        let root = tempfile::tempdir().unwrap();
        let preferences = Preferences {
            visual_style: VisualStyle::FrutigerAero,
            progress_pet: ProgressPet::SleepingGirl,
            ..Default::default()
        };
        preferences.save(root.path()).unwrap();
        let mut preferences = Preferences::load(root.path());
        assert_eq!(preferences.active_progress_pet(), ProgressPet::SleepingGirl);
        for style in [VisualStyle::Classic, VisualStyle::Glassmorphism, VisualStyle::Winamp, VisualStyle::Terminal] {
            preferences.visual_style = style;
            assert_eq!(preferences.active_progress_pet(), ProgressPet::None);
        }
        preferences.visual_style = VisualStyle::FrutigerAero;
        assert_eq!(preferences.active_progress_pet(), ProgressPet::SleepingGirl);
        preferences.progress_pet = ProgressPet::None;
        preferences.save(root.path()).unwrap();
        assert_eq!(Preferences::load(root.path()).active_progress_pet(), ProgressPet::None);
    }

    #[test]
    fn aero_palettes_remember_selection_and_preserve_existing_styles() {
        use crate::theme::{AeroTheme, GlassTheme, Theme, VisualStyle, WinampTheme};
        let root = tempfile::tempdir().unwrap();
        for aero_theme in [AeroTheme::Sky, AeroTheme::Ocean, AeroTheme::Aurora] {
            let preferences = Preferences { visual_style: VisualStyle::FrutigerAero, aero_theme,
                theme: Theme::Cosmic, glass_theme: GlassTheme::Frost, winamp_theme: WinampTheme::Classic,
                ..Default::default() };
            preferences.save(root.path()).unwrap();
            let mut reopened = Preferences::load(root.path());
            assert_eq!(reopened.visual_style, VisualStyle::FrutigerAero);
            assert_eq!(reopened.aero_theme, aero_theme);
            assert_eq!(reopened.palette(), aero_theme.palette());
            // Dark type must remain legible even over the most saturated part of the sky.
            let luminance = |color: u32| -> f32 {
                [(16, 0.2126), (8, 0.7152), (0, 0.0722)].into_iter().map(|(shift, weight)| {
                    let c = ((color >> shift) & 255) as f32 / 255.;
                    weight * if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
                }).sum()
            };
            let palette = reopened.palette();
            assert!((luminance(palette.bg) + 0.05) / (luminance(palette.text) + 0.05) >= 4.5);
            reopened.visual_style = VisualStyle::Classic;
            assert_eq!(reopened.palette(), Theme::Cosmic.palette());
            reopened.visual_style = VisualStyle::Glassmorphism;
            assert_eq!(reopened.palette(), GlassTheme::Frost.palette(reopened.glass_settings));
            reopened.visual_style = VisualStyle::Winamp;
            assert_eq!(reopened.palette(), WinampTheme::Classic.palette());
        }
        fs::write(root.path().join("settings.json"), r#"{"visual_style":"glassmorphism"}"#).unwrap();
        let legacy = Preferences::load(root.path());
        assert_eq!(legacy.aero_theme, AeroTheme::Sky);
        assert_eq!(legacy.palette(), GlassTheme::default().palette(legacy.glass_settings));
    }

    #[test]
    fn winamp_variants_survive_restart_and_leave_other_palettes_independent() {
        use crate::theme::{TerminalColors, Theme, VisualStyle, WinampTheme};
        let root = tempfile::tempdir().unwrap();
        for variant in [WinampTheme::Modern, WinampTheme::Classic] {
            let preferences = Preferences {
                visual_style: VisualStyle::Winamp,
                winamp_theme: variant,
                theme: Theme::Cosmic,
                terminal_colors: TerminalColors { background: 0x101522, accent: 0xffba66 },
                ..Default::default()
            };
            preferences.save(root.path()).unwrap();
            let mut reopened = Preferences::load(root.path());
            assert_eq!(reopened.winamp_theme, variant);
            assert_eq!(reopened.palette().winamp_classic(), variant == WinampTheme::Classic);
            if variant == WinampTheme::Classic {
                assert_eq!(reopened.palette().bg, 0xc0c0c0);
                assert_eq!(reopened.palette().text, 0x000000);
                assert_eq!(reopened.palette().display_background(), 0x000000);
                assert_eq!(reopened.palette().display_foreground(), 0x00ff00);
            }
            reopened.visual_style = VisualStyle::Classic;
            assert_eq!(reopened.palette(), Theme::Cosmic.palette());
            reopened.visual_style = VisualStyle::Terminal;
            assert_eq!(reopened.palette(), preferences.terminal_colors.palette());
            reopened.visual_style = VisualStyle::Winamp;
            assert_eq!(reopened.palette(), preferences.palette());
        }
        fs::write(root.path().join("settings.json"), r#"{"visual_style":"winamp"}"#).unwrap();
        let legacy = Preferences::load(root.path());
        assert_eq!(legacy.winamp_theme, WinampTheme::Modern);
        assert_eq!(legacy.palette(), VisualStyle::Winamp.palette(Theme::Forest));
    }

    #[test]
    fn terminal_colors_survive_restart_and_do_not_replace_other_styles() {
        use crate::theme::{TerminalColors, Theme, VisualStyle};
        let root = tempfile::tempdir().unwrap();
        let colors = TerminalColors { background: 0xf6eee2, accent: 0x7040ac };
        let prefs = Preferences { visual_style: VisualStyle::Terminal, terminal_colors: colors, theme: Theme::Cosmic, ..Default::default() };
        prefs.save(root.path()).unwrap();
        let mut loaded = Preferences::load(root.path());
        assert_eq!(loaded.terminal_colors, colors);
        assert_eq!(loaded.palette().bg, colors.background);
        assert_eq!(loaded.palette().accent, colors.accent);
        assert!(loaded.palette().text < 0x404040, "light backgrounds need dark body text");
        loaded.visual_style = VisualStyle::Classic;
        assert_eq!(loaded.palette(), Theme::Cosmic.palette());
        loaded.visual_style = VisualStyle::Winamp;
        assert_eq!(loaded.palette(), VisualStyle::Winamp.palette(Theme::Cosmic));
        fs::write(root.path().join("settings.json"), r#"{"terminal_colors":{"accent":16755200}}"#).unwrap();
        assert_eq!(Preferences::load(root.path()).terminal_colors.background, TerminalColors::default().background);
        fs::write(root.path().join("settings.json"), "{}").unwrap();
        assert_eq!(Preferences::load(root.path()).terminal_colors, TerminalColors::default());
    }

    #[test]
    fn retro_styles_and_stereo_balance_survive_restart_without_replacing_palettes() {
        use crate::theme::{GlassTheme, Theme, VisualStyle};
        let root = tempfile::tempdir().unwrap();
        for style in [VisualStyle::Winamp, VisualStyle::Terminal] {
            let preferences = Preferences {
                visual_style: style, balance: -0.35, theme: Theme::Cosmic, glass_theme: GlassTheme::Frost,
                ..Default::default()
            };
            preferences.save(root.path()).unwrap();
            let mut reopened = Preferences::load(root.path());
            assert_eq!(reopened.visual_style, style);
            assert_eq!(reopened.balance, -0.35);
            assert!(!reopened.palette().glass);
            reopened.visual_style = VisualStyle::Classic;
            assert_eq!(reopened.palette(), Theme::Cosmic.palette());
            reopened.visual_style = VisualStyle::Glassmorphism;
            assert_eq!(reopened.palette(), GlassTheme::Frost.palette(reopened.glass_settings));
        }
        fs::write(root.path().join("settings.json"), r#"{"balance":5}"#).unwrap();
        assert_eq!(Preferences::load(root.path()).balance, 1.);
        fs::write(root.path().join("settings.json"), "{}").unwrap();
        assert_eq!(Preferences::load(root.path()).balance, 0.);
    }

    #[test]
    fn independent_style_palettes_and_glass_settings_survive_restart() {
        use crate::theme::{GlassSettings, GlassTheme, Theme, VisualStyle};
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("settings.json"), "{}").unwrap();
        let legacy = Preferences::load(root.path());
        assert_eq!(legacy.glass_settings, GlassSettings::default());
        assert_eq!(legacy.glass_theme, GlassTheme::Neutral);
        let partial: Preferences = serde_json::from_str(r#"{"glass_settings":{"transparency":90}}"#).unwrap();
        assert_eq!(partial.glass_settings.blur, 24, "older settings retain blur");
        let clear: Preferences = serde_json::from_str(r#"{"glass_settings":{"frosted":false}}"#).unwrap();
        assert_eq!(clear.glass_settings.blur, 0);
        let preferences = Preferences {
            theme: Theme::Minimal, glass_theme: GlassTheme::Frost,
            visual_style: VisualStyle::Glassmorphism,
            glass_settings: GlassSettings { blur: 0, transparency: 90, shading: 35, highlights: 12 },
            ..Default::default()
        };
        preferences.save(root.path()).unwrap();
        let mut reopened = Preferences::load(root.path());
        assert_eq!(reopened.glass_settings, preferences.glass_settings);
        assert_eq!(reopened.palette(), GlassTheme::Frost.palette(preferences.glass_settings));
        reopened.visual_style = VisualStyle::Classic;
        assert_eq!(reopened.palette(), Theme::Minimal.palette());
        reopened.glass_settings = GlassSettings { blur: 255, transparency: 255, shading: 240, highlights: 101 };
        reopened.save(root.path()).unwrap();
        assert_eq!(Preferences::load(root.path()).glass_settings,
            GlassSettings { blur: 40, transparency: 100, shading: 100, highlights: 100 });
    }
    #[test]
    #[cfg(feature = "desktop")]
    fn clear_glass_and_classic_select_the_correct_native_backdrop() {
        use crate::theme::VisualStyle;
        use gpui::WindowBackgroundAppearance;
        let mut preferences = Preferences {
            visual_style: VisualStyle::Glassmorphism,
            ..Default::default()
        };
        assert!(matches!(
            preferences.window_background_appearance(),
            WindowBackgroundAppearance::Transparent
        ));
        preferences.glass_settings.blur = 0;
        assert!(matches!(
            preferences.window_background_appearance(),
            WindowBackgroundAppearance::Transparent
        ));
        preferences.visual_style = VisualStyle::Classic;
        assert!(matches!(
            preferences.window_background_appearance(),
            WindowBackgroundAppearance::Opaque
        ));
    }
    #[test]
    fn background_saves_keep_latest_settings_and_flush_on_shutdown() {
        let root = tempfile::tempdir().unwrap();
        let writer = PreferencesWriter::new(root.path().to_path_buf());
        for volume in [0.1, 0.2, 0.3] {
            writer.save(Preferences {
                volume,
                ..Default::default()
            });
        }
        writer.flush_and_wait();
        assert_eq!(Preferences::load(root.path()).volume, 0.3);
        assert!(writer.take_error().is_none());
    }
    #[test]
    fn preferences_survive_restart_and_handle_invalid_files() {
        let root = tempfile::tempdir().unwrap();
        let defaults = Preferences::load(root.path());
        assert!(!defaults.show_fps);
        assert!(!defaults.discord.enabled);
        assert!(defaults.discord.show_artwork);
        assert!(defaults.discord.show_button);
        assert!(defaults.update_notifications);
        assert!(!defaults.sidebar_collapsed);
        assert!(defaults.sync_warn_duplicates);
        assert!(!defaults.sync_ignore_duplicates);
        assert!(defaults.download_warn_duplicates);
        assert!(!defaults.download_ignore_duplicates);
        assert!(!defaults.download_use_cookies);
        assert!(defaults.download_cookie_file.is_none());
        assert!(defaults.download_cookies().is_none());
        let preferences = Preferences {
            discord: DiscordPreferences {
                enabled: true,
                application_id: "123456789012345678".into(),
                show_title: false,
                show_artist: false,
                show_artwork: false,
                show_time: false,
                show_button: false,
                show_paused: true,
            },
            update_notifications: false,
            language: crate::i18n::Language::English,
            sidebar_collapsed: true,
            volume: 0.32,
            audio_output: Some("Headphones".into()),
            audio_monitoring: false,
            obs_stream: true,
            refresh_inactive: true,
            show_fps: true,
            progress_pet: crate::pets::ProgressPet::Frog,
            cat_color: crate::pets::PetColor::Grooving,
            bird_color: crate::pets::PetColor::White,
            dancing_cats_color: crate::pets::PetColor::Gray,
            frog_variant: crate::pets::PetColor::Melancholy,
            cursor_pet: crate::pets::CursorPet::Frog,
            cursor_pet_speed: 35,
            shuffle: true,
            queue_visible: false,
            theme: crate::theme::Theme::Onyx,
            visual_style: crate::theme::VisualStyle::Glassmorphism,
            repeat: crate::queue::RepeatMode::One,
            sync_warn_duplicates: false,
            sync_ignore_duplicates: true,
            download_warn_duplicates: false,
            download_ignore_duplicates: true,
            download_use_cookies: true,
            download_cookie_file: Some(root.path().join("cookies с пробелами.txt")),
            ..Default::default()
        };
        preferences.save(root.path()).unwrap();
        preferences.save(root.path()).unwrap();
        let reopened = Preferences::load(root.path());
        assert_eq!(reopened.discord, preferences.discord);
        assert!(!reopened.update_notifications);
        assert!(reopened.sidebar_collapsed);
        assert_eq!(reopened.volume, 0.32);
        assert_eq!(reopened.audio_output.as_deref(), Some("Headphones"));
        assert!(!reopened.audio_monitoring);
        assert!(reopened.obs_stream);
        assert_eq!(reopened.language, crate::i18n::Language::English);
        assert!(reopened.refresh_inactive);
        assert!(reopened.show_fps);
        assert_eq!(reopened.progress_pet, crate::pets::ProgressPet::Frog);
        assert_eq!(reopened.cat_color, crate::pets::PetColor::Grooving);
        assert_eq!(reopened.bird_color, crate::pets::PetColor::White);
        assert_eq!(reopened.dancing_cats_color, crate::pets::PetColor::Gray);
        assert_eq!(reopened.frog_variant, crate::pets::PetColor::Melancholy);
        assert_eq!(reopened.cursor_pet, crate::pets::CursorPet::Frog);
        assert_eq!(reopened.cursor_pet_speed, 35);
        assert!(reopened.shuffle);
        assert!(!reopened.queue_visible);
        assert_eq!(reopened.theme, crate::theme::Theme::Onyx);
        assert_eq!(reopened.visual_style, crate::theme::VisualStyle::Glassmorphism);
        assert_eq!(reopened.repeat, crate::queue::RepeatMode::One);
        assert!(!reopened.sync_warn_duplicates);
        assert!(reopened.sync_ignore_duplicates);
        assert!(!reopened.download_warn_duplicates);
        assert!(reopened.download_ignore_duplicates);
        assert_eq!(reopened.download_cookies(), Some(crate::download_tools::DownloadCookies::File(
            root.path().join("cookies с пробелами.txt")
        )));
        Preferences {
            progress_pet: crate::pets::ProgressPet::Pig,
            cursor_pet: crate::pets::CursorPet::Pig,
            pig_variant: crate::pets::PetColor::Gray,
            ..preferences.clone()
        }
        .save(root.path())
        .unwrap();
        let pig = Preferences::load(root.path());
        assert_eq!(pig.progress_pet, crate::pets::ProgressPet::Pig);
        assert_eq!(pig.cursor_pet, crate::pets::CursorPet::Pig);
        assert_eq!(pig.pig_variant, crate::pets::PetColor::Gray);
        for theme in [crate::theme::Theme::PickMe, crate::theme::Theme::Cosmic] {
            Preferences {
                theme,
                ..preferences.clone()
            }
            .save(root.path())
            .unwrap();
            assert_eq!(Preferences::load(root.path()).theme, theme);
        }
        fs::write(root.path().join("settings.json"), "broken").unwrap();
        assert_eq!(Preferences::load(root.path()).volume, 0.7);
        fs::write(root.path().join("settings.json"), r#"{"volume":4}"#).unwrap();
        let upgraded = Preferences::load(root.path());
        assert!(!upgraded.show_fps);
        assert_eq!(upgraded.discord, DiscordPreferences::default());
        assert_eq!(upgraded.visual_style, crate::theme::VisualStyle::Classic);
        assert!(upgraded.update_notifications);
        assert!(!upgraded.sidebar_collapsed);
        assert!(upgraded.audio_output.is_none());
        assert!(upgraded.audio_monitoring);
        assert!(!upgraded.obs_stream);
        assert_eq!(upgraded.cursor_pet, crate::pets::CursorPet::None);
        assert_eq!(upgraded.cursor_pet_speed, 50);
        assert_eq!(upgraded.volume, 1.0);
        assert!(upgraded.sync_warn_duplicates);
        assert!(!upgraded.sync_ignore_duplicates);
    }
}
