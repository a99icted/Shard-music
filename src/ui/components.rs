use super::*;

#[derive(Clone, Copy)]
pub(super) enum SliderKind {
    Volume,
    Balance,
    BackgroundBlur,
    HeaderHue,
    HeaderSaturation,
    HeaderLightness,
    CursorPetSpeed,
    GlassTransparency,
    GlassShading,
    GlassHighlights,
    GlassBlur,
    TerminalBackgroundHue,
    TerminalBackgroundSaturation,
    TerminalBackgroundLightness,
    TerminalAccentHue,
    TerminalAccentSaturation,
    TerminalAccentLightness,
}
impl SliderKind {
    fn is_header(self) -> bool {
        matches!(
            self,
            Self::HeaderHue | Self::HeaderSaturation | Self::HeaderLightness
        )
    }

    pub(super) fn index(self) -> usize {
        match self {
            Self::Volume => 0,
            Self::Balance => 10,
            Self::BackgroundBlur => 1,
            Self::HeaderHue => 2,
            Self::HeaderSaturation => 3,
            Self::HeaderLightness => 4,
            Self::CursorPetSpeed => 5,
            Self::GlassTransparency => 6,
            Self::GlassShading => 7,
            Self::GlassHighlights => 8,
            Self::GlassBlur => 9,
            Self::TerminalBackgroundHue => 11,
            Self::TerminalBackgroundSaturation => 12,
            Self::TerminalBackgroundLightness => 13,
            Self::TerminalAccentHue => 14,
            Self::TerminalAccentSaturation => 15,
            Self::TerminalAccentLightness => 16,
        }
    }
}

impl MusicApp {
    /// Paint-only feedback keeps button geometry and event identity stable.
    /// Animation frames stop as soon as the short hover/press transition finishes.
    pub(super) fn button_feedback(&self, radius: f32) -> AnyElement {
        if self.colors().is_aero() { return div().into_any_element(); }
        #[derive(Default)]
        struct Feedback {
            hover: f32,
            last: Option<Instant>,
            press: Option<Instant>,
        }
        let glass = self.is_glass();
        div()
            .absolute()
            .inset_0()
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let state = window.use_keyed_state("button-feedback-state", cx, |_, _| {
                            Feedback::default()
                        });
                        let hover =
                            window.is_window_active() && bounds.contains(&window.mouse_position());
                        let alpha = state.update(cx, |s, _| {
                            let now = Instant::now();
                            let dt = s
                                .last
                                .map_or(1., |last| now.duration_since(last).as_secs_f32());
                            s.last = Some(now);
                            let target = if hover { 1. } else { 0. };
                            let step = (dt / 0.14).min(1.);
                            s.hover += (target - s.hover).clamp(-step, step);
                            let pulse = s.press.map_or(0., |at| {
                                (1. - now.duration_since(at).as_secs_f32() / 0.2).max(0.)
                            });
                            if (target - s.hover).abs() > 0.001 || pulse > 0. {
                                window.request_animation_frame();
                            }
                            if glass { 0.02 * s.hover + 0.04 * pulse } else { 0.065 * s.hover + 0.1 * pulse }
                        });
                        (state, alpha)
                    },
                    move |bounds, (state, alpha), window, _cx| {
                        if alpha > 0.001 {
                            let mut quad = fill(bounds, rgba(0xffffff00 | (alpha * 255.) as u32));
                            quad.corner_radii = px(radius).into();
                            quad.corner_radii = quad.corner_radii.clamp_radii_for_quad_size(bounds.size);
                            window.paint_quad(quad);
                        }
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble
                                && event.button == MouseButton::Left
                                && bounds.contains(&event.position)
                            {
                                state.update(cx, |s, _| s.press = Some(Instant::now()));
                                window.refresh();
                            }
                        });
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    pub(super) fn brand_mark(&self, size: f32) -> AnyElement {
        if self.preferences.visual_style == VisualStyle::Terminal {
            return div().size(px(size)).flex_shrink_0().text_size(px(12.)).child("[S]").into_any_element();
        }
        img(if self.is_glass() { Theme::Onyx.logo_path() } else { self.preferences.theme.logo_path() })
            .image_cache(&self.images)
            .size(px(size))
            .flex_shrink_0()
            .into_any_element()
    }

    pub(super) fn library_artwork(&self, size: f32) -> AnyElement {
        let colors = self.colors();
        if colors.style == VisualStyle::Terminal {
            return div().size(px(size)).flex_shrink_0().flex().items_center().justify_center()
                .font_family("Consolas").text_color(rgb(colors.muted)).child("[=]").into_any_element();
        }
        div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(colors.radius(16.)))
            .overflow_hidden()
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(colors.accent), 0.),
                linear_color_stop(rgb(colors.hero), 1.),
            ))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(self.style_icon("icons/library-cover.svg"))
                    .size(px(size * 0.58))
                    .text_color(rgb(colors.text)),
            )
            .into_any_element()
    }

    pub(super) fn playback_mode_control(
        &self,
        id: &'static str,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let mode = self.playback_mode();
        div()
            .id(id)
            .relative()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(colors.radius(999.)))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_color(rgb(if mode == shard::queue::PlaybackMode::Ordered {
                colors.muted
            } else {
                colors.accent
            }))
            .when(colors.glass, |s| s.border_1().border_color(colors.stroke())
                .bg(colors.surface(colors.button)).shadow(styles::glass_shadow()))
            .hover(move |s| s.bg(colors.surface(colors.button_hover)))
            .active(move |s| if colors.is_aero() { s.bg(rgb(colors.active)) } else { s.opacity(0.65) })
            .tooltip(move |_, cx| {
                cx.new(|_| super::sidebar::SidebarTooltip(mode.label().into()))
                    .into()
            })
            .child(
                svg()
                    .path(self.style_icon(mode.icon()))
                    .size(px(size * 0.55))
                    .with_animation(
                        ("mode-change", mode as u64),
                        Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                        |icon, delta| {
                            icon.with_transformation(
                                Transformation::rotate(radians(-0.35 * (1. - delta)))
                                    .with_scaling(gpui::size(0.8 + 0.2 * delta, 0.8 + 0.2 * delta)),
                            )
                        },
                    ),
            )
            .on_click(cx.listener(|app, _, _, cx| app.cycle_playback_mode(cx)))
            .child(self.button_feedback(size / 2.))
            .into_any_element()
    }

    pub(super) fn playlist_artwork(&self, playlist: &Playlist, size: f32) -> AnyElement {
        let colors = self.colors();
        if colors.style == VisualStyle::Terminal {
            return div().size(px(size)).flex_shrink_0().flex().items_center().justify_center()
                .font_family("Consolas").text_color(rgb(colors.muted)).child("[=]").into_any_element();
        }
        let radius = colors.radius((size * 0.22).clamp(5., 20.));
        let inner_radius = (radius - 1.).max(0.);
        let system_icon = if playlist.id == shard::favorites::FAVORITES_ID {
            Some("icons/favorites-cover.svg")
        } else {
            match playlist.mix_type.as_deref() {
                Some("daily_recent") => Some("icons/daily-mix-1.svg"),
                Some("daily_classic") => Some("icons/daily-mix-2.svg"),
                Some("daily_rediscover") => Some("icons/daily-mix-3.svg"),
                Some("daily_fresh") => Some("icons/daily-mix-4.svg"),
                _ => None,
            }
        };
        if let Some(icon) = system_icon {
            return div()
                .size(px(size))
                .flex_shrink_0()
                .rounded(px(radius))
                .border_1()
                .border_color(colors.stroke())
                .overflow_hidden()
                .bg(linear_gradient(
                    135.,
                    linear_color_stop(rgb(colors.accent), 0.),
                    linear_color_stop(rgb(colors.hero), 1.),
                ))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(self.style_icon(icon))
                        .size(px(size * 0.78))
                        .text_color(rgb(colors.text)),
                )
                .into_any_element();
        }
        let mut cover = div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(radius))
            .border_1()
            .border_color(colors.stroke())
            .overflow_hidden()
            .bg(self.surface(if self.is_glass() { colors.hero } else {
                playlist.header_color.or(playlist.cover_color).unwrap_or(colors.hero)
            }));
        cover = if let Some(path) = &playlist.cover_path
            && (size > 96. || self.preview_paths.contains(&self.data_directory.join(path)))
        {
            cover.child(
                img(if size <= 96. {
                    shard::artwork::thumbnail_path(&self.data_directory.join(path))
                } else {
                    self.data_directory.join(path)
                })
                .image_cache(&self.images)
                .size_full()
                .rounded(px(inner_radius))
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || {
                    div()
                        .size_full()
                        .rounded(px(inner_radius))
                        .bg(colors.surface(colors.hero))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path(colors.icon("icons/playlist.svg"))
                                .size(px(size * 0.52))
                                .text_color(rgb(colors.text)),
                        )
                        .into_any_element()
                }),
            )
        } else {
            cover
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size * 0.4))
                .text_color(rgb(colors.text))
                .child(svg().path(colors.icon("icons/playlist.svg")).size(px(size * 0.52)))
        };
        cover.into_any_element()
    }

    fn collection_header(&self, dense: bool, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let playlist = self
            .selected_playlist
            .and_then(|id| self.playlists.iter().find(|p| p.id == id));
        let color = if self.is_glass() || colors.is_aero() {
            colors.hero
        } else {
            playlist.and_then(|p| p.header_color.or(p.cover_color)).unwrap_or(colors.hero)
        };
        let shaded = [16, 8, 0].into_iter().fold(0, |result, shift| {
            (result << 8) | (((color >> shift) & 255) * 4 / 5)
        });
        let brightness =
            ((color >> 16) & 255) * 212 + ((color >> 8) & 255) * 715 + (color & 255) * 73;
        let heading_color = if brightness > 155_000 {
            0x101412
        } else {
            0xf5f5f7
        };
        let regular_playlist = playlist.is_some_and(|p| p.id != shard::favorites::FAVORITES_ID);
        let cover_size = if dense {
            64.
        } else if regular_playlist {
            152.
        } else {
            88.
        };
        let count = self.visible_tracks.len();
        let duration = self.visible_duration_ms;
        let mut cover = div()
            .id("collection-cover")
            .flex_shrink_0()
            .rounded(px(colors.radius(8.)))
            .overflow_hidden();
        cover = if let Some(playlist) = playlist {
            let id = playlist.id;
            cover
                .cursor_pointer()
                .child(self.playlist_artwork(playlist, cover_size))
                .on_click(cx.listener(move |app, _, window, cx| {
                    if id != shard::favorites::FAVORITES_ID {
                        app.open_modal(Modal::PlaylistAppearance(id), window, cx);
                    }
                }))
        } else {
            cover.child(self.library_artwork(cover_size))
        };
        div()
            .flex_shrink_0()
            .rounded(px(colors.radius(16.)))
            .overflow_hidden()
            .bg(linear_gradient(
                135.,
                linear_color_stop(self.surface(color), 0.),
                linear_color_stop(self.surface(shaded), 1.),
            ))
            .border_1()
            .border_color(colors.stroke())
            .p(px(if dense { 12. } else { 24. }))
            .when(colors.is_aero(), |s| s.group("webcore-control").relative().bg(colors.panel_surface()).shadow(aero::shadow(false)).child(aero::material(16., false)))
            .when(colors.glass, |s| s.bg(rgba(0)).border_0().px(px(colors.spacing(0.))))
            .flex()
            .items_center()
            .gap(px(if dense { 14. } else { 24. }))
            .child(cover)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(if dense { 4. } else { 10. }))
                    .children((!dense).then(|| {
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgba((heading_color << 8) | 0xbb))
                            .child(if playlist.is_some_and(|p| p.mix_type.is_some()) {
                                tr("Миксы на день")
                            } else if playlist.is_some() {
                                tr("ВАШ ПЛЕЙЛИСТ")
                            } else {
                                tr("МУЗЫКАЛЬНАЯ БИБЛИОТЕКА")
                            })
                    }))
                    .child(
                        div()
                            .text_size(px(if dense {
                                24.
                            } else if regular_playlist {
                                40.
                            } else {
                                34.
                            }))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(heading_color))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.current_title()),
                    )
                    .child(
                        div()
                            .text_size(px(colors.font_size(14.)))
                            .text_color(rgba((heading_color << 8) | 0xbb))
                            .child(localized_format!(
                                "Треков: {count}  ·  {} мин",
                                "Tracks: {count}  ·  {} min",
                                duration / 60_000
                            )),
                    )
                    .children(
                        (playlist.is_some_and(|p| p.id != shard::favorites::FAVORITES_ID)
                            && !dense)
                            .then(|| {
                                div()
                                    .text_size(px(colors.font_size(12.)))
                                    .text_color(rgba((heading_color << 8) | 0x99))
                                    .child(tr("Нажмите на обложку, чтобы изменить оформление"))
                            }),
                    ),
            )
            .children(playlist.map(|playlist| {
                let id = playlist.id;
                let actions = playlist.clone();
                div()
                    .flex()
                    .gap(px(colors.spacing(8.)))
                    .items_center()
                    .children((id != shard::favorites::FAVORITES_ID).then(|| {
                        self.icon_button("playlist-appearance", "✎", false)
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.open_modal(Modal::PlaylistAppearance(id), window, cx)
                            }))
                    }))
                    .child(
                        self.icon_button("playlist-menu", "⋯", false)
                            .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                app.open_playlist_menu(
                                    actions.clone(),
                                    event.position(),
                                    window,
                                    cx,
                                )
                            })),
                    )
            }))
            .children(
                (playlist.is_none() && self.sync_service.is_some()).then(|| {
                    self.button(
                        "sync-library-header",
                        tr("Синхронизировать все треки"),
                        false,
                    )
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.request_sync(shard::sync::SyncSelection::Library, window, cx)
                    }))
                }),
            )
            .into_any_element()
    }

    pub(super) fn download_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let label = self.active_download.as_ref()?;
        if matches!(self.modal, Some(Modal::Downloads)) {
            return None;
        }
        let colors = self.colors();
        let progress = self.job_progress.as_ref();
        let known =
            progress.is_some_and(|p| p.total > 1 || p.current_title.is_none() && p.total > 0);
        let fraction = progress
            .filter(|p| p.total > 0)
            .map(|p| p.completed as f32 / p.total as f32)
            .unwrap_or(0.);
        let phase = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            % 2400;
        let bar = div()
            .relative()
            .h(px(3.))
            .w_full()
            .rounded(px(colors.radius(999.)))
            .overflow_hidden()
            .bg(colors.surface(colors.border))
            .child(
                div()
                    .absolute()
                    .h_full()
                    .rounded(px(colors.radius(999.)))
                    .bg(rgb(colors.accent))
                    .left(relative(if known {
                        0.
                    } else {
                        phase as f32 / 2400. * 0.75
                    }))
                    .w(relative(if known { fraction.clamp(0., 1.) } else { 0.25 })),
            );
        let mut card =
            div()
                .id("download-card")
                .flex_shrink_0()
                .p(px(colors.spacing(12.)))
                .rounded(px(colors.radius(8.)))
                .bg(colors.surface(colors.input))
                .border_1()
                .border_color(colors.stroke())
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(8.)))
                        .child(div().flex_1().text_size(px(colors.font_size(12.))).text_color(rgb(colors.text)).child(
                            if self.download_cancel.is_some() {
                                tr("↓ Загрузка")
                            } else {
                                tr("Обработка")
                            },
                        ))
                        .child(
                            div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                                progress
                                    .filter(|p| p.total > 0)
                                    .map(|p| format!("{}/{}", p.completed, p.total))
                                    .unwrap_or("…".into()),
                            ),
                        ),
                )
                .child(
                    div()
                        .my(px(colors.spacing(8.)))
                        .text_size(px(colors.font_size(12.)))
                        .text_color(rgb(colors.muted))
                        .text_ellipsis()
                        .overflow_hidden()
                        .child(
                            progress
                                .and_then(|p| p.current_title.clone())
                                .unwrap_or(label.clone()),
                        ),
                )
                .child(bar)
                .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                    localized_format!(
                        "В ожидании: {} · Открыть загрузки",
                        "Waiting: {} · Open downloads",
                        self.pending_downloads.len()
                    ),
                ))
                .on_click(
                    cx.listener(|app, _, window, cx| app.open_modal(Modal::Downloads, window, cx)),
                );
        if let Some(cancel) = &self.download_cancel {
            let token = cancel.clone();
            card = card.child(
                div()
                    .id("cancel-mini-download")
                    .relative()
                    .mt(px(colors.spacing(8.)))
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.muted))
                    .child(if cancel.load(Ordering::Relaxed) {
                        tr("Останавливаем…")
                    } else {
                        tr("Остановить")
                    })
                    .child(self.button_feedback(4.))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        token.store(true, Ordering::Relaxed);
                        cx.notify();
                    })),
            );
        }
        Some(card.into_any_element())
    }

    pub(super) fn notifications(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let colors = self.colors();
        if self.message.is_none() && self.error.is_none() {
            return None;
        }
        let has_error = self.error.is_some();
        let mut heading = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(colors.spacing(12.)))
            .child(
                div()
                    .text_color(rgb(if has_error { colors.error() } else { colors.accent }))
                    .child(if has_error { "!" } else { "✓" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(colors.font_size(14.)))
                    .when(has_error, |s| s.text_color(rgb(colors.error())))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(
                        if has_error {
                            self.errors.front().map(|entry| entry.summary.clone())
                                .unwrap_or_else(|| tr("Не удалось выполнить действие").into())
                        } else {
                            self.message.clone().unwrap_or_default()
                        },
                    ),
            );
        if has_error {
            heading = heading.child(
                div()
                    .id("error-details")
                    .relative()
                    .text_size(px(colors.font_size(12.)))
                    .cursor_pointer()
                    .text_color(rgb(colors.muted))
                    .hover(move |s| s.text_color(rgb(colors.text)))
                    .child(if self.error_details_open {
                        tr("Свернуть")
                    } else {
                        tr("Подробнее")
                    })
                    .child(self.button_feedback(4.))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.error_details_open = !app.error_details_open;
                        cx.notify();
                    })),
            );
            let details = self.error.clone().unwrap_or_default();
            heading = heading.child(self.button("copy-notification-error", &localized_format!("Копировать", "Copy"), false)
                .on_click(cx.listener(move |app, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(details.clone()));
                    app.message = Some(localized_format!("Ошибка скопирована", "Error copied"));
                    cx.notify();
                })));
        }
        heading = heading.child(self.button("open-error-log", tr("Журнал ошибок"), false)
            .on_click(cx.listener(|app, _, window, cx| app.open_modal(Modal::ErrorLog, window, cx))));
        heading = heading.child(
            self.icon_button("close-notification", "×", false)
                .on_click(cx.listener(|app, _, _, cx| app.close_notifications(cx))),
        );
        let mut banner = div()
            .min_w_0()
            .flex_shrink_0()
            .rounded(px(colors.radius(8.)))
            .bg(colors.surface(colors.button))
            .border_1()
            .border_color(colors.stroke())
            .when(has_error && colors.is_aero(), |s| s.bg(rgb(0xfff4f4)).border_color(rgb(colors.error())))
            .px(px(colors.spacing(12.)))
            .py(px(colors.spacing(8.)))
            .child(heading);
        if self.error_details_open
            && let Some(error) = &self.error
        {
            banner = banner.child(
                div()
                    .id("notification-details")
                    .mt(px(colors.spacing(12.)))
                    .max_h(px(128.))
                    .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.error()))
                    .child(error.clone()),
            );
        }
        Some(banner.into_any_element())
    }

    fn track_row(
        &self,
        track: Track,
        index: usize,
        state: &crate::player::PlaybackState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let active = state.track_id == Some(track.id);
        let id = track.id;
        let clicked = track.clone();
        let menu = track.clone();
        let favorite = self.favorite_ids.contains(&id);
        let selected = self.selection.contains(id);
        div()
            .id(("track", id as u64))
            .w_full()
            .flex()
            .items_center()
            .gap(px(colors.spacing(12.)))
            .px(px(colors.spacing(12.)))
            .py(px(colors.spacing(8.)))
            .rounded(px(colors.radius(8.)))
            .border_1()
            .border_color(if selected { rgb(colors.accent).into() } else if active || colors.glass { colors.stroke() } else { rgba(0x00000000).into() })
            .cursor_pointer()
            .bg(if active || selected {
                self.surface(colors.active)
            } else if colors.glass {
                self.panel_surface()
            } else if self.active_background().is_some() {
                rgba((colors.bg << 8) | 0x35).into()
            } else {
                rgb(colors.bg).into()
            })
            .hover(move |s| s.border_color(rgb(colors.hover_border)))
            .when(colors.is_aero(), |s| s.group("webcore-control").relative().bg(if active || selected { aero::gel(colors, true) } else { colors.panel_surface().into() })
                .border_color(colors.stroke()).when(active || selected, |s| s.child(aero::material(12., true))))
            .child(if self.selection.active {
                self.selection_checkbox(id, cx).into_any_element()
            } else {
                div()
                    .w_7()
                    .flex_shrink_0()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(if active { colors.accent } else { colors.muted }))
                    .child(if active {
                        if state.paused {
                            "▶".into()
                        } else {
                            "Ⅱ".into()
                        }
                    } else {
                        format!("{:02}", index + 1)
                    }).into_any_element()
            })
            .child(self.track_artwork(&track, 40.))
            .child(self.track_caption(&track, active))
            .child(
                div()
                    .w_12()
                    .flex_shrink_0()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.muted))
                    .child(format_duration(track.duration_ms)),
            )
            .child(
                div()
                    .id(("favorite-track", id as u64))
                    .relative()
                    .size_8()
                    .flex_shrink_0()
                    .rounded(px(colors.radius(8.)))
                    .when(colors.glass, |s| s.rounded(px(colors.radius(999.))).border_1().border_color(colors.stroke())
                        .bg(colors.surface(colors.button)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(colors.surface(colors.button_hover)))
                    .child(
                        svg()
                            .path(self.style_icon(if favorite {
                                "icons/heart.svg"
                            } else {
                                "icons/heart-outline.svg"
                            }))
                            .size_5()
                            .text_color(rgb(if favorite {
                                colors.accent
                            } else {
                                colors.muted
                            })),
                    )
                    .child(self.button_feedback(if colors.glass { 100. } else { 8. }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        app.toggle_favorite(id, cx);
                    })),
            )
            .child(
                self.icon_button(("track-menu", id as u64), "⋯", false)
                    .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        app.open_track_menu(menu.clone(), event.position(), window, cx);
                    })),
            )
            .on_click(cx.listener(move |app, _, _, cx| {
                if app.selection.active {
                    app.toggle_track_selection(id, cx);
                } else {
                    app.play(clicked.clone(), cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    app.open_track_menu(track.clone(), event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    fn queue_panel(&self, full_width: bool, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let state = self.player.state();
        let current = state.track_id.and_then(|id| self.find_playback_track(id));
        let mut panel = div()
            .id("queue-panel")
            .w(px(288.))
            .when(full_width, |s| s.w_full().flex_1().min_w_0())
            .h_full()
            .min_h_0()
            .overflow_hidden()
            .flex_shrink_0()
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_l_1()
            .border_color(colors.stroke())
            .when(colors.glass, |s| s.bg(rgba(0)).border_0())
            .p(px(colors.spacing(20.)))
            .flex()
            .flex_col()
            .gap(px(colors.spacing(16.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(colors.font_size(18.)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Очередь")),
                    )
                    .child(
                        self.icon_button("hide-queue", "×", false)
                            .on_click(cx.listener(|app, _, _, cx| app.toggle_queue(cx))),
                    ),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.muted))
                    .child(tr("СЕЙЧАС ИГРАЕТ")),
            );
        if let Some(track) = current {
            panel = panel.child(
                div()
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(8.)))
                    .bg(colors.surface(colors.active))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .child(self.track_artwork(track, 42.))
                    .child(self.track_caption(track, true)),
            );
        } else {
            panel = panel.child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.muted))
                    .child(tr("Выберите трек или нажмите «Слушать»")),
            );
        }
        panel =
            panel
                .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                    localized_format!("ДАЛЕЕ · {}", "UP NEXT · {}", state.queue.upcoming().len()),
                ))
                .child(
                    div()
                        .text_size(px(colors.font_size(14.)))
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(self.playback_context.clone()),
                );
        if state.queue.upcoming().is_empty() {
            panel = panel.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(colors.spacing(12.)))
                    .child(
                        div()
                            .text_color(rgb(colors.muted))
                            .text_size(px(colors.font_size(14.)))
                            .child(tr("В очереди пока пусто")),
                    )
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(tr("Выберите подборку или добавьте трек через меню ⋯")),
                    ),
            );
        } else {
            let queue = state.queue.clone();
            panel = panel.child(
                uniform_list(
                    "queue-scroll",
                    queue.upcoming().len(),
                    cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| {
                                let id = queue.upcoming()[index];
                                let mut row = div()
                                    .id(("queued", id as u64))
                                    .w_full()
                                    .h(px(64.))
                                    .flex()
                                    .items_center()
                                    .gap(px(colors.spacing(8.)))
                                    .p(px(colors.spacing(8.)))
                                    .rounded(px(colors.radius(8.)))
                                    .border_1()
                                    .border_color(colors.stroke())
                                    .cursor_pointer()
                                    .hover(move |s| s.border_color(rgb(colors.hover_border)))
                                    .child(
                                        div()
                                            .w_5()
                                            .text_size(px(colors.font_size(12.)))
                                            .text_color(rgb(colors.muted))
                                            .child((index + 1).to_string()),
                                    );
                                if let Some(track) = app.find_playback_track(id) {
                                    row = row
                                        .child(app.track_artwork(track, 32.))
                                        .child(app.track_caption(track, false));
                                }
                                row.child(
                                    app.icon_button(("unqueue", id as u64), "×", false)
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            cx.stop_propagation();
                                            app.player.remove(id);
                                        })),
                                )
                                .on_click(cx.listener(move |app, _, _, _| app.player.select(id)))
                            })
                            .collect()
                    }),
                )
                .flex_1()
                .min_h_0()
                .when(colors.glass, |mut list| {
                    list.style().overflow_fade = Some(px(12.));
                    list
                }),
            );
        }
        panel
            .with_animation(
                "queue-enter",
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |panel, t| panel.opacity(t),
            )
            .into_any_element()
    }

    pub(super) fn slider(
        &self,
        id: &'static str,
        kind: SliderKind,
        value: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.preferences.visual_style.is_retro() {
            return self.retro_slider(id, kind, value, cx);
        }
        let colors = self.colors();
        let weak = cx.weak_entity();
        let header = kind.is_header();
        if colors.is_aero() && !header { return self.aero_slider(id, kind, value, cx); }
        let color = self.header_color_state(self.background_scope());
        let stops: Vec<Hsla> = match kind {
            SliderKind::HeaderHue => (0..=6)
                .map(|step| hsla(step as f32 / 6., 1., 0.5, 1.))
                .collect(),
            SliderKind::HeaderSaturation => vec![
                hsla(color.h, 0., color.l, 1.),
                hsla(color.h, 1., color.l, 1.),
            ],
            SliderKind::HeaderLightness => vec![
                hsla(0., 0., 0., 1.),
                hsla(color.h, color.s, 0.5, 1.),
                hsla(0., 0., 1., 1.),
            ],
            _ => Vec::new(),
        };
        div()
            .id(id)
            .relative()
            .h(px(20.))
            .w_full()
            .cursor_pointer()
            .flex()
            .items_center()
            .child(
                div()
                    .h(px(if header { 12. } else { 4. }))
                    .w_full()
                    .rounded(px(colors.radius(999.)))
                    .bg(colors.surface(colors.border))
                    .flex()
                    .overflow_hidden()
                    .children(stops.windows(2).map(|pair| {
                        div().h_full().flex_1().bg(linear_gradient(
                            90.,
                            linear_color_stop(pair[0], 0.),
                            linear_color_stop(pair[1], 1.),
                        ))
                    }))
                    .children((!header).then(|| {
                        div()
                            .h_full()
                            .w(relative(value.clamp(0., 1.)))
                            .rounded(px(colors.radius(999.)))
                            .bg(rgb(colors.accent))
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left(relative(value.clamp(0., 1.)))
                    .ml(px(-4.))
                    .size_2()
                    .rounded(px(colors.radius(999.)))
                    .bg(rgb(colors.text)),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let _ = weak
                            .update(cx, |app, _| app.slider_bounds[kind.index()] = Some(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if kind.is_header() && app.busy.is_some() {
                        return;
                    }
                    app.dragging_slider = Some(kind);
                    app.change_slider(kind, event.position, cx);
                }),
            )
            .on_scroll_wheel(cx.listener(move |app, event: &ScrollWheelEvent, _, cx| {
                if matches!(kind, SliderKind::Volume) {
                    let delta = event.delta.pixel_delta(px(20.)).y / px(20.);
                    let step = if event.modifiers.shift { 0.001 } else { 0.01 };
                    if delta != 0. {
                        app.set_volume(app.preferences.volume + delta.signum() * step, cx);
                        app.save_preferences();
                    }
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }

    pub(super) fn change_slider(
        &mut self,
        kind: SliderKind,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.slider_bounds[kind.index()] else {
            return;
        };
        if bounds.size.width <= px(0.) {
            return;
        }
        let value = ((position.x - bounds.left()) / bounds.size.width).clamp(0., 1.);
        match kind {
            SliderKind::TerminalBackgroundHue | SliderKind::TerminalBackgroundSaturation | SliderKind::TerminalBackgroundLightness
                | SliderKind::TerminalAccentHue | SliderKind::TerminalAccentSaturation | SliderKind::TerminalAccentLightness => {
                let index = usize::from(kind.index() >= 14);
                let mut color = self.terminal_color_drafts[index];
                match kind {
                    SliderKind::TerminalBackgroundHue | SliderKind::TerminalAccentHue => color.h = value,
                    SliderKind::TerminalBackgroundSaturation | SliderKind::TerminalAccentSaturation => color.s = value,
                    _ => color.l = value,
                }
                self.set_terminal_color(index, color, cx);
            }
            SliderKind::HeaderHue | SliderKind::HeaderSaturation | SliderKind::HeaderLightness => {
                let id = self.background_scope();
                let mut color = self.header_color_state(id);
                match kind {
                    SliderKind::HeaderHue => color.h = value,
                    SliderKind::HeaderSaturation => color.s = value,
                    _ => color.l = value,
                }
                self.header_color_draft = Some((id, color));
                self.input.update(cx, |input, cx| {
                    input.set_value(&format!("#{:06X}", Self::header_color_value(color)));
                    cx.notify();
                });
                cx.notify();
            }
            SliderKind::Volume => self.set_volume(value, cx),
            SliderKind::Balance => {
                self.preferences.balance = value * 2. - 1.;
                if self.preferences.balance.abs() < 0.04 { self.preferences.balance = 0.; }
                self.player.set_balance(self.preferences.balance);
                cx.notify();
            }
            SliderKind::CursorPetSpeed => {
                self.preferences.cursor_pet_speed = 20 + (value * 130.).round() as u16;
                cx.notify();
            }
            SliderKind::BackgroundBlur => {
                self.blur_preview = Some((value * 40.).round() as u8);
                cx.notify();
            }
            SliderKind::GlassTransparency | SliderKind::GlassShading | SliderKind::GlassHighlights | SliderKind::GlassBlur => {
                let percent = (value * 100.).round() as u8;
                match kind {
                    SliderKind::GlassBlur => self.preferences.glass_settings.blur = (value * 40.).round() as u8,
                    SliderKind::GlassTransparency => self.preferences.glass_settings.transparency = percent,
                    SliderKind::GlassShading => self.preferences.glass_settings.shading = percent,
                    _ => self.preferences.glass_settings.highlights = percent,
                }
                self.refresh_visual_preferences(cx);
            }
        }
    }

    fn finish_slider(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.dragging_slider.take() else {
            return;
        };
        match Some(kind) {
            Some(SliderKind::BackgroundBlur) => {
                if let Some(blur) = self.blur_preview.take() {
                    self.apply_background_blur(self.background_scope(), blur, cx);
                }
            }
            Some(
                SliderKind::HeaderHue | SliderKind::HeaderSaturation | SliderKind::HeaderLightness,
            ) => {
                if let Some((id, color)) = self.header_color_draft {
                    self.set_playlist_color(id, Some(Self::header_color_value(color)), cx);
                }
            }
            Some(SliderKind::Volume | SliderKind::Balance | SliderKind::CursorPetSpeed | SliderKind::GlassTransparency
                | SliderKind::GlassShading | SliderKind::GlassHighlights | SliderKind::GlassBlur
                | SliderKind::TerminalBackgroundHue | SliderKind::TerminalBackgroundSaturation | SliderKind::TerminalBackgroundLightness
                | SliderKind::TerminalAccentHue | SliderKind::TerminalAccentSaturation | SliderKind::TerminalAccentLightness) => self.save_preferences(),
            None => {}
        }
        cx.notify();
    }

    fn footer(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        if self.preferences.visual_style.is_retro() { return self.retro_player(false, cx); }
        if compact { return self.compact_player(false, cx); }
        let colors = aero::player_palette(self.colors());
        let state = self.player.state();
        let current = state.track_id.and_then(|id| self.find_playback_track(id));
        let mut caption = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(colors.spacing(12.)))
            .children(
                current.map(|track| self.track_artwork(track, if compact { 36. } else { 48. })),
            );
        caption = if let Some(track) = current {
            let id = track.id;
            let favorite = self.favorite_ids.contains(&id);
            caption
                .child(self.player_caption(track))
                .child(
                    self.icon_button("ignore-playing-track", "⊘", self.ignored_ids.contains(&id))
                        .when(id < 0, |s| s.invisible())
                        .tooltip(|_, cx| {
                            cx.new(|_| {
                                super::sidebar::SidebarTooltip(tr("Игнорировать трек").into())
                            })
                            .into()
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if id > 0 {
                                app.set_track_ignored(id, true, cx);
                            }
                        })),
                )
                .child(
                    div()
                        .id("favorite-playing-track")
                        .relative()
                        .size_8()
                        .flex_shrink_0()
                        .rounded(px(colors.radius(8.)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                        .child(
                            svg()
                                .path(self.style_icon(if favorite {
                                    "icons/heart.svg"
                                } else {
                                    "icons/heart-outline.svg"
                                }))
                                .size_5()
                                .text_color(rgb(if favorite {
                                    colors.accent
                                } else {
                                    colors.muted
                                })),
                        )
                        .child(self.button_feedback(8.))
                        .when(id > 0, |s| {
                            s.on_click(
                                cx.listener(move |app, _, _, cx| app.toggle_favorite(id, cx)),
                            )
                        })
                        .when(id < 0, |s| s.invisible()),
                )
        } else {
            caption.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(colors.font_size(14.))).child(tr("Музыка всегда рядом")))
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .mt(px(colors.spacing(4.)))
                            .text_color(rgb(colors.muted))
                            .child(tr("Выберите трек в библиотеке")),
                    ),
            )
        };
        let transport =
            div()
                .w_full()
                .max_w(px(560.))
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(colors.spacing(4.)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(colors.spacing(8.)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(colors.spacing(8.)))
                                .child(self.playback_mode_control("shuffle-player", 32., cx))
                                .child(self.icon_button("previous", "‹‹", false).on_click(
                                    cx.listener(|app, _, _, cx| {
                                        app.player.previous();
                                        cx.notify();
                                    }),
                                )),
                        )
                        .child(
                            div()
                                .id("toggle-play")
                                .relative()
                                .size_10()
                                .rounded(px(colors.radius(999.)))
                                .bg(rgb(colors.accent))
                                .text_color(rgb(colors.bg))
                                .when(colors.glass, |s| {
                                    s.border_1()
                                        .border_color(colors.stroke())
                                        .bg(colors.surface(colors.button_hover))
                                        .text_color(rgb(colors.text))
                                        .child(styles::glass_material(20., true))
                                })
                                .when(colors.is_aero(), |s| s.group("webcore-control").size(px(48.)).bg(aero::gel(colors, true)).text_color(rgb(colors.text))
                                    .border_1().border_color(colors.stroke()).shadow(aero::shadow(true))
                                    .child(aero::material(0., true)).hover(|s| s.shadow(aero::shadow(true)))
                                    .active(move |s| s.bg(rgb(colors.active))))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(colors.font_size(18.)))
                                .child(if state.buffering {
                                    self.search_spinner("player-buffering", 20.)
                                } else {
                                    svg()
                                        .path(self.style_icon(if current.is_some() && !state.paused {
                                            "icons/pause.svg"
                                        } else {
                                            "icons/play.svg"
                                        }))
                                        .size_5()
                                        .into_any_element()
                                })
                                .child(self.button_feedback(20.))
                                .child(self.transport_button_probe(cx))
                                .on_click(cx.listener(|app, _, _, cx| app.toggle_playback(cx))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(colors.spacing(8.)))
                                .child(self.icon_button("next", "››", false).on_click(cx.listener(
                                    |app, _, _, cx| {
                                        app.player.next();
                                        cx.notify();
                                    },
                                )))
                                .child(self.icon_button("stop-player", "■", false).on_click(
                                    cx.listener(|app, _, _, cx| {
                                        app.player.stop();
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    self.icon_button(
                                        "repeat-player",
                                        match self.preferences.repeat {
                                            RepeatMode::Off => tr("↻ Выкл"),
                                            RepeatMode::All => tr("↻ Всё"),
                                            RepeatMode::One => tr("↻ Трек"),
                                        },
                                        self.preferences.repeat != RepeatMode::Off,
                                    )
                                    .w(px(76.))
                                    .text_size(px(colors.font_size(12.)))
                                    .on_click(cx.listener(|app, _, _, cx| app.cycle_repeat(cx))),
                                ),
                        ),
                )
                .child(self.progress_view());
        let volume_tools = div()
            .w(px(if compact { 264. } else { 280. }))
            .max_w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(colors.spacing(8.)))
            .child(
                self.icon_button("expand-track", "⛶", self.now_playing_open)
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            super::sidebar::SidebarTooltip(localized_format!(
                                "Полный экран · F11",
                                "Fullscreen · F11"
                            ))
                        })
                        .into()
                    })
                    .on_click(cx.listener(|app, _, window, cx| app.toggle_now_playing(window, cx))),
            )
            .child(
                div()
                    .id("toggle-queue")
                    .relative()
                    .px(px(colors.spacing(8.)))
                    .py(px(colors.spacing(8.)))
                    .rounded(px(colors.radius(8.)))
                    .text_size(px(colors.font_size(12.)))
                    .cursor_pointer()
                    .text_color(rgb(if self.preferences.queue_visible {
                        colors.accent
                    } else {
                        colors.muted
                    }))
                    .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                    .child(tr("≡ Очередь"))
                    .child(self.button_feedback(8.))
                    .on_click(cx.listener(|app, _, _, cx| app.toggle_queue(cx))),
            )
            .child(
                self.icon_button(
                    "mute",
                    if self.preferences.volume == 0. {
                        "♩"
                    } else {
                        "♪"
                    },
                    self.preferences.volume == 0.,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    let volume = if app.preferences.volume == 0. {
                        app.last_volume
                    } else {
                        0.
                    };
                    app.set_volume(volume, cx);
                    app.save_preferences();
                })),
            )
            .child(div().flex_1().min_w_0().child(self.slider(
                "volume-slider",
                SliderKind::Volume,
                self.preferences.volume,
                cx,
            )))
            .child(div().w_12().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                if self.preferences.volume > 0. && self.preferences.volume < 0.1 {
                    format!("{:.1}%", self.preferences.volume * 100.)
                } else {
                    format!("{:.0}%", self.preferences.volume * 100.)
                },
            ));
        let footer = div()
            .flex_shrink_0()
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).bg(aero::player_chrome()).text_color(rgb(colors.text)).pt(px(28.)).child(aero::player_material()).child(aero::window_header("MUSIC.EXE", colors))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_t_1()
            .border_color(colors.stroke())
            .when(colors.glass, |s| s.bg(rgba(0)).border_0())
            .px(px(if compact { 16. } else { 24. }));
        if compact {
            footer
                .h(px(128.))
                .py(px(colors.spacing(8.)))
                .flex()
                .flex_col()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(16.)))
                        .child(caption)
                        .child(volume_tools),
                )
                .child(transport)
                .into_any_element()
        } else {
            // Equal side columns keep play/pause exactly on the window centre,
            // independent of the current title or volume controls' width.
            footer
                .h(px(if colors.is_aero() { 112. } else { 104. }
                    + if self.preferences.active_progress_pet() == shard::pets::ProgressPet::SleepingGirl { 48. } else { 0. }))
                .flex()
                .items_center()
                .gap(px(colors.spacing(20.)))
                .child(caption)
                .child(
                    div()
                        .w(relative(0.44))
                        .max_w(px(560.))
                        .flex_shrink_0()
                        .child(transport),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_end()
                        .child(volume_tools),
                )
                .into_any_element()
        }
    }
}

impl MusicApp {
    // The header is the first item of the virtual list, so it scrolls away with the tracks.
    fn collection_intro(
        &self,
        viewport: Size<Pixels>,
        empty: bool,
        state: &crate::player::PlaybackState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let compact = viewport.width < px(1100.);
        let dense = compact || viewport.height < px(700.);
        let short = viewport.height < px(620.);
        let active_context = state.track_id.is_some()
            && self.playback_playlist == self.selected_playlist
            && self.playback_context == self.current_title();
        let controls = div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(colors.spacing(12.)))
            .child(
                self.button(
                    "play-collection",
                    if active_context && !state.paused {
                        tr("Ⅱ  Пауза")
                    } else {
                        tr("▶  Слушать")
                    },
                    true,
                )
                .on_click(cx.listener(|app, _, _, cx| app.play_collection(cx))),
            )
            .child(self.playback_mode_control("shuffle-collection", 44., cx));
        let mut content = div()
            .id("collection-content")
            .w_full()
            .max_w(px(1120.))
            .min_w_0()
            .flex_shrink_0()
            .pt(px(if dense { 8. } else { 28. }))
            .pb(px(if dense { 8. } else { 16. }))
            .flex()
            .flex_col()
            .gap(px(if dense { 8. } else { 16. }))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(16.)))
                    .child(div().flex_1().min_w_0().child(self.search_controls(cx)))
                    .child(
                        self.button(
                            "import",
                            if compact {
                                tr("+  Музыка")
                            } else {
                                tr("+  Добавить музыку")
                            },
                            true,
                        )
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.open_modal(Modal::Import, window, cx)
                        })),
                    ),
            )
            .child(self.collection_header(dense, cx))
            .child(controls);
        content = content.children(self.notifications(cx));
        content = content.child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Треки")))
                .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                    if self.selected_playlist.is_some() {
                        tr("В порядке плейлиста")
                    } else {
                        tr("Недавно добавленные")
                    },
                )),
        );
        if empty {
            let searching = !self.search.read(cx).value().is_empty();
            content = content.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(colors.spacing(16.)))
                    .child(
                        div()
                            .text_size(px(44.))
                            .text_color(rgb(colors.muted))
                            .child("♫"),
                    )
                    .child(div().text_size(px(colors.font_size(18.))).child(if self.library_loading {
                        localized_format!("Загружаем треки…", "Loading tracks…")
                    } else if searching {
                        tr("Ничего не найдено").into()
                    } else {
                        tr("Здесь будет ваша музыка").into()
                    }))
                    .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(
                        if self.library_loading {
                            ""
                        } else if searching {
                            tr("Попробуйте другое название или исполнителя")
                        } else {
                            tr("Добавьте музыку или выберите треки из библиотеки")
                        },
                    )),
            );
        } else {
            content = content.children((!short).then(|| {
                div()
                    .flex_shrink_0()
                    .px(px(colors.spacing(12.)))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.muted))
                    .child(div().w_7().child("#"))
                    .child(div().flex_1().child(tr("НАЗВАНИЕ / ИСПОЛНИТЕЛЬ")))
                    .child(div().w_12().child(tr("ВРЕМЯ")))
                    .child(div().w(px(76.)))
            }));
        }
        content.into_any_element()
    }
}

impl Render for MusicApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors();
        if self.preferences.show_fps {
            if self.fps_counter.is_none() {
                self.fps_counter = Some(cx.new(|cx| super::fps::FpsCounter::new(window, cx)));
            }
        } else {
            self.fps_counter = None;
        }
        if !self.settings_open || self.settings_category != settings::SettingsCategory::Audio {
            self.audio_output_menu = None;
        }
        self.update_background_animation(window, cx);
        if self.image_cache_dirty {
            self.images.update(cx, |cache, cx| cache.clear(window, cx));
            self.image_cache_dirty = false;
        }
        for path in std::mem::take(&mut self.image_invalidations) {
            self.images
                .update(cx, |cache, cx| cache.remove_path(path, window, cx));
        }
        if self.storage_moving {
            return self.moving_storage_view(cx);
        }
        if self.storage_clearing {
            return div()
                .size_full()
                .bg(rgb(self.colors().bg))
                .text_color(rgb(self.colors().text))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(colors.spacing(16.)))
                .child(self.brand_mark(56.))
                .child(localized_format!("Очищаем хранилище…", "Clearing storage…"));
        }
        let colors = self.colors();
        let viewport = window.viewport_size();
        let compact = viewport.width < px(1100.);
        self.sync_glass_blur(window);
        self.configure_progress(window, cx);
        self.cursor_companion.update(cx, |view, cx| {
            view.configure(
                if self.preferences.visual_style.is_retro() { shard::pets::CursorPet::None } else { self.preferences.cursor_pet },
                self.preferences.cursor_pet_speed,
                window,
                cx,
            )
        });
        self.configure_pet_picker(window, cx);
        if self.library_body.is_none() {
            let parent = cx.weak_entity();
            let body = cx.new(|_| LibraryBody { parent });
            cx.observe(&cx.entity(), {
                let weak = body.downgrade();
                move |_, _, cx| {
                    let _ = weak.update(cx, |_, cx| cx.notify());
                }
            })
            .detach();
            self.library_body = Some(body);
        }
        let body = AnyView::from(self.library_body.as_ref().unwrap().clone())
            .cached(div().flex_1().min_h_0().w_full().style().clone());
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(colors.surface(colors.bg))
            .text_color(rgb(colors.text))
            .font_family("Segoe UI")
            .when(colors.is_aero(), |s| s.font_family("Consolas"))
            .when(self.preferences.visual_style.is_retro(), |s| s.font_family("Consolas"))
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_drop(cx.listener(|app, paths: &ExternalPaths, window, cx| {
                app.drop_tracks_json(paths, window, cx);
            }))
            .key_context("MusicApp")
            .on_action(cx.listener(|app, _: &FullscreenTrack, window, cx| {
                app.toggle_now_playing(window, cx)
            }))
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::select_all_tracks))
            .on_action(cx.listener(|app, _: &TogglePlayback, _, cx| app.toggle_playback(cx)))
            .on_action(cx.listener(|app, _: &NextTrack, _, cx| {
                app.player.next();
                cx.notify();
            }))
            .on_action(cx.listener(|app, _: &PreviousTrack, _, cx| {
                app.player.previous();
                cx.notify();
            }))
            .on_action(cx.listener(|app, _: &ToggleQueue, _, cx| app.toggle_queue(cx)))
            .on_action(cx.listener(|app, _: &VolumeUp, _, cx| {
                app.set_volume(app.preferences.volume + 0.01, cx);
                app.save_preferences();
            }))
            .on_action(cx.listener(|app, _: &VolumeDown, _, cx| {
                app.set_volume(app.preferences.volume - 0.01, cx);
                app.save_preferences();
            }))
            .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, window, cx| {
                app.cursor_companion
                    .update(cx, |view, cx| view.follow(event.position, window, cx));
                if let Some(kind) = app.dragging_slider {
                    app.change_slider(kind, event.position, cx);
                }
                if app.progress.read(cx).is_dragging() {
                    app.progress
                        .update(cx, |view, cx| view.drag(event.position, cx));
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    app.progress.update(cx, |view, cx| view.finish(cx));
                    app.finish_slider(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    app.progress.update(cx, |view, cx| view.finish(cx));
                    app.finish_slider(cx);
                }),
            )
            .flex()
            .flex_col()
            .children(self.is_glass().then(|| self.glass_backdrop()))
            .children(colors.is_aero().then(|| aero::backdrop(colors)))
            .children(self.active_background().map(|background| {
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(self.background_visual(background))
                    .child(div().absolute().inset_0().bg(rgba((colors.bg << 8) | 0x94)))
            }))
            .children((!window.is_fullscreen()).then(|| self.window_titlebar(window, cx)))
            .child(if mini_player::is_mini(viewport) {
                self.compact_player(true, cx)
            } else if self.now_playing_open {
                self.now_playing_view(viewport, cx)
            } else {
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body)
                    .child(self.footer(compact, cx))
                    .into_any_element()
            })
            .children(self.floating_update_notice(viewport, cx))
            .children(self.modal_view(viewport, cx))
            .children(self.context_menu_view(viewport, cx))
            .children(self.audio_output_menu_view(viewport, cx))
            .child(self.cursor_companion.clone())
            .children(colors.is_aero().then(aero::crt_overlay))
            .children(self.fps_counter.clone())
    }
}

impl MusicApp {
    pub(super) fn transport_button_probe(&self, cx: &mut Context<Self>) -> AnyElement {
        #[cfg(debug_assertions)]
        {
            let weak = cx.weak_entity();
            canvas(move |bounds, _, cx| {
                let _ = weak.update(cx, |app, _| app.transport_play_bounds = Some(bounds));
            }, |_, _, _, _| {}).absolute().inset_0().into_any_element()
        }
        #[cfg(not(debug_assertions))]
        { let _ = cx; div().into_any_element() }
    }

    pub(super) fn icon_button(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        active: bool,
    ) -> Stateful<Div> {
        self.icon_button_with_radius(id, label, active, if self.is_glass() { 100. } else { 8. })
    }

    pub(super) fn round_icon_button(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        active: bool,
    ) -> Stateful<Div> {
        self.icon_button_with_radius(id, label, active, 100.)
    }

    fn icon_button_with_radius(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        active: bool,
        radius: f32,
    ) -> Stateful<Div> {
        if self.preferences.visual_style.is_retro() {
            let label = match label {
                "▶" => "PLAY", "Ⅱ" => "PAUSE", "‹‹" => "PREV", "››" => "NEXT",
                "×" | "✕" => "X", "■" => "STOP", "✎" => "EDIT", "⊘" => "SKIP",
                "🗑" => "DEL", "⤨" => "SHUF", "↻" => "SYNC", "⋯" => "...", _ => label,
            };
            return self.retro_button(id, label.to_owned(), active);
        }
        let colors = self.colors();
        let path = match label {
            "⊘" => Some("icons/ban.svg"),
            "🗑" => Some("icons/trash.svg"),
            "▶" => Some("icons/play.svg"),
            "Ⅱ" => Some("icons/pause.svg"),
            "‹‹" => Some("icons/previous.svg"),
            "››" => Some("icons/next.svg"),
            "×" | "✕" => Some("icons/close.svg"),
            "⋯" => Some("icons/more.svg"),
            "✎" => Some("icons/edit.svg"),
            "⤨" => Some("icons/shuffle.svg"),
            "■" => Some("icons/stop.svg"),
            "↻" => Some("icons/refresh-cw.svg"),
            _ => None,
        };
        let radius = colors.radius(radius);
        let content = if let Some(path) = path {
            svg().path(self.style_icon(path)).size_5().into_any_element()
        } else {
            div().child(label.to_owned()).into_any_element()
        };
        div()
            .id(id)
            .size_8()
            .relative()
            .flex_shrink_0()
            .rounded(px(radius))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(18.))
            .text_color(rgb(if active { colors.accent } else { colors.muted }))
            .bg(if active {
                rgb(colors.active)
            } else {
                rgba(0x00000000)
            })
            .when(colors.glass, |s| s.rounded(px(colors.radius(999.))).border_1().border_color(colors.stroke())
                .bg(colors.surface(if active { colors.active } else { colors.button }))
                .shadow(styles::glass_shadow())
                .child(styles::glass_material(100., true)))
            .active(move |s| if colors.is_aero() { s.bg(rgb(colors.active)) } else { s.opacity(0.65) })
            .hover(move |s| {
                let s = s.bg(colors.surface(colors.button_hover)).text_color(rgb(colors.text));
                if colors.is_aero() { s.shadow(aero::shadow(true)) } else { s }
            })
            .when(colors.is_aero(), |s| s.group("webcore-control").bg(aero::gel(colors, active)).text_color(rgb(colors.text))
                .border_1().border_color(colors.stroke()).shadow(aero::shadow(false))
                .child(aero::material(radius, true))
                )
            .child(content)
            .child(self.button_feedback(radius))
    }

    pub(super) fn track_artwork(&self, track: &Track, size: f32) -> AnyElement {
        if self.preferences.visual_style == VisualStyle::Terminal {
            return div().w(px(size.min(24.))).h(px(20.)).flex_shrink_0().text_size(px(11.)).child("[~]").into_any_element();
        }
        if let Some((_, result)) = self.discovery.previews.get(&track.id) {
            return self.search_artwork(result, size);
        }
        let colors = self.colors();
        if !self
            .preview_paths
            .contains(&shard::artwork::track_path(&self.data_directory, track))
        {
            return div()
                .size(px(size))
                .flex_shrink_0()
                .rounded(px(colors.radius(8.)))
                .bg(colors.surface(colors.button))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(colors.icon("icons/music.svg"))
                        .size(px(size * 0.5))
                        .text_color(rgb(colors.muted)),
                )
                .into_any_element();
        }
        div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(colors.radius(8.)))
            .overflow_hidden()
            .child(
                img(shard::artwork::thumbnail_path(&shard::artwork::track_path(
                    &self.data_directory,
                    track,
                )))
                .image_cache(&self.images)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || {
                    div()
                        .size_full()
                        .bg(colors.surface(colors.button))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path(colors.icon("icons/music.svg"))
                                .size(px(size * 0.5))
                                .text_color(rgb(colors.muted)),
                        )
                        .into_any_element()
                }),
            )
            .into_any_element()
    }

    pub(super) fn track_caption(&self, track: &Track, _active: bool) -> Div {
        let colors = self.colors();
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(4.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .min_w_0()
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(colors.font_size(14.)))
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_color(rgb(colors.text))
                            .child(track.title.clone()),
                    )
                    .children(self.ignored_ids.contains(&track.id).then(|| {
                        div()
                            .flex_shrink_0()
                            .px(px(colors.spacing(8.)))
                            .rounded(px(colors.radius(6.)))
                            .text_size(px(10.))
                            .bg(colors.surface(colors.button))
                            .text_color(rgb(colors.muted))
                            .child(tr("Игнор"))
                    })),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.muted))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(if track.artist.is_empty() {
                        tr("Неизвестный исполнитель").into()
                    } else {
                        track.artist.clone()
                    }),
            )
    }
}

impl MusicApp {
    fn render_library_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        {
            self.library_renders += 1;
        }
        if self.preferences.visual_style.is_retro() {
            return self.retro_workspace(window.viewport_size(), cx);
        }
        let colors = self.colors();
        let viewport = window.viewport_size();
        let compact = viewport.width < px(1100.);
        let dense = compact || viewport.height < px(700.);
        let queue_page = self.preferences.queue_visible && viewport.width < px(1100.);
        let state = self.player.state();
        let query = self.search.read(cx).value();
        if self.collection_dirty
            || self.collection_query != query
            || self.scroll_context != self.selected_playlist
        {
            let tracks = self.filtered_tracks(cx);
            let ids: Vec<_> = tracks.iter().map(|track| track.id).collect();
            if self.scroll_context != self.selected_playlist
                || self.collection_query != query
                || self.collection_items != ids
            {
                self.collection_list.reset(tracks.len() + 1);
            }
            self.scroll_context = self.selected_playlist;
            self.collection_query = query;
            self.collection_items = ids;
            self.collection_tracks = Rc::new(tracks);
            self.collection_dirty = false;
        }
        let tracks = self.collection_tracks.clone();
        let empty = tracks.is_empty();
        let page = if queue_page {
            transitions::Page::Queue
        } else if self.settings_open {
            transitions::Page::Settings
        } else if self.discovery.online {
            transitions::Page::Search
        } else if self.home_open && self.search.read(cx).value().is_empty() {
            transitions::Page::Home
        } else {
            transitions::Page::Library(self.selected_playlist)
        };
        let content = list(
            self.collection_list.clone(),
            cx.processor(move |app, index: usize, _, cx| {
                if index == 0 {
                    app.collection_intro(viewport, empty, &state, cx)
                } else {
                    app.track_row(tracks[index - 1].clone(), index - 1, &state, cx)
                }
            }),
        )
        .size_full()
        .max_w(px(1120.))
        .min_h_0();
        let mut body = div()
            .relative()
            .size_full()
            .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s.overflow_hidden() })
            .flex()
            .min_h_0()
            .child(self.sidebar(compact || viewport.height < px(700.), cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(colors.glass, |mut s| {
                        s.style().overflow_fade_x = Some(px(16.));
                        s.overflow_hidden()
                    })
                    .flex()
                    .justify_center()
                    .px(px(if colors.glass && self.settings_open { 0. } else if dense { 16. } else { 32. }))
                    .when(colors.is_aero(), |s| s.group("webcore-control").h_auto().mx(px(12.)).my(px(12.)).p(px(10.)).pt(px(34.)).rounded(px(0.))
                        .bg(colors.panel_surface()).shadow(aero::shadow(false)).child(aero::material(0., false))
                        .child(aero::window_header(if self.settings_open { "CONTROL PANEL" } else if self.discovery.online { "WEB.EXE" }
                            else if self.home_open { "SHARD.EXE / HOME" } else { "PLAYLIST.EXE" }, colors)))
                    .child(transitions::PageTransition::content(page,
                        if queue_page {
                            self.queue_panel(true, cx)
                        } else if self.library_loading && self.playlists.is_empty() && !self.settings_open
                        {
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(colors.muted))
                                .child(localized_format!(
                                    "Загружаем библиотеку…",
                                    "Loading library…"
                                ))
                                .into_any_element()
                        } else if self.settings_open {
                            self.settings_view(if dense { 16. } else { 32. }, cx)
                        } else if self.discovery.online {
                            self.online_search_view(cx)
                        } else if self.home_open && self.search.read(cx).value().is_empty() {
                            self.home_view(viewport, cx)
                        } else {
                            content.into_any_element()
                        },
                    ))
                    .children(
                        (!queue_page && !self.home_open && !self.settings_open && !self.discovery.online && {
                            let top = self.collection_list.logical_scroll_top();
                            top.item_ix > 0 || top.offset_in_item > px(180.)
                        })
                        .then(|| {
                            div()
                                .id("back-to-top")
                                .absolute()
                                .right_5()
                                .bottom_5()
                                .size_11()
                                .rounded(px(colors.radius(999.)))
                                .occlude()
                                .bg(rgb(colors.accent))
                                .text_color(rgb(colors.bg))
                                .when(!colors.style.is_retro(), |s| s.shadow_lg())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(colors.font_size(20.)))
                                .child("↑")
                                .on_click(cx.listener(|app, _, _, cx| {
                                    cx.stop_propagation();
                                    app.collection_list.scroll_to(ListOffset::default());
                                    cx.notify();
                                }))
                        }),
                    ),
            );
        if self.preferences.queue_visible && !queue_page {
            body = body.child(self.queue_panel(false, cx));
        }
        if self.selection.active {
            body = body.child(self.selection_panel((f32::from(viewport.width) * 0.38).clamp(220., 288.), cx));
        }
        body.into_any_element()
    }
}

pub(super) struct LibraryBody {
    parent: WeakEntity<MusicApp>,
}
impl Render for LibraryBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.parent
            .update(cx, |app, cx| app.render_library_body(window, cx))
            .unwrap_or_else(|_| div().into_any_element())
    }
}
