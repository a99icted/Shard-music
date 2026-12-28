use super::*;

pub(super) fn listening_time(ms: i64) -> String {
    let seconds = ms.max(0) / 1000;
    if seconds < 60 {
        localized_format!("{seconds} сек", "{seconds} sec")
    } else if seconds < 3600 {
        localized_format!("{} мин", "{} min", seconds / 60)
    } else {
        localized_format!(
            "{} ч {} мин",
            "{} hr {} min",
            seconds / 3600,
            seconds % 3600 / 60
        )
    }
}

impl MusicApp {
    pub(super) fn refresh_statistics(&mut self, cx: &mut Context<Self>) {
        if self.statistics_loading {
            return;
        }
        self.statistics_loading = true;
        self.statistics_updated = Instant::now();
        let service = self.statistics.clone();
        let player = self.player.clone();
        let period = self.statistics_period;
        let year = self.statistics_year;
        let revision = self.statistics_revision;
        let viewing_review = self.statistics_review_open
            && self.settings_open
            && self.settings_category == settings::SettingsCategory::Statistics;
        let task = cx.background_executor().spawn(async move {
            player.flush_and_wait();
            let mut dashboard = service.dashboard(period, year)?;
            if viewing_review
                && shard::statistics::holiday_review_year(&dashboard.today)
                    == Some(dashboard.review.year)
            {
                service.mark_review_viewed(dashboard.review.year)?;
                dashboard.holiday_review_viewed = true;
            }
            Ok::<_, anyhow::Error>(dashboard)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.statistics_loading = false;
                if app.statistics_period != period
                    || app.statistics_year != year
                    || app.statistics_revision != revision
                {
                    app.refresh_statistics(cx);
                    return;
                }
                let changed;
                let mut seasonal_review_changed = false;
                match result {
                    Ok(dashboard) => {
                        changed = app.statistics_dashboard != dashboard;
                        seasonal_review_changed = shard::statistics::holiday_review_year(&app.statistics_dashboard.today)
                            != shard::statistics::holiday_review_year(&dashboard.today)
                            || app.statistics_dashboard.holiday_review_viewed != dashboard.holiday_review_viewed;
                        app.listening = dashboard.summary.clone();
                        app.statistics_dashboard = dashboard;
                    }
                    Err(error) => {
                        changed = true;
                        app.record_error(localized_format!(
                            "Не удалось прочитать статистику: {error:#}",
                            "Could not read statistics: {error:#}"
                        ))
                    }
                }
                if seasonal_review_changed
                    || (changed && (app.home_open || app.settings_open))
                    || (app.settings_open
                        && app.settings_category == settings::SettingsCategory::Statistics)
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn home_view(&self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let dense = viewport.width < px(1100.) || viewport.height < px(700.);
        let available = (f32::from(viewport.width)
            - self.sidebar_width(dense)
            - if dense { 32. } else { 64. }
            - if self.preferences.queue_visible && viewport.width >= px(1280.) {
                288.
            } else {
                0.
            }
            - 4.)
            .clamp(220., 1120.);
        let columns = ((available + 12.) / 260.).floor().max(1.) as usize;
        let card_width = ((available - 12. * (columns - 1) as f32) / columns as f32).max(220.);
        let mut view = div()
            .id("home-scroll")
            .size_full()
            .max_w(px(1120.))
            .min_w_0()
            .overflow_y_scroll()
            .when(colors.glass, |mut s| {
                s.style().overflow_fade = Some(px(24.));
                s
            })
            .py(px(if dense { 16. } else { 28. }))
            .flex()
            .flex_col()
            .gap(px(if dense { 20. } else { 28. }))
            .child(self.search_controls(cx))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(colors.spacing(12.)))
                    .child(
                        div()
                            .text_size(px(colors.font_size(24.)))
                            .font_weight(FontWeight::BOLD)
                            .child(tr("Главная")),
                    )
                    .child(self.button("home-import", tr("+ Музыка"), true).on_click(
                        cx.listener(|app, _, window, cx| app.open_modal(Modal::Import, window, cx)),
                    )),
            )
            .children(self.notifications(cx))
            .children(self.holiday_statistics_banner(cx));

        // The three most played tracks are the first content on the page.
        if !self.listening.top.is_empty() {
            let mut podium = div().flex().items_end().gap(px(colors.spacing(12.)));
            for (rank, track) in self.listening.top.iter().enumerate() {
                let id = track.id;
                let tint = if colors.glass {
                    colors.muted
                } else {
                    [0xe6bf75, 0xb6c5dc, 0xc79176][rank.min(2)]
                };
                podium = podium.child(
                    div()
                        .id(("top-track", id as u64))
                        .flex_1()
                        .min_w_0()
                        .h(px(if rank == 0 { 132. } else { 122. }))
                        .p(px(colors.spacing(12.)))
                        .rounded(px(colors.radius(16.)))
                        .border_1()
                        .border_color(rgba((tint << 8) | 0x35))
                        .overflow_hidden()
                        .cursor_pointer()
                        .bg(linear_gradient(
                            125.,
                            linear_color_stop(rgba((tint << 8) | 0x28), 0.),
                            linear_color_stop(self.panel_surface(), 1.),
                        ))
                        .when(colors.is_aero(), |s| s.relative().group("webcore-control").bg(rgb(colors.panel))
                            .border_color(colors.stroke()).child(aero::material(0., true)))
                        .hover(move |s| s.border_color(rgba((tint << 8) | 0x90)))
                        .active(|s| s.opacity(0.75))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(colors.spacing(8.)))
                                .child(
                                    div()
                                        .text_size(px(if rank == 0 { 24. } else { 20. }))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(tint))
                                        .child(format!("{:02}", rank + 1)),
                                )
                                .child(
                                    div()
                                        .text_size(px(colors.font_size(12.)))
                                        .text_color(rgb(colors.muted))
                                        .child(format!("{} ×", track.plays)),
                                ),
                        )
                        .child(
                            div()
                                .mt(px(colors.spacing(12.)))
                                .flex()
                                .items_center()
                                .gap(px(colors.spacing(8.)))
                                .children(self.tracks.iter().find(|t| t.id == id).map(|track| {
                                    self.track_artwork(track, if dense { 32. } else { 44. })
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(colors.font_size(14.)))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(track.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .mt(px(colors.spacing(4.)))
                                                .text_size(px(colors.font_size(12.)))
                                                .text_color(rgb(colors.muted))
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(track.artist.clone()),
                                        ),
                                ),
                        )
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.set_search_mode(false, cx);
                            app.settings_open = false;
                            app.home_open = false;
                            app.selected_playlist = None;
                            app.search.update(cx, |input, cx| {
                                input.reset();
                                cx.notify();
                            });
                            app.refresh(cx);
                            if let Some(track) = app.tracks.iter().find(|t| t.id == id).cloned() {
                                app.play(track, cx);
                            }
                        }))
                        .with_animation(
                            ("podium-enter", id as u64),
                            Animation::new(Duration::from_millis(220 + rank as u64 * 45))
                                .with_easing(ease_out_quint()),
                            |card, t| card.relative().top(px(8. * (1. - t))).opacity(t),
                        ),
                );
            }
            view = view.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(colors.spacing(12.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(colors.font_size(14.)))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(localized_format!("На повторе", "On repeat")),
                            )
                            .child(
                                div()
                                    .text_size(px(colors.font_size(12.)))
                                    .text_color(rgb(colors.muted))
                                    .child(tr("Топ-3 за всё время")),
                            ),
                    )
                    .child(podium),
            );
        }

        view = view.child(self.daily_mixes_view(card_width, cx));
        let user_playlists: Vec<_> = self
            .playlists
            .iter()
            .filter(|p| p.mix_type.is_none())
            .collect();
        view = view.child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(colors.font_size(18.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Ваши плейлисты")),
                )
                .child(
                    self.button("home-new-playlist", tr("+ Создать"), false)
                        .py(px(colors.spacing(8.)))
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.open_modal(Modal::CreatePlaylist, window, cx)
                        })),
                ),
        );
        let limit = if self.home_playlists_expanded {
            user_playlists.len()
        } else {
            columns * 2
        };
        let mut cards = div().flex_shrink_0().flex().flex_wrap().gap(px(colors.spacing(12.)));
        for playlist in user_playlists.iter().take(limit) {
            let id = playlist.id;
            cards = cards.child(
                div()
                    .id(("home-playlist", id as u64))
                    .w(px(card_width))
                    .flex_shrink_0()
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(12.)))
                    .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                    .border_1()
                    .border_color(colors.stroke())
                    .hover(move |s| {
                        s.border_color(rgb(colors.accent))
                            .bg(colors.surface(colors.button_hover))
                    })
                    .active(|s| s.opacity(0.8))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .child(self.playlist_artwork(playlist, 48.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(colors.font_size(14.)))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(playlist.name.clone()),
                            )
                            .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                                localized_format!("{} треков", "{} tracks", playlist.track_count),
                            )),
                    )
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.set_search_mode(false, cx);
                        app.settings_open = false;
                        app.home_open = false;
                        app.selected_playlist = Some(id);
                        app.search.update(cx, |input, cx| {
                            input.reset();
                            cx.notify();
                        });
                        app.refresh(cx);
                        window.focus(&app.focus);
                    }))
                    .with_animation(
                        ("playlist-enter", id as u64),
                        Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
                        |card, t| card.relative().top(px(4. * (1. - t))).opacity(t),
                    ),
            );
        }
        view = view.child(cards);
        if user_playlists.len() > columns * 2 {
            view = view.child(
                self.button(
                    "home-expand-playlists",
                    &if self.home_playlists_expanded {
                        localized_format!("Свернуть", "Show less")
                    } else {
                        localized_format!(
                            "Все плейлисты · {}",
                            "All playlists · {}",
                            user_playlists.len()
                        )
                    },
                    false,
                )
                .py(px(colors.spacing(8.)))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.home_playlists_expanded = !app.home_playlists_expanded;
                    cx.notify();
                })),
            );
        }

        let colors = self.colors();
        let mut activity = div()
            .flex_shrink_0()
            .px(px(colors.spacing(12.)))
            .py(px(colors.spacing(8.)))
            .rounded(px(colors.radius(12.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_1()
            .border_color(colors.stroke())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(colors.spacing(8.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .gap(px(colors.spacing(12.)))
                            .children(
                                [
                                    (
                                        localized_format!("Сегодня", "Today"),
                                        self.listening.today_ms,
                                    ),
                                    (localized_format!("Месяц", "Month"), self.listening.month_ms),
                                    (localized_format!("Год", "Year"), self.listening.year_ms),
                                ]
                                .into_iter()
                                .map(|(label, ms)| {
                                    div()
                                        .min_w(px(76.))
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .text_color(rgb(colors.muted))
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(colors.font_size(14.)))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(listening_time(ms)),
                                        )
                                }),
                            ),
                    )
                    .child(
                        self.settings_button(
                            "home-statistics-details",
                            &localized_format!("Подробнее →", "Details →"),
                            false,
                        )
                        .px(px(colors.spacing(8.)))
                        .py(px(colors.spacing(4.)))
                        .text_size(px(colors.font_size(12.)))
                        .text_color(rgb(colors.accent))
                        .on_click(cx.listener(|app, _, _, cx| app.open_statistics(None, cx))),
                    )
                    .child(
                        self.icon_button(
                            "home-activity",
                            if self.home_activity_expanded {
                                "−"
                            } else {
                                "+"
                            },
                            false,
                        )
                        .size(px(28.))
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.home_activity_expanded = !app.home_activity_expanded;
                            cx.notify();
                        })),
                    ),
            );
        if self.home_activity_expanded {
            activity = activity.child(
                self.statistics_chart("home-week-chart", &self.listening.week, 28., cx)
                    .mt(px(colors.spacing(4.))),
            );
        }
        view.child(activity)
            .with_animation(
                "home-enter",
                Animation::new(Duration::from_millis(180)),
                |view, t| view.opacity(t),
            )
            .into_any_element()
    }

    fn daily_mixes_view(&self, card_width: f32, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut cards = div().flex().flex_wrap().gap(px(colors.spacing(12.)));
        let mut count = 0;
        for playlist in self.playlists.iter().filter(|p| {
            self.home_daily_mixes_expanded && p.mix_type.is_some() && p.track_count >= 5
        }) {
            count += 1;
            let id = playlist.id;
            cards = cards.child(
                div()
                    .id(("daily-mix", id as u64))
                    .w(px(card_width))
                    .flex_shrink_0()
                    .p(px(colors.spacing(12.)))
                    .rounded(px(colors.radius(12.)))
                    .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                    .border_1()
                    .border_color(colors.stroke())
                    .hover(move |s| {
                        s.border_color(rgb(colors.accent))
                            .bg(colors.surface(colors.button_hover))
                    })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .child(self.playlist_artwork(playlist, 48.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(colors.font_size(14.)))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(playlist.name.clone()),
                            )
                            .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                                localized_format!("{} треков", "{} tracks", playlist.track_count),
                            )),
                    )
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.set_search_mode(false, cx);
                        app.settings_open = false;
                        app.home_open = false;
                        app.selected_playlist = Some(id);
                        app.search.update(cx, |input, cx| {
                            input.reset();
                            cx.notify();
                        });
                        app.refresh(cx);
                        window.focus(&app.focus);
                    })),
            );
        }
        let mut section = div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(12.))).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(colors.spacing(12.)))
                .child(
                    div()
                        .id("toggle-daily-mixes")
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(8.)))
                        .cursor_pointer()
                        .hover(move |s| s.text_color(rgb(colors.accent)))
                        .child(div().w_5().text_size(px(colors.font_size(18.))).text_color(rgb(colors.muted)).child(
                            if self.home_daily_mixes_expanded {
                                "−"
                            } else {
                                "+"
                            },
                        ))
                        .child(
                            div()
                                .text_size(px(colors.font_size(18.)))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Миксы на день")),
                        )
                        .tooltip({
                            let expanded = self.home_daily_mixes_expanded;
                            move |_, cx| {
                                cx.new(|_| {
                                    super::sidebar::SidebarTooltip(
                                        tr(if expanded {
                                            "Свернуть миксы"
                                        } else {
                                            "Развернуть миксы"
                                        })
                                        .into(),
                                    )
                                })
                                .into()
                            }
                        })
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.home_daily_mixes_expanded = !app.home_daily_mixes_expanded;
                            cx.notify();
                        })),
                )
                .children(self.home_daily_mixes_expanded.then(|| {
                    self.icon_button("refresh-daily-mixes", "↻", false)
                        .tooltip(|_, cx| {
                            cx.new(|_| super::sidebar::SidebarTooltip(tr("Обновить миксы").into()))
                                .into()
                        })
                        .on_click(cx.listener(|app, _, _, cx| {
                            let service = app.daily_mix.clone();
                            let player = app.player.clone();
                            app.run_job(
                                tr("Обновляем миксы…"),
                                move || {
                                    player.flush_and_wait();
                                    service.regenerate_daily_mixes()
                                },
                                |app, _, _| {
                                    app.message = Some(tr("Миксы обновлены").to_owned());
                                },
                                cx,
                            );
                        }))
                })),
        );
        if !self.home_daily_mixes_expanded {
            return section.into_any_element();
        }
        if count == 0 {
            section = section.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted))
                .child(tr("Для миксов нужно хотя бы 5 доступных треков разных исполнителей. Добавьте музыку и обновите миксы.")));
        } else {
            section = section.child(cards);
        }
        section.into_any_element()
    }
}
