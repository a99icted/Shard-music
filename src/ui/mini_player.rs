use super::*;

pub(super) fn is_mini(viewport: Size<Pixels>) -> bool {
    viewport.width < px(640.) || viewport.height < px(360.)
}

impl MusicApp {
    fn set_mini_player_pinned(
        &mut self,
        pinned: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.mini_player_pinned == pinned {
            return;
        }
        if let Err(error) = crate::desktop::set_always_on_top(window, pinned) {
            eprintln!("Shard: {error:#}");
            self.error = Some(localized_format!(
                "Не удалось изменить закрепление окна.",
                "Could not change the window's always-on-top state."
            ));
        } else {
            self.mini_player_pinned = pinned;
        }
        cx.notify();
    }

    pub(super) fn reset_mini_player_pin(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !is_mini(window.viewport_size()) {
            self.set_mini_player_pinned(false, window, cx);
        }
    }

    pub(super) fn mini_player_pin(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let pinned = self.mini_player_pinned;
        let button = if self.preferences.visual_style.is_retro() {
            self.retro_button("mini-player-pin", "PIN", pinned)
        } else { self.icon_button("mini-player-pin", "", pinned) };
        button
            .ml(px(colors.spacing(8.)))
            .children((!self.preferences.visual_style.is_retro()).then(|| svg().path("window/pin.svg").size_4()))
            .tooltip(move |_, cx| {
                cx.new(|_| {
                    sidebar::SidebarTooltip(if pinned {
                        localized_format!("Открепить миниплеер", "Unpin mini player")
                    } else {
                        localized_format!("Поверх всех окон", "Always on top")
                    })
                })
                .into()
            })
            .on_click(cx.listener(|app, _, window, cx| {
                cx.stop_propagation();
                if is_mini(window.viewport_size()) {
                    app.set_mini_player_pinned(!app.mini_player_pinned, window, cx);
                }
            }))
            .into_any_element()
    }

    /// Shared compact transport for the narrow footer and the small window.
    pub(super) fn compact_player(&self, standalone: bool, cx: &mut Context<Self>) -> AnyElement {
        if self.preferences.visual_style.is_retro() { return self.retro_player(standalone, cx); }
        let colors = aero::player_palette(self.colors());
        let nnka = self.preferences.active_progress_pet() == shard::pets::ProgressPet::SleepingGirl;
        let state = self.player.state();
        let current = state.track_id.and_then(|id| self.find_playback_track(id));
        let artwork = current
            .map(|track| self.track_artwork(track, if standalone && !colors.is_aero() { 64. } else { 44. }))
            .unwrap_or_else(|| {
                div()
                    .size(px(if standalone && !colors.is_aero() { 64. } else { 44. }))
                    .flex_shrink_0()
                    .rounded(px(colors.radius(8.)))
                    .bg(colors.surface(colors.button))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(svg().path(colors.icon("icons/music.svg")).size_6())
                    .into_any_element()
            });
        let caption = current
            .map(|track| self.player_caption(track))
            .unwrap_or_else(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(colors.font_size(14.)))
                    .child(tr("Музыка всегда рядом"))
                    .into_any_element()
            });
        let mut row = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(colors.spacing(12.)))
            .child(artwork)
            .child(caption);
        if !standalone {
            let controls = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(colors.spacing(8.)))
                .child(
                    self.icon_button("compact-previous", "‹‹", false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.player.previous();
                            cx.notify();
                        })),
                )
                .child(
                    self.round_icon_button(
                        "compact-play",
                        if current.is_some() && !state.paused {
                            "Ⅱ"
                        } else {
                            "▶"
                        },
                        true,
                    )
                    .size_10()
                    .rounded(px(colors.radius(999.)))
                    .child(self.transport_button_probe(cx))
                    .on_click(cx.listener(|app, _, _, cx| app.toggle_playback(cx))),
                )
                .child(
                    self.icon_button("compact-next", "››", false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.player.next();
                            cx.notify();
                        })),
                );
            row = row.child(controls);
        }
        let action = if standalone {
            self.icon_button("leave-mini-player", "⛶", false)
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        sidebar::SidebarTooltip(localized_format!(
                            "Развернуть плеер",
                            "Expand player"
                        ))
                    })
                    .into()
                })
                .on_click(cx.listener(|_, _, window, _| window.resize(size(px(1120.), px(760.)))))
        } else {
            self.icon_button("compact-queue", "≡", self.preferences.queue_visible)
                .on_click(cx.listener(|app, _, _, cx| app.toggle_queue(cx)))
        };
        row = row.child(action);
        let mut view = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(8.)))
            .px(px(colors.spacing(16.)))
            .py(px(colors.spacing(12.)))
            .bg(if colors.glass {
                rgba(0).into()
            } else {
                colors.panel_surface()
            })
            .when(standalone, |s| s.flex_1().min_h_0().justify_center())
            .when(!standalone, |s| {
                s.flex_shrink_0()
                    .h(px(if colors.is_aero() { 128. } else { 100. }))
                    .border_t_1()
                    .border_color(colors.stroke())
            })
            .child(row);
        view = view.when(colors.is_aero(), |s| s.group("webcore-control").relative().bg(aero::player_chrome()).text_color(rgb(colors.text))
            .border_t_1().border_color(colors.stroke()).child(aero::player_material())
            .when(!standalone, |s| s.pt(px(30.)).h(px(if nnka { 196. } else { 148. })).child(aero::window_header("MUSIC.EXE", colors))));
        if standalone {
            let controls = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(colors.spacing(12.)))
                .child(
                    self.icon_button("mini-previous", "‹‹", false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.player.previous();
                            cx.notify();
                        })),
                )
                .child(
                    self.round_icon_button(
                        "mini-play",
                        if current.is_some() && !state.paused {
                            "Ⅱ"
                        } else {
                            "▶"
                        },
                        true,
                    )
                    .size_10()
                    .when(colors.is_aero(), |s| s.group("webcore-control").size(px(48.)))
                    .rounded(px(colors.radius(999.)))
                    .child(self.transport_button_probe(cx))
                    .on_click(cx.listener(|app, _, _, cx| app.toggle_playback(cx))),
                )
                .child(
                    self.icon_button("mini-next", "››", false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.player.next();
                            cx.notify();
                        })),
                );
            view = view.child(controls);
        }
        view.child(self.progress_view())
            .when(colors.is_aero(), |s| s.group("webcore-control").child(div().flex().items_center().gap(px(8.))
                .child(svg().path(self.style_icon("icons/volume.svg")).size_4())
                .child(div().flex_1().min_w_0().child(self.slider("mini-aero-volume", components::SliderKind::Volume, self.preferences.volume, cx)))
                .child(div().w(px(34.)).text_size(px(11.)).child(format!("{}%", (self.preferences.volume * 100.).round() as u32)))))
            .into_any_element()
    }
}
