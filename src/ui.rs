use shard::{i18n::tr, localized_format};
#[path = "ui/artwork.rs"]
mod artwork;
#[path = "ui/batch_metadata.rs"]
mod batch_metadata;
#[path = "ui/background_animation.rs"]
mod background_animation;
#[path = "ui/components.rs"]
mod components;
#[path = "ui/context_menu.rs"]
mod context_menu;
#[path = "ui/cursor.rs"]
mod cursor;
#[path = "ui/devices.rs"]
mod devices;
#[path = "ui/downloads.rs"]
mod downloads;
#[path = "ui/error_log.rs"]
mod error_log;
#[path = "ui/track_exchange.rs"]
mod track_exchange;
#[path = "ui/duplicates.rs"]
mod duplicates;
use downloads::DownloadResult;
#[path = "ui/analytics.rs"]
mod analytics;
#[path = "ui/home.rs"]
mod home;
#[path = "ui/fps.rs"]
mod fps;
#[path = "ui/ignored.rs"]
mod ignored;
#[path = "ui/image_cache.rs"]
mod image_cache;
#[path = "ui/integrations.rs"]
mod integrations;
#[path = "ui/now_playing.rs"]
mod now_playing;
#[path = "ui/particles.rs"]
mod particles;
#[path = "ui/progress.rs"]
mod progress;
#[path = "ui/retro_player.rs"]
mod retro_player;
#[path = "ui/search.rs"]
mod search;
#[path = "ui/selection.rs"]
mod selection;
#[path = "ui/settings.rs"]
mod settings;
#[path = "ui/styles.rs"]
mod styles;
#[path = "ui/aero.rs"]
mod aero;
#[path = "ui/transitions.rs"]
mod transitions;
#[path = "ui/mini_player.rs"]
mod mini_player;
#[path = "ui/sidebar.rs"]
mod sidebar;
#[path = "ui/storage.rs"]
mod storage;
#[path = "ui/synchronization.rs"]
mod synchronization;
#[path = "ui/updates.rs"]
mod updates;

use crate::{
    input::TextInput,
    player::{PlaybackTrack, Player},
};
use anyhow::Result;
use gpui::{prelude::*, *};
use shard::{
    appearance::AppearanceService,
    backgrounds::{Background, BackgroundService},
    db::Database,
    models::{Playlist, Track},
    preferences::{Preferences, PreferencesWriter},
    queue::RepeatMode,
    services::{AUDIO_EXTENSIONS, PlaylistService, TrackService},
    statistics::{ListeningSummary, StatisticsDashboard, StatisticsPeriod, StatisticsService},
    theme::{GlassSettings, GlassTheme, Palette, Theme, VisualStyle},
    youtube::YoutubeProgress,
};
use std::{
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

actions!(
    shard,
    [
        Dismiss,
        Submit,
        TogglePlayback,
        NextTrack,
        PreviousTrack,
        ToggleQueue,
        VolumeUp,
        VolumeDown,
        FullscreenTrack,
        SelectAllTracks
    ]
);
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("f11", FullscreenTrack, Some("MusicApp && !TextInput")),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new("enter", Submit, None),
        KeyBinding::new("space", TogglePlayback, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-right", NextTrack, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-left", PreviousTrack, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-q", ToggleQueue, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-a", SelectAllTracks, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-up", VolumeUp, Some("MusicApp && !TextInput")),
        KeyBinding::new("ctrl-down", VolumeDown, Some("MusicApp && !TextInput")),
    ]);
}

#[derive(Clone)]
enum Modal {
    ConfirmUpdate,
    SyncHelp,
    SyncOptions(shard::sync::SyncSelection),
    SyncOptionsHelp(shard::sync::SyncSelection),
    Duplicates,
    EditTrack(Track),
    PlaylistAppearance(i64),
    Import,
    Downloads,
    ErrorLog,
    MoveStorage(PathBuf),
    ClearStorage,
    ExportTracks,
    ImportTracks(Arc<shard::track_exchange::ImportPreview>),
    MergePlaylist(Playlist),
    CreatePlaylist,
    AddToPlaylist(Track),
    PickTracks(i64),
    SelectionActions(Vec<Track>, Option<Playlist>),
    EditSelection(Vec<Track>),
    AddSelectionToPlaylist(Vec<Track>),
    CreateSelectionPlaylist(Vec<Track>),
    DeleteSelection(Vec<Track>),
    DeleteTrack(Track),
    DeleteIgnoredTracks(Vec<Track>),
    DeletePlaylist(Playlist),
}

pub(crate) struct UiTheme(pub Palette);
impl Global for UiTheme {}
impl UiTheme {
    pub(crate) fn palette(&self) -> Palette {
        self.0
    }
}

pub struct MusicApp {
    applied_glass_blur: Option<u8>,
    mini_player_pinned: bool,
    images: Entity<image_cache::ArtworkCache>,
    progress: Entity<progress::PlaybackProgress>,
    cursor_companion: Entity<cursor::CursorCompanion>,
    library_body: Option<Entity<components::LibraryBody>>,
    fps_counter: Option<Entity<fps::FpsCounter>>,
    particles: Option<Entity<particles::Particles>>,
    holiday_hat: bool,
    now_playing_open: bool,
    restore_fullscreen: bool,
    library_renders: u64,
    image_cache_dirty: bool,
    library_loading: bool,
    thumbnail_cancel: Option<Arc<AtomicBool>>,
    thumbnail_queue: std::collections::VecDeque<PathBuf>,
    thumbnail_pending: std::collections::HashSet<PathBuf>,
    preview_paths: std::collections::HashSet<PathBuf>,
    image_invalidations: Vec<PathBuf>,
    favorites_service: shard::favorites::FavoritesService,
    favorite_ids: std::collections::HashSet<i64>,
    favorite_pending: std::collections::HashSet<i64>,
    ignored_service: shard::ignored::IgnoredTracksService,
    ignored_ids: std::collections::HashSet<i64>,
    sync_service: Option<shard::sync::SyncService>,
    sync_status: shard::sync::SyncStatus,
    sync_input: Entity<TextInput>,
    sync_qr: Option<PathBuf>,
    sync_job_generation: u64,
    sync_duplicate_requests: Option<mpsc::Receiver<duplicates::DuplicateRequest>>,
    duplicate_prompt: Option<duplicates::DuplicatePrompt>,
    settings_open: bool,
    updates: updates::UpdateUi,
    discord: shard::discord::DiscordPresence,
    discord_status: shard::discord::Status,
    discord_id_input: Entity<TextInput>,
    discord_id_error: bool,
    storage_moving: bool,
    storage_clearing: bool,
    storage_ready: bool,
    storage_exchange_open: bool,
    exchange_playlists: std::collections::HashSet<i64>,
    track_export: track_exchange::ExportUi,
    settings_category: settings::SettingsCategory,
    audio_output_menu: Option<(settings::AudioDevicePicker, Point<Pixels>)>,
    audio_output_bounds: [Option<Bounds<Pixels>>; 3],
    customization_category: settings::CustomizationCategory,
    pet_picker: Option<Entity<progress::PetPicker>>,
    playlist_name: Entity<TextInput>,
    playlist_name_task: Option<Task<()>>,
    playlist_name_pending: std::collections::HashMap<i64, String>,
    header_color_draft: Option<(i64, Hsla)>,
    background_service: BackgroundService,
    backgrounds: Vec<Background>,
    background_animation: background_animation::BackgroundAnimation,
    blur_preview: Option<u8>,
    collection_list: ListState,
    collection_tracks: Rc<Vec<Track>>,
    collection_dirty: bool,
    collection_items: Vec<i64>,
    collection_query: String,
    scroll_context: Option<i64>,
    home_open: bool,
    home_playlists_expanded: bool,
    home_activity_expanded: bool,
    home_daily_mixes_expanded: bool,
    statistics: StatisticsService,
    daily_mix: shard::daily_mix::DailyMixService,
    listening: ListeningSummary,
    statistics_updated: Instant,
    statistics_loading: bool,
    statistics_dashboard: StatisticsDashboard,
    statistics_period: StatisticsPeriod,
    statistics_year: i32,
    statistics_review_open: bool,
    statistics_toggle_pending: bool,
    statistics_revision: u64,
    library_generation: u64,
    loaded_playlist: Option<i64>,
    appearance_service: AppearanceService,
    job_progress: Option<YoutubeProgress>,
    tracks_service: TrackService,
    playlists_service: PlaylistService,
    tracks: Vec<Track>,
    selection: selection::TrackSelection,
    batch_metadata: Option<batch_metadata::BatchMetadataEditor>,
    track_index: std::collections::HashMap<i64, usize>,
    artwork_cancel: Option<Arc<AtomicBool>>,
    playlists: Vec<Playlist>,
    visible_tracks: Vec<Track>,
    visible_duration_ms: i64,
    selected_playlist: Option<i64>,
    modal: Option<Modal>,
    modal_scroll: ScrollHandle,
    #[cfg(debug_assertions)]
    modal_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    context_menu: Option<context_menu::ContextMenu>,
    input: Entity<TextInput>,
    artist_input: Entity<TextInput>,
    search: Entity<TextInput>,
    discovery: search::SearchUi,
    focus: FocusHandle,
    busy: Option<String>,
    message: Option<String>,
    error: Option<String>,
    errors: std::collections::VecDeque<shard::error_log::ErrorEntry>,
    next_error_id: u64,
    player: Player,
    pending_downloads: std::collections::VecDeque<downloads::DownloadRequest>,
    active_download: Option<String>,
    active_download_collection: Option<shard::youtube::search::CollectionDownload>,
    download_history: Vec<DownloadResult>,
    download_progress: Option<mpsc::Receiver<YoutubeProgress>>,
    download_cancel: Option<Arc<AtomicBool>>,
    download_duplicate_requests: Option<mpsc::Receiver<duplicates::DuplicateRequest>>,
    preferences: Preferences,
    preferences_writer: PreferencesWriter,
    data_directory: PathBuf,
    error_details_open: bool,
    playback_context: String,
    playback_playlist: Option<i64>,
    playback_query: String,
    slider_bounds: [Option<Bounds<Pixels>>; 12],
    dragging_slider: Option<components::SliderKind>,
    #[cfg(debug_assertions)]
    transport_play_bounds: Option<Bounds<Pixels>>,
    last_volume: f32,
}

impl MusicApp {
    fn set_language(&mut self, language: shard::i18n::Language, cx: &mut Context<Self>) {
        self.preferences.language = language;
        shard::i18n::set_language(language);
        let online = self.discovery.online;
        self.search.update(cx, |input, cx| {
            input.set_placeholder(if online {
                tr("Поиск на YouTube")
            } else {
                tr("Поиск по названию или исполнителю")
            });
            cx.notify();
        });
        if let Some(id) = self.playback_playlist {
            if let Some(playlist) = self.playlists.iter().find(|p| p.id == id) {
                self.playback_context = playlist.name.clone();
            }
        } else {
            self.playback_context = tr("Ваша библиотека").into();
        }
        self.message = None;
        self.error = None;
        self.collection_dirty = true;
        if let Some(playlist) = self
            .playlists
            .iter_mut()
            .find(|p| p.id == shard::favorites::FAVORITES_ID)
        {
            playlist.name = tr("Избранное").into();
        }
        self.save_preferences();
        self.track_export.query.update(cx, |input, cx| { input.set_placeholder(tr("Поиск плейлистов")); cx.notify(); });
        #[cfg(windows)]
        crate::desktop::refresh_language(cx);
        cx.notify();
    }
    pub fn player(&self) -> Player {
        self.player.clone()
    }

    fn colors(&self) -> Palette {
        self.preferences.palette()
    }

    fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.preferences.theme = theme;
        self.refresh_visual_preferences(cx);
        self.save_preferences();
        cx.notify();
    }

    pub fn new(db: Database, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new(tr("Поиск по названию или исполнителю"), cx).with_rounded_corners(12.));
        cx.observe(&search, |app, _, cx| app.search_changed(cx))
            .detach();
        let focus = cx.focus_handle();
        let data_directory = db.root().to_path_buf();
        let preferences = Preferences::load(&data_directory);
        search.update(cx, |search, _| search.set_corner_radius(if preferences.visual_style.is_retro() || preferences.visual_style == VisualStyle::FrutigerAero { 0. } else { 12. }));
        shard::i18n::set_language(preferences.language);
        search.update(cx, |search, _| {
            search.set_placeholder(tr("Поиск по названию или исполнителю"))
        });
        let player = Player::new(preferences.volume, preferences.shuffle, Some(db.clone()));
        player.set_repeat(preferences.repeat);
        player.set_balance(preferences.balance);
        player.set_output_device(preferences.audio_output.clone());
        player.set_monitoring(preferences.audio_monitoring);
        player.set_obs_stream(preferences.obs_stream);
        cx.set_global(UiTheme(preferences.palette()));
        window.set_background_appearance(preferences.window_background_appearance());
        window.focus(&focus);
        let mut app = Self {
            applied_glass_blur: None,
            mini_player_pinned: false,
            images: image_cache::ArtworkCache::new(cx),
            progress: cx.new(|cx| progress::PlaybackProgress::new(player.clone(), window, cx)),
            cursor_companion: cx.new(|cx| cursor::CursorCompanion::new(window, cx)),
            library_body: None,
            fps_counter: None,
            particles: None,
            holiday_hat: particles::local_date().as_deref().is_some_and(particles::hat_season),
            now_playing_open: false,
            restore_fullscreen: false,
            library_renders: 0,
            image_cache_dirty: false,
            library_loading: false,
            thumbnail_cancel: None,
            thumbnail_queue: Default::default(),
            thumbnail_pending: Default::default(),
            preview_paths: Default::default(),
            image_invalidations: vec![],
            favorites_service: shard::favorites::FavoritesService::new(db.clone()),
            favorite_ids: Default::default(),
            favorite_pending: Default::default(),
            ignored_service: shard::ignored::IgnoredTracksService::new(db.clone()),
            ignored_ids: Default::default(),
            sync_service: None,
            sync_status: Default::default(),
            sync_input: cx.new(|cx| TextInput::new(tr("Вставьте код другого устройства"), cx)),
            sync_qr: None,
            sync_job_generation: 0,
            sync_duplicate_requests: None,
            duplicate_prompt: None,
            settings_open: false,
            updates: Default::default(),
            discord: shard::discord::DiscordPresence::with_library(data_directory.clone()),
            discord_status: shard::discord::Status::Disabled,
            discord_id_input: cx.new(|cx| {
                let mut input = TextInput::new("Discord Application ID", cx);
                input.set_value(&preferences.discord.application_id);
                input
            }),
            discord_id_error: false,
            storage_moving: false,
            storage_clearing: false,
            storage_ready: false,
            storage_exchange_open: false,
            exchange_playlists: Default::default(),
            track_export: track_exchange::ExportUi::new(cx),
            settings_category: settings::SettingsCategory::Customization,
            audio_output_menu: None,
            audio_output_bounds: [None; 3],
            customization_category: settings::CustomizationCategory::Themes,
            pet_picker: None,
            playlist_name: cx.new(|cx| TextInput::new(tr("Название плейлиста"), cx)),
            playlist_name_task: None,
            playlist_name_pending: Default::default(),
            header_color_draft: None,
            background_service: BackgroundService::new(db.clone()),
            backgrounds: vec![],
            background_animation: Default::default(),
            blur_preview: None,
            collection_list: ListState::new(1, ListAlignment::Top, px(256.)),
            collection_tracks: Rc::new(vec![]),
            collection_dirty: true,
            collection_items: vec![],
            collection_query: String::new(),
            scroll_context: None,
            home_open: true,
            home_playlists_expanded: false,
            home_activity_expanded: true,
            home_daily_mixes_expanded: true,
            statistics: StatisticsService::new(db.clone()),
            daily_mix: shard::daily_mix::DailyMixService::new(db.clone()),
            listening: ListeningSummary::default(),
            statistics_updated: Instant::now(),
            statistics_loading: false,
            statistics_dashboard: StatisticsDashboard::default(),
            statistics_period: StatisticsPeriod::AllTime,
            statistics_year: 0,
            statistics_review_open: false,
            statistics_toggle_pending: false,
            statistics_revision: 0,
            library_generation: 0,
            loaded_playlist: None,
            appearance_service: AppearanceService::new(db.clone()),
            job_progress: None,
            tracks_service: TrackService::new(db.clone()),
            playlists_service: PlaylistService::new(db),
            tracks: vec![],
            selection: Default::default(),
            batch_metadata: None,
            track_index: std::collections::HashMap::new(),
            artwork_cancel: None,
            playlists: vec![],
            visible_tracks: vec![],
            visible_duration_ms: 0,
            selected_playlist: None,
            modal: None,
            modal_scroll: ScrollHandle::new(),
            #[cfg(debug_assertions)]
            modal_bounds: Default::default(),
            context_menu: None,
            input: cx.new(|cx| TextInput::new("", cx)),
            artist_input: cx.new(|cx| TextInput::new(tr("Исполнитель"), cx)),
            search,
            discovery: search::SearchUi::new(),
            focus,
            busy: None,
            message: None,
            error: None,
            errors: Default::default(),
            next_error_id: 1,
            player,
            pending_downloads: Default::default(),
            active_download: None,
            active_download_collection: None,
            download_history: vec![],
            download_progress: None,
            download_cancel: None,
            download_duplicate_requests: None,
            last_volume: if preferences.volume > 0. {
                preferences.volume
            } else {
                0.7
            },
            preferences_writer: PreferencesWriter::new(data_directory.clone()),
            preferences,
            data_directory,
            error_details_open: false,
            playback_context: tr("Ваша библиотека").into(),
            playback_playlist: None,
            playback_query: String::new(),
            slider_bounds: [None; 12],
            dragging_slider: None,
            #[cfg(debug_assertions)]
            transport_play_bounds: None,
        };
        let name_focus = app.playlist_name.focus_handle(cx);
        cx.on_blur(&name_focus, window, |app, _, cx| {
            app.commit_playlist_name(cx)
        })
        .detach();
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_window_bounds(window, |app, window, cx| {
            app.reset_mini_player_pin(window, cx);
        })
        .detach();
        app.save_preferences();
        if app.preferences.sync_enabled {
            app.start_sync(cx);
        }
        app.refresh(cx);
        app.schedule_update_checks(cx);
        cx.on_release(|app, cx| {
            app.cancel_export_fetch();
            app.discord.shutdown();
            app.updates.cancel.store(true, Ordering::Relaxed);
            drop(app.background_animation.suspend(cx));
            if let Some(cancel) = &app.thumbnail_cancel {
                cancel.store(true, Ordering::Relaxed);
            }
            if let Some(path) = app.sync_qr.take() {
                let _ = std::fs::remove_file(path);
            }
            if let Some(service) = &app.sync_service {
                service.stop();
            }
            app.player.flush_and_wait();
            app.preferences_writer.flush_and_wait();
        })
        .detach();
        cx.on_app_quit(|app, cx| {
            app.cancel_export_fetch();
            app.player.set_soundpad(None, app.preferences.soundpad_volume);
            app.discord.shutdown();
            app.updates.cancel.store(true, Ordering::Relaxed);
            drop(app.background_animation.suspend(cx));
            if let Some(cancel) = &app.thumbnail_cancel {
                cancel.store(true, Ordering::Relaxed);
            }
            if let Some(service) = &app.sync_service {
                service.stop();
            }
            app.commit_playlist_name(cx);
            if let Some(cancel) = &app.download_cancel {
                cancel.store(true, Ordering::Relaxed);
            }
            if let Some(cancel) = &app.artwork_cancel {
                cancel.store(true, Ordering::Relaxed);
            }
            app.player.stop();
            app.player.flush_and_wait();
            app.preferences_writer.flush_and_wait();
            let name_task = app.playlist_name_task.take();
            async move {
                if let Some(task) = name_task {
                    task.await;
                }
            }
        })
        .detach();
        let changes = app.player.subscribe_changes();
        cx.spawn_in(window, async move |this, cx| {
            while changes.recv().await.is_ok() {
                if this.update_in(cx, |app, _, cx| {
                    app.finish_preview_start();
                    cx.notify();
                }).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            let mut last_player = None;
            let mut last_calendar_check = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                if this
                    .update_in(cx, |app, window, cx| {
                        let progress = app.player.progress();
                        let snapshot = (progress.0, progress.1);
                        let mut changed = last_player != Some(snapshot);
                        changed |= app.poll_update_progress();
                        changed |= app.refresh_discord();
                        if app.duplicate_prompt.is_none()
                            && let Some(request) = app
                                .sync_duplicate_requests
                                .as_ref()
                                .and_then(|receiver| receiver.try_recv().ok())
                                .or_else(|| {
                                    app.download_duplicate_requests
                                        .as_ref()
                                        .and_then(|receiver| receiver.try_recv().ok())
                                })
                        {
                            app.duplicate_prompt = Some(duplicates::DuplicatePrompt::new(request));
                            app.open_modal(Modal::Duplicates, window, cx);
                            changed = true;
                        }
                        if let Some(service) = &app.sync_service {
                            let status = service.status();
                            if status != app.sync_status {
                                if status.error != app.sync_status.error
                                    && let Some(error) = &status.error
                                {
                                    app.record_error(error.clone());
                                }
                                let refresh = status.revision != app.sync_status.revision;
                                app.sync_status = status;
                                changed = true;
                                if refresh {
                                    app.refresh(cx);
                                }
                            }
                        }
                        last_player = Some(snapshot);
                        if last_calendar_check.elapsed() >= Duration::from_secs(30) {
                            last_calendar_check = Instant::now();
                            if let Some(today) = particles::local_date() {
                                let holiday_hat = particles::hat_season(&today);
                                changed |= app.holiday_hat != holiday_hat;
                                app.holiday_hat = holiday_hat;
                                if app.statistics_dashboard.today != today {
                                    app.refresh_statistics(cx);
                                }
                            }
                        }
                        if (window.is_window_active() || app.preferences.refresh_inactive)
                            && (app.home_open
                                || (app.settings_open
                                    && app.settings_category
                                        == settings::SettingsCategory::Statistics))
                            && app.statistics_updated.elapsed()
                                >= Duration::from_secs(if snapshot.0.is_some() && !snapshot.1 {
                                    5
                                } else {
                                    60
                                })
                        {
                            app.refresh_statistics(cx);
                        }
                        if let Some(error) = app.player.take_error() {
                            app.record_error(error);
                            app.error_details_open = false;
                            changed = true;
                        }
                        if let Some(error) = app.preferences_writer.take_error() {
                            app.record_error(error);
                            changed = true;
                        }
                        if let Some(progress) = app
                            .download_progress
                            .as_ref()
                            .and_then(|receiver| receiver.try_iter().last())
                        {
                            let imported = app
                                .job_progress
                                .as_ref()
                                .is_some_and(|previous| progress.completed > previous.completed);
                            app.job_progress = Some(progress.clone());
                            changed = true;
                            if imported {
                                app.refresh(cx);
                            }
                        }
                        if changed
                            && (window.is_window_active() || app.preferences.refresh_inactive)
                        {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        app
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.storage_clearing || self.storage_moving {
            return;
        }
        if self.home_open {
            self.refresh_statistics(cx);
        }
        self.library_generation += 1;
        if self.library_loading {
            return;
        }
        self.library_loading = true;
        let generation = self.library_generation;
        let selected = self.selected_playlist;
        if self.loaded_playlist != selected {
            self.visible_tracks.clear();
            self.visible_duration_ms = 0;
            self.collection_dirty = true;
        }
        let tracks = self.tracks_service.clone();
        let playlists = self.playlists_service.clone();
        let backgrounds = self.background_service.clone();
        let favorites = self.favorites_service.clone();
        let ignored = self.ignored_service.clone();
        let data_root = self.data_directory.clone();
        let daily_mix = self.daily_mix.clone();
        let ensure_mixes = self.home_open;
        let task = cx.background_executor().spawn(async move {
            if ensure_mixes {
                daily_mix.ensure_daily_mixes()?;
            }
            let tracks = tracks.list_tracks()?;
            let visible = match selected {
                Some(id) => playlists.list_playlist_tracks(id)?,
                None => tracks.clone(),
            };
            let mut lists = playlists.list_playlists()?;
            lists.insert(0, favorites.playlist()?);
            let previews = shard::artwork::PreviewPlan::inspect(
                lists
                    .iter()
                    .filter_map(|playlist| {
                        playlist
                            .cover_path
                            .as_ref()
                            .map(|path| data_root.join(path))
                    })
                    .chain(
                        visible
                            .iter()
                            .map(|track| shard::artwork::track_path(&data_root, track)),
                    )
                    .chain(
                        tracks
                            .iter()
                            .map(|track| shard::artwork::track_path(&data_root, track)),
                    ),
            );
            Ok::<_, anyhow::Error>((
                tracks,
                lists,
                visible,
                backgrounds.list()?,
                favorites.ids()?,
                ignored.ids()?,
                previews,
            ))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                // A slower previous request must not overwrite a newer navigation or import.
                app.library_loading = false;
                if app.library_generation != generation {
                    app.refresh(cx);
                    return;
                }
                match result {
                    Ok((
                        tracks,
                        playlists,
                        visible,
                        backgrounds,
                        favorite_ids,
                        ignored_ids,
                        previews,
                    )) => {
                        app.favorite_ids = favorite_ids;
                        app.ignored_ids = ignored_ids;
                        app.player.set_ignored(app.ignored_ids.clone());
                        app.preview_paths = previews.ready;
                        app.track_index = tracks
                            .iter()
                            .enumerate()
                            .map(|(index, track)| (track.id, index))
                            .collect();
                        app.player.set_library(
                            tracks
                                .iter()
                                .filter_map(|track| app.playback_track(track).ok())
                                .collect(),
                            app.preferences.autoplay,
                        );
                        app.tracks = tracks;
                        app.selection.retain_tracks(&app.tracks);
                        app.update_search_matches();
                        app.playlists = playlists;
                        app.visible_duration_ms =
                            visible.iter().filter_map(|t| t.duration_ms).sum();
                        app.visible_tracks = visible;
                        app.backgrounds = backgrounds;
                        if app.busy.is_none() {
                            app.background_animation.resume();
                        }
                        app.loaded_playlist = selected;
                        app.collection_dirty = true;
                        app.prepare_previews(previews.pending, cx);
                    }
                    Err(error) => app.record_error(format!("{error:#}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn run_job<T: Send + 'static>(
        &mut self,
        label: &str,
        job: impl FnOnce() -> Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label.to_owned());
        self.error = None;
        self.error_details_open = false;
        self.message = None;
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.busy = None;
                match result {
                    Ok(value) => done(app, value, cx),
                    Err(error) => app.record_error(format!("{error:#}")),
                }
                app.refresh(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn commit_playlist_name(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::PlaylistAppearance(id)) = self.modal else {
            return;
        };
        let Some(playlist) = self.playlists.iter().find(|p| p.id == id) else {
            return;
        };
        let name = self.playlist_name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            let previous = self
                .playlist_name_pending
                .get(&id)
                .cloned()
                .unwrap_or_else(|| playlist.name.clone());
            self.playlist_name.update(cx, |input, cx| {
                input.set_value(&previous);
                cx.notify();
            });
            return;
        }
        let current_name = self
            .playlist_name_pending
            .get(&id)
            .unwrap_or(&playlist.name);
        if &name == current_name {
            return;
        }
        self.playlist_name_pending.insert(id, name.clone());
        let previous = self.playlist_name_task.take();
        let service = self.playlists_service.clone();
        self.playlist_name_task = Some(cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let saved_name = name.clone();
            let task = cx
                .background_executor()
                .spawn(async move { service.rename_playlist(id, &saved_name) });
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.playlist_name_pending.get(&id) != Some(&name) {
                    return;
                }
                app.playlist_name_pending.remove(&id);
                match result {
                    Ok(()) => {
                        if let Some(playlist) = app.playlists.iter_mut().find(|p| p.id == id) {
                            playlist.name = name.clone();
                        }
                        if app.playback_playlist == Some(id) {
                            app.playback_context = name;
                        }
                        app.collection_dirty = true;
                    }
                    Err(error) => app.record_error(format!("{error:#}")),
                }
                cx.notify();
            });
        }));
    }

    fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.modal, Some(Modal::ExportTracks)) { self.cancel_export_fetch(); }
        self.context_menu = None;
        self.audio_output_menu = None;
        if matches!(self.modal, Some(Modal::Duplicates)) && !matches!(modal, Modal::Duplicates) {
            self.cancel_duplicate_review();
        }
        self.commit_playlist_name(cx);
        self.header_color_draft = None;
        let has_input = matches!(
            modal,
            Modal::Import | Modal::CreatePlaylist | Modal::CreateSelectionPlaylist(_) | Modal::EditTrack(_)
        ) || matches!(&modal, Modal::PlaylistAppearance(id) if self.playlists.iter().find(|p| p.id == *id).is_some_and(|p| p.header_color.is_some()));
        let placeholder = match modal {
            Modal::Import => "https://…",
            Modal::EditTrack(_) => tr("Название трека"),
            Modal::CreatePlaylist | Modal::CreateSelectionPlaylist(_) => tr("Например, Вечерний маршрут"),
            Modal::PlaylistAppearance(_) => tr("Свой цвет: #34465E"),
            _ => "",
        };
        self.input = cx.new(|cx| TextInput::new(placeholder, cx));
        match &modal {
            Modal::ExportTracks => {
                self.track_export.query.update(cx, |input, cx| { input.reset(); cx.notify(); });
            }
            Modal::PlaylistAppearance(id) => {
                if let Some(playlist) = self.playlists.iter().find(|p| p.id == *id) {
                    let name = self.playlist_name_pending.get(id).unwrap_or(&playlist.name);
                    self.playlist_name
                        .update(cx, |input, _| input.set_value(name));
                }
                if let Some(color) = self
                    .playlists
                    .iter()
                    .find(|p| p.id == *id)
                    .and_then(|p| p.header_color)
                {
                    self.input
                        .update(cx, |input, _| input.set_value(&format!("#{color:06X}")));
                }
            }
            Modal::EditTrack(track) => {
                self.input
                    .update(cx, |input, _| input.set_value(&track.title));
                self.artist_input = cx.new(|cx| TextInput::new(tr("Исполнитель"), cx));
                self.artist_input
                    .update(cx, |input, _| input.set_value(&track.artist));
            }
            Modal::EditSelection(tracks) => {
                self.batch_metadata = Some(batch_metadata::BatchMetadataEditor::new(tracks, cx));
            }
            _ => {}
        }
        self.modal = Some(modal);
        self.modal_scroll.set_offset(Point::default());
        self.error = None;
        self.message = None;
        if matches!(self.modal, Some(Modal::ExportTracks)) {
            let input = if self.track_export.online { &self.track_export.link } else { &self.track_export.query };
            window.focus(&input.focus_handle(cx));
        } else if has_input {
            window.focus(&self.input.focus_handle(cx));
        } else {
            window.focus(&self.focus);
        }
        cx.notify();
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.audio_output_menu.take().is_some() {
            cx.notify();
            return;
        }
        if self.context_menu.take().is_some() {
            window.focus(&self.focus);
            cx.notify();
            return;
        }
        if self.modal.is_none() && self.discovery.dismiss_suggestions() {
            cx.notify();
            return;
        }
        if self.now_playing_open {
            self.toggle_now_playing(window, cx);
            return;
        }
        if let Some(Modal::SyncOptionsHelp(selection)) = self.modal.clone() {
            self.open_modal(Modal::SyncOptions(selection), window, cx);
            return;
        }
        if matches!(self.modal, Some(Modal::Duplicates)) {
            self.cancel_duplicate_review();
        }
        self.commit_playlist_name(cx);
        if matches!(self.modal, Some(Modal::ExportTracks)) { self.cancel_export_fetch(); }
        if self.modal.take().is_none() {
            if self.selection.active {
                self.selection.clear();
            } else if self.preferences.queue_visible {
                self.toggle_queue(cx);
            }
        }
        window.focus(&self.focus);
        cx.notify();
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_none()
            && self.discovery.online
            && self.search.focus_handle(cx).is_focused(window)
        {
            self.submit_online_search(cx);
            return;
        }
        match self.modal.clone() {
            Some(Modal::ExportTracks) if self.track_export.online => self.fetch_export_tracks(cx),
            Some(Modal::EditSelection(tracks)) => {
                self.save_batch_metadata(tracks, cx);
            }
            Some(Modal::CreateSelectionPlaylist(tracks)) => {
                self.add_selection_to_playlist(tracks, None, cx);
                window.focus(&self.focus);
            }
            Some(Modal::EditTrack(track)) => {
                let service = self.tracks_service.clone();
                let title = self.input.read(cx).value();
                let artist = self.artist_input.read(cx).value();
                self.run_job(
                    tr("Сохраняем…"),
                    move || service.update_metadata(track.id, &title, &artist),
                    |app, _, cx| {
                        app.modal = None;
                        app.refresh_statistics(cx);
                    },
                    cx,
                );
                window.focus(&self.focus);
            }
            Some(Modal::PlaylistAppearance(id)) => {
                if self.playlist_name.focus_handle(cx).is_focused(window) {
                    self.commit_playlist_name(cx);
                    window.focus(&self.focus);
                    return;
                }
                if !self
                    .playlists
                    .iter()
                    .find(|p| p.id == id)
                    .is_some_and(|p| p.header_color.is_some())
                {
                    return;
                }
                match shard::appearance::parse_color(&self.input.read(cx).value()) {
                    Ok(color) => self.set_playlist_color(id, Some(color), cx),
                    Err(error) => {
                        self.record_error(format!("{error:#}"));
                        cx.notify();
                    }
                }
            }
            Some(Modal::Import) => {
                let input = self.input.read(cx).value();
                if input.trim().is_empty() {
                    return;
                }
                let url = match shard::services::validate_music_url(&input) {
                    Ok(url) => url.to_string(),
                    Err(error) => {
                        self.record_error(format!("{error:#}"));
                        cx.notify();
                        return;
                    }
                };
                if self.active_download.as_ref() == Some(&url)
                    || self.pending_downloads.iter().any(|request| request.url == url)
                {
                    self.message = Some(localized_format!(
                        "Эта ссылка уже в очереди загрузок",
                        "This link is already queued"
                    ));
                } else {
                    self.pending_downloads.push_back(downloads::DownloadRequest::new(
                        url, self.preferences.download_cookies(),
                    ));
                    self.start_next_download(cx);
                    self.input.update(cx, |input, cx| {
                        input.reset();
                        cx.notify();
                    });
                    self.message = Some(localized_format!(
                        "Добавлено в очередь загрузок",
                        "Added to download queue"
                    ));
                }
                cx.notify();
                window.focus(&self.input.focus_handle(cx));
            }
            Some(Modal::CreatePlaylist) => {
                let service = self.playlists_service.clone();
                let name = self.input.read(cx).value();
                self.run_job(
                    tr("Создаём плейлист…"),
                    move || service.create_playlist(&name),
                    |app, id, _| {
                        app.settings_open = false;
                        app.home_open = false;
                        app.selected_playlist = Some(id);
                        app.modal = None;
                        app.message =
                            Some(tr("Плейлист создан. Добавьте в него треки из библиотеки").into());
                    },
                    cx,
                );
                window.focus(&self.focus);
            }
            _ => {}
        }
    }

    fn import_local(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let service = self.tracks_service.clone();
        self.run_job(
            tr("Добавляем локальные файлы…"),
            move || {
                // GPUI's worker pool uses MTA; Windows file dialogs require their own STA thread.
                let paths = std::thread::Builder::new()
                    .name("shard-file-picker".into())
                    .spawn(|| {
                        rfd::FileDialog::new()
                            .set_title(tr("Добавить музыку в Shard"))
                            .add_filter(tr("Аудиофайлы"), AUDIO_EXTENSIONS)
                            .pick_files()
                            .unwrap_or_default()
                    })?
                    .join()
                    .map_err(|_| anyhow::anyhow!(tr("Не удалось открыть окно выбора файла")))?;
                let mut imported = 0;
                let mut failures = vec![];
                for path in paths {
                    match service.import_local(&path) {
                        Ok(_) => imported += 1,
                        Err(error) => failures.push(format!(
                            "{}: {error:#}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        )),
                    }
                }
                Ok((imported, failures))
            },
            |app, (count, failures), _| {
                if matches!(app.modal, Some(Modal::Import)) {
                    app.modal = None;
                }
                if count > 0 {
                    app.message = Some(localized_format!(
                        "Добавлено треков: {count}",
                        "Tracks added: {count}"
                    ));
                }
                if !failures.is_empty() {
                    app.record_error(failures.join("\n"));
                }
            },
            cx,
        );
    }

    fn add_to_playlist(&mut self, playlist: i64, track: i64, cx: &mut Context<Self>) {
        let service = self.playlists_service.clone();
        self.run_job(
            tr("Добавляем трек в плейлист…"),
            move || service.add_track(playlist, track),
            |app, added, _| {
                app.message = Some(
                    if added {
                        tr("Трек добавлен в плейлист")
                    } else {
                        tr("Этот трек уже есть в плейлисте")
                    }
                    .into(),
                )
            },
            cx,
        );
    }

    fn current_title(&self) -> String {
        self.selected_playlist
            .and_then(|id| self.playlists.iter().find(|p| p.id == id))
            .map(|p| p.name.clone())
            .unwrap_or(tr("Все треки").into())
    }

    fn filtered_tracks(&self, cx: &App) -> Vec<Track> {
        let query = self.search.read(cx).value().to_lowercase();
        let tracks = if self.home_open && !query.is_empty() {
            &self.tracks
        } else {
            &self.visible_tracks
        };
        tracks
            .iter()
            .filter(|track| {
                query.is_empty()
                    || track.title.to_lowercase().contains(&query)
                    || track.artist.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn playback_track(&self, track: &Track) -> Result<PlaybackTrack> {
        Ok(PlaybackTrack {
            id: track.id,
            path: self.tracks_service.audio_path(track)?,
        })
    }

    fn play(&mut self, track: Track, cx: &mut Context<Self>) {
        self.cancel_pending_preview();
        let state = self.player.state();
        let query = self.search.read(cx).value();
        if state.track_id == Some(track.id) {
            self.player.toggle();
        } else if self.playback_playlist == self.selected_playlist
            && self.playback_context == self.current_title()
            && self.playback_query == query
            && state.queue.contains(track.id)
        {
            self.player.select(track.id);
        } else {
            let context = if self.settings_open {
                vec![track.clone()]
            } else {
                self.filtered_tracks(cx)
            };
            let result: Result<Vec<_>> = context
                .iter()
                .map(|track| self.playback_track(track))
                .collect();
            match result {
                Ok(tracks) => {
                    self.playback_context = if self.settings_open {
                        tr("Игнорирование").into()
                    } else {
                        self.current_title()
                    };
                    self.playback_playlist = self.selected_playlist;
                    self.playback_query = query;
                    self.player.start(tracks, track.id);
                }
                Err(error) => self.record_error(format!("{error:#}")),
            }
        }
        cx.notify();
    }

    fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        if self.player.state().track_id.is_some() {
            self.player.toggle();
        } else if let Some(track) = self
            .filtered_tracks(cx)
            .into_iter()
            .find(|track| !self.ignored_ids.contains(&track.id))
        {
            self.play(track, cx);
        }
        cx.notify();
    }

    fn play_collection(&mut self, cx: &mut Context<Self>) {
        self.cancel_pending_preview();
        if self.player.state().track_id.is_some()
            && self.playback_playlist == self.selected_playlist
            && self.playback_context == self.current_title()
        {
            self.player.toggle();
        } else if let Some(track) = self
            .filtered_tracks(cx)
            .into_iter()
            .find(|track| !self.ignored_ids.contains(&track.id))
        {
            self.play(track, cx);
        }
        cx.notify();
    }

    fn save_preferences(&mut self) {
        self.preferences_writer.save(self.preferences.clone());
        self.refresh_discord();
    }

    fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.preferences.volume = volume.clamp(0., 1.);
        if volume > 0. {
            self.last_volume = volume;
        }
        self.player.set_volume(self.preferences.volume);
        cx.notify();
    }

    fn playback_mode(&self) -> shard::queue::PlaybackMode {
        shard::queue::PlaybackMode::from_flags(self.preferences.shuffle, self.preferences.autoplay)
    }

    fn cycle_playback_mode(&mut self, cx: &mut Context<Self>) {
        let (shuffle, autoplay) = self.playback_mode().next().flags();
        self.preferences.shuffle = shuffle;
        self.preferences.autoplay = autoplay;
        self.player.set_shuffle(shuffle);
        self.player.set_library(
            self.tracks
                .iter()
                .filter_map(|track| self.playback_track(track).ok())
                .collect(),
            autoplay,
        );
        self.save_preferences();
        cx.notify();
    }

    fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.preferences.repeat = self.preferences.repeat.next();
        self.player.set_repeat(self.preferences.repeat);
        self.save_preferences();
        cx.notify();
    }

    fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        self.preferences.queue_visible = !self.preferences.queue_visible;
        self.save_preferences();
        cx.notify();
    }

    fn choose_cover(&mut self, id: i64, cx: &mut Context<Self>) {
        let service = self.appearance_service.clone();
        self.run_job(
            tr("Готовим обложку…"),
            move || {
                let path = std::thread::Builder::new()
                    .name("shard-cover-picker".into())
                    .spawn(|| {
                        rfd::FileDialog::new()
                            .set_title(tr("Обложка плейлиста"))
                            .add_filter(tr("Изображения"), &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                    })?
                    .join()
                    .map_err(|_| anyhow::anyhow!(tr("Не удалось открыть выбор изображения")))?;
                if let Some(path) = path {
                    service.set_cover(id, &path)?;
                }
                Ok(())
            },
            |_, _, _| {},
            cx,
        );
    }

    fn set_playlist_color(&mut self, id: i64, color: Option<u32>, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if let Some(color) = color {
            if self.header_color_draft.is_none_or(|(draft_id, draft)| {
                draft_id != id || Self::header_color_value(draft) != color
            }) {
                self.header_color_draft = Some((id, rgb(color).into()));
            }
            self.input.update(cx, |input, cx| {
                input.set_value(&format!("#{color:06X}"));
                cx.notify();
            });
        } else {
            self.header_color_draft = None;
            self.input.update(cx, |input, cx| {
                input.reset();
                cx.notify();
            });
        }
        let service = self.appearance_service.clone();
        self.run_job(
            tr("Сохраняем цвет плейлиста…"),
            move || service.set_header_color(id, color),
            |_, (), _| {},
            cx,
        );
    }

    fn enqueue_track(&mut self, track: &Track, cx: &mut Context<Self>) {
        if self.ignored_ids.contains(&track.id) {
            self.message = Some(
                tr("Этот трек игнорируется. Запустите его напрямую или уберите из игнора.").into(),
            );
        } else if self.player.state().queue.contains(track.id) {
            self.message = Some(tr("Этот трек уже есть в очереди").into());
        } else {
            match self.playback_track(track) {
                Ok(track) => {
                    self.player.enqueue(track);
                    self.message = Some(tr("Трек добавлен в очередь").into());
                }
                Err(error) => self.record_error(format!("{error:#}")),
            }
        }
        cx.notify();
    }

    fn remove_from_playlist(&mut self, id: i64, track: &Track, cx: &mut Context<Self>) {
        let service = self.playlists_service.clone();
        let track_id = track.id;
        self.run_job(
            tr("Убираем трек из плейлиста…"),
            move || service.remove_track(id, track_id),
            move |app, _, _| {
                if app.playback_playlist == Some(id) {
                    app.player.remove(track_id);
                }
                app.message =
                    Some(tr("Трек убран из плейлиста. Он доступен в общей библиотеке").into());
            },
            cx,
        );
    }

    fn delete_track(&mut self, track: Track, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let player = self.player.clone();
        let service = self.tracks_service.clone();
        self.modal = None;
        self.run_job(
            tr("Удаляем трек из хранилища…"),
            move || {
                player.remove_and_wait(track.id)?;
                service.delete_track(track.id)?;
                Ok(track.title)
            },
            |app, title, _| {
                app.message = Some(localized_format!(
                    "«{title}» удалён из хранилища",
                    "“{title}” deleted from storage"
                ));
            },
            cx,
        );
    }

    fn delete_playlist(&mut self, playlist: Playlist, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let service = self.playlists_service.clone();
        let id = playlist.id;
        self.modal = None;
        let video = self.background_animation.suspend(cx);
        self.run_job(
            tr("Удаляем плейлист…"),
            move || {
                if let Some(video) = video {
                    video.stop();
                }
                service.delete_playlist(id)
            },
            move |app, (), _| {
                if app.selected_playlist == Some(id) {
                    app.selected_playlist = None;
                    app.home_open = true;
                    app.settings_open = false;
                }
                if app.playback_playlist == Some(id) {
                    app.playback_playlist = None;
                    app.playback_context = tr("Очередь воспроизведения").into();
                }
                app.message = Some(localized_format!(
                    "«{}» удалён. Треки остались в библиотеке",
                    "“{}” deleted. Tracks remain in your library",
                    playlist.name
                ));
            },
            cx,
        );
    }

    fn close_notifications(&mut self, cx: &mut Context<Self>) {
        self.message = None;
        self.error = None;
        self.error_details_open = false;
        self.player.take_error();
        cx.notify();
    }

    fn modal_view(&self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let colors = self.colors();
        let modal = self.modal.clone()?;
        let (eyebrow, title, description) = match &modal {
            Modal::ExportTracks => (
                "JSON", tr("Экспорт треков"),
                localized_format!("Выберите локальные плейлисты или получите список по ссылке из интернета. В JSON сохранятся метаданные и ссылки.",
                    "Choose local playlists or read a track list from an Internet link. JSON contains metadata and source links."),
            ),
            Modal::ImportTracks(_) => (
                "JSON", tr("Импорт треков"),
                localized_format!("Проверьте содержимое файла. Загрузка начнётся только после нажатия «Скачать треки».",
                    "Review the file. Downloads begin only after you click Download tracks."),
            ),
            Modal::ErrorLog => (
                "SHARD", tr("Журнал ошибок"),
                localized_format!("Ошибки текущего сеанса. Разверните запись или скопируйте подробности.",
                    "Errors from this session. Expand an entry or copy its details."),
            ),
            Modal::ConfirmUpdate => (
                "SHARD",
                tr("Обновить приложение?"),
                localized_format!(
                    "Будет скачана и установлена версия {}. Shard закроется и откроется снова после обновления. Музыка, плейлисты и настройки сохранятся.",
                    "Version {} will be downloaded and installed. Shard will close and reopen after the update. Your music, playlists and settings will be kept.",
                    self.updates
                        .available
                        .as_ref()
                        .map(|u| u.version.as_str())
                        .unwrap_or("")
                ),
            ),
            Modal::DeleteIgnoredTracks(tracks) => (
                tr("УДАЛЕНИЕ ИЗ ХРАНИЛИЩА"),
                tr("Удалить все игнорируемые треки?"),
                localized_format!(
                    "Из хранилища, библиотеки и всех плейлистов будут удалены игнорируемые треки: {}. Исходные файлы на устройстве сохранятся.",
                    "Ignored tracks will be deleted from storage, your library and all playlists: {}. Original files on your device will be kept.",
                    tracks.len()
                ),
            ),
            Modal::ClearStorage => (
                "SHARD",
                tr("Очистить хранилище?"),
                localized_format!(
                    "Будут безвозвратно удалены все {} треков из папки {} и обложки этих треков. Все плейлисты станут пустыми. Настройки, оформление и статистика сохранятся. Исходные файлы, из которых вы импортировали музыку, не затрагиваются.",
                    "All {} tracks in {} and their track covers will be permanently deleted. All playlists become empty. Settings, appearance and listening totals are kept. Original files used for imports are untouched.",
                    self.tracks.len(),
                    self.data_directory.display()
                ),
            ),
            Modal::SyncOptions(selection) => (
                tr("ПЕРЕДАЧА МУЗЫКИ"),
                tr("Настройки синхронизации"),
                self.sync_selection_title(*selection),
            ),
            Modal::SyncOptionsHelp(_) => (
                tr("ПОМОЩЬ"),
                tr("Как обрабатывать дубликаты"),
                tr("Выберите, что делать с треками, которые уже есть на другом устройстве.").into(),
            ),
            Modal::Duplicates => (
                if self
                    .duplicate_prompt
                    .as_ref()
                    .is_some_and(|p| p.is_download())
                {
                    tr("Загрузки")
                } else {
                    tr("ПЕРЕДАЧА МУЗЫКИ")
                },
                tr("Найдены дубликаты"),
                if self
                    .duplicate_prompt
                    .as_ref()
                    .is_some_and(|p| p.is_download())
                {
                    localized_format!(
                        "Выберите: использовать имеющийся трек или скачать ещё одну копию.",
                        "Choose whether to reuse the existing track or download another copy."
                    )
                } else {
                    tr("Выберите: использовать имеющийся трек или передать ещё одну копию.").into()
                },
            ),
            Modal::SyncHelp => (
                tr("ПОМОЩЬ"),
                tr("Как работает синхронизация"),
                tr("Передавайте музыку между устройствами в одной локальной сети.").to_owned(),
            ),
            Modal::MoveStorage(destination) => (
                "SHARD",
                tr("Изменить хранилище"),
                localized_format!(
                    "Перенести библиотеку в {}? Треки, обложки, плейлисты и настройки будут скопированы, затем SHARD перезапустится. Исходная папка сохранится как резервная копия.",
                    "Move the library to {}? Tracks, artwork, playlists and settings will be copied, then SHARD will restart. The original folder stays as a backup.",
                    destination.display()
                ),
            ),
            Modal::Downloads => (
                "SHARD",
                tr("Загрузки"),
                localized_format!(
                    "Альбомы и треки скачиваются по очереди. Можно продолжать пользоваться библиотекой.",
                    "Albums and tracks download in order. Your library stays available."
                ),
            ),
            Modal::MergePlaylist(playlist) => (
                "SHARD",
                tr("Объединить плейлисты"),
                localized_format!(
                    "Выберите пару для «{}». Создадим новый плейлист без повторов; исходные подборки сохранятся.",
                    "Choose a partner for “{}”. A new playlist will contain unique tracks; both originals are kept.",
                    playlist.name
                ),
            ),
            Modal::EditTrack(_) => (
                tr("УПРАВЛЕНИЕ ТРЕКОМ"),
                tr("Изменить трек"),
                tr("Измените название и исполнителя в библиотеке.").to_owned(),
            ),
            Modal::EditSelection(tracks) => (
                tr("ВЫБРАННЫЕ ТРЕКИ"), tr("Изменить выбранные треки"),
                localized_format!("Выбрано треков: {}. Проверьте результат перед сохранением.",
                    "Selected tracks: {}. Review the changes before saving.", tracks.len()),
            ),
            Modal::DeletePlaylist(playlist) => (
                tr("УПРАВЛЕНИЕ ПЛЕЙЛИСТОМ"),
                tr("Удалить плейлист?"),
                localized_format!(
                    "«{}» будет удалён вместе с обложкой и фоном. Все треки останутся в общей библиотеке и других плейлистах.",
                    "“{}” and its cover and background will be deleted. All tracks remain in your library and other playlists.",
                    playlist.name
                ),
            ),
            Modal::PlaylistAppearance(_) => (
                tr("ОФОРМЛЕНИЕ ПОДБОРКИ"),
                tr("Редактировать плейлист"),
                tr("Название, обложка, цвет шапки и фон плейлиста.").to_owned(),
            ),
            Modal::Import => (
                tr("ПОПОЛНИТЬ КОЛЛЕКЦИЮ"),
                tr("Добавить музыку"),
                tr("YouTube, Spotify или Яндекс Музыка: трек, альбом или плейлист").to_owned(),
            ),
            Modal::CreatePlaylist => (
                tr("НОВАЯ ПОДБОРКА"),
                tr("Создать плейлист"),
                tr("Дайте название своей следующей музыкальной истории.").to_owned(),
            ),
            Modal::AddToPlaylist(track) => (
                tr("ДОБАВИТЬ В ПОДБОРКУ"),
                tr("Выберите плейлист"),
                localized_format!("Трек: {}", "Track: {}", track.title),
            ),
            Modal::PickTracks(_) => (
                tr("ИЗ ВАШЕЙ БИБЛИОТЕКИ"),
                tr("Добавить треки"),
                tr("Нажмите на трек, чтобы добавить его в этот плейлист.").to_owned(),
            ),
            Modal::SelectionActions(tracks, _) => (
                tr("ВЫБРАННЫЕ ТРЕКИ"),
                tr("Действия с выбранными треками"),
                localized_format!("Выбрано треков: {}", "Selected tracks: {}", tracks.len()),
            ),
            Modal::AddSelectionToPlaylist(tracks) => (
                tr("ДОБАВИТЬ В ПОДБОРКУ"), tr("Выберите плейлист"),
                localized_format!("Выбрано треков: {}", "Selected tracks: {}", tracks.len()),
            ),
            Modal::CreateSelectionPlaylist(tracks) => (
                tr("НОВАЯ ПОДБОРКА"), tr("Создать плейлист"),
                localized_format!("В новый плейлист будут добавлены выбранные треки: {}.", "Selected tracks will be added to the new playlist: {}.", tracks.len()),
            ),
            Modal::DeleteSelection(tracks) => (
                tr("УДАЛЕНИЕ ИЗ ХРАНИЛИЩА"), tr("Удалить выбранные треки?"),
                localized_format!("Будет удалено треков: {}. Они исчезнут из библиотеки, всех плейлистов и папки приложения. Исходные файлы на вашем устройстве сохранятся.", "Tracks to delete: {}. They will be removed from the library, all playlists and app storage. Original files on your device will be kept.", tracks.len()),
            ),
            Modal::DeleteTrack(track) => (
                tr("УДАЛЕНИЕ ИЗ ХРАНИЛИЩА"),
                tr("Удалить трек?"),
                localized_format!(
                    "«{}» будет удалён из библиотеки, всех плейлистов и папки приложения. Исходный файл на вашем устройстве сохранится.",
                    "“{}” will be deleted from your library, all playlists and app storage. The original file on your device will be kept.",
                    track.title
                ),
            ),
        };
        let modal_height = px(760.).min((viewport.height - px(32.)).max(px(1.)));
        let chrome_height = if colors.is_aero() { px(32.) } else { px(2.) };
        // Keep content at its natural height inside a separate scroll viewport.
        // Window decorations must measure the visible frame, not scrolled content.
        let mut card = div()
            .flex_shrink_0()
            .min_w_0()
            .w_full()
            .p(px(if colors.is_aero() { 20. } else { colors.spacing(28.) }))
            .flex()
            .flex_col()
            .gap(px(colors.spacing(16.)))
            .child(
                div()
                    .flex_shrink_0()
                    .min_w_0()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.accent))
                            .child(eyebrow),
                    )
                    .children(matches!(modal, Modal::Import).then(|| {
                        self.icon_button("minimize-import", "−", false).on_click(
                            cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                        )
                    }))
                    .children(match &modal {
                        Modal::SyncOptions(selection) => {
                            let selection = *selection;
                            Some(
                                div()
                                    .id("sync-options-help")
                                    .size_7()
                                    .mr(px(colors.spacing(8.)))
                                    .flex_shrink_0()
                                    .rounded(px(colors.radius(999.)))
                                    .border_1()
                                    .border_color(rgb(colors.muted))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(colors.font_size(14.)))
                                    .text_color(rgb(colors.muted))
                                    .cursor_pointer()
                                    .child("?")
                                    .hover(move |style| {
                                        style
                                            .bg(colors.surface(colors.button_hover))
                                            .text_color(rgb(colors.accent))
                                    })
                                    .on_click(cx.listener(move |app, _, window, cx| {
                                        app.open_modal(
                                            Modal::SyncOptionsHelp(selection),
                                            window,
                                            cx,
                                        )
                                    })),
                            )
                        }
                        _ => None,
                    })
                    .child(self.icon_button("close-modal", "✕", false).on_click(
                        cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                    )),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(24.)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.muted))
                    .child(description),
            );
        match modal {
            Modal::ErrorLog => { card = card.child(self.error_log_view(cx)); }
            Modal::ExportTracks => { card = card.child(self.export_tracks_view(cx)); }
            Modal::ImportTracks(preview) => { card = card.child(self.import_tracks_preview(&preview, cx)); }
            Modal::EditSelection(tracks) => {
                card = card.child(self.batch_metadata_content(&tracks, cx));
            }
            selection_modal @ (Modal::SelectionActions(..) | Modal::AddSelectionToPlaylist(_)
                | Modal::CreateSelectionPlaylist(_) | Modal::DeleteSelection(_)) => {
                card = card.child(self.selection_modal_content(selection_modal, cx));
            }
            Modal::ConfirmUpdate => {
                card = card
                    .child(
                        self.button(
                            "confirm-application-update",
                            &localized_format!("Да, обновить", "Yes, update"),
                            true,
                        )
                        .on_click(cx.listener(|app, _, _, cx| app.download_application_update(cx))),
                    )
                    .child(
                        self.button("cancel-application-update", tr("Отмена"), false)
                            .on_click(
                                cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                            ),
                    );
            }
            Modal::DeleteIgnoredTracks(tracks) => {
                card = card
                    .child(
                        self.button(
                            "confirm-delete-ignored",
                            tr("Удалить все игнорируемые треки"),
                            false,
                        )
                        .text_color(rgb(colors.error()))
                        .on_click(cx.listener(
                            move |app, _, window, cx| {
                                app.delete_ignored_tracks(tracks.clone(), cx);
                                window.focus(&app.focus);
                            },
                        )),
                    )
                    .child(
                        self.button("cancel-delete-ignored", tr("Отмена"), false)
                            .on_click(
                                cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                            ),
                    );
            }
            Modal::SyncOptions(selection) => {
                card = card.child(self.sync_options_view(selection, cx));
            }
            Modal::SyncOptionsHelp(selection) => {
                card = card.child(self.sync_options_help()).child(
                    self.button("back-sync-options", tr("Понятно"), true)
                        .on_click(cx.listener(move |app, _, window, cx| {
                            app.open_modal(Modal::SyncOptions(selection), window, cx)
                        })),
                );
            }
            Modal::Duplicates => {
                card = card.child(self.duplicates_view(cx));
            }
            Modal::SyncHelp => {
                card = card.child(self.sync_help()).child(
                    self.button("close-sync-help", tr("Понятно"), true)
                        .on_click(
                            cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                        ),
                );
            }
            Modal::ClearStorage => {
                card = card.child(
                    self.button(
                        "confirm-clear-storage",
                        &localized_format!("Удалить всю музыку", "Delete all music"),
                        false,
                    )
                    .text_color(rgb(colors.error()))
                    .on_click(cx.listener(|app, _, _, cx| app.clear_storage(cx))),
                );
            }
            Modal::MoveStorage(destination) => {
                card = card.child(
                    self.button(
                        "confirm-storage-move",
                        tr("Перенести и перезапустить"),
                        true,
                    )
                    .on_click(
                        cx.listener(move |app, _, _, cx| app.move_storage(destination.clone(), cx)),
                    ),
                );
            }
            Modal::Downloads => {
                card = card.child(self.downloads_view(cx)).child(
                    self.button(
                        "downloads-add",
                        &localized_format!("+ Добавить музыку", "+ Add music"),
                        true,
                    )
                    .on_click(
                        cx.listener(|app, _, window, cx| app.open_modal(Modal::Import, window, cx)),
                    ),
                );
            }
            Modal::MergePlaylist(source) => {
                let first = source.id;
                let source_name = source.name.clone();
                card = card.child(
                    div()
                        .id("merge-targets")
                        .max_h(px(300.))
                        .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                        .children(self.playlists.iter().filter(|p| p.id != first).map(
                            |playlist| {
                                let second = playlist.id;
                                let name: String = format!("{} + {}", source_name, playlist.name)
                                    .chars()
                                    .take(100)
                                    .collect();
                                div()
                                    .id(("merge-with", second as u64))
                                    .p(px(colors.spacing(12.)))
                                    .mb(px(colors.spacing(8.)))
                                    .rounded(px(colors.radius(8.)))
                                    .bg(colors.surface(colors.button))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                                    .child(playlist.name.clone())
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        let service = app.playlists_service.clone();
                                        let name = name.clone();
                                        app.run_job(
                                            tr("Сохраняем…"),
                                            move || service.merge_playlists(first, second, &name),
                                            |app, id, _| {
                                                app.selected_playlist = Some(id);
                                                app.home_open = false;
                                                app.settings_open = false;
                                                app.modal = None;
                                            },
                                            cx,
                                        );
                                    }))
                            },
                        )),
                );
            }
            Modal::EditTrack(_) => {
                card = card
                    .child(div().text_size(px(colors.font_size(14.))).child(
                        if matches!(self.modal, Some(Modal::EditTrack(_))) {
                            tr("Название трека")
                        } else {
                            tr("Название плейлиста")
                        },
                    ))
                    .child(self.input.clone());
                if matches!(self.modal, Some(Modal::EditTrack(_))) {
                    card = card
                        .child(div().text_size(px(colors.font_size(14.))).child(tr("Исполнитель")))
                        .child(self.artist_input.clone());
                }
                card = card.child(
                    self.button("save-metadata", tr("Сохранить"), true)
                        .on_click(
                            cx.listener(|app, _, window, cx| app.submit(&Submit, window, cx)),
                        ),
                );
            }
            Modal::DeletePlaylist(playlist) => {
                card = card
                    .child(
                        self.button("confirm-delete-playlist", tr("Удалить плейлист"), false)
                            .text_color(rgb(colors.error()))
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.delete_playlist(playlist.clone(), cx);
                                window.focus(&app.focus);
                            })),
                    )
                    .child(
                        self.button("cancel-delete-playlist", tr("Отмена"), false)
                            .on_click(
                                cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                            ),
                    );
            }
            Modal::PlaylistAppearance(id) => {
                if let Some(playlist) = self.playlists.iter().find(|p| p.id == id) {
                    card = card.child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(colors.spacing(16.)))
                            .child(self.playlist_artwork(playlist, 72.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(colors.spacing(8.)))
                                    .child(
                                        div()
                                            .text_size(px(colors.font_size(12.)))
                                            .text_color(rgb(colors.muted))
                                            .child(tr("Название плейлиста")),
                                    )
                                    .child(self.playlist_name.clone()),
                            ),
                    );
                }
                card = card
                    .child(
                        self.button("choose-cover", tr("Выбрать обложку…"), true)
                            .on_click(cx.listener(move |app, _, _, cx| app.choose_cover(id, cx))),
                    )
                    .child(self.header_color_controls(id, cx))
                    .child(
                        self.button("remove-cover", tr("Убрать обложку"), false)
                            .on_click(cx.listener(move |app, _, _, cx| {
                                let service = app.appearance_service.clone();
                                app.run_job(
                                    tr("Убираем обложку…"),
                                    move || service.remove_cover(id),
                                    |_, (), _| {},
                                    cx,
                                );
                            })),
                    )
                    .child(self.background_controls(id, cx));
            }
            Modal::Import => {
                card = card
                    .child(
                        self.button("local-file", tr("↗   Выбрать аудиофайлы"), false).on_click(
                            cx.listener(|app, _, window, cx| app.import_local(window, cx)),
                        ),
                    )
                    .child(self.input.clone())
                    .child(self.download_options_view(cx))
                    .child(self.button("download", if self.active_download.is_some() { tr("Добавить в очередь") } else { tr("Скачать и добавить") }, true).on_click(
                        cx.listener(|app, _, window, cx| app.submit(&Submit, window, cx)),
                    ))
                    .child(self.button("show-downloads", tr("Загрузки"), false)
                        .on_click(cx.listener(|app, _, window, cx| app.open_modal(Modal::Downloads, window, cx))))
                    .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                        tr("Плейлист сохранится в приложении. Треки Spotify и Яндекс Музыки ищутся на YouTube по названию и исполнителю."),
                    ));
            }
            Modal::CreatePlaylist => {
                card = card.child(self.input.clone()).child(
                    self.button("create", tr("Создать плейлист"), true)
                        .on_click(
                            cx.listener(|app, _, window, cx| app.submit(&Submit, window, cx)),
                        ),
                )
            }
            Modal::AddToPlaylist(track) => {
                let id = track.id;
                card = card.child(
                    div()
                        .id("choose-playlist")
                        .min_h_0()
                        .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                        .children(self.playlists.iter().map(|p| {
                            let playlist_id = p.id;
                            div()
                                .id(("choose", p.id as u64))
                                .p(px(colors.spacing(12.)))
                                .mb(px(colors.spacing(4.)))
                                .rounded(px(colors.radius(8.)))
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.surface(colors.active)))
                                .child(p.name.clone())
                                .on_click(cx.listener(move |app, _, window, cx| {
                                    app.add_to_playlist(playlist_id, id, cx);
                                    app.modal = None;
                                    window.focus(&app.focus);
                                }))
                        })),
                );
                if self.playlists.is_empty() {
                    card = card.child(
                        div()
                            .text_color(rgb(colors.muted))
                            .child(tr("Пока нет плейлистов. Создайте первый кнопкой ниже.")),
                    );
                }
                card = card.child(
                    self.button("create-first", tr("+  Новый плейлист"), false)
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.open_modal(Modal::CreatePlaylist, window, cx)
                        })),
                );
            }
            Modal::PickTracks(playlist) => {
                let current = &self.visible_tracks;
                card = card.child(
                    div()
                        .id("choose-tracks")
                        .min_h_0()
                        .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                        .children(self.tracks.iter().map(|track| {
                            let id = track.id;
                            let added = current.iter().any(|t| t.id == id);
                            div()
                                .id(("pick", id as u64))
                                .p(px(colors.spacing(12.)))
                                .mb(px(colors.spacing(4.)))
                                .rounded(px(colors.radius(8.)))
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.surface(colors.active)))
                                .flex()
                                .justify_between()
                                .gap(px(colors.spacing(12.)))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(track.title.clone()),
                                )
                                .child(div().text_color(rgb(colors.accent)).child(if added {
                                    "✓"
                                } else {
                                    "+"
                                }))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.add_to_playlist(playlist, id, cx)
                                }))
                        })),
                );
                if self.tracks.is_empty() {
                    card = card.child(
                        div()
                            .text_color(rgb(colors.muted))
                            .child(tr("Сначала добавьте музыку в общую библиотеку.")),
                    );
                }
            }
            Modal::DeleteTrack(track) => {
                card = card
                    .child(
                        self.button("confirm-delete-track", tr("Удалить файл и трек"), false)
                            .bg(rgb(0x713e37))
                            .text_color(rgb(0xffe3dd))
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.delete_track(track.clone(), cx);
                                window.focus(&app.focus);
                            })),
                    )
                    .child(
                        self.button("cancel-delete-track", tr("Отмена"), false)
                            .on_click(
                                cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                            ),
                    );
            }
        }
        if let Some(busy) = &self.busy {
            card = card.child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.accent))
                    .child(busy.clone()),
            );
        }
        if let Some(cancel) = &self.download_cancel
            && !matches!(self.modal, Some(Modal::Duplicates))
        {
            let cancel = cancel.clone();
            card = card.child(
                self.button("cancel-download", tr("Остановить загрузку"), false)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cancel.store(true, Ordering::Relaxed);
                        cx.notify();
                    })),
            );
        }
        if matches!(self.modal, Some(Modal::ErrorLog)) {
            card = card.children(self.message.as_ref().map(|message| {
                div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(message.clone())
            }));
        } else {
            card = card.children(self.notifications(cx));
        }
        let frame = div()
            .id("modal-frame")
            .relative()
            .w(px(560.).min((viewport.width - px(32.)).max(px(1.))))
            .max_h(modal_height)
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(colors.radius(16.)))
            .bg(if colors.glass { colors.elevated_surface() } else { self.panel_surface() })
            .border_1()
            .border_color(colors.stroke())
            .when(!colors.style.is_retro() && !colors.is_aero(), |s| s.shadow_lg())
            .when(colors.is_aero(), |s| s.pt(px(30.)).shadow(aero::shadow(false))
                .child(aero::material(0., false)).child(aero::window_header(title.to_owned(), colors)))
            .child(div()
                .id("modal-card")
                .min_w_0()
                .max_h((modal_height - chrome_height).max(px(1.)))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .track_scroll(&self.modal_scroll)
                .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                .child(card))
            .children(matches!(self.modal, Some(Modal::ExportTracks)).then(|| {
                self.icon_button("export-scroll-top", "↑", false)
                    .absolute().right(px(colors.spacing(16.))).bottom(px(colors.spacing(16.)))
                    .occlude().bg(colors.elevated_surface())
                    .tooltip(|_, cx| { cx.new(|_| sidebar::SidebarTooltip(localized_format!("Наверх", "Back to top"))).into() })
                    .on_click(cx.listener(|app, _, _, cx| app.scroll_export_to_top(cx)))
            }));
        #[cfg(debug_assertions)]
        let frame = frame.child({
            let measured = self.modal_bounds.clone();
            canvas(move |bounds, _, _| { measured.set(Some(bounds)); }, |_, _, _, _| {})
                .absolute().inset_0()
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
                    if let Some(kind) = app.dragging_slider {
                        app.change_slider(kind, event.position, cx);
                    }
                }))
                .bg(rgba(0x060a08cc))
                .flex()
                .items_center()
                .justify_center()
                .child(frame.with_animation(
                    "modal-enter",
                    Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                    |card, t| card.opacity(t),
                ))
                .into_any_element(),
        )
    }
}

impl MusicApp {
    fn button(&self, id: impl Into<ElementId>, label: &str, primary: bool) -> Stateful<Div> {
        if self.preferences.visual_style.is_retro() {
            return self.retro_button(id, label.to_owned(), primary).h_auto().min_h(px(26.)).py(px(3.));
        }
        let colors = self.colors();
        div()
            .id(id)
            .relative()
            .px(px(colors.spacing(16.)))
            .py(px(colors.spacing(12.)))
            .flex_shrink_0()
            .rounded(px(colors.radius(12.)))
            .border_1()
            .border_color(rgb(if primary {
                colors.accent
            } else {
                colors.border
            }))
            .cursor_pointer()
            .text_size(px(colors.font_size(14.)))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(rgb(if primary {
                colors.accent
            } else {
                colors.button
            }))
            .text_color(rgb(if primary { colors.bg } else { colors.text }))
            .hover(move |s| {
                let s = s.bg(colors.surface(if primary && !colors.glass {
                    colors.accent
                } else {
                    colors.button_hover
                }));
                if colors.is_aero() { s.shadow(aero::shadow(true)) } else { s }
            })
            .when(colors.glass, |s| s.rounded(px(colors.radius(999.))).border_color(colors.stroke())
                .bg(linear_gradient(165.,
                    linear_color_stop(if primary { rgba(0xffffff1c).into() } else { colors.surface(colors.button_hover) }, 0.),
                    linear_color_stop(if primary { rgba(0xffffff08).into() } else { colors.surface(colors.button) }, 1.)))
                .text_color(rgb(colors.text))
                .shadow(styles::glass_shadow())
                .child(styles::glass_material(100., true)))
            .when(colors.is_aero(), |s| s.group("webcore-control").bg(aero::gel(colors, primary)).text_color(rgb(colors.text))
                .border_color(colors.stroke()).shadow(aero::shadow(false))
                .child(aero::material(16., true)))
            .active(move |s| if colors.is_aero() { s.bg(rgb(colors.active)) } else { s.opacity(0.72) })
            .child(self.button_feedback(if colors.glass { 100. } else { 12. }))
            .child(label.to_owned())
    }
}

fn format_duration(ms: Option<i64>) -> String {
    match ms {
        Some(ms) => format!("{}:{:02}", ms.max(0) / 60_000, ms.max(0) / 1000 % 60),
        None => "—".into(),
    }
}
