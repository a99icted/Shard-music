use super::*;

pub(super) fn is_mini(viewport: Size<Pixels>) -> bool {
    viewport.width < px(640.) || viewport.height < px(360.)
}

impl MusicApp {
    /// Shared compact transport for the narrow footer and the small window.
    pub(super) fn compact_player(&self, standalone: bool, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let state = self.player.state();
        let current = state.track_id.and_then(|id| self.find_playback_track(id));
        let artwork = current
            .map(|track| self.track_artwork(track, if standalone { 64. } else { 44. }))
            .unwrap_or_else(|| {
                div()
                    .size(px(if standalone { 64. } else { 44. }))
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(colors.surface(colors.button))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(svg().path(colors.icon("icons/music.svg")).size_6())
                    .into_any_element()
            });
        let caption = current
            .map(|track| self.track_caption(track, false))
            .unwrap_or_else(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .child(tr("Музыка всегда рядом"))
            });
        let mut row = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_3()
            .child(artwork)
            .child(caption);
        if !standalone {
            let controls = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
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
                    .rounded_full()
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
            .gap_2()
            .px_4()
            .py_3()
            .bg(if colors.glass {
                rgba(0).into()
            } else {
                colors.panel_surface()
            })
            .when(standalone, |s| s.flex_1().min_h_0().justify_center())
            .when(!standalone, |s| {
                s.flex_shrink_0()
                    .h(px(100.))
                    .border_t_1()
                    .border_color(colors.stroke())
            })
            .child(row);
        if standalone {
            let controls = div()
                .flex()
                .items_center()
                .justify_center()
                .gap_3()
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
                    .rounded_full()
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
        view.child(self.progress_view()).into_any_element()
    }
}
