use super::*;
use shard::track_exchange::ImportPreview;

pub(super) struct ExportUi {
    pub online: bool,
    pub query: Entity<TextInput>,
    pub link: Entity<TextInput>,
    pub remote: Option<Arc<shard::track_exchange::RemoteTrackList>>,
    fetching: Option<Arc<AtomicBool>>,
    generation: u64,
    last_link: String,
}

impl ExportUi {
    pub(super) fn new(cx: &mut Context<MusicApp>) -> Self {
        let query = cx.new(|cx| TextInput::new(tr("Поиск плейлистов"), cx));
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        let link = cx.new(|cx| TextInput::new("https://…", cx));
        cx.observe(&link, |app, _, cx| {
            let value = app.track_export.link.read(cx).value();
            if value != app.track_export.last_link {
                app.cancel_export_fetch();
                app.track_export.remote = None;
                app.track_export.last_link = value;
            }
            cx.notify();
        })
        .detach();
        Self {
            online: false,
            query,
            link,
            remote: None,
            fetching: None,
            generation: 0,
            last_link: String::new(),
        }
    }
}

impl Drop for ExportUi {
    fn drop(&mut self) {
        if let Some(cancel) = &self.fetching {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl MusicApp {
    pub(super) fn track_exchange_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        div().flex().flex_col().gap(px(colors.spacing(16.))).min_w_0()
            .child(div().text_size(px(colors.font_size(16.))).font_weight(FontWeight::SEMIBOLD)
                .child(localized_format!("Импорт и экспорт треков", "Import and export tracks")))
            .child(div().text_size(px(colors.font_size(13.))).text_color(rgb(colors.muted))
                .child(localized_format!("Сохраните все треки или несколько плейлистов в JSON с метаданными. Общие треки экспортируются один раз; состав и порядок плейлистов сохраняются.",
                    "Save all tracks or several playlists as JSON with metadata. Shared tracks are exported once; playlist membership and order are preserved.")))
            .child(self.settings_button("export-tracks-json", &localized_format!("Экспорт в JSON…", "Export to JSON…"), false)
                .on_click(cx.listener(|app, _, window, cx| {
                    app.exchange_playlists.clear();
                    app.open_modal(Modal::ExportTracks, window, cx);
                })))
            .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(14.))).font_weight(FontWeight::SEMIBOLD)
                .child(localized_format!("Импорт из JSON", "Import from JSON")))
            .child(div().id("tracks-json-drop-zone").w_full().min_h(px(120.)).flex_shrink_0()
                .min_w_0().p(px(colors.spacing(20.))).border_2().border_dashed().border_color(rgb(colors.muted))
                .rounded(px(colors.radius(10.))).cursor_pointer().flex().flex_col().items_center().justify_center()
                .gap(px(colors.spacing(8.))).text_center()
                .hover(move |s| s.border_color(rgb(colors.accent)).bg(colors.surface(colors.button_hover)))
                .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(rgb(colors.accent)).bg(colors.surface(colors.active)))
                .child(svg().path(self.style_icon("icons/download.svg")).size(px(24.)).text_color(rgb(colors.accent)))
                .child(localized_format!("Перетащите JSON-файл сюда", "Drop a JSON file here"))
                .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted))
                    .child(localized_format!("или нажмите, чтобы выбрать файл", "or click to choose a file")))
                .on_drop(cx.listener(|app, paths: &ExternalPaths, window, cx| app.drop_tracks_json(paths, window, cx)))
                .on_click(cx.listener(|app, _, _, cx| app.choose_tracks_json(cx))))
            .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted))
                .child(localized_format!("Автоопределение: Shard, JSON плейлистов/библиотеки Spotify и YouTube / yt-dlp. После проверки файла Shard предложит скачать треки. Дубликаты игнорируются автоматически. JSON содержит метаданные и ссылки, без аудиофайлов.",
                    "Auto-detects Shard, Spotify playlist/library JSON and YouTube / yt-dlp JSON. Shard checks the file before offering to download tracks. Duplicates are ignored automatically. JSON contains metadata and links, without audio files.")))
            .into_any_element()
    }

    pub(super) fn export_tracks_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(12.)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(colors.spacing(8.)))
                    .child(
                        self.settings_button(
                            "export-local-mode",
                            &localized_format!("Локально", "Local"),
                            !self.track_export.online,
                        )
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.set_export_online(false, window, cx)
                        })),
                    )
                    .child(
                        self.settings_button(
                            "export-online-mode",
                            &localized_format!("Интернет", "Internet"),
                            self.track_export.online,
                        )
                        .on_click(
                            cx.listener(|app, _, window, cx| {
                                app.set_export_online(true, window, cx)
                            }),
                        ),
                    ),
            )
            .child(if self.track_export.online {
                self.export_online_view(cx)
            } else {
                self.export_local_view(cx)
            })
            .pb(px(colors.spacing(48.)))
            .into_any_element()
    }

    fn export_local_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let playlists = self.filtered_export_playlists(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(8.)))
            .min_w_0()
            .child(
                self.button(
                    "export-selected-playlists",
                    &localized_format!(
                        "Сохранить выбранные · {}",
                        "Save selected · {}",
                        self.exchange_playlists.len()
                    ),
                    true,
                )
                .when(self.exchange_playlists.is_empty(), |s| s.opacity(0.5))
                .on_click(cx.listener(|app, _, _, cx| {
                    let selected = app
                        .playlists
                        .iter()
                        .filter(|p| app.exchange_playlists.contains(&p.id))
                        .map(|p| p.id)
                        .collect::<Vec<_>>();
                    if !selected.is_empty() {
                        app.save_tracks_json(Some(selected), cx);
                    }
                })),
            )
            .child(
                self.button(
                    "export-entire-library",
                    &localized_format!("Все треки · {}", "All tracks · {}", self.tracks.len()),
                    true,
                )
                .on_click(cx.listener(|app, _, _, cx| app.save_tracks_json(None, cx))),
            )
            .child(
                div()
                    .mt(px(colors.spacing(8.)))
                    .text_color(rgb(colors.muted))
                    .child(localized_format!(
                        "Или выберите несколько плейлистов:",
                        "Or select several playlists:"
                    )),
            )
            .child(self.track_export.query.clone())
            .children(playlists.is_empty().then(|| {
                div().text_color(rgb(colors.muted)).child(localized_format!(
                    "Плейлисты не найдены",
                    "No playlists found"
                ))
            }))
            .children(playlists.into_iter().map(|playlist| {
                let id = playlist.id;
                let selected = self.exchange_playlists.contains(&id);
                self.button(
                    ("export-playlist-json", id as u64),
                    &format!(
                        "{}  {} · {}",
                        if selected { "☑" } else { "☐" },
                        playlist.name,
                        playlist.track_count
                    ),
                    selected,
                )
                .min_w_0()
                .on_click(cx.listener(move |app, _, _, cx| {
                    if !app.exchange_playlists.insert(id) {
                        app.exchange_playlists.remove(&id);
                    }
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    pub(super) fn filtered_export_playlists(&self, cx: &App) -> Vec<&Playlist> {
        let query = self
            .track_export
            .query
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        self.playlists
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&query))
            .collect()
    }

    fn export_online_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div().flex().flex_col().gap(px(colors.spacing(12.))).min_w_0()
            .child(div().text_size(px(colors.font_size(13.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Вставьте ссылку Spotify, Яндекс Музыки или YouTube на плейлист, альбом или трек. Shard получит метаданные для JSON.",
                "Paste a Spotify, Yandex Music or YouTube playlist, album or track link. Shard will read its metadata for JSON.")))
            .child(self.track_export.link.clone())
            .child(self.download_cookie_options_view(cx));
        if self.track_export.fetching.is_some() {
            view = view
                .child(
                    div()
                        .text_color(rgb(colors.accent))
                        .child(localized_format!(
                            "Получаем список треков…",
                            "Reading track list…"
                        )),
                )
                .child(
                    self.button("cancel-export-fetch", tr("Отмена"), false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.cancel_export_fetch();
                            cx.notify();
                        })),
                );
        } else {
            view = view.child(
                self.button(
                    "fetch-export-tracks",
                    &localized_format!("Получить список", "Get track list"),
                    true,
                )
                .on_click(cx.listener(|app, _, _, cx| app.fetch_export_tracks(cx))),
            );
        }
        if let Some(remote) = &self.track_export.remote {
            let save = remote.clone();
            view = view
                .child(
                    div().font_weight(FontWeight::SEMIBOLD).child(
                        remote
                            .document
                            .playlists
                            .first()
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| localized_format!("Трек", "Track")),
                    ),
                )
                .child(localized_format!(
                    "Уникальных треков: {} · Без ссылки: {}",
                    "Unique tracks: {} · Without a link: {}",
                    remote.document.tracks.len(),
                    remote.unavailable
                ))
                .child(
                    self.button(
                        "save-remote-tracks-json",
                        &localized_format!("Сохранить JSON…", "Save JSON…"),
                        true,
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.save_export_json(None, Some(save.clone()), cx)
                    })),
                )
                .children(remote.document.tracks.iter().take(8).map(|t| {
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(colors.font_size(12.)))
                        .text_color(rgb(colors.muted))
                        .child(format!("{} — {}", t.artist, t.title))
                }));
        }
        view.into_any_element()
    }

    pub(super) fn cancel_export_fetch(&mut self) {
        if let Some(cancel) = self.track_export.fetching.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.track_export.generation += 1;
    }

    pub(super) fn set_export_online(
        &mut self,
        online: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.track_export.online != online {
            self.cancel_export_fetch();
        }
        self.track_export.online = online;
        self.scroll_export_to_top(cx);
        let input = if online {
            &self.track_export.link
        } else {
            &self.track_export.query
        };
        window.focus(&input.focus_handle(cx));
        cx.notify();
    }

    pub(super) fn scroll_export_to_top(&mut self, cx: &mut Context<Self>) {
        self.modal_scroll.set_offset(Point::default());
        cx.notify();
    }

    pub(super) fn fetch_export_tracks(&mut self, cx: &mut Context<Self>) {
        if self.track_export.fetching.is_some() || !self.exchange_available(cx) {
            return;
        }
        let input = self.track_export.link.read(cx).value().trim().to_owned();
        if let Err(error) = shard::services::validate_music_url(&input) {
            self.record_error(format!("{error:#}"));
            cx.notify();
            return;
        }
        self.cancel_export_fetch();
        self.track_export.last_link = self.track_export.link.read(cx).value();
        self.track_export.remote = None;
        self.error = None;
        self.message = None;
        let cancel = Arc::new(AtomicBool::new(false));
        self.track_export.fetching = Some(cancel.clone());
        let generation = self.track_export.generation;
        let service = self.tracks_service.clone();
        let cookies = self.preferences.download_cookies();
        let requested = input.clone();
        let token = cancel.clone();
        let task = cx
            .background_executor()
            .spawn(async move { service.tracks_json_from_url(&input, cookies, &token) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.track_export.generation != generation {
                    return;
                }
                app.track_export.fetching = None;
                if cancel.load(Ordering::Relaxed)
                    || !matches!(app.modal, Some(Modal::ExportTracks))
                    || !app.track_export.online
                    || app.track_export.link.read(cx).value().trim() != requested
                {
                    return;
                }
                match result {
                    Ok(list) => app.track_export.remote = Some(Arc::new(list)),
                    Err(error) => app.record_error(format!("{error:#}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn save_tracks_json(&mut self, selected: Option<Vec<i64>>, cx: &mut Context<Self>) {
        self.save_export_json(selected, None, cx);
    }

    fn save_export_json(
        &mut self,
        selected: Option<Vec<i64>>,
        remote: Option<Arc<shard::track_exchange::RemoteTrackList>>,
        cx: &mut Context<Self>,
    ) {
        if !self.exchange_available(cx) {
            return;
        }
        let service = self.tracks_service.clone();
        self.run_job(
            &localized_format!("Сохраняем JSON…", "Saving JSON…"),
            move || {
                let path = std::thread::Builder::new()
                    .name("shard-json-export-picker".into())
                    .spawn(|| {
                        rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .set_file_name("shard-tracks.json")
                            .set_title(localized_format!(
                                "Сохранить треки в JSON",
                                "Save tracks as JSON"
                            ))
                            .save_file()
                    })?
                    .join()
                    .map_err(|_| anyhow::anyhow!(tr("Не удалось открыть окно выбора файла")))?;
                path.map(|mut path| {
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    anyhow::ensure!(
                        path.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("json")),
                        tr("Выберите файл с расширением .json")
                    );
                    let count = if let Some(remote) = &remote {
                        shard::track_exchange::write(&remote.document, &path)?
                    } else {
                        service.export_tracks_json(selected.as_deref(), &path)?
                    };
                    Ok((path, count))
                })
                .transpose()
            },
            |app, result, _| {
                if let Some((path, count)) = result {
                    app.modal = None;
                    app.message = Some(localized_format!(
                        "Экспортировано уникальных треков: {}. Файл: {}",
                        "Unique tracks exported: {}. File: {}",
                        count,
                        path.display()
                    ));
                }
            },
            cx,
        );
    }

    fn exchange_available(&mut self, cx: &mut Context<Self>) -> bool {
        if self.library_loading
            || self.storage_clearing
            || self.storage_moving
            || self.busy.is_some()
            || self.duplicate_prompt.is_some()
        {
            self.record_error(localized_format!(
                "Дождитесь завершения операций с библиотекой.",
                "Wait for library operations to finish."
            ));
            cx.notify();
            return false;
        }
        true
    }

    fn choose_tracks_json(&mut self, cx: &mut Context<Self>) {
        if !self.exchange_available(cx) {
            return;
        }
        self.run_job(
            &localized_format!("Проверяем JSON…", "Checking JSON…"),
            || {
                let path = std::thread::Builder::new()
                    .name("shard-json-import-picker".into())
                    .spawn(|| {
                        rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .set_title(localized_format!(
                                "Импорт треков из JSON",
                                "Import tracks from JSON"
                            ))
                            .pick_file()
                    })?
                    .join()
                    .map_err(|_| anyhow::anyhow!(tr("Не удалось открыть окно выбора файла")))?;
                path.map(|path| shard::track_exchange::read(&path))
                    .transpose()
            },
            |app, result, _| {
                if let Some(preview) = result {
                    app.show_tracks_preview(preview);
                }
            },
            cx,
        );
    }

    pub(super) fn drop_tracks_json(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.paths().len() != 1 {
            self.record_error(localized_format!(
                "Перетащите один JSON-файл за раз.",
                "Drop one JSON file at a time."
            ));
            cx.notify();
            return;
        }
        if !self.exchange_available(cx) {
            return;
        }
        self.commit_playlist_name(cx);
        self.cancel_export_fetch();
        self.context_menu = None;
        self.modal = None;
        self.now_playing_open = false;
        self.settings_open = true;
        self.settings_category = settings::SettingsCategory::Storage;
        self.storage_exchange_open = true;
        window.focus(&self.focus);
        self.read_tracks_json(paths.paths()[0].clone(), cx);
    }

    pub(super) fn read_tracks_json(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.exchange_available(cx) {
            return;
        }
        self.run_job(
            &localized_format!("Проверяем JSON…", "Checking JSON…"),
            move || shard::track_exchange::read(&path),
            |app, preview, _| app.show_tracks_preview(preview),
            cx,
        );
    }

    fn show_tracks_preview(&mut self, preview: ImportPreview) {
        self.modal = Some(Modal::ImportTracks(Arc::new(preview)));
        self.modal_scroll.set_offset(Point::default());
    }

    pub(super) fn import_tracks_preview(
        &self,
        preview: &Arc<ImportPreview>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let available = preview.document.downloadable_count();
        let unavailable = preview.unavailable + preview.document.tracks.len() - available;
        let confirm = preview.clone();
        div().flex().flex_col().gap(px(colors.spacing(12.))).min_w_0()
            .child(preview.format.label())
            .child(localized_format!("Треков для загрузки: {} · Без ссылки / недоступно: {} · Плейлистов: {}", "Tracks to download: {} · Without a link / unavailable: {} · Playlists: {}", available, unavailable, preview.document.playlists.len()))
            .children(preview.partial.then(|| div().text_color(rgb(colors.accent)).child(localized_format!(
                "Файл содержит только часть списка. Будут импортированы только записи из этого файла.", "The file contains only part of the list. Only entries present in this file will be imported."))))
            .children(preview.document.playlists.iter().take(8).map(|p| div().min_w_0().overflow_hidden().text_ellipsis().child(format!("{} · {}", p.name, p.tracks.len()))))
            .children(preview.document.tracks.iter().take(8).map(|t| div().min_w_0().overflow_hidden().text_ellipsis().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(format!("{} — {}", t.artist, t.title))))
            .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Дубликаты будут пропущены автоматически. В плейлисты добавятся уже имеющиеся треки. Треки без исходной ссылки скачать нельзя.",
                "Duplicates will be skipped automatically. Existing tracks will be added to playlists. Tracks without a source link cannot be downloaded.")))
            .child(self.download_cookie_options_view(cx))
            .children((available > 0).then(|| self.button("confirm-json-download", &localized_format!("Скачать треки", "Download tracks"), true)
                .on_click(cx.listener(move |app, _, window, cx| {
                    app.pending_downloads.push_back(downloads::DownloadRequest {
                        url: localized_format!("JSON · {} треков", "JSON · {} tracks", confirm.document.downloadable_count()),
                        collection: None, metadata: Some(Arc::new(confirm.document.clone())), cookies: app.preferences.download_cookies(),
                    });
                    app.modal = None;
                    app.start_next_download(cx);
                    window.focus(&app.focus);
                    cx.notify();
                }))))
            .child(self.button("cancel-json-download", tr("Отмена"), false)
                .on_click(cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx))))
            .into_any_element()
    }
}
