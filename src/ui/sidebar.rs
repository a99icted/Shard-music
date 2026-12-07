use super::*;

pub(super) struct SidebarTooltip(pub(super) String);
impl Render for SidebarTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.global::<UiTheme>().palette();
        div()
            .px(px(colors.spacing(12.)))
            .py(px(colors.spacing(8.)))
            .rounded(px(colors.radius(8.)))
            .bg(colors.elevated_surface())
            .border_1()
            .border_color(colors.stroke())
            .text_size(px(colors.font_size(14.)))
            .text_color(rgb(colors.text))
            .when(!colors.style.is_retro(), |s| s.shadow_lg())
            .child(self.0.clone())
    }
}

impl MusicApp {
    fn favorites_navigation(&self, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let active = !self.home_open
            && !self.settings_open
            && self.selected_playlist == Some(shard::favorites::FAVORITES_ID);
        let icon = svg()
            .path(self.style_icon("icons/heart.svg"))
            .size_5()
            .text_color(rgb(colors.accent));
        let mut item = if collapsed {
            self.sidebar_icon("favorites", tr("Избранное").into(), active)
                .child(icon)
        } else {
            div()
                .id("favorites")
                .relative()
                .flex_shrink_0()
                .px(px(colors.spacing(12.)))
                .py(px(colors.spacing(12.)))
                .rounded(px(colors.radius(8.)))
                .cursor_pointer()
                .bg(if active { colors.surface(colors.active) } else { self.panel_surface() })
                .when(colors.is_aero() && active, |s| s.bg(aero::gel(colors, true)).child(aero::material(12., true)))
                .text_color(rgb(if active { colors.accent } else { colors.text }))
                .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                .flex()
                .items_center()
                .gap(px(colors.spacing(8.)))
                .child(icon)
                .child(div().flex_1().child(tr("Избранное")))
                .child(div().text_size(px(colors.font_size(12.))).child(self.favorite_ids.len().to_string()))
                .child(self.button_feedback(8.))
        };
        item = item.on_click(cx.listener(|app, _, window, cx| {
            window.focus(&app.focus);
            app.set_search_mode(false, cx);
            app.settings_open = false;
            app.home_open = false;
            app.modal = None;
            app.selected_playlist = Some(shard::favorites::FAVORITES_ID);
            app.search.update(cx, |search, cx| {
                search.reset();
                cx.notify();
            });
            app.refresh(cx);
        }));
        if let Some(favorites) = self
            .playlists
            .iter()
            .find(|p| p.id == shard::favorites::FAVORITES_ID)
        {
            let actions = favorites.clone();
            item = item.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    app.open_playlist_menu(actions.clone(), event.position, window, cx);
                }),
            );
        }
        item.into_any_element()
    }

    fn sidebar_icon(&self, id: impl Into<ElementId>, title: String, active: bool) -> Stateful<Div> {
        let colors = self.colors();
        div()
            .id(id)
            .relative()
            .w_full()
            .h(px(48.))
            .flex_shrink_0()
            .rounded(px(colors.radius(8.)))
            .when(colors.glass, |s| s.rounded(px(colors.radius(999.))).child(styles::glass_material(24., false)))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(if active { colors.surface(colors.active) } else { self.panel_surface() })
                .when(colors.is_aero() && active, |s| s.bg(aero::gel(colors, true)).child(aero::material(12., true)))
            .text_color(rgb(if active { colors.accent } else { colors.muted }))
            .hover(move |s| {
                s.bg(colors.surface(colors.button_hover))
                    .text_color(rgb(colors.accent))
            })
            .tooltip(move |_, cx| cx.new(|_| SidebarTooltip(title.clone())).into())
            .child(self.button_feedback(8.))
    }

    fn collapsed_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div()
            .w(px(72.))
            .h_full()
            .flex_shrink_0()
            .p(px(colors.spacing(8.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_r_1()
            .border_color(colors.stroke())
            .when(colors.glass, |s| s.bg(rgba(0)).border_0())
            .flex()
            .flex_col()
            .items_center()
            .gap(px(colors.spacing(8.)))
            .child(self.sidebar_toggle(cx))
            .child(
                self.sidebar_icon(
                    "home-logo",
                    tr("Главная").into(),
                    self.home_open && !self.settings_open,
                )
                .child(self.brand_mark(36.))
                .on_click(cx.listener(|app, _, window, cx| {
                    app.set_search_mode(false, cx);
                    app.settings_open = false;
                    app.home_open = true;
                    app.modal = None;
                    app.refresh(cx);
                    window.focus(&app.focus);
                })),
            )
            .child(
                self.sidebar_icon(
                    "library",
                    tr("Все треки").into(),
                    !self.home_open && !self.settings_open && self.selected_playlist.is_none(),
                )
                .text_size(px(colors.font_size(20.)))
                .child(svg().path(self.style_icon("icons/library.svg")).size_5())
                .on_click(cx.listener(|app, _, window, cx| {
                    window.focus(&app.focus);
                    app.set_search_mode(false, cx);
                    app.settings_open = false;
                    app.home_open = false;
                    app.selected_playlist = None;
                    app.search.update(cx, |s, cx| {
                        s.reset();
                        cx.notify();
                    });
                    app.refresh(cx);
                })),
            )
            .child(self.favorites_navigation(true, cx))
            .child(
                self.sidebar_icon("new-playlist", tr("Создать плейлист").into(), false)
                    .text_size(px(colors.font_size(24.)))
                    .child("+")
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.open_modal(Modal::CreatePlaylist, window, cx)
                    })),
            )
            .child(
                div()
                    .id("playlist-scroll")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(colors.glass, |mut s| { s.style().overflow_fade = Some(px(24.)); s })
                    .children(
                        self.playlists
                            .iter()
                            .filter(|p| p.id != shard::favorites::FAVORITES_ID && p.mix_type.is_none())
                            .map(|playlist| {
                                let id = playlist.id;
                                let actions = playlist.clone();
                                self.sidebar_icon(
                                    ("playlist", id as u64),
                                    playlist.name.clone(),
                                    !self.settings_open
                                        && !self.home_open
                                        && self.selected_playlist == Some(id),
                                )
                                .mb(px(colors.spacing(4.)))
                                .child(self.playlist_artwork(playlist, 36.))
                                .on_click(cx.listener(move |app, _, window, cx| {
                                    window.focus(&app.focus);
                                    app.set_search_mode(false, cx);
                                    app.settings_open = false;
                                    app.home_open = false;
                                    app.selected_playlist = Some(id);
                                    app.search.update(cx, |s, cx| {
                                        s.reset();
                                        cx.notify();
                                    });
                                    app.refresh(cx);
                                }))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        app.open_playlist_menu(
                                            actions.clone(),
                                            event.position,
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                            }),
                    ),
            );
        if let Some(progress) = &self.sync_status.progress {
            let fraction = if progress.complete {
                1.
            } else if progress.total > 0 {
                progress.bytes as f32 / progress.total as f32
            } else {
                0.
            };
            view = view.child(
                self.sidebar_icon("compact-sync-progress", progress.title.clone(), false)
                    .flex_col()
                    .gap(px(colors.spacing(8.)))
                    .text_size(px(colors.font_size(12.)))
                    .child("⇄")
                    .child(
                        div()
                            .w_8()
                            .h(px(3.))
                            .rounded(px(colors.radius(999.)))
                            .overflow_hidden()
                            .bg(colors.surface(colors.border))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction.clamp(0., 1.)))
                                    .bg(rgb(colors.accent)),
                            ),
                    )
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.settings_open = true;
                        app.settings_category = settings::SettingsCategory::Synchronization;
                        cx.notify();
                    })),
            );
        }
        if self.active_download.is_some() {
            view = view.child(
                self.sidebar_icon("compact-download", tr("Загрузки").into(), false)
                    .text_size(px(colors.font_size(20.)))
                    .child(svg().path(self.style_icon("icons/download.svg")).size_5())
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.open_modal(Modal::Downloads, window, cx)
                    })),
            );
        }
        view.child(
            self.sidebar_icon("open-settings", tr("Настройки").into(), self.settings_open)
                .text_size(px(colors.font_size(20.)))
                .child(svg().path(self.style_icon("icons/settings.svg")).size_5())
                .on_click(cx.listener(|app, _, window, cx| {
                    app.settings_open = true;
                    app.modal = None;
                    app.blur_preview = None;
                    window.focus(&app.focus);
                    cx.notify();
                })),
        )
        .children(self.holiday_statistics_shortcut(true, cx))
        .into_any_element()
    }

    pub(super) fn sidebar_width(&self, compact: bool) -> f32 {
        if self.preferences.sidebar_collapsed {
            72.
        } else if compact {
            176.
        } else {
            224.
        }
    }

    fn sidebar_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = self.colors();
        div()
            .id("toggle-sidebar")
            .relative()
            .size_8()
            .rounded(px(colors.radius(8.)))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(colors.surface(colors.button_hover)))
            .child(
                svg()
                    .path(self.style_icon(if self.preferences.sidebar_collapsed {
                        "icons/panel-expand.svg"
                    } else {
                        "icons/panel-collapse.svg"
                    }))
                    .size_5()
                    .text_color(rgb(colors.muted)),
            )
            .tooltip(|_, cx| {
                cx.new(|_| SidebarTooltip(tr("Свернуть / развернуть боковую панель").into()))
                    .into()
            })
            .child(self.button_feedback(8.))
            .on_click(cx.listener(|app, _, _, cx| {
                app.preferences.sidebar_collapsed = !app.preferences.sidebar_collapsed;
                app.save_preferences();
                cx.notify();
            }))
    }

    pub(super) fn sidebar(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        if self.preferences.sidebar_collapsed {
            return self.collapsed_sidebar(cx);
        }
        let colors = self.colors();
        let selected = self.selected_playlist;
        let playlist_indices: Vec<_> = self
            .playlists
            .iter()
            .enumerate()
            .filter_map(|(index, playlist)| {
                (playlist.id != shard::favorites::FAVORITES_ID && playlist.mix_type.is_none()).then_some(index)
            })
            .collect();
        let mini_download =
            compact && self.active_download.is_some() && !matches!(self.modal, Some(Modal::Import));
        div()
            .w(px(self.sidebar_width(compact)))
            .h_full()
            .flex_shrink_0()
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_r_1()
            .border_color(colors.stroke())
            .when(colors.glass, |s| s.bg(rgba(0)).border_0())
            .p(px(if compact { 12. } else { 20. }))
            .flex()
            .flex_col()
            .gap(px(if mini_download { 4. } else { 8. }))
            .when(colors.is_aero(), |s| s.mx(px(8.)).my(px(12.)).h_auto().pt(px(32.)).px(px(10.))
                .child(aero::window_header("EXPLORER", colors)))
            .child(div().flex().justify_end().child(self.sidebar_toggle(cx)))
            .children((!mini_download).then(|| {
                div()
                    .id("home-logo")
                    .cursor_pointer()
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.set_search_mode(false, cx);
                        app.settings_open = false;
                        app.home_open = true;
                        app.modal = None;
                        app.search.update(cx, |search, cx| {
                            search.reset();
                            cx.notify();
                        });
                        app.refresh(cx);
                        window.focus(&app.focus);
                    }))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .mb(px(if compact { 12. } else { 28. }))
                    .mt(px(colors.spacing(8.)))
                    .child(self.brand_mark(if compact { 36. } else { 42. }))
                    .child(
                        div()
                            .text_size(px(colors.font_size(24.)))
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(if compact { 23. } else { 27. }))
                            .child(shard::app_identity::HEADER),
                    )
            }))
            .children(mini_download.then(|| {
                self.button("mini-home", tr("⌂ Главная"), false)
                    .py(px(colors.spacing(8.)))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.set_search_mode(false, cx);
                        app.settings_open = false;
                        app.home_open = true;
                        app.refresh(cx);
                    }))
            }))
            .child(
                div()
                    .id("library")
                    .relative()
                    .flex_shrink_0()
                    .px(px(colors.spacing(12.)))
                    .py(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(8.)))
                    .cursor_pointer()
                    .bg(colors.surface(if selected.is_none() {
                        colors.active
                    } else {
                        colors.panel
                    }))
                    .text_color(rgb(if selected.is_none() {
                        colors.accent
                    } else {
                        colors.text
                    }))
                    .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .child(
                        svg()
                            .path(self.style_icon("icons/library.svg"))
                            .size_5()
                            .text_color(rgb(colors.accent)),
                    )
                    .when(colors.is_aero() && selected.is_none() && !self.settings_open && !self.home_open, |s| s.bg(aero::gel(colors, true)).child(aero::material(12., true)))
                    .child(div().flex_1().child(tr("Все треки")))
                    .child(div().text_size(px(colors.font_size(12.))).child(self.tracks.len().to_string()))
                    .child(self.button_feedback(8.))
                    .on_click(cx.listener(|app, _, window, cx| {
                        window.focus(&app.focus);
                        app.set_search_mode(false, cx);
                        app.settings_open = false;
                        app.home_open = false;
                        app.selected_playlist = None;
                        app.search.update(cx, |s, cx| {
                            s.reset();
                            cx.notify();
                        });
                        app.refresh(cx);
                    })),
            )
            .child(self.favorites_navigation(false, cx))
            .child(
                div()
                    .mt(px(if compact { 12. } else { 28. }))
                    .mb(px(colors.spacing(8.)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(tr("ПЛЕЙЛИСТЫ")),
                    )
                    .child(
                        div()
                            .id("new-playlist")
                            .cursor_pointer()
                            .text_size(px(colors.font_size(18.)))
                            .text_color(rgb(colors.muted))
                            .hover(move |s| s.text_color(rgb(colors.accent)))
                            .child("+")
                            .on_click(cx.listener(|app, _, window, cx| {
                                app.open_modal(Modal::CreatePlaylist, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("playlist-scroll")
                    .flex_1()
                    .min_h(px(if mini_download { 48. } else { 0. }))
                    .overflow_hidden()
                    .when(colors.glass, |mut s| {
                        s.style().overflow_fade = Some(px(24.));
                        s.style().overflow_fade_x = Some(px(8.));
                        s
                    })
                    .child(
                        uniform_list(
                            "sidebar-playlists",
                            playlist_indices.len(),
                            cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|index| {
                                        let playlist = &app.playlists[playlist_indices[index]];
                                        let id = playlist.id;
                                        let delete = playlist.clone();
                                        div()
                                            .id(("playlist", id as u64))
                                            .relative()
                                            .px(px(colors.spacing(12.)))
                                            .py(px(colors.spacing(12.)))
                                            .mb(px(colors.spacing(4.)))
                                            .rounded(px(colors.radius(8.)))
                                            .cursor_pointer()
                                            .bg(colors.surface(if selected == Some(id) {
                                                colors.active
                                            } else {
                                                colors.panel
                                            }))
                                            .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap(px(colors.spacing(8.)))
                                                    .items_center()
                                                    .child(app.playlist_artwork(playlist, 24.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .overflow_hidden()
                                                            .text_ellipsis()
                                                            .child(playlist.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(colors.font_size(12.)))
                                                            .text_color(rgb(colors.muted))
                                                            .child(
                                                                playlist.track_count.to_string(),
                                                            ),
                                                    ),
                                            )
                                            .child(app.button_feedback(8.))
                                            .when(colors.is_aero() && selected == Some(id), |s| s.bg(aero::gel(colors, true)).child(aero::material(12., true)))
                                            .on_click(cx.listener(move |app, _, window, cx| {
                                                window.focus(&app.focus);
                                                app.set_search_mode(false, cx);
                                                app.settings_open = false;
                                                app.home_open = false;
                                                app.selected_playlist = Some(id);
                                                app.search.update(cx, |s, cx| {
                                                    s.reset();
                                                    cx.notify();
                                                });
                                                app.refresh(cx);
                                            }))
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                                                    cx.stop_propagation();
                                                    app.open_playlist_menu(delete.clone(), event.position, window, cx);
                                                }),
                                            )
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .size_full(),
                    ),
            )
            .children(self.sync_progress_card())
            .children(self.download_card(cx))
            .child(
                self.button("open-settings", "", self.settings_open)
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .child(svg().path(self.style_icon("icons/settings.svg")).size_5())
                    .child(tr("Настройки"))
                    .py(px(colors.spacing(8.)))
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.settings_open = true;
                        app.modal = None;
                        app.blur_preview = None;
                        window.focus(&app.focus);
                        cx.notify();
                    })),
            )
            .children(self.holiday_statistics_shortcut(false, cx))
            .children(if compact {
                None
            } else {
                self.update_notice(cx)
            })
            .into_any_element()
    }
}
