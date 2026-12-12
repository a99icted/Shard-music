use super::*;

pub(super) struct DownloadRequest {
    pub url: String,
    pub collection: Option<shard::youtube::search::CollectionDownload>,
    pub cookies: Option<shard::download_tools::DownloadCookies>,
    pub metadata: Option<Arc<shard::track_exchange::Document>>,
}
impl DownloadRequest {
    pub(super) fn new(url: String, cookies: Option<shard::download_tools::DownloadCookies>) -> Self {
        Self {
            url,
            collection: None,
            cookies,
            metadata: None,
        }
    }
}

pub(super) struct DownloadResult {
    pub url: String,
    pub message: String,
    pub details: Option<String>,
}

impl MusicApp {
    pub(super) fn start_next_download(&mut self, cx: &mut Context<Self>) {
        if self.active_download.is_some() {
            return;
        }
        let Some(request) = self.pending_downloads.pop_front() else {
            return;
        };
        self.active_download_collection = request.collection.clone();
        let options = shard::services::DownloadOptions {
            warn_duplicates: self.preferences.download_warn_duplicates,
            ignore_duplicates: self.preferences.download_ignore_duplicates,
            cookies: request.cookies,
        };
        self.launch_download(
            request.url,
            move |service, url, cancel, sender, requests| {
                let progress = |progress| {
                    let _ = sender.send(progress);
                };
                let decide = |duplicates: &[shard::sync::DuplicateTrack]| {
                    let (response, receiver) = mpsc::channel();
                    requests
                        .send(duplicates::DuplicateRequest {
                            tracks: duplicates.to_vec(),
                            response,
                            download: true,
                        })
                        .map_err(|_| anyhow::anyhow!(tr("Загрузка остановлена")))?;
                    loop {
                        anyhow::ensure!(
                            !cancel.load(Ordering::Relaxed),
                            tr("Загрузка остановлена")
                        );
                        match receiver.recv_timeout(Duration::from_millis(200)) {
                            Ok(Some(decisions)) => return Ok(decisions),
                            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                                cancel.store(true, Ordering::Relaxed);
                                anyhow::bail!(tr("Загрузка остановлена"));
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                        }
                    }
                };
                if let Some(document) = request.metadata {
                    service.download_tracks_json_with_options(
                        &document, &cancel, progress, options, decide,
                    )
                } else if let Some(collection) = request.collection {
                    service.download_search_collection_with_options(
                        &collection,
                        &cancel,
                        progress,
                        options,
                        decide,
                    )
                } else {
                    service
                        .download_collection_with_options(&url, &cancel, progress, options, decide)
                }
            },
            cx,
        );
    }

    pub(super) fn launch_download(
        &mut self,
        url: String,
        job: impl FnOnce(
            TrackService,
            String,
            Arc<AtomicBool>,
            mpsc::Sender<YoutubeProgress>,
            mpsc::Sender<duplicates::DuplicateRequest>,
        ) -> Result<shard::youtube::YoutubeDownloadReport>
        + Send
        + 'static,
        cx: &mut Context<Self>,
    ) {
        self.active_download = Some(url.clone());
        self.job_progress = Some(YoutubeProgress {
            completed: 0,
            total: 0,
            current_title: None,
        });
        let service = self.tracks_service.clone();
        let (sender, receiver) = mpsc::channel();
        let (requests, duplicate_requests) = mpsc::channel();
        self.download_duplicate_requests = Some(duplicate_requests);
        let cancel = Arc::new(AtomicBool::new(false));
        self.download_progress = Some(receiver);
        self.download_cancel = Some(cancel.clone());
        let task = cx.background_executor().spawn(async move {
            let result = job(service, url.clone(), cancel, sender, requests);
            (url, result)
        });
        cx.spawn(async move |this, cx| {
            let (url, result) = task.await;
            let _ = this.update(cx, |app, cx| {
                app.active_download = None;
                app.active_download_collection = None;
                app.download_progress = None;
                app.download_cancel = None;
                app.download_duplicate_requests = None;
                if app
                    .duplicate_prompt
                    .as_ref()
                    .is_some_and(|p| p.is_download())
                {
                    app.duplicate_prompt = None;
                    if matches!(app.modal, Some(Modal::Duplicates)) {
                        app.modal = None;
                    }
                }
                app.job_progress = None;
                let (message, details) = match result {
                    Ok(report) => {
                        for failure in &report.failures {
                            app.record_error(format!("{}\nTrack: {}\nURL: {url}", failure.message, failure.title));
                        }
                        (report.message(), report.error_details())
                    }
                    Err(error) => {
                        app.record_error(format!("{error:#}\nURL: {url}"));
                        (localized_format!("Не удалось скачать", "Download failed"), Some(format!("{error:#}")))
                    }
                };
                app.message = Some(message.clone());
                app.download_history.insert(
                    0,
                    DownloadResult {
                        url,
                        message,
                        details,
                    },
                );
                app.download_history.truncate(20);
                app.refresh(cx);
                app.start_next_download(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn download_options_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        div().flex().flex_col().gap(px(colors.spacing(8.)))
            .child(self.download_cookie_options_view(cx))
            .child(self.duplicate_option_toggle("warn-download-duplicates", tr("Предупреждать о дубликатах"),
                &localized_format!("Показать найденные совпадения перед скачиванием.", "Show detected matches before downloading."),
                self.preferences.download_warn_duplicates)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.preferences.download_warn_duplicates = !app.preferences.download_warn_duplicates;
                    app.save_preferences(); cx.notify();
                })))
            .child(self.duplicate_option_toggle("ignore-download-duplicates", tr("Игнорировать дубликаты"),
                tr("Использовать уже имеющиеся треки, не создавая новые копии."), self.preferences.download_ignore_duplicates)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.preferences.download_ignore_duplicates = !app.preferences.download_ignore_duplicates;
                    app.save_preferences(); cx.notify();
                })))
            .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(self.colors().muted)).child(
                if self.preferences.download_warn_duplicates {
                    localized_format!("При совпадении можно использовать имеющийся трек или скачать копию. Решение можно применить ко всем найденным дубликатам.",
                        "For matches, reuse the existing track or download a copy. Apply your choice to all detected duplicates if needed.")
                } else if self.preferences.download_ignore_duplicates {
                    tr("Совпадения будут пропущены без предупреждения. В плейлист добавятся уже имеющиеся треки.").into()
                } else {
                    localized_format!("Предупреждения выключены: найденные дубликаты будут скачаны как новые копии.",
                        "Warnings are off: detected duplicates will be downloaded as new copies.")
                }))
            .into_any_element()
    }

    pub(super) fn download_cookie_options_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let source = self.preferences.download_cookie_file.as_ref().map_or_else(
            || {
                if self.preferences.download_use_cookies {
                    localized_format!("Источник: Google Chrome", "Source: Google Chrome")
                } else {
                    localized_format!(
                        "Выберите cookies.txt или Chrome",
                        "Choose cookies.txt or Chrome"
                    )
                }
            },
            |path| localized_format!("Файл: {}", "File: {}", path.display()),
        );
        div().flex().flex_col().gap(px(colors.spacing(8.)))
            .child(self.duplicate_option_toggle("download-use-cookies",
                &localized_format!("Использовать cookies", "Use cookies"),
                &localized_format!("Экспортированный файл cookies.txt для доступа к YouTube.",
                    "An exported cookies.txt file for YouTube access."),
                self.preferences.download_use_cookies)
                .on_click(cx.listener(|app, _, _, cx| {
                    if !app.preferences.download_use_cookies && app.preferences.download_cookie_file.is_none() {
                        app.choose_download_cookie_file(cx);
                        return;
                    }
                    app.preferences.download_use_cookies = !app.preferences.download_use_cookies;
                    app.save_preferences();
                    cx.notify();
                })))
            .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(source))
            .child(div().flex().flex_wrap().gap(px(colors.spacing(8.)))
                .child(self.button("download-cookies-chrome", "Chrome", self.preferences.download_use_cookies && self.preferences.download_cookie_file.is_none())
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.preferences.download_cookie_file = None;
                        app.preferences.download_use_cookies = true;
                        app.save_preferences();
                        cx.notify();
                    })))
                .child(self.button("download-cookies-file",
                    &localized_format!("Выбрать cookies.txt…", "Choose cookies.txt…"),
                    self.preferences.download_cookie_file.is_some())
                    .on_click(cx.listener(|app, _, _, cx| app.choose_download_cookie_file(cx)))))
            .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                localized_format!(
                    "Рекомендуется экспортированный cookies.txt в формате Netscape. Chrome использует отдельную базу браузера: она может отсутствовать, быть заблокирована или защищена шифрованием Windows. Выбор применяется к новым загрузкам.",
                    "An exported Netscape cookies.txt is recommended. Chrome uses the browser's separate database, which may be missing, locked or protected by Windows encryption. Applies to newly queued downloads."
                )))
            .into_any_element()
    }

    fn choose_download_cookie_file(&mut self, cx: &mut Context<Self>) {
        self.run_job(
            &localized_format!("Выбираем файл cookies…", "Choosing cookies file…"),
            || {
                std::thread::Builder::new()
                    .name("shard-cookie-picker".into())
                    .spawn(|| rfd::FileDialog::new()
                        .set_title("YouTube cookies.txt (Netscape)")
                        .add_filter("Cookies", &["txt"])
                        .pick_file())?
                    .join()
                    .map_err(|_| anyhow::anyhow!(localized_format!(
                        "Не удалось открыть выбор файла cookies", "Could not open cookies file picker"
                    )))
            },
            |app, path, _| {
                if let Some(path) = path {
                    app.preferences.download_cookie_file = Some(path);
                    app.preferences.download_use_cookies = true;
                    app.save_preferences();
                }
            },
            cx,
        );
    }

    pub(super) fn downloads_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div()
            .id("downloads-scroll")
            .max_h(px(360.))
            .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
            .flex()
            .flex_col()
            .gap(px(colors.spacing(12.)))
            .child(self.button("downloads-error-log", tr("Журнал ошибок"), false)
                .on_click(cx.listener(|app, _, window, cx| app.open_modal(Modal::ErrorLog, window, cx))));
        if let Some(url) = &self.active_download {
            view = view.child(
                div()
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(12.)))
                    .bg(colors.surface(colors.active))
                    .child(
                        div().text_size(px(colors.font_size(14.))).child(
                            self.job_progress
                                .as_ref()
                                .map(|p| p.message())
                                .unwrap_or_default(),
                        ),
                    )
                    .child(
                        div()
                            .mt(px(colors.spacing(8.)))
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(url.clone()),
                    )
                    .child(
                        self.button(
                            "stop-active-download",
                            &localized_format!("Остановить текущую", "Stop current"),
                            false,
                        )
                        .mt(px(colors.spacing(8.)))
                        .on_click(cx.listener(|app, _, _, cx| {
                            if let Some(token) = &app.download_cancel {
                                token.store(true, Ordering::Relaxed);
                            }
                            cx.notify();
                        })),
                    ),
            );
        }
        for (index, request) in self.pending_downloads.iter().enumerate() {
            view = view.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(8.)))
                    .bg(colors.surface(colors.button))
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(format!("{:02}", index + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(colors.font_size(14.)))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(
                                request
                                    .collection
                                    .as_ref()
                                    .map(|c| c.collection.title.clone())
                                    .unwrap_or_else(|| request.url.clone()),
                            ),
                    )
                    .child(
                        self.icon_button(("remove-download", index as u64), "×", false)
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.pending_downloads.remove(index);
                                cx.notify();
                            })),
                    ),
            );
        }
        if !self.pending_downloads.is_empty() {
            view = view.child(
                self.button(
                    "clear-download-queue",
                    &localized_format!("Убрать все ожидающие", "Clear waiting downloads"),
                    false,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    app.pending_downloads.clear();
                    cx.notify();
                })),
            );
        }
        if self.active_download.is_none() && self.pending_downloads.is_empty() {
            view = view.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(
                localized_format!("Очередь загрузок пуста", "No pending downloads"),
            ));
        }
        for (index, result) in self.download_history.iter().enumerate() {
            view = view.child(
                div()
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(8.)))
                    .border_1()
                    .border_color(colors.stroke())
                    .child(div().text_size(px(colors.font_size(14.))).child(result.message.clone()))
                    .child(
                        div()
                            .mt(px(colors.spacing(8.)))
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(result.url.clone()),
                    )
                    .children(result.details.as_ref().map(|_| {
                        self.button(("download-error-log", index as u64), tr("Журнал ошибок"), false)
                            .text_color(rgb(colors.error()))
                            .on_click(cx.listener(|app, _, window, cx| app.open_modal(Modal::ErrorLog, window, cx)))
                    })),
            );
        }
        view.into_any_element()
    }
}
