//! Isolated layout preview: cargo run --example layout_preview -- 760 520
//! Uses a temporary library with silent audio; never opens the user's library.
#[cfg(windows)]
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/input.rs"]
mod input;
#[path = "../src/player.rs"]
mod player;
mod ui {
    include!("../src/ui.rs");

    /// Exercise JSON review and settings in a temporary library without network downloads.
    #[cfg(debug_assertions)]
    pub fn check_track_exchange(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            let path = this.update_in(cx, |app, window, cx| {
                let path = app.data_directory.join("exchange-preview.json");
                app.tracks_service.export_tracks_json(None, &path).unwrap();
                app.settings_open = true;
                app.settings_category = settings::SettingsCategory::Storage;
                app.storage_exchange_open = true;
                window.focus(&app.focus);
                app.read_tracks_json(path.clone(), cx);
                path
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none()).unwrap() { break; }
            }
            let preview = this.update_in(cx, |app, window, cx| {
                let Some(Modal::ImportTracks(preview)) = app.modal.clone() else { panic!("JSON file did not open review: {:?}", app.error); };
                assert!(app.active_download.is_none() && app.pending_downloads.is_empty(), "reading JSON started a download");
                app.dismiss(&Dismiss, window, cx);
                assert!(app.active_download.is_none() && app.pending_downloads.is_empty(), "cancelling JSON started a download");
                preview
            }).unwrap();
            this.update_in(cx, |app, window, cx| {
                app.open_modal(Modal::ExportTracks, window, cx);
                let playlist = app.playlists[0].clone();
                app.exchange_playlists.insert(playlist.id);
                app.track_export.query.update(cx, |input, cx| { input.set_value(&format!("  {}  ", playlist.name.to_uppercase())); cx.notify(); });
                assert!(app.filtered_export_playlists(cx).iter().any(|p| p.id == playlist.id));
                app.track_export.query.update(cx, |input, cx| { input.set_value("__missing_playlist__"); cx.notify(); });
                assert!(app.filtered_export_playlists(cx).is_empty());
                assert!(app.exchange_playlists.contains(&playlist.id), "search erased a hidden selection");
                app.track_export.query.update(cx, |input, cx| { input.reset(); cx.notify(); });
                app.set_export_online(true, window, cx);
                app.track_export.link.update(cx, |input, cx| { input.set_value("https://evil.example/playlist"); cx.notify(); });
                app.submit(&Submit, window, cx);
                assert!(app.error.is_some() && app.track_export.remote.is_none());
                assert!(app.active_download.is_none() && app.pending_downloads.is_empty());
                app.track_export.link.update(cx, |input, cx| { input.set_value("https://www.youtube.com/playlist?list=PLfixture"); cx.notify(); });
                app.dismiss(&Dismiss, window, cx);
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(50)).await;
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism, VisualStyle::FrutigerAero, VisualStyle::Winamp, VisualStyle::Terminal] {
                for (width, height) in [(960., 640.), (640., 360.), (340., 240.)] {
                    for mode in ["import", "local", "internet"] {
                        this.update_in(cx, |app, window, cx| {
                            window.resize(size(px(width), px(height)));
                            app.set_visual_style(style, window, cx);
                            app.track_export.online = mode == "internet";
                            app.track_export.remote = (mode == "internet").then(|| Arc::new(shard::track_exchange::RemoteTrackList {
                                document: preview.document.clone(), unavailable: preview.document.tracks.len() - preview.document.downloadable_count(),
                            }));
                            app.open_modal(if mode == "import" { Modal::ImportTracks(preview.clone()) } else { Modal::ExportTracks }, window, cx);
                        }).unwrap();
                        cx.background_executor().timer(Duration::from_millis(180)).await;
                        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                        this.update_in(cx, |app, window, cx| {
                            let frame = app.modal_bounds.get().expect("JSON dialog was not painted");
                            let viewport = window.viewport_size();
                            assert!(frame.left() >= px(0.) && frame.top() >= px(0.) && frame.right() <= viewport.width && frame.bottom() <= viewport.height,
                                "JSON dialog exceeds viewport: {style:?} {width}x{height}");
                            assert!(app.modal_scroll.max_offset().width <= px(1.), "JSON dialog overflows horizontally");
                            app.modal_scroll.set_offset(point(px(0.), -app.modal_scroll.max_offset().height));
                            if mode != "import" {
                                app.scroll_export_to_top(cx);
                                assert_eq!(app.modal_scroll.offset(), Point::default(), "export arrow did not return to the top");
                            }
                            cx.notify();
                        }).unwrap();
                        println!("JSON_DIALOG_OK: {style:?} {width}x{height}, mode={mode}");
                    }
                }
            }
            this.update_in(cx, |app, window, cx| {
                app.dismiss(&Dismiss, window, cx);
                std::fs::write(&path, b"not JSON").unwrap();
                app.read_tracks_json(path.clone(), cx);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none()).unwrap() { break; }
            }
            this.read_with(cx, |app, _| {
                assert!(app.error.is_some() && app.modal.is_none(), "invalid JSON did not produce an error");
                assert!(app.active_download.is_none() && app.pending_downloads.is_empty());
            }).unwrap();
            println!("JSON_IMPORT_UI_OK: file review, cancellation and invalid-file rejection without downloads");
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn show_diagnostic_dialog(app: &mut MusicApp, show_log: bool, window: &mut Window, cx: &mut Context<MusicApp>) {
        app.preferences.download_use_cookies = true;
        app.open_modal(if show_log { Modal::ErrorLog } else { Modal::Import }, window, cx);
        if show_log {
            app.record_error("yt-dlp: WARNING: retrying\nERROR: HTTP Error 403: Forbidden\nExit code: 1\nURL: https://www.youtube.com/watch?v=fixture\nПричина: тестовая ошибка загрузчика, без обращения к сети.".into());
            app.record_error("Не удалось открыть файл cookies: C:\\Music\\cookies.txt\nПричина: файл не найден (os error 2). Выберите доступный cookies.txt или выключите cookies.".into());
        }
    }

    #[cfg(debug_assertions)]
    pub fn check_diagnostic_dialogs(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            for style in [VisualStyle::FrutigerAero, VisualStyle::Classic, VisualStyle::Glassmorphism] {
                for (width, height) in [(960., 640.), (640., 360.), (340., 240.)] {
                    for log in [false, true] {
                        this.update_in(cx, |app, window, cx| {
                            window.resize(size(px(width), px(height)));
                            app.set_visual_style(style, window, cx);
                            app.errors.clear();
                            show_diagnostic_dialog(app, log, window, cx);
                            if log {
                                for entry in &mut app.errors { entry.expanded = true; }
                            }
                            cx.notify();
                        }).unwrap();
                        cx.background_executor().timer(Duration::from_millis(250)).await;
                        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                        this.update_in(cx, |app, window, cx| {
                            let viewport = window.viewport_size();
                            let frame = app.modal_bounds.get().expect("dialog frame was not rendered");
                            assert!(frame.left() >= px(0.) && frame.top() >= px(0.)
                                && frame.right() <= viewport.width && frame.bottom() <= viewport.height,
                                "{style:?} {width}x{height}: dialog frame {frame:?} outside {viewport:?}");
                            assert!(app.modal_scroll.max_offset().height > px(0.), "long dialog must scroll");
                            assert!(app.modal_scroll.max_offset().width <= px(1.), "dialog overflows horizontally");
                            app.modal_scroll.set_offset(point(px(0.), -app.modal_scroll.max_offset().height));
                            assert!(app.modal_scroll.offset().y < px(0.), "cannot scroll to dialog footer");
                            cx.notify();
                        }).unwrap();
                        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                        this.update_in(cx, |app, window, cx| {
                            assert!(app.modal_bounds.get().unwrap().bottom() <= window.viewport_size().height,
                                "scrolling moved dialog frame");
                            if log {
                                let expected = app.errors[0].copy_text();
                                app.copy_error_entry(app.errors[0].id, cx);
                                assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), expected);
                                let count = app.errors.len();
                                app.close_notifications(cx);
                                assert_eq!(app.errors.len(), count, "closing notification erased error log");
                            }
                        }).unwrap();
                        println!("DIALOG_LAYOUT_OK: {style:?} {width}x{height}, log={log}; bounded frame, vertical scrolling, footer accessible, copy and retention");
                    }
                }
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    /// Repeat a full layout/scene build without presenting to isolate CPU cost.
    pub fn measure_render(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading && !app.statistics_loading).unwrap() {
                    break;
                }
            }
            let mut samples = Vec::new();
            for index in 0..40 {
                let elapsed = cx.update(|window, cx| {
                    window.refresh();
                    let start = Instant::now();
                    window.draw(cx).clear();
                    start.elapsed().as_secs_f64() * 1000.
                }).unwrap();
                if index >= 10 { samples.push(elapsed); }
                cx.background_executor().timer(Duration::from_millis(10)).await;
            }
            samples.sort_by(f64::total_cmp);
            println!("RENDER_TIMING: CPU layout/scene median={:.2}ms p95={:.2}ms; samples={}; excludes GPU presentation",
                samples[samples.len() / 2], samples[samples.len() * 95 / 100], samples.len());
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    #[cfg(debug_assertions)]
    pub fn check_context_menus(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                for (width, height) in [(960., 640.), (340., 240.)] {
                    this.update_in(cx, |app, window, cx| {
                        window.resize(size(px(width), px(height)));
                        app.set_visual_style(style, window, cx);
                        app.home_open = false;
                        app.settings_open = false;
                        app.selected_playlist = None;
                        app.select_track(app.tracks[0].id, cx);
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(150)).await;
                    for playlist_menu in [false, true] {
                        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
                            this.update_in(cx, |app, window, cx| {
                                let viewport = window.viewport_size();
                                let position = point(if right { viewport.width - px(1.) } else { px(0.) }, if bottom { viewport.height - px(1.) } else { px(0.) });
                                if playlist_menu {
                                    app.open_playlist_menu(app.playlists[0].clone(), position, window, cx);
                                } else {
                                    app.open_track_menu(app.tracks[0].clone(), position, window, cx);
                                }
                            }).unwrap();
                            cx.background_executor().timer(Duration::from_millis(90)).await;
                            cx.update(|window, cx| {
                                let viewport = window.viewport_size();
                                let bounds = this.read_with(cx, |app, _| {
                                    assert!(app.modal.is_none(), "context menu opened a modal");
                                    let menu = app.context_menu.as_ref().unwrap();
                                    assert_eq!(menu.scroll.offset(), Point::default(), "new menu inherited old scroll offset");
                                    if height < 300. && !playlist_menu {
                                        assert!(menu.scroll.max_offset().height > px(0.), "short menu must scroll");
                                        menu.scroll.set_offset(point(px(0.), -menu.scroll.max_offset().height));
                                        assert!(menu.scroll.offset().y < px(0.), "menu did not scroll to last item");
                                    }
                                    menu.bounds.expect("menu not rendered")
                                }).unwrap();
                                assert!(bounds.left() >= px(0.) && bounds.top() >= px(0.) && bounds.right() <= viewport.width && bounds.bottom() <= viewport.height, "{style:?}/{width}x{height}: menu overflow {bounds:?}, viewport {viewport:?}");
                                assert!((bounds.size.width - px(248.)).abs() <= px(2.), "incorrect menu width: {bounds:?}");
                                assert!(bounds.size.height <= viewport.height - px(16.), "short window must constrain scroll area");
                                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                            }).unwrap();
                            cx.background_executor().timer(Duration::from_millis(40)).await;
                            this.read_with(cx, |app, _| {
                                assert!(app.context_menu.is_none(), "Escape did not close menu");
                                assert!(app.selection.active, "Escape also cleared underlying selection");
                            }).unwrap();
                        }
                    }
                    println!("CONTEXT_MENU_BOUNDS_OK: {style:?} {width}x{height}, all corners, track and playlist, Escape preserves selection");
                }
            }
            this.update_in(cx, |app, window, cx| {
                window.resize(size(px(960.), px(640.)));
                app.preferences.queue_visible = false;
                app.selection.clear();
                app.selected_playlist = None;
                app.context_menu = None;
                cx.notify();
            }).unwrap();
            // Check action dispatch, including transitions to forms and confirmations.
            for (playlist_menu, row) in [(false, 0), (false, 1), (false, 2), (false, 3), (false, 4), (false, 5), (true, 0), (true, 1), (true, 2)] {
                this.update_in(cx, |app, window, cx| {
                    app.modal = None;
                    if playlist_menu {
                        let playlist = app.playlists.iter().find(|p| p.id != shard::favorites::FAVORITES_ID).unwrap().clone();
                        app.open_playlist_menu(playlist, point(px(300.), px(120.)), window, cx);
                    } else {
                        app.open_track_menu(app.tracks[0].clone(), point(px(300.), px(120.)), window, cx);
                    }
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(90)).await;
                this.update_in(cx, |app, window, cx| {
                    use context_menu::MenuAction::*;
                    let action = match (playlist_menu, row) {
                        (false, 0) => Enqueue,
                        (false, 1) => AddToPlaylist,
                        (false, 2) => Select,
                        (false, 3) => Edit,
                        (false, 4) => Ignore,
                        (false, 5) => DeleteTrack,
                        (true, 0) => PickTracks,
                        (true, 1) => Merge,
                        (true, 2) => DeletePlaylist,
                        _ => unreachable!(),
                    };
                    app.activate_menu_action(action, window, cx);
                }).unwrap();
                for _ in 0..100 {
                    cx.background_executor().timer(Duration::from_millis(25)).await;
                    if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading && (playlist_menu || row != 0 || app.player.state().queue.contains(app.tracks[0].id))).unwrap() { break; }
                }
                this.read_with(cx, |app, _| {
                    assert!(app.context_menu.is_none(), "item did not close menu: playlist={playlist_menu} row={row}");
                    match (playlist_menu, row) {
                        (false, 0) => { assert!(app.modal.is_none()); assert!(app.player.state().queue.contains(app.tracks[0].id)); }
                        (false, 1) => assert!(matches!(app.modal, Some(Modal::AddToPlaylist(_)))),
                        (false, 2) => { assert!(app.modal.is_none()); assert!(app.selection.contains(app.tracks[0].id)); }
                        (false, 3) => assert!(matches!(app.modal, Some(Modal::EditTrack(_)))),
                        (false, 4) => { assert!(app.modal.is_none()); assert!(app.ignored_ids.contains(&app.tracks[0].id)); }
                        (false, 5) => assert!(matches!(app.modal, Some(Modal::DeleteTrack(_)))),
                        (true, 0) => assert!(matches!(app.modal, Some(Modal::PickTracks(_)))),
                        (true, 1) => assert!(matches!(app.modal, Some(Modal::MergePlaylist(_)))),
                        (true, 2) => assert!(matches!(app.modal, Some(Modal::DeletePlaylist(_)))),
                        _ => unreachable!(),
                    }
                }).unwrap();
            }
            println!("CONTEXT_MENU_ACTIONS_OK: enqueue, selection, ignore, forms and deletion confirmations");
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn show_styles(app: &mut MusicApp) {
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Customization;
        app.customization_category = settings::CustomizationCategory::Themes;
    }

    pub fn check_retro(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..400 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                if this.read_with(cx, |app, _| !app.library_loading && app.thumbnail_cancel.is_none()).unwrap() { break; }
            }
            let playing = this.update(cx, |app, cx| {
                assert!(!app.tracks.is_empty() && !app.library_loading);
                app.home_open = false;
                app.settings_open = false;
                app.preferences.refresh_inactive = true;
                let track = &app.tracks[0];
                app.player.start(app.tracks.iter().map(|track| PlaybackTrack { id: track.id, path: app.data_directory.join(&track.file_path) }).collect(), track.id);
                app.player.toggle();
                app.player.flush_and_wait();
                cx.notify();
                app.player.state().track_id
            }).unwrap();
            for (style, winamp_theme, aero_theme) in [
                (VisualStyle::Winamp, shard::theme::WinampTheme::Modern, shard::theme::AeroTheme::Sky),
                (VisualStyle::Winamp, shard::theme::WinampTheme::Classic, shard::theme::AeroTheme::Sky),
                (VisualStyle::Terminal, shard::theme::WinampTheme::Modern, shard::theme::AeroTheme::Sky),
                (VisualStyle::FrutigerAero, shard::theme::WinampTheme::Modern, shard::theme::AeroTheme::Sky),
                (VisualStyle::FrutigerAero, shard::theme::WinampTheme::Modern, shard::theme::AeroTheme::Ocean),
                (VisualStyle::FrutigerAero, shard::theme::WinampTheme::Modern, shard::theme::AeroTheme::Aurora),
            ] {
                this.update(cx, |app, cx| {
                    app.preferences.winamp_theme = winamp_theme;
                    app.preferences.aero_theme = aero_theme;
                    app.refresh_visual_preferences(cx);
                }).unwrap();
                for (width, height) in [(960., 640.), (760., 520.), (640., 360.), (340., 240.)] {
                    this.update_in(cx, |app, window, cx| {
                        window.resize(size(px(width), px(height)));
                        app.settings_open = false;
                        app.slider_bounds.fill(None);
                        app.preferences.queue_visible = false;
                        app.set_visual_style(style, window, cx);
                        cx.notify();
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                    this.update_in(cx, |app, window, cx| {
                        let viewport = window.viewport_size();
                        let seek = app.progress.read(cx).bounds.expect("retro seek missing");
                        let mut controls = vec![seek, app.slider_bounds[0].expect("volume missing")];
                        if style == VisualStyle::Winamp {
                            controls.push(app.slider_bounds[10].expect("Winamp balance missing"));
                        } else {
                            assert!(app.slider_bounds[10].is_none(), "Terminal must not render balance");
                        }
                        for bounds in controls {
                            assert!(bounds.left() >= px(0.) && bounds.right() <= viewport.width + px(1.)
                                && bounds.top() >= px(0.) && bounds.bottom() <= viewport.height + px(1.), "{style:?} {width}x{height}: {bounds:?} outside {viewport:?}");
                        }
                        assert_eq!(app.player.state().track_id, playing, "style/resize changed current track");
                        assert!(app.player.state().paused, "style/resize resumed playback");
                        // Exercise both ends and intermediate positions using the measured glyph bounds.
                        let duration = app.player.timing().2.expect("decoded duration missing");
                        let volume = app.slider_bounds[0].unwrap();
                        for fraction in [0., 0.25, 0.5, 0.75, 0.95] {
                            let expected = (duration as f32 * fraction) as i64;
                            app.progress.update(cx, |view, cx| { view.drag(point(seek.left() + seek.size.width * fraction, seek.top()), cx); view.finish(cx); });
                            app.player.flush_and_wait();
                            assert!((app.player.progress().2 as i64 - expected).abs() < 250, "{style:?} seek {fraction}: actual {}, expected {expected}", app.player.progress().2);
                            app.change_slider(components::SliderKind::Volume, point(volume.left() + volume.size.width * fraction, volume.top()), cx);
                            assert!((app.preferences.volume - fraction).abs() < 0.001, "volume must use glyph bounds");
                        }
                        app.set_volume(0., cx);
                    }).unwrap();
                    println!("STYLE_LAYOUT_OK: {style:?}/{winamp_theme:?}/{aero_theme:?} {width}x{height}; visible controls, seek/volume at 0/25/50/75/95%, paused playback preserved");
                }
                this.update_in(cx, |app, window, cx| { window.resize(size(px(960.), px(640.))); app.preferences.queue_visible = false; app.home_open = true; app.settings_open = false; cx.notify(); }).unwrap();
                cx.background_executor().timer(Duration::from_millis(250)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                this.update(cx, |app, cx| { app.home_open = false; app.now_playing_open = true; cx.notify(); }).unwrap();
                cx.background_executor().timer(Duration::from_millis(250)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                this.update(cx, |app, cx| { app.now_playing_open = false; app.settings_open = true; cx.notify(); }).unwrap();
                for category in [settings::SettingsCategory::Customization, settings::SettingsCategory::Audio,
                    settings::SettingsCategory::Language, settings::SettingsCategory::Performance,
                    settings::SettingsCategory::Storage, settings::SettingsCategory::Statistics,
                    settings::SettingsCategory::Integrations, settings::SettingsCategory::Synchronization,
                    settings::SettingsCategory::ConnectedDevices, settings::SettingsCategory::Ignoring,
                    settings::SettingsCategory::Updates] {
                    this.update(cx, |app, cx| { app.settings_category = category; cx.notify(); }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(150)).await;
                    cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                }
                for tab in [settings::CustomizationCategory::Themes, settings::CustomizationCategory::Backgrounds,
                    settings::CustomizationCategory::Pets, settings::CustomizationCategory::Cursor] {
                    this.update(cx, |app, cx| { app.settings_category = settings::SettingsCategory::Customization; app.customization_category = tab; cx.notify(); }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(150)).await;
                    cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                }
                if style == VisualStyle::Terminal {
                    for (background, accent) in [(0x101522, 0xffba66), (0xf8eee0, 0x603090)] {
                        this.update(cx, |app, cx| {
                            app.customization_category = settings::CustomizationCategory::Themes;
                            app.set_terminal_color(0, rgb(background).into(), cx);
                            app.set_terminal_color(1, rgb(accent).into(), cx);
                            assert_eq!(app.colors().bg, background);
                            assert_eq!(app.colors().accent, accent);
                            app.save_preferences(); app.preferences_writer.flush_and_wait();
                            assert_eq!(Preferences::load(&app.data_directory).terminal_colors, app.preferences.terminal_colors);
                        }).unwrap();
                        cx.background_executor().timer(Duration::from_millis(200)).await;
                        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                    }
                    this.update(cx, |app, cx| {
                        let before = app.preferences.terminal_colors;
                        app.terminal_color_inputs[1].update(cx, |input, _| input.set_value("invalid"));
                        app.apply_terminal_hex(1, cx);
                        assert!(app.terminal_color_error.is_some()); assert_eq!(app.preferences.terminal_colors, before);
                        let defaults = shard::theme::TerminalColors::default();
                        app.set_terminal_color(0, rgb(defaults.background).into(), cx);
                        app.set_terminal_color(1, rgb(defaults.accent).into(), cx);
                        app.save_preferences();
                    }).unwrap();
                }
                this.update_in(cx, |app, window, cx| {
                    app.open_modal(Modal::Import, window, cx);
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(200)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                this.update_in(cx, |app, window, cx| { app.dismiss(&Dismiss, window, cx); app.settings_open = false; app.preferences.queue_visible = true; cx.notify(); }).unwrap();
                cx.background_executor().timer(Duration::from_millis(250)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                let renders = this.read_with(cx, |app, _| app.library_renders).unwrap();
                cx.background_executor().timer(Duration::from_millis(600)).await;
                this.read_with(cx, |app, _| { assert_eq!(renders, app.library_renders, "display animation invalidated library"); assert_eq!(app.player.state().track_id, playing); }).unwrap();
                #[cfg(debug_assertions)]
                {
                    this.update(cx, show_search_fixture).unwrap();
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                    this.update(cx, |app, cx| { app.set_search_mode(false, cx); cx.notify(); }).unwrap();
                }
                println!("STYLE_PAGES_OK: {style:?}/{winamp_theme:?}/{aero_theme:?}; 11 settings categories, 4 customization tabs, import dialog, queue; display animation isolated");
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }


    pub fn check_selection(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            let (tracks, total, root) = this.update(cx, |app, cx| {
                app.home_open = false;
                app.settings_open = false;
                let tracks = app.tracks.iter().take(2).cloned().collect::<Vec<_>>();
                assert_eq!(tracks.len(), 2);
                for track in &tracks { app.select_track(track.id, cx); }
                app.select_track(tracks[0].id, cx);
                assert_eq!(app.selected_tracks().len(), 2, "selection duplicated a track");
                (tracks, app.tracks.len(), app.data_directory.clone())
            }).unwrap();
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                for (width, height) in [(1380., 820.), (1120., 760.), (1100., 640.), (960., 640.), (760., 520.)] {
                    for queue in [false, true] {
                        this.update_in(cx, |app, window, cx| {
                            window.resize(size(px(width), px(height)));
                            app.set_visual_style(style, window, cx);
                            app.preferences.queue_visible = queue;
                            cx.notify();
                        }).unwrap();
                        cx.background_executor().timer(Duration::from_millis(350)).await;
                        this.read_with(cx, |app, cx| {
                            let panel = app.selection.bounds.expect("selection panel was not rendered");
                            assert!(panel.left() >= px(0.) && panel.right() <= px(width + 1.), "{style:?}/{width}/queue={queue}: selection overflow: {panel:?}");
                            assert!((panel.right() - px(width)).abs() < px(2.), "selection must be the rightmost panel");
                            assert_eq!(app.selected_tracks().len(), 2, "resize lost selection");
                            let progress = app.progress.read(cx).bounds.expect("progress was not rendered");
                            assert!(progress.left() >= px(0.) && progress.right() <= px(width + 1.) && progress.bottom() <= px(height + 1.), "progress overflow: {progress:?}");
                            #[cfg(debug_assertions)]
                            if width >= 1100. {
                                let play = app.transport_play_bounds.expect("Play was not rendered");
                                let center = play.left() + play.size.width / 2.;
                                assert!((center - px(width / 2.)).abs() <= px(1.), "{style:?}/{width}/queue={queue}: Play is off center: {play:?}");
                                let volume = app.slider_bounds[0].expect("volume was not rendered");
                                assert!(volume.left() >= px(0.) && volume.right() <= px(width + 1.), "volume overflow: {volume:?}");
                            }
                        }).unwrap();
                        println!("SELECTION_LAYOUT_OK: {style:?} {width}x{height}, queue={queue}");
                    }
                }
            }
            // The same selection survives filtering, navigation and a background refresh.
            this.update(cx, |app, cx| {
                app.search.update(cx, |input, cx| { input.set_value("no matching track"); cx.notify(); });
                app.selected_playlist = app.playlists.iter().find(|p| p.id > 0).map(|p| p.id);
                app.refresh(cx);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            this.update_in(cx, |app, window, cx| {
                assert_eq!(app.selected_tracks().iter().map(|t| t.id).collect::<Vec<_>>(), tracks.iter().map(|t| t.id).collect::<Vec<_>>());
                app.open_modal(Modal::CreateSelectionPlaylist(tracks.clone()), window, cx);
                app.input.update(cx, |input, cx| { input.set_value("Selection smoke"); cx.notify(); });
                app.submit(&Submit, window, cx);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading).unwrap() { break; }
            }
            let playlist = this.update(cx, |app, cx| {
                assert!(app.error.is_none(), "{:?}", app.error);
                let playlist = app.playlists.iter().find(|p| p.name == "Selection smoke").unwrap().id;
                assert_eq!(app.playlists.iter().find(|p| p.id == playlist).unwrap().track_count, 2);
                app.add_selection_to_playlist(tracks.clone(), Some(playlist), cx);
                playlist
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading).unwrap() { break; }
            }
            this.update(cx, |app, cx| {
                assert_eq!(app.playlists.iter().find(|p| p.id == playlist).unwrap().track_count, 2, "duplicate add changed membership");
                app.player.set_monitoring(false);
                let track = &app.tracks[2];
                app.player.start(vec![PlaybackTrack { id: track.id, path: app.data_directory.join(&track.file_path) }], track.id);
                app.enqueue_selection(tracks.clone(), cx);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading && tracks.iter().all(|t| app.player.state().queue.contains(t.id))).unwrap() { break; }
            }
            this.update(cx, |app, cx| {
                assert!(tracks.iter().all(|t| app.player.state().queue.contains(t.id)), "enqueue lost selected tracks");
                assert_eq!(app.player.state().queue.upcoming(), tracks.iter().map(|t| t.id).collect::<Vec<_>>());
                app.remove_selection_from_playlist(tracks.clone(), playlist, cx);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading).unwrap() { break; }
            }
            this.update_in(cx, |app, window, cx| {
                assert_eq!(app.tracks.len(), total, "removing membership deleted library tracks");
                assert_eq!(app.playlists.iter().find(|p| p.id == playlist).unwrap().track_count, 0);
                for track in &tracks { assert!(root.join(&track.file_path).is_file()); app.select_track(track.id, cx); }
                app.open_modal(Modal::DeleteSelection(tracks.clone()), window, cx);
                app.dismiss(&Dismiss, window, cx);
                assert_eq!(app.selected_tracks().len(), 2, "cancel deleted selection");
            }).unwrap();
            // Force a real SQLite failure on the second deletion. Its staged file
            // must be restored and the track must remain selected for retry.
            let fail_id = tracks[1].id;
            let db_root = root.clone();
            cx.background_executor().spawn(async move {
                let connection = rusqlite::Connection::open(db_root.join("library.sqlite3")).unwrap();
                connection.busy_timeout(Duration::from_secs(5)).unwrap();
                connection.execute_batch(&format!("CREATE TRIGGER selection_delete_failure BEFORE DELETE ON tracks WHEN OLD.id={fail_id} BEGIN SELECT RAISE(ABORT, 'selection fixture failure'); END;")).unwrap();
            }).await;
            this.update(cx, |app, cx| app.delete_selection(tracks.clone(), cx)).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading).unwrap() { break; }
            }
            this.read_with(cx, |app, _| {
                assert_eq!(app.tracks.len(), total - 1);
                assert!(!root.join(&tracks[0].file_path).exists());
                assert!(root.join(&tracks[1].file_path).is_file(), "failed deletion did not restore audio");
                assert_eq!(app.selected_tracks().iter().map(|t| t.id).collect::<Vec<_>>(), [fail_id]);
                assert!(app.error.as_ref().unwrap().contains("selection fixture failure"));
                assert!(!app.player.state().queue.contains(tracks[0].id));
            }).unwrap();
            this.update_in(cx, |app, window, cx| {
                app.dismiss(&Dismiss, window, cx);
                assert!(!app.selection.active, "Escape must exit selection mode");
                app.player.stop();
            }).unwrap();
            println!("SELECTION_ACTIONS_OK: selection persistence, create/add/duplicate handling, queue order, playlist removal, cancellation, partial deletion and audio rollback");
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn check_batch_metadata(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            this.update_in(cx, |app, window, cx| {
                app.home_open = false;
                app.settings_open = false;
                app.selected_playlist = app.playlists.iter().filter(|p| p.id > 0)
                    .max_by_key(|p| p.track_count).map(|p| p.id);
                app.refresh(cx);
                window.focus(&app.focus);
            }).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            cx.update(|window, cx| {
                window.dispatch_keystroke(Keystroke::parse("ctrl-a").unwrap(), cx);
            }).unwrap();
            let tracks = this.update_in(cx, |app, window, cx| {
                assert_eq!(app.selected_tracks().iter().map(|t| t.id).collect::<Vec<_>>(),
                    app.visible_tracks.iter().map(|t| t.id).collect::<Vec<_>>(), "Ctrl+A did not select the playlist in order");
                let tracks = app.selected_tracks().into_iter().take(2).collect::<Vec<_>>();
                assert_eq!(tracks.len(), 2);
                app.selection.clear();
                for track in &tracks { app.select_track(track.id, cx); }
                app.open_modal(Modal::EditSelection(tracks.clone()), window, cx);
                let editor = app.batch_metadata.as_mut().unwrap();
                editor.artist_enabled = true;
                editor.mode = batch_metadata::TitleMode::Replace;
                editor.artist.update(cx, |input, cx| { input.set_value("найтивыход"); cx.notify(); });
                editor.find.update(cx, |input, cx| { input.set_value(" · "); cx.notify(); });
                window.focus(&editor.artist.focus_handle(cx));
                cx.notify();
                tracks
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(150)).await;
            cx.update(|window, cx| {
                window.dispatch_keystroke(Keystroke::parse("ctrl-a").unwrap(), cx);
                window.dispatch_keystroke(Keystroke::parse("x").unwrap(), cx);
            }).unwrap();
            this.update(cx, |app, cx| {
                let editor = app.batch_metadata.as_ref().unwrap();
                assert_eq!(editor.artist.read(cx).value(), "x", "Ctrl+A no longer selects text in the artist field");
                assert_eq!(app.selected_tracks().len(), 2, "Ctrl+A in a text field changed the track selection");
                editor.artist.update(cx, |input, cx| { input.set_value("найтивыход"); cx.notify(); });
            }).unwrap();
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                this.update_in(cx, |app, window, cx| {
                    app.set_visual_style(style, window, cx);
                    window.resize(size(px(960.), px(640.)));
                    cx.notify();
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(150)).await;
                this.read_with(cx, |app, cx| {
                    let edit = app.batch_metadata.as_ref().unwrap().edit(cx);
                    for track in &tracks {
                        let (title, artist) = edit.apply(&track.title, &track.artist).unwrap();
                        assert_eq!(title, track.title.replace(" · ", ""));
                        assert_eq!(artist, "найтивыход");
                    }
                }).unwrap();
            }
            this.update_in(cx, |app, window, cx| app.submit(&Submit, window, cx)).unwrap();
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(25)).await;
                if this.read_with(cx, |app, _| app.busy.is_none() && !app.library_loading).unwrap() { break; }
            }
            this.read_with(cx, |app, _| {
                assert!(app.error.is_none(), "{:?}", app.error);
                assert!(app.modal.is_none());
                assert_eq!(app.selected_tracks().len(), 2);
                for old in &tracks {
                    let track = app.tracks.iter().find(|t| t.id == old.id).unwrap();
                    assert_eq!(track.title, old.title.replace(" · ", ""));
                    assert_eq!(track.artist, "найтивыход");
                    assert_eq!(track.file_path, old.file_path);
                }
                for track in app.tracks.iter().filter(|track| !tracks.iter().any(|old| old.id == track.id)) {
                    assert_eq!(track.artist, "Исполнитель / Artist", "an unselected track was edited");
                }
            }).unwrap();
            println!("BATCH_METADATA_OK: playlist Ctrl+A, text Ctrl+A, both styles, preview and atomic save; unselected tracks unchanged");
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn show_selection(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            this.update(cx, |app, cx| {
                app.home_open = false;
                app.preferences.queue_visible = true;
                let tracks = app.tracks.iter().take(6).cloned().collect::<Vec<_>>();
                for track in tracks.iter().take(3) { app.select_track(track.id, cx); }
                app.player.start(tracks.iter().map(|t| PlaybackTrack {
                    id: t.id, path: app.data_directory.join(&t.file_path),
                }).collect(), tracks[0].id);
                app.player.toggle();
                cx.notify();
            }).unwrap();
        }).detach();
    }

    pub fn check_repeat_progress(app: &mut MusicApp, window: &mut Window, cx: &mut Context<MusicApp>) {
        let updates = Rc::new(std::cell::Cell::new(0u64));
        let observed = updates.clone();
        cx.observe(&app.progress, move |_, _, _| {
            observed.set(observed.get() + 1);
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                for repeat in [RepeatMode::One, RepeatMode::All] {
                  for (width, height, pet, expanded) in [
                    (1380., 820., shard::pets::ProgressPet::None, false),
                    (1380., 820., shard::pets::ProgressPet::Bird, false),
                    (480., 320., shard::pets::ProgressPet::None, false),
                    (1380., 820., shard::pets::ProgressPet::None, true),
                  ] {
                    let player = this.update_in(cx, |app, window, cx| {
                        window.activate_window();
                        window.resize(size(px(width), px(height)));
                        app.set_visual_style(style, window, cx);
                        app.preferences.progress_pet = pet;
                        app.now_playing_open = expanded;
                        let track = &app.tracks[0];
                        app.player.set_repeat(repeat);
                        app.player.start(vec![PlaybackTrack {
                            id: track.id,
                            path: app.data_directory.join(&track.file_path),
                        }], track.id);
                        cx.notify();
                        app.player.clone()
                    }).unwrap();
                    for _ in 0..100 {
                        cx.background_executor().timer(Duration::from_millis(50)).await;
                        if player.progress().2 >= 200 { break; }
                    }
                    let state = player.state();
                    assert!(state.error.is_none(), "Playback error: {:?}", state.error);
                    let duration = state.duration_ms.expect("fixture must have a duration");
                    assert!(duration >= 1500, "repeat fixture must last at least 1.5 seconds");
                    let near_end = duration - 500;
                    for pass in 1..=2 {
                        if pass == 1 && duration <= 3000 {
                            for _ in 0..100 {
                                cx.background_executor().timer(Duration::from_millis(25)).await;
                                if player.progress().2 >= near_end { break; }
                            }
                        } else {
                            player.seek(near_end);
                        }
                        let mut restarted = false;
                        for _ in 0..100 {
                            cx.background_executor().timer(Duration::from_millis(50)).await;
                            let position = player.progress().2;
                            if position < 1000 {
                                restarted = true;
                                break;
                            }
                        }
                        assert!(restarted, "{style:?}/{repeat:?}: track did not repeat");
                        cx.background_executor().timer(Duration::from_millis(300)).await;
                        let before = player.progress().2;
                        let notifications = updates.get();
                        cx.background_executor().timer(Duration::from_millis(800)).await;
                        let after = player.progress().2;
                        assert!(after > before + 400, "{style:?}/{repeat:?}: position froze after repeat {pass}: {before} -> {after}");
                        assert!(updates.get() > notifications + 1, "{style:?}/{repeat:?}: progress stopped updating after repeat {pass}: engine {before} -> {after}");
                        this.read_with(cx, |app, cx| {
                            let progress = app.progress.read(cx);
                            assert!(progress.bounds.is_some(), "progress must remain visible");
                            #[cfg(debug_assertions)]
                            assert!(progress.rendered_position.abs_diff(after) < 350,
                                "{style:?}/{repeat:?}/{width}/{pet:?}/{expanded}: display froze after repeat {pass}: engine={after}, display={}", progress.rendered_position);
                        }).unwrap();
                        println!("REPEAT_PROGRESS_CHECK_OK: {style:?}/{repeat:?}/{width}/{pet:?}/expanded={expanded}, pass {pass}, position {before} -> {after}, updates {}", updates.get() - notifications);
                    }
                    player.stop();
                  }
                }
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn check_responsive(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading && app.thumbnail_cancel.is_none()).unwrap() { break; }
            }
            let playing = this.update(cx, |app, cx| {
                let track = &app.tracks[0];
                app.player.start(app.tracks.iter().take(6).map(|track| PlaybackTrack {
                    id: track.id, path: app.data_directory.join(&track.file_path),
                }).collect(), track.id);
                app.player.toggle();
                app.player.flush_and_wait();
                app.preferences.queue_visible = true;
                show_styles(app);
                cx.notify();
                app.player.state().track_id
            }).unwrap();
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                for (width, height) in [
                    (1380., 820.), (760., 520.), (640., 360.), (639., 360.),
                    (640., 359.), (480., 320.), (340., 240.), (1120., 760.),
                    (340., 240.), (1380., 820.),
                ] {
                    this.update_in(cx, |app, window, cx| {
                        window.resize(size(px(width), px(height)));
                        app.set_visual_style(style, window, cx);
                        cx.notify();
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(500)).await;
                    this.update_in(cx, |app, window, cx| {
                        let viewport = window.viewport_size();
                        let bar = app.progress.read(cx).bounds.expect("progress remains visible");
                        assert!(bar.left() >= px(0.) && bar.right() <= viewport.width, "{style:?}: horizontal overflow at {width}x{height}: {bar:?}");
                        assert!(bar.top() >= px(40.) && bar.bottom() <= viewport.height, "{style:?}: vertical overflow at {width}x{height}: {bar:?}");
                        assert_eq!(app.player.state().track_id, playing, "resizing changed playback");
                        assert!(app.preferences.queue_visible, "resizing lost queue preference");
                        #[cfg(debug_assertions)]
                        {
                            let play = app.transport_play_bounds.expect("Play remains visible");
                            assert!(play.left() >= px(0.) && play.right() <= viewport.width
                                && play.top() >= px(40.) && play.bottom() <= viewport.height,
                                "{style:?}: Play overflow at {width}x{height}: {play:?}");
                            if mini_player::is_mini(viewport) {
                                assert!((play.left() + play.size.width / 2. - viewport.width / 2.).abs() <= px(1.), "mini Play moved off center");
                            }
                        }
                        if width < 640. || height < 360. {
                            assert!(mini_player::is_mini(viewport));
                            assert!(app.progress.read(cx).frames.is_empty(), "mini player retained pet animation");
                        }
                    }).unwrap();
                    println!("RESPONSIVE_CHECK_OK: {style:?} {width}x{height}, progress visible, playback/queue preserved");
                }
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    /// Exercise navigation while transitions are in flight, then verify they stop
    /// invalidating the cached library and preserve scroll on ordinary refreshes.
    pub fn check_navigation(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading && app.thumbnail_cancel.is_none()).unwrap() { break; }
            }
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                let ids = this.update_in(cx, |app, window, cx| {
                    window.activate_window();
                    app.set_visual_style(style, window, cx);
                    app.home_open = false;
                    app.settings_open = false;
                    let ids: Vec<_> = app.playlists.iter().filter(|p| p.track_count > 0).map(|p| p.id).take(2).collect();
                    assert_eq!(ids.len(), 2);
                    app.selected_playlist = Some(ids[0]);
                    app.refresh(cx);
                    ids
                }).unwrap();
                for _ in 0..200 {
                    cx.background_executor().timer(Duration::from_millis(50)).await;
                    if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
                }
                cx.background_executor().timer(Duration::from_millis(300)).await;
                let top = this.update(cx, |app, cx| {
                    app.collection_list.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(0.) });
                    cx.notify();
                    app.collection_list.logical_scroll_top()
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(300)).await;
                this.update(cx, |_, cx| cx.notify()).unwrap();
                cx.background_executor().timer(Duration::from_millis(100)).await;
                this.read_with(cx, |app, _| {
                    let after = app.collection_list.logical_scroll_top();
                    assert_eq!(after.item_ix, top.item_ix, "{style:?}: refresh reset scroll");
                    assert_eq!(after.offset_in_item, top.offset_in_item, "{style:?}: refresh moved scroll");
                }).unwrap();
                for id in [ids[1], ids[0], ids[1]] {
                    this.update(cx, |app, cx| {
                        app.selected_playlist = Some(id);
                        app.refresh(cx);
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(45)).await;
                }
                for category in [settings::SettingsCategory::Audio, settings::SettingsCategory::Performance, settings::SettingsCategory::Customization] {
                    this.update(cx, |app, cx| {
                        app.settings_open = true;
                        app.settings_category = category;
                        cx.notify();
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(45)).await;
                }
                for category in [settings::CustomizationCategory::Backgrounds, settings::CustomizationCategory::Cursor, settings::CustomizationCategory::Themes] {
                    this.update(cx, |app, cx| {
                        app.customization_category = category;
                        cx.notify();
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(45)).await;
                }
                cx.background_executor().timer(Duration::from_millis(600)).await;
                let before = this.read_with(cx, |app, _| app.library_renders).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                this.read_with(cx, |app, _| {
                    assert!(app.library_renders - before <= 2, "{style:?}: navigation animation never settled");
                }).unwrap();
                println!("NAVIGATION_CHECK_OK: {style:?}, rapid playlist/tab switches, scroll retained, animation settled");
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn check_style_switch(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() {
                    break;
                }
            }
            this.update_in(cx, |app, window, cx| {
                app.set_visual_style(VisualStyle::Classic, window, cx);
                app.home_open = true;
                app.settings_open = false;
                assert!(app.active_background().is_some(), "fixture needs a saved custom background");
                let saved_backgrounds = app.backgrounds.clone();
                let saved_theme = app.preferences.theme;
                let track = &app.tracks[0];
                app.player.start(vec![PlaybackTrack {
                    id: track.id,
                    path: app.data_directory.join(&track.file_path),
                }], track.id);
                app.player.toggle();
                app.player.flush_and_wait();
                let playback = app.player.state();
                app.set_visual_style(VisualStyle::Glassmorphism, window, cx);
                let glass = app.colors();
                assert!(app.active_background().is_none());
                for theme in [Theme::Forest, Theme::Onyx, Theme::PickMe, Theme::Cosmic] {
                    app.set_theme(theme, cx);
                    assert_eq!(glass, app.colors());
                }
                app.set_glass_theme(GlassTheme::Minimal, cx);
                let minimal = app.colors();
                app.set_glass_theme(GlassTheme::Frost, cx);
                assert_ne!(minimal, app.colors());
                app.preferences.glass_settings = GlassSettings { blur: 0, transparency: 91, shading: 32, highlights: 7 };
                window.set_background_appearance(app.preferences.window_background_appearance());
                app.refresh_visual_preferences(cx);
                assert_eq!(cx.global::<UiTheme>().palette(), app.colors());
                app.save_preferences();
                app.preferences_writer.flush_and_wait();
                let saved = Preferences::load(&app.data_directory);
                assert_eq!(saved.visual_style, VisualStyle::Glassmorphism);
                assert_eq!(saved.glass_theme, GlassTheme::Frost);
                assert_eq!(saved.glass_settings, app.preferences.glass_settings);
                app.reset_glass_settings(window, cx);
                assert_eq!(app.preferences.glass_settings, GlassSettings::default());
                assert_eq!(app.preferences.glass_theme, GlassTheme::Frost);
                app.preferences_writer.flush_and_wait();
                assert_eq!(Preferences::load(&app.data_directory).glass_settings, GlassSettings::default());
                app.set_theme(saved_theme, cx);
                app.set_visual_style(VisualStyle::Classic, window, cx);
                assert!(app.active_background().is_some());
                assert!(app.backgrounds == saved_backgrounds);
                assert_eq!(app.preferences.theme, saved_theme);
                app.set_visual_style(VisualStyle::Glassmorphism, window, cx);
                assert_eq!(app.preferences.glass_theme, GlassTheme::Frost);
                let after = app.player.state();
                assert_eq!(after.track_id, playback.track_id);
                assert_eq!(after.paused, playback.paused);
                assert_eq!(after.queue.current(), playback.queue.current());
                show_styles(app);
                cx.notify();
            }).unwrap();
            // Exercise each actual render path; a successful model-only switch is insufficient.
            cx.background_executor().timer(Duration::from_millis(350)).await;
            this.update(cx, |app, cx| {
                app.settings_open = false;
                app.home_open = false;
                cx.notify();
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(350)).await;
            this.update_in(cx, |app, window, cx| app.open_modal(Modal::Import, window, cx)).unwrap();
            cx.background_executor().timer(Duration::from_millis(350)).await;
            this.update_in(cx, |app, window, cx| {
                app.modal = None;
                app.toggle_now_playing(window, cx);
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(350)).await;
            this.update_in(cx, |app, window, cx| {
                app.toggle_now_playing(window, cx);
                println!("STYLE_CHECK_OK: independent palettes, glass settings/reset/persistence, background isolation, playback preservation, themes/library/modal/fullscreen rendering");
                cx.quit();
            }).unwrap();
        }).detach();
    }

    /// Exercise real GPUI hit testing/click listeners and then observe native state.
    #[cfg(windows)]
    pub fn check_window_controls(window: &mut Window, cx: &mut Context<MusicApp>) {
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let closed = Arc::new(AtomicUsize::new(0));
        let close_count = closed.clone();
        window.on_window_should_close(cx, move |window, _| {
            close_count.fetch_add(1, Ordering::Relaxed);
            unsafe { ShowWindow(crate::desktop::hwnd(window).unwrap(), SW_HIDE); }
            false
        });
        cx.spawn_in(window, async move |this, cx| {
            let hwnd = cx.update(|window, _| crate::desktop::hwnd(window).unwrap() as usize).unwrap();
            for style in [VisualStyle::Classic, VisualStyle::Glassmorphism] {
                this.update_in(cx, |app, window, cx| app.set_visual_style(style, window, cx)).unwrap();
                cx.background_executor().timer(Duration::from_millis(600)).await;
                let click = |window: &mut Window, cx: &mut App, index: usize| {
                    // Right-aligned caption controls: close=0, maximize=1, minimize=2.
                    let glass = style == VisualStyle::Glassmorphism;
                    let x = f32::from(window.viewport_size().width)
                        - if glass { 26. + index as f32 * 38. } else { 23. + index as f32 * 46. };
                    let scale = window.scale_factor();
                    let x = (x * scale) as u32;
                    let y = ((if glass { 26. } else { 23. }) * scale) as u32;
                    let position = ((y << 16) | (x & 0xffff)) as isize;
                    let hwnd = crate::desktop::hwnd(window).unwrap();
                    let _ = cx;
                    unsafe {
                        PostMessageW(hwnd, WM_MOUSEMOVE, 0, position);
                        PostMessageW(hwnd, WM_LBUTTONDOWN, 1, position);
                        PostMessageW(hwnd, WM_LBUTTONUP, 0, position);
                    }
                };
                cx.update(|window, cx| click(window, cx, 1)).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                assert_ne!(unsafe { IsZoomed(hwnd as _) }, 0, "{style:?}: maximize click failed");
                cx.update(|window, cx| click(window, cx, 1)).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                assert_eq!(unsafe { IsZoomed(hwnd as _) }, 0, "{style:?}: restore click failed");
                cx.update(|window, cx| click(window, cx, 2)).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                assert_ne!(unsafe { IsIconic(hwnd as _) }, 0, "{style:?}: minimize click failed");
                cx.update(|_, _| unsafe { ShowWindow(hwnd as _, SW_RESTORE); }).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                // F11 goes through the native keyboard route and GPUI action binding.
                for fullscreen in [true, false] {
                    cx.update(|_, _| unsafe {
                        PostMessageW(hwnd as _, WM_KEYDOWN, 0x7a, 0);
                        PostMessageW(hwnd as _, WM_KEYUP, 0x7a, 0);
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(400)).await;
                    cx.update(|window, _| assert_eq!(window.is_fullscreen(), fullscreen,
                        "{style:?}: F11 fullscreen transition failed")).unwrap();
                }
                let before = closed.load(Ordering::Relaxed);
                cx.update(|window, cx| click(window, cx, 0)).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                assert_eq!(closed.load(Ordering::Relaxed), before + 1, "{style:?}: close callback failed");
                assert_eq!(unsafe { IsWindowVisible(hwnd as _) }, 0, "{style:?}: close-to-tray failed");
                cx.update(|_, _| unsafe { ShowWindow(hwnd as _, SW_SHOW); }).unwrap();
                println!("WINDOW_CONTROLS_OK: {style:?} maximize, restore, minimize, F11 fullscreen/exit, close-to-tray");
            }
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }

    pub fn show_ignored(app: &mut MusicApp) {
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Ignoring;
    }

    pub fn show_integrations(app: &mut MusicApp) {
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Integrations;
    }
    pub fn show_search(app: &mut MusicApp, cx: &mut Context<MusicApp>) {
        app.set_search_mode(true, cx);
        app.search.update(cx, |input, cx| { input.set_value("Daft Punk"); cx.notify(); });
        app.submit_online_search(cx);
    }

    #[cfg(debug_assertions)]
    pub fn show_search_fixture(app: &mut MusicApp, cx: &mut Context<MusicApp>) {
        use shard::youtube::search::{ResultKind, SearchResult};
        let items = [ResultKind::Track, ResultKind::Album, ResultKind::Playlist].into_iter().enumerate().map(|(index, kind)| SearchResult {
            id: format!("preview-{index}"), title: ["Around the World", "Discovery", "Evening playlist"][index].into(),
            artist: "Daft Punk".into(), url: "https://www.youtube.com/".into(), thumbnail: None,
            duration_ms: Some(247000), play_count: Some("4900000".into()), kind,
        }).collect();
        app.preview_search_results(items, cx);
    }

    pub fn show_updates(app: &mut MusicApp, available: bool, collapsed: bool) {
        // Keep the fixture stable; manual checks still exercise the real API.
        app.updates.automatic_checks = None;
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Updates;
        app.preferences.sidebar_collapsed = collapsed;
        #[cfg(debug_assertions)]
        if available {
            app.updates.available = Some(shard::updates::AvailableUpdate::preview());
        }
        #[cfg(not(debug_assertions))]
        let _ = available;
    }

    pub fn show_devices(app: &mut MusicApp, code: &str, cx: &mut Context<MusicApp>) {
        app.start_sync(cx);
        app.sync_service.as_ref().unwrap().pair(code).unwrap();
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::ConnectedDevices;
    }

    pub fn show_now_playing(_app: &mut MusicApp, window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if this
                    .read_with(cx, |app, _| {
                        !app.library_loading && app.thumbnail_cancel.is_none()
                    })
                    .unwrap()
                {
                    break;
                }
            }
            this.update_in(cx, |app, window, cx| {
                let queue: Vec<_> = app
                    .tracks
                    .iter()
                    .map(|track| PlaybackTrack {
                        id: track.id,
                        path: app.data_directory.join(&track.file_path),
                    })
                    .collect();
                let selected = queue[0].id;
                app.player.start(queue, selected);
                app.player.set_repeat(RepeatMode::All);
                app.preferences.progress_pet = shard::pets::ProgressPet::Bird;
                app.preferences.refresh_inactive = true;
                app.toggle_now_playing(window, cx);
            })
            .unwrap();
        })
        .detach();
    }
    pub fn show_pets(app: &mut MusicApp, frog: bool, pig: bool) {
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Customization;
        app.customization_category = settings::CustomizationCategory::Pets;
        app.preferences.progress_pet = if pig {
            shard::pets::ProgressPet::Pig
        } else if frog {
            shard::pets::ProgressPet::Frog
        } else {
            shard::pets::ProgressPet::Bird
        };
        app.preferences.refresh_inactive = true;
    }
    pub fn show_sleeping_girl(app: &mut MusicApp) {
        app.preferences.progress_pet = shard::pets::ProgressPet::SleepingGirl;
        app.preferences.refresh_inactive = true;
        app.home_open = false;
    }
    pub fn check_sleeping_girl(window: &mut Window, cx: &mut Context<MusicApp>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading).unwrap() { break; }
            }
            for (width, height) in [(1380., 820.), (960., 640.), (640., 360.), (480., 320.), (340., 240.)] {
                this.update_in(cx, |app, window, cx| {
                    app.preferences.refresh_inactive = true;
                    app.preferences.progress_pet = shard::pets::ProgressPet::SleepingGirl;
                    app.set_visual_style(VisualStyle::FrutigerAero, window, cx);
                    app.home_open = false;
                    app.settings_open = false;
                    window.resize(size(px(width), px(height)));
                    cx.notify();
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(200)).await;
                cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(); }).unwrap();
                this.read_with(cx, |app, cx| {
                    let progress = app.progress.read(cx);
                    assert_eq!(progress.frames.len(), 4, "nnka must reuse four poses at {width}x{height}");
                    assert_eq!(progress.frames.iter().map(|frame| frame.as_bytes(0).unwrap().len()).sum::<usize>(),
                        192 * 1024, "nnka must not allocate duplicate reverse poses");
                    let bounds = progress.bounds.expect("timeline must remain visible");
                    assert!(bounds.left() >= px(0.) && bounds.right() <= px(width) + px(2.)
                        && bounds.top() >= px(0.) && bounds.bottom() <= px(height) + px(2.),
                        "nnka timeline outside viewport {width}x{height}: {bounds:?}");
                    println!("NNKA_SIZE_OK: {width}x{height}, four cached poses (192 KiB), timeline {bounds:?}");
                }).unwrap();
            }
            this.update_in(cx, |app, window, cx| {
                app.preferences.progress_pet = shard::pets::ProgressPet::None;
                app.configure_progress(window, cx);
                assert!(app.progress.read(cx).frames.is_empty(), "nnka must switch off");
                app.preferences.progress_pet = shard::pets::ProgressPet::SleepingGirl;
                app.set_visual_style(VisualStyle::Classic, window, cx);
                app.configure_progress(window, cx);
                assert!(app.progress.read(cx).frames.is_empty(), "nnka must be Webcore-exclusive");
                println!("NNKA_CHECK_OK: responsive, mini player, off switch, exclusive style");
            }).unwrap();
            cx.update(|_, cx| cx.quit()).unwrap();
        }).detach();
    }
    pub fn choose_variant(app: &mut MusicApp, variant: shard::pets::PetColor) {
        app.preferences.cat_color = shard::pets::ProgressPet::Cat.normalize_color(variant);
        app.preferences.frog_variant = variant;
    }
    pub fn show_cursor(app: &mut MusicApp) {
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Customization;
        app.customization_category = settings::CustomizationCategory::Cursor;
        app.preferences.cursor_pet = shard::pets::CursorPet::Kitten;
    }
    pub fn visual_check(
        app: &mut MusicApp,
        fullscreen: bool,
        frog: bool,
        pig: bool,
        cursor_check: bool,
        window: &mut Window,
        cx: &mut Context<MusicApp>,
    ) {
        app.preferences.progress_pet = if pig {
            shard::pets::ProgressPet::Pig
        } else if frog {
            shard::pets::ProgressPet::Frog
        } else {
            shard::pets::ProgressPet::Cat
        };
        app.preferences.refresh_inactive = true;
        app.home_open = false;
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.read_with(cx, |app, _| !app.library_loading && app.thumbnail_cancel.is_none()).unwrap() { break; }
            }
            let expected_background = this.update_in(cx, |app, window, cx| {
                assert!(!app.tracks.is_empty());
                let track = &app.tracks[0];
                app.player.start(vec![PlaybackTrack { id: track.id, path: app.data_directory.join(&track.file_path) }], track.id);
                let background = app.active_background().cloned();
                if fullscreen { app.toggle_now_playing(window, cx); }
                cx.notify();
                background
            }).unwrap();
            // Image loading and entry transitions may outlive metadata loading
            // on a busy machine. Measure steady playback after those settle.
            let mut previous = None;
            let mut quiet = 0;
            for _ in 0..40 {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let count = this.read_with(cx, |app, _| app.library_renders).unwrap();
                quiet = if previous == Some(count) { quiet + 1 } else { 0 };
                previous = Some(count);
                if quiet >= 2 { break; }
            }
            assert!(quiet >= 2, "Library redraws never settled after startup");
            if cursor_check {
                this.update_in(cx, |app, window, cx| {
                    window.activate_window();
                    app.preferences.cursor_pet = shard::pets::CursorPet::Kitten;
                    app.cursor_companion.update(cx, |view, cx| view.configure(app.preferences.cursor_pet, app.preferences.cursor_pet_speed, window, cx));
                    cx.notify();
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(400)).await;
                this.update_in(cx, |app, window, cx| app.cursor_companion.update(cx, |view, cx| view.follow(point(px(100.), px(100.)), window, cx))).unwrap();
                let cadence_before = this.read_with(cx, |app, cx| app.cursor_companion.read(cx).diagnostics().1).unwrap();
                let cadence_started = Instant::now();
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let cadence_after = this.read_with(cx, |app, cx| app.cursor_companion.read(cx).diagnostics().1).unwrap();
                println!("Cursor movement cadence: {:.1} updates/s", (cadence_after - cadence_before) as f32 / cadence_started.elapsed().as_secs_f32());
            }
            let before = this.read_with(cx, |app, _| app.library_renders).unwrap();
            cx.background_executor().timer(Duration::from_secs(if cursor_check { 4 } else { 2 })).await;
            this.update_in(cx, |app, window, cx| {
                let delta = app.library_renders - before;
                println!("Library rendered {delta} times during pet animation");
                assert!(delta <= 2, "Animation invalidates the library body");
                let progress = app.progress.read(cx);
                let pet = app.preferences.active_progress_pet();
                assert_eq!(progress.frames.len(), pet.frame_count());
                let sprite_bytes: usize = progress.frames.iter().map(|frame| frame.as_bytes(0).unwrap().len()).sum();
                let (width, height) = pet.display_size();
                assert_eq!(sprite_bytes, width as usize * height as usize * 4 * pet.frame_count(),
                    "Selected pet must use bounded, cached display frames");
                assert!(progress.bounds.is_some(), "Progress must have visible bounds");
                println!("Progress bounds: {:?}", progress.bounds);
                if cursor_check {
                    let (moving, ticks, bytes) = app.cursor_companion.read(cx).diagnostics();
                    assert!(ticks > 5, "Cursor companion did not animate in the active window");
                    assert!(!moving, "Cursor companion did not settle beside its target");
                    assert_eq!(bytes, 216 * 1024);
                    println!("Cursor companion settled after {ticks} ticks, using {bytes} bytes");
                }
                if fullscreen {
                    assert!(window.is_fullscreen());
                    assert_eq!(app.active_background(), expected_background.as_ref(), "Fullscreen replaced the active background");
                    if expected_background.as_ref().is_some_and(|b| b.is_animated()) {
                        let frames = app.background_animation.displayed_frames(cx);
                        assert!(frames > 5, "Animated background stopped in fullscreen");
                        println!("Fullscreen background displayed {frames} animated frames");
                    }
                    app.toggle_now_playing(window, cx);
                    assert!(!app.now_playing_open);
                }
                app.preferences.progress_pet = shard::pets::ProgressPet::None;
                cx.notify();
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(500)).await;
            this.update_in(cx, |app, window, cx| {
                if fullscreen {
                    assert!(!window.is_fullscreen(), "Fullscreen exit did not complete");
                    // Missing artwork must not affect the chosen app background.
                    let path = shard::artwork::track_path(&app.data_directory, &app.tracks[0]);
                    app.preview_paths.remove(&path);
                    app.toggle_now_playing(window, cx);
                    assert_eq!(app.active_background(), expected_background.as_ref());
                }
                app.preferences.progress_pet = shard::pets::ProgressPet::None;
                cx.notify();
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let bounds = this.read_with(cx, |app, cx| app.progress.read(cx).bounds).unwrap();
            this.update_in(cx, |app, _, cx| { app.preferences.progress_pet = shard::pets::ProgressPet::Bird; cx.notify(); }).unwrap();
            cx.background_executor().timer(Duration::from_millis(500)).await;
            this.read_with(cx, |app, cx| {
                assert_eq!(bounds, app.progress.read(cx).bounds, "Pet selection moved the progress bar");
                println!("Visual regression passed: cached library, bounded sprites, fixed control geometry, fullscreen and missing artwork");
            }).unwrap();
            if cursor_check {
                // Layout changes can deliver the real pointer position after the
                // synthetic target above. Wait for that final chase to settle.
                let settling = Instant::now();
                loop {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    let moving = this.read_with(cx, |app, cx| app.cursor_companion.read(cx).diagnostics().0).unwrap();
                    if !moving { break; }
                    assert!(settling.elapsed() < Duration::from_secs(5), "Cursor companion never settled");
                }
                let idle_ticks = this.read_with(cx, |app, cx| app.cursor_companion.read(cx).diagnostics().1).unwrap();
                cx.background_executor().timer(Duration::from_millis(300)).await;
                this.read_with(cx, |app, cx| {
                    assert_eq!(idle_ticks, app.cursor_companion.read(cx).diagnostics().1, "Idle companion keeps ticking");
                }).unwrap();
                this.update_in(cx, |app, window, cx| {
                    let bounds = app.progress.read(cx).bounds.unwrap();
                    let click = point(bounds.center().x + px(20.), bounds.center().y);
                    app.player.toggle();
                    app.preferences.cursor_pet = shard::pets::CursorPet::Frog;
                    app.cursor_companion.update(cx, |view, cx| {
                        view.configure(app.preferences.cursor_pet, app.preferences.cursor_pet_speed, window, cx);
                        view.follow(point(click.x - px(26.), click.y - px(24.)), window, cx);
                    });
                    cx.notify();
                }).unwrap();
                cx.background_executor().timer(Duration::from_secs(4)).await;
                this.read_with(cx, |app, cx| {
                    let (moving, _, bytes) = app.cursor_companion.read(cx).diagnostics();
                    assert!(!moving);
                    assert_eq!(bytes, 216 * 1024);
                    assert!(app.player.progress().1);
                }).unwrap();
                this.update_in(cx, |app, window, cx| {
                    app.preferences.cursor_pet = shard::pets::CursorPet::None;
                    app.cursor_companion.update(cx, |view, cx| view.configure(app.preferences.cursor_pet, app.preferences.cursor_pet_speed, window, cx));
                    assert_eq!(app.cursor_companion.read(cx).diagnostics().2, 0);
                    println!("Cursor regression passed: both animals, idle sleep, released disabled frames");
                }).unwrap();
            }
            let _ = cx.update(|_, cx| cx.quit());
        }).detach();
    }

    pub fn show_statistics(app: &mut MusicApp, review: bool, cx: &mut Context<MusicApp>) {
        app.open_statistics(None, cx);
        app.statistics_review_open = review;
    }

    pub fn show_holiday(_app: &mut MusicApp, seen: bool, cx: &mut Context<MusicApp>) {
        cx.spawn(async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
                if !this.read_with(cx, |app, _| app.statistics_loading).unwrap() {
                    break;
                }
            }
            this.update(cx, |app, cx| {
                let year = app.statistics_dashboard.review.year;
                app.statistics_dashboard.today = format!("{year}-12-30");
                app.statistics_dashboard.holiday_review_viewed = seen;
                cx.notify();
            })
            .unwrap();
        })
        .detach();
    }

    pub fn show_audio(app: &mut MusicApp) {
        app.home_open = false;
        app.settings_open = true;
        app.settings_category = settings::SettingsCategory::Audio;
        app.player.refresh_output_devices();
    }

    // Regression: old libraries must appear before thumbnail migration finishes,
    // including when one cover is corrupt. Navigation must remain independent.
    pub fn check_startup_artwork(
        app: &mut MusicApp,
        count: usize,
        window: &mut Window,
        cx: &mut Context<MusicApp>,
    ) {
        app.home_open = false;
        app.selected_playlist = None;
        app.refresh(cx);
        cx.spawn_in(window, async move |this, cx| {
            let started = Instant::now();
            loop {
                cx.background_executor().timer(Duration::from_millis(10)).await;
                let ready = this.read_with(cx, |app, _| !app.library_loading).unwrap();
                assert!(started.elapsed() < Duration::from_secs(60), "Library metadata did not load");
                if ready { break; }
            }
            this.update_in(cx, |app, _, cx| {
                assert_eq!(app.tracks.len(), count);
                assert_eq!(app.visible_tracks.len(), count);
                assert!(app.active_background().is_some(), "Background metadata is missing");
                assert!(!app.thumbnail_pending.is_empty(), "Migration finished before the startup check could run");
                println!("Library ready in {:.2}s: {} tracks, background available, {} previews still pending", started.elapsed().as_secs_f64(), app.tracks.len(), app.thumbnail_pending.len());
                app.selected_playlist = app.playlists.iter().find(|p| p.id != shard::favorites::FAVORITES_ID && p.track_count == count as i64).map(|p| p.id);
                assert!(app.selected_playlist.is_some());
                app.refresh(cx);
            }).unwrap();
            loop {
                cx.background_executor().timer(Duration::from_millis(20)).await;
                let ready = this.read_with(cx, |app, _| !app.library_loading).unwrap();
                assert!(started.elapsed() < Duration::from_secs(60), "Navigation did not finish");
                if ready { break; }
            }
            this.read_with(cx, |app, _| {
                assert_eq!(app.visible_tracks.len(), count);
                assert!(app.active_background().is_some());
                println!("Playlist navigation passed during background migration");
            }).unwrap();
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let done = this.read_with(cx, |app, _| app.thumbnail_cancel.is_none()).unwrap();
                assert!(started.elapsed() < Duration::from_secs(60), "Preview migration did not finish");
                if done { break; }
            }
            this.read_with(cx, |app, _| {
                let ready = app.tracks.iter().filter(|track| app.preview_paths.contains(&shard::artwork::track_path(&app.data_directory, track))).count();
                assert_eq!(ready, count - 1, "Valid previews must appear; the corrupt cover must stay a placeholder");
                assert!(app.thumbnail_queue.is_empty() && app.thumbnail_pending.is_empty());
                assert!(app.active_background().is_some());
                println!("Startup artwork regression passed: {ready} previews, one corrupt cover isolated, tracks and background retained");
            }).unwrap();
            let _ = cx.update(|_, cx| cx.quit());
        }).detach();
    }

    // Exercise cache eviction using the real virtual list and temporary artwork.
    pub fn stress_artwork(app: &mut MusicApp, window: &mut Window, cx: &mut Context<MusicApp>) {
        app.home_open = false;
        app.selected_playlist = None;
        app.refresh(cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if this
                    .read_with(cx, |app, _| {
                        !app.library_loading && app.thumbnail_cancel.is_none()
                    })
                    .unwrap_or(true)
                {
                    break;
                }
            }
            let count = this.read_with(cx, |app, _| app.tracks.len()).unwrap_or(0);
            for pass in 0..3 {
                for index in (0..count).step_by(6) {
                    let _ = this.update_in(cx, |app, _, cx| {
                        app.collection_list.scroll_to(ListOffset {
                            item_ix: index + 1,
                            offset_in_item: px(0.),
                        });
                        cx.notify();
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                }
                let _ = this.update_in(cx, |app, window, cx| {
                    app.images
                        .update(cx, |cache, cx| cache.begin_frame(window, cx));
                    let (images, bytes) = app.images.update(cx, |cache, _| cache.diagnostics());
                    println!(
                        "Artwork pass {}: {images} cached images, {:.2} MiB decoded",
                        pass + 1,
                        bytes as f64 / 1048576.
                    );
                    assert!(
                        images <= 96 && bytes <= 32 * 1024 * 1024,
                        "Artwork cache exceeded its budget"
                    );
                });
            }
            println!("Artwork cache stress passed");
            let _ = cx.update(|_, cx| cx.quit());
        })
        .detach();
    }

    // Exercise real duplicate review against a second temporary library.
    pub fn prepare_sync(
        app: &mut MusicApp,
        peer_code: &str,
        window: &mut Window,
        cx: &mut Context<MusicApp>,
    ) -> anyhow::Result<()> {
        app.start_sync(cx);
        app.sync_service
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Preview synchronization did not start"))?
            .pair(peer_code)?;
        app.request_sync(shard::sync::SyncSelection::Library, window, cx);
        Ok(())
    }

    // Deterministic UI fixture; uses the same worker, progress channel and cancellation
    // path as an import, without network access or changes to the user's library.
    pub fn simulate_download(app: &mut MusicApp, cx: &mut Context<MusicApp>) {
        app.launch_download(
            "https://youtube.com/watch?v=preview".into(),
            |_, _, cancel, sender, _| {
                for completed in 0..12 {
                    sender.send(YoutubeProgress {
                        completed,
                        total: 12,
                        current_title: Some(format!("Тестовый трек {}", completed + 1)),
                    })?;
                    for _ in 0..100 {
                        if cancel.load(Ordering::Relaxed) {
                            return Ok(shard::youtube::YoutubeDownloadReport {
                                cancelled: true,
                                ..Default::default()
                            });
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
                Ok(shard::youtube::YoutubeDownloadReport::default())
            },
            cx,
        );
    }

    // Exercise the real review channel and shared dialog without contacting a music service.
    pub fn simulate_download_duplicates(app: &mut MusicApp, cx: &mut Context<MusicApp>) {
        app.launch_download(
            "https://youtube.com/playlist?list=preview".into(),
            |_, _, cancel, _, requests| {
                let (response, receiver) = mpsc::channel();
                requests.send(duplicates::DuplicateRequest {
                    download: true,
                    response,
                    tracks: [
                        shard::sync::DuplicateKind::SameSource,
                        shard::sync::DuplicateKind::SimilarMetadata,
                        shard::sync::DuplicateKind::IdenticalFile,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, kind)| shard::sync::DuplicateTrack {
                        index,
                        kind,
                        title: format!("Тестовый трек {}", index + 1),
                        artist: "Исполнитель / Artist".into(),
                        existing_title: format!("Имеющийся трек {}", index + 1),
                    })
                    .collect(),
                })?;
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(shard::youtube::YoutubeDownloadReport {
                            cancelled: true,
                            ..Default::default()
                        });
                    }
                    match receiver.recv_timeout(Duration::from_millis(200)) {
                        Ok(Some(decisions)) => {
                            return Ok(shard::youtube::YoutubeDownloadReport {
                                total: 3,
                                reused: decisions.iter().filter(|d| !d.copy).count(),
                                ..Default::default()
                            });
                        }
                        Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            return Ok(shard::youtube::YoutubeDownloadReport {
                                cancelled: true,
                                ..Default::default()
                            });
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
            },
            cx,
        );
    }
}

use anyhow::Result;
use gpui::{App, AppContext, Application, Bounds, WindowBounds, WindowOptions, px, size};
use shard::{db::Database, models::NewTrack, preferences::Preferences, repositories::*};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let width: f32 = args.next().unwrap_or("960".into()).parse()?;
    let height: f32 = args.next().unwrap_or("640".into()).parse()?;
    let options: Vec<_> = args.collect();
    let hidden = options.iter().any(|arg| arg == "--hidden");
    let measure_render = options.iter().any(|arg| arg == "--render-timing");
    let show_audio = options.iter().any(|arg| arg == "--audio");
    let diagnostic_dialog = options.iter().any(|arg| arg == "--import" || arg == "--error-log");
    #[cfg(debug_assertions)]
    let exchange_check = options.iter().any(|arg| arg == "--exchange-check");
    #[cfg(debug_assertions)]
    let dialog_check = options.iter().any(|arg| arg == "--dialog-check");
    let show_error_log = options.iter().any(|arg| arg == "--error-log");
    let show_statistics = options.iter().any(|arg| arg == "--statistics");
    let show_review = options.iter().any(|arg| arg == "--year-review");
    let holiday_preview = options.iter().any(|arg| arg == "--holiday-preview");
    let holiday_seen = options.iter().any(|arg| arg == "--holiday-seen");
    let glass = options.iter().any(|arg| arg == "--glass");
    let show_styles = options.iter().any(|arg| arg == "--styles");
    let controls_check = options.iter().any(|arg| arg == "--window-controls-check");
    let style_check = options.iter().any(|arg| arg == "--style-check");
    let navigation_check = options.iter().any(|arg| arg == "--navigation-check");
    let responsive_check = options.iter().any(|arg| arg == "--responsive-check");
    let retro_check = options.iter().any(|arg| arg == "--retro-check");
    let selection_check = options.iter().any(|arg| arg == "--selection-check");
    let batch_metadata_check = options.iter().any(|arg| arg == "--batch-metadata-check");
    #[cfg(debug_assertions)]
    let context_menu_check = options.iter().any(|arg| arg == "--context-menu-check");
    let show_selection = options.iter().any(|arg| arg == "--selection");
    let repeat_progress_check = options.iter().any(|arg| arg == "--repeat-progress-check");
    let repeat_audio = options
        .iter()
        .find_map(|arg| arg.strip_prefix("--repeat-audio="))
        .map(std::path::PathBuf::from);
    let show_now_playing = options.iter().any(|arg| arg == "--now-playing");
    let show_pets = options.iter().any(|arg| arg == "--pets");
    let show_frog = options.iter().any(|arg| arg == "--frog");
    let show_pig = options.iter().any(|arg| arg == "--pig");
    let show_sleeping_girl = options.iter().any(|arg| arg == "--sleeping-girl");
    let sleeping_girl_check = options.iter().any(|arg| arg == "--sleeping-girl-check");
    let listening = options.iter().any(|arg| arg == "--headphones");
    let grooving = options.iter().any(|arg| arg == "--grooving");
    let melancholy = options.iter().any(|arg| arg == "--melancholy");
    let show_cursor = options.iter().any(|arg| arg == "--cursor");
    let cursor_check = options.iter().any(|arg| arg == "--cursor-check");
    let visual_check = options.iter().any(|arg| arg == "--visual-check");
    let fullscreen_check = options.iter().any(|arg| arg == "--fullscreen-check");
    let background_source = options
        .iter()
        .find_map(|arg| arg.strip_prefix("--background="))
        .map(std::path::PathBuf::from);
    let show_ignored = options.iter().any(|arg| arg == "--ignored");
    let show_integrations = options.iter().any(|arg| arg == "--integrations");
    let show_updates = options.iter().any(|arg| arg == "--updates");
    let show_search = options.iter().any(|arg| arg == "--search");
    let show_search_fixture = options.iter().any(|arg| arg == "--search-fixture");
    let available_update = options.iter().any(|arg| arg == "--update-available");
    let collapsed_sidebar = options.iter().any(|arg| arg == "--collapsed");
    let show_devices = options.iter().any(|arg| arg == "--devices");
    let simulate_download = options.iter().any(|arg| arg == "--download");
    let simulate_download_duplicates = options.iter().any(|arg| arg == "--download-duplicates");
    let simulate_sync = options.iter().any(|arg| arg == "--sync");
    let stress_artwork = options.iter().any(|arg| arg == "--artwork-stress");
    let check_startup_artwork = options.iter().any(|arg| arg == "--startup-artwork-check");
    let daily_mixes = options.iter().any(|arg| arg == "--daily-mixes");
    #[cfg(windows)]
    let taskbar = options.iter().any(|arg| arg == "--taskbar");
    let track_count: usize = options
        .iter()
        .find_map(|arg| arg.strip_prefix("--tracks="))
        .unwrap_or("12")
        .parse()?;
    let root = tempfile::tempdir()?;
    let db = Database::open(root.path())?;
    Preferences {
        volume: 0.,
        show_fps: options.iter().any(|arg| arg == "--fps"),
        aero_theme: if options.iter().any(|arg| arg == "--ocean") { shard::theme::AeroTheme::Ocean }
            else if options.iter().any(|arg| arg == "--aurora") { shard::theme::AeroTheme::Aurora } else { Default::default() },
        winamp_theme: if options.iter().any(|arg| arg == "--winamp-classic") { shard::theme::WinampTheme::Classic } else { Default::default() },
        visual_style: if options.iter().any(|arg| arg == "--winamp" || arg == "--winamp-classic") { shard::theme::VisualStyle::Winamp }
            else if options.iter().any(|arg| arg == "--aero") { shard::theme::VisualStyle::FrutigerAero }
            else if options.iter().any(|arg| arg == "--terminal") { shard::theme::VisualStyle::Terminal }
            else if glass { shard::theme::VisualStyle::Glassmorphism } else { Default::default() },
        queue_visible: false,
        ..Default::default()
    }
    .save(root.path())?;
    let tracks = TrackRepository::new(db.clone());
    let playlists = PlaylistRepository::new(db.clone());
    let playlist = playlists.create("Вечерняя музыка — длинное название плейлиста")?;
    let other_playlists = [
        playlists.create("Дорога домой")?,
        playlists.create("Сосредоточиться")?,
        playlists.create("Пустой плейлист")?,
    ];
    for index in 0..6 {
        playlists.create(&format!("Тестовая подборка {}", index + 1))?;
    }
    let cover_path = root.path().join("preview-cover.png");
    image::RgbImage::from_fn(480, 480, |x, y| {
        image::Rgb([(40 + x * 120 / 480) as u8, (50 + y * 80 / 480) as u8, 190])
    })
    .save(&cover_path)?;
    shard::appearance::AppearanceService::new(db.clone()).set_cover(playlist, &cover_path)?;
    if (fullscreen_check || style_check) && background_source.is_none() {
        shard::backgrounds::BackgroundService::new(db.clone()).set_image(0, &cover_path)?;
    }
    if check_startup_artwork {
        anyhow::ensure!(
            track_count > 16,
            "Startup regression needs more than two thumbnail batches"
        );
        shard::backgrounds::BackgroundService::new(db.clone()).set_image(0, &cover_path)?;
    }
    if let Some(source) = &background_source {
        shard::backgrounds::BackgroundService::new(db.clone()).set_media(0, source)?;
    }
    println!("Preview cover: {}", cover_path.display());
    // Twenty seconds of silence, sufficient for inspecting active playback.
    let fixture_seconds = if repeat_progress_check { 2 } else { 20 };
    let samples = vec![0u8; 8000 * 2 * fixture_seconds];
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(&samples);
    let silent_audio = if let Some(path) = repeat_audio {
        path
    } else {
        let path = root.path().join("silent.wav");
        std::fs::write(&path, &wav)?;
        path
    };
    for index in 1..=track_count {
        let extension = silent_audio.extension().and_then(|ext| ext.to_str()).unwrap_or("wav");
        let path = format!("audio/{index}.{extension}");
        if std::fs::hard_link(&silent_audio, root.path().join(&path)).is_err() {
            std::fs::copy(&silent_audio, root.path().join(&path))?;
        }
        let track = tracks.insert(&NewTrack {
            title: format!("{index:02} · Длинное название трека — вечерний город 🎵"),
            artist: if daily_mixes {
                format!("Исполнитель / Artist {}", index % 10)
            } else {
                "Исполнитель / Artist".into()
            },
            source_url: None,
            file_path: path,
            duration_ms: Some(fixture_seconds as i64 * 1000),
        })?;
        std::fs::create_dir_all(root.path().join("artwork"))?;
        std::fs::copy(&cover_path, shard::artwork::track_path(root.path(), &track))?;
        if check_startup_artwork && index == track_count {
            std::fs::write(
                shard::artwork::track_path(root.path(), &track),
                b"broken image",
            )?;
        }
        playlists.add_track(playlist, track.id)?;
        if index <= 6 {
            playlists.add_track(other_playlists[0], track.id)?;
        }
        if index <= 3 {
            playlists.add_track(other_playlists[1], track.id)?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs() as i64;
            for play in 0..(4 - index) {
                shard::statistics::StatisticsService::new(db.clone()).record(
                    &format!("preview-{index}-{play}"),
                    track.id,
                    20000,
                    now,
                )?;
            }
        }
        if (show_statistics || show_review || holiday_preview || holiday_seen) && index <= 5 {
            let current_year: i32 = db.connect()?.query_row(
                "SELECT CAST(strftime('%Y','now','localtime') AS INTEGER)",
                [],
                |r| r.get(0),
            )?;
            let stats = shard::statistics::StatisticsService::new(db.clone());
            for year in current_year - 2..=current_year {
                for month in 1..=12 {
                    let at: i64 = db.connect()?.query_row(
                        "SELECT unixepoch(?1,'utc')",
                        [format!("{year}-{month:02}-01 12:00:00")],
                        |r| r.get(0),
                    )?;
                    stats.record(
                        &format!("history-{index}-{year}-{month}"),
                        track.id,
                        ((index * month as usize) % 7 + 1) as u64 * 900000,
                        at,
                    )?;
                }
            }
        }
    }
    let receiver_root = tempfile::tempdir()?;
    let receiver = if simulate_sync || show_devices {
        let receiver_db = Database::open(receiver_root.path())?;
        shard::services::TrackService::new(receiver_db.clone()).import_local(&silent_audio)?;
        Some(shard::sync::SyncService::start(
            receiver_db,
            uuid::Uuid::new_v4().to_string(),
            "Preview receiver".into(),
        )?)
    } else {
        None
    };
    let peer_code = receiver.as_ref().map(|service| service.code().to_owned());
    Application::new()
        .with_assets(shard::branding::Assets)
        .run(move |cx: &mut App| {
            input::bind_keys(cx);
            ui::bind_keys(cx);
            let bounds =
                Bounds::centered(None, size(px(width.max(340.)), px(height.max(240.))), cx);
            cx.open_window(
                WindowOptions {
                    show: !hidden,
                    focus: !hidden,
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(340.), px(240.))),
                    titlebar: Some(gpui::TitlebarOptions {
                        appears_transparent: true,
                        title: Some("Shard — Layout preview".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| {
                        if show_ignored {
                            let ignored = shard::ignored::IgnoredTracksService::new(db.clone());
                            for track in shard::services::TrackService::new(db.clone())
                                .list_tracks()
                                .unwrap()
                                .into_iter()
                                .take(3)
                            {
                                ignored.set(track.id, true).unwrap();
                            }
                        }
                        let mut app = ui::MusicApp::new(db, window, cx);
                        #[cfg(debug_assertions)]
                        if dialog_check { ui::check_diagnostic_dialogs(window, cx); }
                        #[cfg(debug_assertions)]
                        if exchange_check { ui::check_track_exchange(window, cx); }
                        if diagnostic_dialog {
                            ui::show_diagnostic_dialog(&mut app, show_error_log, window, cx);
                        }
                        if controls_check {
                            ui::check_window_controls(window, cx);
                        }
                        if style_check {
                            ui::check_style_switch(window, cx);
                        }
                        if navigation_check {
                            ui::check_navigation(window, cx);
                        }
                        if responsive_check {
                            ui::check_responsive(window, cx);
                        }
                        if retro_check { ui::check_retro(window, cx); }
                        #[cfg(debug_assertions)]
                        if context_menu_check {
                            ui::check_context_menus(window, cx);
                        }
                        if selection_check {
                            ui::check_selection(window, cx);
                        }
                        if batch_metadata_check {
                            ui::check_batch_metadata(window, cx);
                        }
                        if show_selection {
                            ui::show_selection(window, cx);
                        }
                        if repeat_progress_check {
                            ui::check_repeat_progress(&mut app, window, cx);
                        }
                        if show_styles {
                            ui::show_styles(&mut app);
                        }
                        if listening || grooving || melancholy {
                            let variant = if melancholy {
                                shard::pets::PetColor::Melancholy
                            } else if grooving {
                                shard::pets::PetColor::Grooving
                            } else {
                                shard::pets::PetColor::Headphones
                            };
                            ui::choose_variant(&mut app, variant);
                        }
                        if show_audio {
                            ui::show_audio(&mut app);
                        }
                        if show_statistics || show_review {
                            ui::show_statistics(&mut app, show_review, cx);
                        }
                        if measure_render {
                            ui::measure_render(window, cx);
                        }
                        if holiday_preview || holiday_seen {
                            ui::show_holiday(&mut app, holiday_seen, cx);
                        }
                        if (show_pets || show_frog || show_pig)
                            && !visual_check
                            && !fullscreen_check
                        {
                            ui::show_pets(&mut app, show_frog, show_pig);
                        }
                        if show_cursor {
                            ui::show_cursor(&mut app);
                        }
                        if show_sleeping_girl {
                            ui::show_sleeping_girl(&mut app);
                        }
                        if sleeping_girl_check {
                            ui::check_sleeping_girl(window, cx);
                        }
                        if show_now_playing {
                            ui::show_now_playing(&mut app, window, cx);
                        }
                        if visual_check || fullscreen_check {
                            ui::visual_check(
                                &mut app,
                                fullscreen_check,
                                show_frog,
                                show_pig,
                                cursor_check,
                                window,
                                cx,
                            );
                        }
                        if show_ignored {
                            ui::show_ignored(&mut app);
                        }
                        if show_integrations {
                            ui::show_integrations(&mut app);
                        }
                        if show_search { ui::show_search(&mut app, cx); }
                        #[cfg(debug_assertions)]
                        if show_search_fixture { ui::show_search_fixture(&mut app, cx); }
                        if show_updates {
                            ui::show_updates(&mut app, available_update, collapsed_sidebar);
                        }
                        if simulate_download {
                            ui::simulate_download(&mut app, cx);
                        }
                        if simulate_download_duplicates {
                            ui::simulate_download_duplicates(&mut app, cx);
                        }
                        if stress_artwork {
                            ui::stress_artwork(&mut app, window, cx);
                        }
                        if check_startup_artwork {
                            ui::check_startup_artwork(&mut app, track_count, window, cx);
                        }
                        if let Some(code) = &peer_code {
                            if show_devices {
                                ui::show_devices(&mut app, code, cx);
                            } else {
                                ui::prepare_sync(&mut app, code, window, cx)
                                    .expect("prepare sync preview");
                            }
                        }
                        app
                    });
                    #[cfg(windows)]
                    if taskbar {
                        desktop::install(window, cx, view.read(cx).player())
                            .expect("desktop integration");
                    }
                    view
                },
            )
            .expect("open preview");
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            if !hidden { cx.activate(true); }
        });
    if let Some(receiver) = receiver {
        receiver.stop();
    }
    drop(root);
    Ok(())
}
