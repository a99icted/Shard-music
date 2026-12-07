use super::components::SliderKind;
use super::*;

/// Square, one-pixel light/shadow edges, shared by the Winamp modules.
pub(super) fn bevel(inset: bool, colors: Palette) -> Div {
    let (highlight, shadow) = colors.bevel_colors();
    let light = if inset { shadow } else { highlight };
    let dark = if inset { highlight } else { shadow };
    div()
        .relative()
        .border_1()
        .border_color(rgb(dark))
        .child(
            div()
                .id("bevel-top")
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(rgb(light))
                .group_active("retro-button", move |s| s.bg(rgb(dark))),
        )
        .child(
            div()
                .id("bevel-left")
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(light))
                .group_active("retro-button", move |s| s.bg(rgb(dark))),
        )
        .child(
            div()
                .id("bevel-bottom")
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(rgb(dark))
                .group_active("retro-button", move |s| s.bg(rgb(light))),
        )
        .child(
            div()
                .id("bevel-right")
                .absolute()
                .right_0()
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(dark))
                .group_active("retro-button", move |s| s.bg(rgb(light))),
        )
}

pub(super) fn panel_edges(colors: Palette) -> Div {
    let (light, dark) = if colors.style == VisualStyle::Winamp {
        colors.bevel_colors()
    } else {
        (colors.border, colors.border)
    };
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(rgb(light)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(light)),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(rgb(dark)),
        )
        .child(
            div()
                .absolute()
                .right_0()
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(rgb(dark)),
        )
}

impl MusicApp {
    fn terminal(&self) -> bool {
        self.preferences.visual_style == VisualStyle::Terminal
    }

    pub(super) fn retro_toolbar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(px(3.))
            .p(px(6.))
            .flex_shrink_0()
            .child(
                self.retro_nav_button(
                    "retro-nav-library",
                    localized_format!("БИБЛИОТЕКА", "LIBRARY"),
                    !self.settings_open && !self.discovery.online,
                )
                .on_click(cx.listener(|app, _, window, cx| {
                    app.preferences.queue_visible = false;
                    app.retro_navigate(None, cx);
                    app.save_preferences();
                    window.focus(&app.focus);
                })),
            )
            .child(
                self.retro_nav_button(
                    "retro-nav-music",
                    localized_format!("+ МУЗЫКА", "+ MUSIC"),
                    false,
                )
                .on_click(
                    cx.listener(|app, _, window, cx| app.open_modal(Modal::Import, window, cx)),
                ),
            )
            .child(
                self.retro_nav_button(
                    "retro-nav-settings",
                    localized_format!("НАСТРОЙКИ", "SETTINGS"),
                    self.settings_open,
                )
                .on_click(cx.listener(|app, _, window, cx| {
                    app.set_search_mode(false, cx);
                    app.preferences.queue_visible = false;
                    app.save_preferences();
                    app.settings_open = true;
                    app.home_open = false;
                    window.focus(&app.focus);
                    cx.notify();
                })),
            )
            .child(
                self.retro_nav_button(
                    "retro-nav-downloads",
                    localized_format!("ЗАГРУЗКИ", "DOWNLOADS"),
                    false,
                )
                .on_click(
                    cx.listener(|app, _, window, cx| app.open_modal(Modal::Downloads, window, cx)),
                ),
            )
            .child(
                self.retro_nav_button("retro-nav-web", "WEB", self.discovery.online)
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.settings_open = false;
                        app.set_search_mode(true, cx);
                    })),
            )
    }

    pub(super) fn retro_workspace(
        &mut self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.settings_open && !self.discovery.online {
            return self.retro_library(viewport, cx);
        }
        let colors = self.colors();
        let toolbar = self.retro_toolbar(cx);
        let page = if self.settings_open {
            self.settings_view(8., cx)
        } else {
            let search = self.online_search_view(cx);
            if self.terminal() {
                div()
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .relative()
                    .pt(px(20.))
                    .pb(px(16.))
                    .px(px(12.))
                    .child(tui::frame("WEB / SEARCH", colors))
                    .child(search)
                    .into_any_element()
            } else {
                div().size_full().min_w_0().min_h_0().relative().p(px(6.)).bg(rgb(colors.panel))
                    .child(panel_edges(colors)).child(search).into_any_element()
            }
        };
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(colors.bg))
            .font_family(colors.retro_font())
            .text_size(px(12.))
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .px(px(6.))
                    .pb(px(6.))
                    .child(page),
            )
            .into_any_element()
    }

    pub(super) fn retro_slider(
        &self,
        id: &'static str,
        kind: SliderKind,
        value: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let value = value.clamp(0., 1.);
        let weak = cx.weak_entity();
        let mut slider = div()
            .id(id)
            .relative()
            .h(px(20.))
            .w_full()
            .min_w_0()
            .cursor_pointer()
            .flex()
            .items_center();
        if self.terminal() {
            let weak = weak.clone();
            slider = slider.child(tui::gauge(value, colors.accent, move |bounds, cx| {
                let _ = weak.update(cx, |app, _| app.slider_bounds[kind.index()] = Some(bounds));
            }));
        } else {
            slider = slider
                .child(bevel(true, colors).h(px(5.)).w_full().bg(rgb(if colors.winamp_classic() { 0x808080 } else { 0x171720 })))
                .child(
                    div()
                        .absolute()
                        .left(px(5.))
                        .right(px(5.))
                        .h(px(11.))
                        .child(
                            bevel(false, colors)
                                .absolute()
                                .left(relative(value))
                                .ml(px(-5.))
                                .w(px(10.))
                                .h(px(11.))
                                .bg(rgb(if colors.winamp_classic() { colors.button } else { 0xb0b0c1 })),
                        ),
                );
        }
        slider
            .when(!self.terminal(), |s| {
                s.child(
                    canvas(
                        move |bounds, _, cx| {
                            let _ = weak.update(cx, |app, _| {
                                app.slider_bounds[kind.index()] = Some(bounds)
                            });
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if app.terminal()
                        && !app.slider_bounds[kind.index()]
                            .is_some_and(|bounds| bounds.contains(&event.position))
                    {
                        return;
                    }
                    if matches!(
                        kind,
                        SliderKind::HeaderHue
                            | SliderKind::HeaderSaturation
                            | SliderKind::HeaderLightness
                    ) && app.busy.is_some()
                    {
                        return;
                    }
                    app.dragging_slider = Some(kind);
                    app.change_slider(kind, event.position, cx);
                }),
            )
            .on_scroll_wheel(cx.listener(move |app, event: &ScrollWheelEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.)).y / px(20.);
                if delta == 0. {
                    return;
                }
                let step = delta.signum() * if event.modifiers.shift { 0.001 } else { 0.01 };
                if matches!(kind, SliderKind::Volume) {
                    app.set_volume(app.preferences.volume + step, cx);
                } else if matches!(kind, SliderKind::Balance) {
                    app.preferences.balance = (app.preferences.balance + step).clamp(-1., 1.);
                    app.player.set_balance(app.preferences.balance);
                    cx.notify();
                } else {
                    return;
                }
                app.save_preferences();
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    pub(super) fn retro_button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> Stateful<Div> {
        self.retro_control(id, label, active, false)
    }

    pub(super) fn retro_nav_button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> Stateful<Div> {
        self.retro_control(id, label, active, true)
    }

    fn retro_control(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        navigation: bool,
    ) -> Stateful<Div> {
        let terminal = self.terminal();
        let colors = self.colors();
        let label: SharedString = label.into();
        let button = if terminal { div() } else { bevel(false, colors) };
        button
            .id(id)
            .group("retro-button")
            .h(px(24.))
            .px(px(7.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .font_family(colors.retro_font())
            .text_size(px(11.))
            .line_height(px(16.))
            .cursor_pointer()
            .text_color(rgb(if active && colors.winamp_classic() { 0xffffff } else if active { colors.accent } else { colors.text }))
            .bg(rgb(if active {
                if colors.winamp_classic() { colors.accent } else { colors.active }
            } else if terminal {
                colors.bg
            } else {
                colors.button
            }))
            .hover(move |s| {
                s.bg(rgb(if active && colors.winamp_classic() {
                    colors.accent
                } else if terminal {
                    colors.active
                } else {
                    colors.button_hover
                }))
                .text_color(rgb(if active && colors.winamp_classic() {
                    0xffffff
                } else if terminal {
                    colors.accent
                } else {
                    colors.text
                }))
            })
            .active(move |s| s.bg(rgb(colors.active)).text_color(rgb(if colors.winamp_classic() { 0xffffff } else { colors.accent })))
            .when(terminal && navigation, |s| {
                s.child(
                    div()
                        .w(px(13.25))
                        .flex_shrink_0()
                        .child(if active { ">" } else { " " }),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(if terminal {
                        format!("[ {label} ]")
                    } else {
                        label.to_string()
                    }),
            )
    }

    pub(super) fn retro_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let terminal = self.terminal();
        let colors = self.colors();
        let mut titlebar = div()
            .h(px(28.))
            .pt(px(4.))
            .px(px(4.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(3.))
            .bg(rgb(colors.panel))
            .when(colors.winamp_classic() || colors.is_aero(), |s| s.bg(rgb(colors.accent)))
            .border_b_1()
            .border_color(rgb(colors.border));
        if mini_player::is_mini(window.viewport_size()) {
            titlebar = titlebar.child(self.mini_player_pin(cx));
        }
        titlebar = titlebar.child(
            div()
                .id("retro-window-drag")
                .flex_1()
                .min_w_0()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .flex()
                .items_center()
                .overflow_hidden()
                .text_size(px(11.))
                .text_color(rgb(if colors.winamp_classic() || colors.is_aero() { 0xffffff } else { colors.accent }))
                .child(if terminal { "SHARD" } else { "≡  S H A R D" }),
        );
        for (id, label, command) in [
            (
                "retro-minimize",
                "_",
                crate::desktop::WindowCommand::Minimize,
            ),
            (
                "retro-maximize",
                if window.is_maximized() { "-" } else { "+" },
                crate::desktop::WindowCommand::ToggleMaximize,
            ),
            ("retro-close", "x", crate::desktop::WindowCommand::Close),
        ] {
            titlebar = titlebar.child(
                self.retro_button(id, label, false)
                    .h(px(19.))
                    .px(px(5.))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        crate::desktop::window_command(window, command);
                    }),
            );
        }
        titlebar.into_any_element()
    }

    pub(super) fn retro_player(&self, standalone: bool, cx: &mut Context<Self>) -> AnyElement {
        let terminal = self.terminal();
        let colors = self.colors();
        let state = self.player.state();
        let playing = state.track_id.is_some() && !state.paused;
        let mut transport = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(3.))
            .child(
                self.retro_button(
                    "retro-previous",
                    if terminal {
                        if standalone { "PREV" } else { "< PREV" }
                    } else {
                        "|◀"
                    },
                    false,
                )
                .when(standalone, |s| s.px(px(4.)).h(px(22.)))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.player.previous();
                    cx.notify();
                })),
            )
            .child(
                self.retro_button(
                    "retro-play",
                    if terminal {
                        if standalone {
                            if playing { "PAUSE" } else { "PLAY" }
                        } else if playing {
                            "|| PAUSE"
                        } else {
                            "> PLAY"
                        }
                    } else if playing {
                        "Ⅱ"
                    } else {
                        "▶"
                    },
                    playing,
                )
                .w(px(if terminal {
                    if standalone { 62. } else { 88. }
                } else {
                    32.
                }))
                .when(standalone, |s| s.px(px(4.)).h(px(22.)))
                .relative()
                .child(self.transport_button_probe(cx))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.toggle_playback(cx);
                })),
            )
            .child(
                self.retro_button("retro-stop", if terminal { "STOP" } else { "■" }, false)
                    .when(standalone, |s| s.px(px(4.)).h(px(22.)))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.cancel_pending_preview();
                        app.player.stop();
                        cx.notify();
                    })),
            )
            .child(
                self.retro_button(
                    "retro-next",
                    if terminal {
                        if standalone { "NEXT" } else { "NEXT >" }
                    } else {
                        "▶|"
                    },
                    false,
                )
                .when(standalone, |s| s.px(px(4.)).h(px(22.)))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.player.next();
                    cx.notify();
                })),
            );
        if standalone {
            transport = transport.child(
                self.retro_button("retro-expand", if terminal { "EXPAND" } else { "↗" }, false)
                    .px(px(4.))
                    .h(px(22.))
                    .on_click(
                        cx.listener(|_, _, window, _| window.resize(size(px(1120.), px(760.)))),
                    ),
            );
        }
        let repeat = match self.preferences.repeat {
            RepeatMode::Off => "OFF",
            RepeatMode::All => "ALL",
            RepeatMode::One => "ONE",
        };
        let shuffle = if self.preferences.autoplay {
            "AUTO"
        } else if self.preferences.shuffle {
            "ON"
        } else {
            "OFF"
        };
        let modes = div()
            .flex()
            .gap(px(3.))
            .flex_wrap()
            .child(
                self.retro_button(
                    "retro-shuffle",
                    format!(
                        "{}SHUFFLE: {shuffle}",
                        if !terminal && self.preferences.shuffle {
                            "● "
                        } else {
                            ""
                        }
                    ),
                    self.preferences.shuffle,
                )
                .on_click(cx.listener(|app, _, _, cx| app.cycle_playback_mode(cx))),
            )
            .child(
                self.retro_button(
                    "retro-repeat",
                    format!(
                        "{}REPEAT: {repeat}",
                        if !terminal && self.preferences.repeat != RepeatMode::Off {
                            "● "
                        } else {
                            ""
                        }
                    ),
                    self.preferences.repeat != RepeatMode::Off,
                )
                .on_click(cx.listener(|app, _, _, cx| app.cycle_repeat(cx))),
            );
        let sliders = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(22.))
            .child(div().flex_shrink_0().child(if terminal {
                "VOL".into()
            } else {
                format!(
                    "VOL {:03}%",
                    (self.preferences.volume * 100.).round() as u32
                )
            }))
            .child(div().flex_1().min_w_0().child(self.slider(
                "retro-volume",
                SliderKind::Volume,
                self.preferences.volume,
                cx,
            )))
            .when(!terminal, |s| {
                s.child(div().flex_shrink_0().child(format!(
                    "BAL {}",
                    if self.preferences.balance.abs() < 0.01 {
                        "C".into()
                    } else {
                        format!(
                            "{}{:02}",
                            if self.preferences.balance < 0. {
                                "L"
                            } else {
                                "R"
                            },
                            (self.preferences.balance.abs() * 100.).round() as u32
                        )
                    }
                )))
                .child(div().flex_1().min_w_0().child(self.slider(
                    "retro-balance",
                    SliderKind::Balance,
                    (self.preferences.balance + 1.) / 2.,
                    cx,
                )))
            });
        let panel = if terminal {
            div().relative()
        } else {
            bevel(false, colors)
        };
        let mut panel = panel
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .p(px(6.))
            .when(terminal, |s| {
                s.pt(px(16.))
                    .pb(px(14.))
                    .px(px(12.))
                    .child(tui::frame("PLAYER", colors))
            })
            .flex()
            .flex_col()
            .gap(px(4.))
            .font_family(colors.retro_font())
            .text_size(px(11.))
            .line_height(px(16.))
            .bg(rgb(colors.panel))
            .child(self.progress_view())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(4.))
                    .child(transport)
                    .when(!standalone, |s| s.child(modes)),
            )
            .child(sliders);
        if standalone {
            panel = panel.flex_1().min_h_0().justify_center().gap(px(3.));
        }
        panel.into_any_element()
    }

    fn retro_navigate(&mut self, playlist: Option<i64>, cx: &mut Context<Self>) {
        self.set_search_mode(false, cx);
        self.home_open = false;
        self.settings_open = false;
        self.selected_playlist = playlist;
        self.search.update(cx, |search, cx| {
            search.reset();
            cx.notify();
        });
        self.refresh(cx);
    }

    pub(super) fn retro_library(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let terminal = self.terminal();
        let colors = self.colors();
        let state = self.player.state();
        let queue = self.preferences.queue_visible;
        let tracks = if queue {
            state
                .track_id
                .into_iter()
                .chain(state.queue.upcoming().iter().copied())
                .filter_map(|id| self.find_playback_track(id).cloned())
                .collect::<Vec<_>>()
        } else {
            self.filtered_tracks(cx)
        };
        let count = tracks.len();
        let duration = tracks
            .iter()
            .filter_map(|track| track.duration_ms)
            .map(|ms| ms.max(0))
            .sum::<i64>();
        let title = if queue {
            localized_format!("Очередь воспроизведения", "Playback queue")
        } else if self.home_open {
            tr("Все треки").into()
        } else {
            self.current_title()
        };
        let mut header = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(5.))
            .child(self.retro_toolbar(cx))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .px(px(6.))
                    .items_center()
                    .child(div().flex_1().min_w_0().child(self.search.clone()))
                    .child(
                        self.retro_nav_button(
                            "retro-queue",
                            localized_format!("ОЧЕРЕДЬ", "QUEUE"),
                            self.preferences.queue_visible,
                        )
                        .on_click(cx.listener(|app, _, _, cx| app.toggle_queue(cx))),
                    )
                    .child(
                        self.retro_button(
                            "retro-new-playlist",
                            localized_format!("+ ПЛЕЙЛИСТ", "+ PLAYLIST"),
                            false,
                        )
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.open_modal(Modal::CreatePlaylist, window, cx)
                        })),
                    ),
            );
        if viewport.width < px(760.) {
            header = header.child(
                div()
                    .id("retro-collection-tabs")
                    .h(px(26.))
                    .w_full()
                    .overflow_x_scroll()
                    .flex()
                    .gap(px(3.))
                    .children(self.playlists.iter().map(|playlist| {
                        let id = playlist.id;
                        self.retro_nav_button(
                            ("retro-tab", id as u64),
                            playlist.name.clone(),
                            self.selected_playlist == Some(id),
                        )
                        .on_click(cx.listener(
                            move |app, _, window, cx| {
                                app.retro_navigate(Some(id), cx);
                                window.focus(&app.focus);
                            },
                        ))
                    })),
            );
        }
        let mut collections = div()
            .id("retro-collections")
            .overflow_y_scroll()
            .w(px(190.))
            .h_full()
            .flex_shrink_0()
            .p(px(5.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .border_r_1()
            .border_color(rgb(colors.border))
            .when(terminal, |s| s.w_full().p_0().border_0())
            .when(!terminal, |s| {
                s.child(
                    div()
                        .py(px(5.))
                        .text_color(rgb(colors.muted))
                        .child("≡  PLAYLIST EDITOR"),
                )
            })
            .child(
                self.retro_nav_button(
                    "retro-all",
                    localized_format!("Все треки", "All tracks"),
                    self.selected_playlist.is_none(),
                )
                .justify_start()
                .on_click(cx.listener(|app, _, window, cx| {
                    app.retro_navigate(None, cx);
                    window.focus(&app.focus);
                })),
            );
        for playlist in &self.playlists {
            let id = playlist.id;
            let actions = playlist.clone();
            collections = collections.child(
                self.retro_nav_button(
                    ("retro-collection", id as u64),
                    playlist.name.clone(),
                    self.selected_playlist == Some(id),
                )
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .justify_start()
                .text_ellipsis()
                .on_click(cx.listener(move |app, _, window, cx| {
                    app.retro_navigate(Some(id), cx);
                    window.focus(&app.focus);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                        app.open_playlist_menu(actions.clone(), event.position, window, cx);
                    }),
                ),
            );
        }
        let collections = if terminal {
            div()
                .w(px(214.))
                .h_full()
                .min_h_0()
                .flex_shrink_0()
                .relative()
                .pt(px(20.))
                .pb(px(16.))
                .px(px(10.))
                .child(tui::frame("COLLECTIONS", colors))
                .child(collections)
                .into_any_element()
        } else {
            collections.into_any_element()
        };
        let track_list = uniform_list(
            "retro-tracks",
            count,
            cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|index| {
                        let track = tracks[index].clone();
                        let id = track.id;
                        let active = state.track_id == Some(id);
                        let actions = track.clone();
                        let ignored = app.ignored_ids.contains(&id);
                        let selected = app.selection.contains(id);
                        let mut row = div()
                            .id(("retro-track", id as u64))
                            .w_full()
                            .h(px(27.))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .cursor_pointer()
                            .overflow_hidden()
                            .text_color(rgb(if active && colors.winamp_classic() {
                                0xffffff
                            } else if active && terminal {
                                colors.bg
                            } else if active {
                                colors.accent
                            } else if ignored {
                                colors.muted
                            } else {
                                colors.text
                            }))
                            .bg(rgb(if active {
                                if terminal || colors.winamp_classic() { colors.accent } else { 0x282839 }
                            } else {
                                colors.input
                            }))
                            .hover(move |s| {
                                s.bg(rgb(if active && (terminal || colors.winamp_classic()) {
                                    colors.accent
                                } else {
                                    colors.active
                                }))
                            })
                            .child(div().w(px(45.)).flex_shrink_0().child(format!(
                                "{} {:03}",
                                if selected {
                                    "*"
                                } else if active {
                                    ">"
                                } else {
                                    " "
                                },
                                index + 1
                            )))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!(
                                        "{} - {}{}",
                                        track.artist,
                                        track.title,
                                        if ignored { " [SKIP]" } else { "" }
                                    )),
                            );
                        row = row.child(
                            div()
                                .w(px(45.))
                                .flex_shrink_0()
                                .text_right()
                                .child(format_duration(track.duration_ms)),
                        );
                        row.on_click(cx.listener(move |app, _, window, cx| {
                            window.focus(&app.focus);
                            if app.selection.active && !queue {
                                app.select_track(id, cx);
                            } else if queue {
                                app.player.select(id);
                                cx.notify();
                            } else {
                                app.play(track.clone(), cx);
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                                app.open_track_menu(actions.clone(), event.position, window, cx);
                            }),
                        )
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let list_panel = if terminal {
            div()
                .relative()
                .pt(px(18.))
                .pb(px(16.))
                .px(px(12.))
                .child(tui::frame(title.to_string(), colors))
        } else {
            bevel(true, colors)
        };
        let mut list_panel = list_panel
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(colors.input))
            .child(
                div()
                    .flex_shrink_0()
                    .h(px(27.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(colors.accent))
                    .bg(rgb(colors.panel))
                    .when(colors.winamp_classic(), |s| s.bg(rgb(0x000080)).text_color(rgb(0xffffff)))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(if terminal {
                                "#   ARTIST / TRACK".to_string()
                            } else {
                                format!("≡ {title}")
                            }),
                    )
                    .child(format!("{count} / {}", format_duration(Some(duration)))),
            )
            .child(track_list);
        if count == 0 {
            list_panel = list_panel.child(div().p_4().text_color(rgb(colors.muted)).child(
                if self.library_loading {
                    localized_format!("Загружаем библиотеку…", "Loading library…")
                } else {
                    localized_format!(
                        "Нет треков. Добавьте музыку или выберите другую подборку.",
                        "No tracks. Add music or choose another collection."
                    )
                },
            ));
        }
        div().size_full().flex_1().min_h_0().min_w_0().flex().flex_col().font_family(colors.retro_font())
            .text_size(px(12.)).line_height(px(18.)).bg(rgb(colors.bg))
            .child(header)
            .child(div().flex_1().min_h_0().flex().p(px(5.)).gap(px(5.))
                .when(viewport.width >= px(760.), |s| s.child(collections)).child(list_panel)
                .when(self.selection.active, |s| s.child(self.selection_panel((f32::from(viewport.width) * 0.38).clamp(220., 288.), cx))))
            .children(self.notifications(cx))
            .child(div().h(px(22.)).flex_shrink_0().px(px(8.)).text_size(px(10.)).text_color(rgb(colors.muted))
                .overflow_hidden().child(if terminal { "└─ SPACE play/pause · CTRL+←/→ track · CTRL+↑/↓ volume · F11 fullscreen" } else { "SHARD  ·  LOCAL AUDIO  ·  STEREO  ·  RIGHT CLICK FOR TRACK / PLAYLIST ACTIONS" }))
            .into_any_element()
    }

    pub(super) fn retro_style_preview(&self) -> AnyElement {
        let terminal = self.terminal();
        let colors = self.colors();
        let panel = if terminal {
            div().relative().child(tui::frame("SHARD", colors))
        } else {
            bevel(false, colors)
        };
        panel
            .max_w(px(560.))
            .p(px(10.))
            .when(terminal, |s| s.pt(px(20.)).pb(px(16.)).px(px(12.)))
            .bg(rgb(colors.panel))
            .font_family(colors.retro_font())
            .text_size(px(12.))
            .line_height(px(22.))
            .when(!terminal, |s| {
                s.child(
                    div()
                        .text_color(rgb(if colors.winamp_classic() { 0xffffff } else { colors.accent }))
                        .when(colors.winamp_classic(), |s| s.bg(rgb(0x000080)).px(px(3.)))
                        .child("≡  S H A R D"),
                )
            })
            .child(
                div()
                    .bg(rgb(colors.display_background()))
                    .px(px(8.))
                    .text_color(rgb(colors.display_foreground()))
                    .child(if terminal {
                        "NOW PLAYING: Artist - Track"
                    } else {
                        "01:24   ▂▄▆█▅▃▇▄   Artist - Track"
                    }),
            )
            .child(div().text_color(rgb(colors.accent)).child(if terminal {
                "[████████────────────] 40%"
            } else {
                "━━━━━━━━━━━━▣━━━━━━━━━━━━━━━━"
            }))
            .child(if terminal {
                "[ < PREV ] [ > PLAY ] [ NEXT > ]"
            } else {
                "|◀   ▶   ■   ▶|     ● SHUFFLE"
            })
            .into_any_element()
    }
}
