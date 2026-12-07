use super::*;
use shard::statistics::holiday_review_year;

fn exact_listening_time(ms: i64) -> String {
    let seconds = ms.max(0) / 1000;
    localized_format!(
        "{} ч {} мин {} сек",
        "{} hr {} min {} sec",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

impl MusicApp {
    pub(super) fn open_statistics(&mut self, review_year: Option<i32>, cx: &mut Context<Self>) {
        self.statistics_revision = self.statistics_revision.wrapping_add(1);
        self.set_search_mode(false, cx);
        self.home_open = false;
        self.settings_open = true;
        self.settings_category = settings::SettingsCategory::Statistics;
        self.statistics_review_open = review_year.is_some();
        if let Some(year) = review_year {
            self.statistics_year = year;
        }
        self.refresh_statistics(cx);
        cx.notify();
    }

    pub(super) fn statistics_chart(
        &self,
        id: &'static str,
        values: &[(String, i64)],
        height: f32,
        _cx: &mut Context<Self>,
    ) -> Div {
        let colors = self.colors();
        let maximum = values.iter().map(|(_, ms)| *ms).max().unwrap_or(0).max(1);
        if colors.style == VisualStyle::Terminal {
            return div().flex().flex_col().gap(px(3.)).children(values.iter().map(|(label, ms)| {
                let count = ((*ms).max(0) as f64 / maximum as f64 * 18.).round() as usize;
                div().flex().gap(px(8.)).text_size(px(11.))
                    .child(div().w(px(54.)).flex_shrink_0().child(label.clone()))
                    .child(div().text_color(rgb(colors.accent)).child(format!("[{}{}]", "#".repeat(count), ".".repeat(18 - count))))
                    .child(exact_listening_time(*ms))
            }));
        }
        div()
            .flex()
            .items_end()
            .gap(px(colors.spacing(8.)))
            .h(px(height + 20.))
            .children(values.iter().enumerate().map(|(index, (label, ms))| {
                let tooltip = format!("{label} · {}", exact_listening_time(*ms));
                div()
                    .id((id, index))
                    .flex_1()
                    .min_w(px(22.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(colors.spacing(4.)))
                    .tooltip(move |_, cx| {
                        cx.new(|_| super::sidebar::SidebarTooltip(tooltip.clone()))
                            .into()
                    })
                    .child(
                        div()
                            .w(px(9.))
                            .h(px(if *ms > 0 {
                                (height * *ms as f32 / maximum as f32).max(3.)
                            } else {
                                2.
                            }))
                            .rounded(px(colors.radius(999.)))
                            .bg(rgb(if *ms > 0 {
                                colors.accent
                            } else {
                                colors.border
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(colors.muted))
                            .child(label.clone()),
                    )
            }))
    }

    fn statistic_metric(&self, label: &str, value: String) -> Div {
        let colors = self.colors();
        div()
            .flex_1()
            .min_w(px(120.))
            .p(px(colors.spacing(12.)))
            .rounded(px(colors.radius(8.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_1()
            .border_color(colors.stroke())
            .child(
                div()
                    .text_size(px(colors.font_size(12.)))
                    .text_color(rgb(colors.muted))
                    .child(label.to_owned()),
            )
            .child(
                div()
                    .mt(px(colors.spacing(4.)))
                    .text_size(px(colors.font_size(18.)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value),
            )
    }

    fn statistics_rankings(
        &self,
        tracks: &[shard::statistics::RankedTrack],
        artists: &[shard::statistics::RankedArtist],
    ) -> Div {
        let colors = self.colors();
        let mut columns = div().flex().flex_wrap().gap(px(colors.spacing(16.)));
        for is_tracks in [true, false] {
            let count = if is_tracks {
                tracks.len()
            } else {
                artists.len()
            };
            let mut column = div()
                .flex_1()
                .min_w(px(210.))
                .p(px(colors.spacing(12.)))
                .rounded(px(colors.radius(12.)))
                .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                .border_1()
                .border_color(colors.stroke())
                .child(
                    div()
                        .mb(px(colors.spacing(8.)))
                        .text_size(px(colors.font_size(14.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if is_tracks {
                            localized_format!("Топ треков", "Top tracks")
                        } else {
                            localized_format!("Топ исполнителей", "Top artists")
                        }),
                );
            if count == 0 {
                column = column.child(div().py(px(colors.spacing(12.))).text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(
                    localized_format!(
                        "За этот период пока нет прослушиваний.",
                        "No listening history for this period yet."
                    ),
                ));
            }
            for index in 0..count {
                let (title, subtitle, plays, ms) = if is_tracks {
                    let track = &tracks[index];
                    (
                        track.title.clone(),
                        track.artist.clone(),
                        track.plays,
                        track.listened_ms,
                    )
                } else {
                    let artist = &artists[index];
                    (
                        artist.artist.clone(),
                        String::new(),
                        artist.plays,
                        artist.listened_ms,
                    )
                };
                column = column.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .py(px(colors.spacing(8.)))
                        .border_b_1()
                        .border_color(colors.stroke())
                        .child(
                            div()
                                .w(px(18.))
                                .text_size(px(colors.font_size(12.)))
                                .text_color(rgb(colors.accent))
                                .child(format!("{:02}", index + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(colors.font_size(14.)))
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(title),
                                )
                                .when(!subtitle.is_empty(), |s| {
                                    s.child(
                                        div()
                                            .text_size(px(colors.font_size(12.)))
                                            .text_color(rgb(colors.muted))
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(subtitle),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_right()
                                .text_size(px(colors.font_size(12.)))
                                .text_color(rgb(colors.muted))
                                .child(format!("{plays} ×"))
                                .child(div().child(super::home::listening_time(ms))),
                        ),
                );
            }
            columns = columns.child(column);
        }
        columns
    }

    fn winter_card(&self) -> Div {
        let colors = self.colors();
        if colors.style.is_retro() {
            return div().relative().border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel))
                .child(retro_player::panel_edges(colors));
        }
        div()
            .relative()
            .rounded(px(colors.radius(12.)))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(0xe8c78b45))
            .bg(linear_gradient(
                125.,
                linear_color_stop(rgba(0x28463b60), 0.),
                linear_color_stop(self.panel_surface(), 1.),
            ))
            .child(
                svg()
                    .path("decoration/winter-branch.svg")
                    .absolute()
                    .top(px(6.))
                    .left_0()
                    .w(px(100.))
                    .h(px(54.))
                    .text_color(rgba(0x8ab19c50)),
            )
            .child(
                svg()
                    .path("decoration/winter-branch.svg")
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .w(px(100.))
                    .h(px(54.))
                    .text_color(rgba(0x8ab19c35)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left_4()
                    .right_4()
                    .h(px(10.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .children((0..15).map(|index| {
                        div()
                            .size(px(if index % 3 == 0 { 4. } else { 3. }))
                            .rounded(px(colors.radius(999.)))
                            .bg(rgb(0xf1d499))
                            .shadow(vec![BoxShadow {
                                color: rgba(0xf6d18a65).into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(8.),
                                spread_radius: px(2.),
                            }])
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top(px(28.))
                    .right(px(18.))
                    .text_color(rgba((colors.text << 8) | 0x15))
                    .text_size(px(colors.font_size(20.)))
                    .child("✧  ·  ✧"),
            )
    }

    pub(super) fn holiday_statistics_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let colors = self.colors();
        if self.statistics_dashboard.holiday_review_viewed {
            return None;
        }
        let year = holiday_review_year(&self.statistics_dashboard.today)?;
        Some(
            self.winter_card().flex_shrink_0().child(
                div()
                    .relative()
                    .px(px(colors.spacing(16.)))
                    .pt(px(colors.spacing(24.)))
                    .pb(px(colors.spacing(16.)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(colors.spacing(12.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .child(
                                div()
                                    .text_size(px(colors.font_size(18.)))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(localized_format!("С Новым годом!", "Happy New Year!")),
                            )
                            .child(
                                div()
                                    .mt(px(colors.spacing(4.)))
                                    .text_size(px(colors.font_size(14.)))
                                    .text_color(rgb(self.colors().muted))
                                    .child(localized_format!(
                                        "Ваша музыка и любимые моменты {year} года",
                                        "Your music and favorite moments of {year}"
                                    )),
                            ),
                    )
                    .child(
                        self.settings_button(
                            "holiday-open-review",
                            &localized_format!("Открыть итоги года", "Open year in review"),
                            true,
                        )
                        .on_click(
                            cx.listener(move |app, _, _, cx| app.open_statistics(Some(year), cx)),
                        ),
                    ),
            ),
        )
    }

    pub(super) fn holiday_statistics_shortcut(
        &self,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let colors = self.colors();
        let year = holiday_review_year(&self.statistics_dashboard.today)?;
        if !self.statistics_dashboard.holiday_review_viewed {
            return None;
        }
        let tooltip = localized_format!("Итоги {year} года", "{year} year in review");
        Some(
            self.winter_card()
                .id("holiday-sidebar-review")
                .flex_shrink_0()
                .cursor_pointer()
                .hover(|s| s.border_color(rgba(0xe8c78b90)))
                .tooltip(move |_, cx| {
                    cx.new(|_| super::sidebar::SidebarTooltip(tooltip.clone()))
                        .into()
                })
                .child(
                    div()
                        .relative()
                        .px(px(colors.spacing(8.)))
                        .pt(px(colors.spacing(16.)))
                        .pb(px(colors.spacing(8.)))
                        .text_size(px(colors.font_size(12.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xf1d499))
                        .child(if collapsed {
                            "✦".to_owned()
                        } else {
                            localized_format!("✦ Итоги {year} →", "✦ {year} in review →")
                        }),
                )
                .on_click(cx.listener(move |app, _, _, cx| app.open_statistics(Some(year), cx))),
        )
    }

    fn statistics_year_picker(&self, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let d = &self.statistics_dashboard;
        let selected = d.review.year;
        let mut years: Vec<i32> = d.years.iter().map(|(y, _)| *y).collect();
        if selected > 0 && !years.contains(&selected) {
            years.push(selected);
            years.sort_unstable();
        }
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(colors.spacing(8.)))
            .child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(self.colors().muted))
                    .child(localized_format!("Год", "Year")),
            )
            .children(years.into_iter().map(|year| {
                self.settings_button(
                    ("statistics-year", year as u64),
                    &year.to_string(),
                    year == selected,
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.statistics_year = year;
                    app.refresh_statistics(cx);
                    cx.notify();
                }))
            }))
    }

    pub(super) fn statistics_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let d = &self.statistics_dashboard;
        let mut view=div().flex().flex_col().gap(px(colors.spacing(16.)))
            .child(self.settings_row(&localized_format!("Собирать статистику", "Collect listening statistics"),
                &localized_format!("Считается только время воспроизведения. При отключении новые прослушивания не записываются, история сохраняется.", "Only playback time counts. Turning this off stops new records and keeps your history."),
                self.settings_switch("statistics-enabled",d.enabled).when(self.statistics_toggle_pending || d.today.is_empty(),|s|s.opacity(0.5))
                    .on_click(cx.listener(|app,_,_,cx| {
                        if app.statistics_toggle_pending || app.statistics_dashboard.today.is_empty() {return;}
                        app.statistics_toggle_pending=true;
                        app.statistics_revision=app.statistics_revision.wrapping_add(1);
                        let enabled=!app.statistics_dashboard.enabled;
                        app.statistics_dashboard.enabled=enabled;
                        app.player.set_statistics_enabled(enabled);
                        let player=app.player.clone();
                        let task=cx.background_executor().spawn(async move {player.flush_and_wait();});
                        cx.spawn(async move |this,cx| {task.await;let _=this.update(cx,|app,cx| {app.statistics_toggle_pending=false;app.refresh_statistics(cx);cx.notify();});}).detach();
                        cx.notify();
                    }))))
            .child(div().flex().flex_wrap().items_center().gap(px(colors.spacing(8.)))
                .child(self.settings_button("statistics-overview",&localized_format!("Обзор", "Overview"),!self.statistics_review_open)
                    .on_click(cx.listener(|app,_,_,cx| {app.statistics_review_open=false;cx.notify();})))
                .child(self.settings_button("statistics-review",&localized_format!("Итоги года", "Year in review"),self.statistics_review_open)
                    .on_click(cx.listener(|app,_,_,cx| {app.statistics_review_open=true;app.statistics_revision=app.statistics_revision.wrapping_add(1);app.refresh_statistics(cx);cx.notify();}))))
            .child(self.statistics_year_picker(cx));
        if self.statistics_loading {
            view = view.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                localized_format!("Обновляем статистику…", "Updating statistics…"),
            ));
        }
        if !d.enabled {
            view = view.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(
                localized_format!(
                    "Сбор выключен. Вы просматриваете сохранённую историю.",
                    "Collection is off. You are viewing saved history."
                ),
            ));
        }
        if d.has_legacy_history {
            view=view.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(localized_format!("Подробная история доступна с {}. Ранее накопленное время включено в графики и сводки; старые топы доступны за всё время.", "Detailed history starts on {}. Earlier listening time is included in charts and totals; earlier rankings are available for all time.",d.detail_started_day)));
        }
        if self.statistics_review_open {
            let r = &d.review;
            let greeting = if holiday_review_year(&d.today) == Some(r.year) {
                localized_format!("С Новым годом!", "Happy New Year!")
            } else {
                localized_format!("Ваш год в музыке", "Your year in music")
            };
            view = view.child(
                self.winter_card().child(
                    div()
                        .relative()
                        .p(px(colors.spacing(16.)))
                        .pt(px(colors.spacing(24.)))
                        .flex()
                        .flex_col()
                        .gap(px(colors.spacing(16.)))
                        .child(
                            div()
                                .text_size(px(colors.font_size(24.)))
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{} · {}", r.year, greeting)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(colors.spacing(8.)))
                                .child(self.statistic_metric(
                                    &localized_format!("Время прослушивания", "Listening time"),
                                    super::home::listening_time(r.listened_ms),
                                ))
                                .child(self.statistic_metric(
                                    &localized_format!("Уникальных треков", "Unique tracks"),
                                    r.unique_tracks.to_string(),
                                ))
                                .child(self.statistic_metric(
                                    &localized_format!("Исполнителей", "Artists"),
                                    r.unique_artists.to_string(),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(colors.spacing(8.)))
                                .child(
                                    self.statistic_metric(
                                        &localized_format!("Самый активный день", "Busiest day"),
                                        r.busiest_day
                                            .as_ref()
                                            .map(|(day, ms)| {
                                                format!(
                                                    "{day} · {}",
                                                    super::home::listening_time(*ms)
                                                )
                                            })
                                            .unwrap_or_else(|| "—".into()),
                                    ),
                                )
                                .child(
                                    self.statistic_metric(
                                        &localized_format!("Самый активный месяц", "Busiest month"),
                                        r.busiest_month
                                            .as_ref()
                                            .map(|(month, ms)| {
                                                format!(
                                                    "{month}.{} · {}",
                                                    r.year,
                                                    super::home::listening_time(*ms)
                                                )
                                            })
                                            .unwrap_or_else(|| "—".into()),
                                    ),
                                ),
                        )
                        .child(self.statistics_rankings(&r.top_tracks, &r.top_artists)),
                ),
            );
        } else {
            view = view.child(
                div().flex().flex_wrap().gap(px(colors.spacing(8.))).children(
                    [
                        (localized_format!("Сегодня", "Today"), d.summary.today_ms),
                        (
                            localized_format!("Последние 7 дней", "Last 7 days"),
                            d.week_ms,
                        ),
                        (
                            localized_format!("Этот месяц", "This month"),
                            d.summary.month_ms,
                        ),
                        (
                            localized_format!("Этот год", "This year"),
                            d.summary.year_ms,
                        ),
                        (localized_format!("Всё время", "All time"), d.all_time_ms),
                    ]
                    .into_iter()
                    .map(|(label, ms)| {
                        self.statistic_metric(&label, super::home::listening_time(ms))
                    }),
                ),
            );
            let mut periods = div().flex().flex_wrap().items_center().gap(px(colors.spacing(8.)));
            for (period, label, index) in [
                (
                    StatisticsPeriod::Month,
                    localized_format!("Месяц", "Month"),
                    0,
                ),
                (StatisticsPeriod::Year, localized_format!("Год", "Year"), 1),
                (
                    StatisticsPeriod::AllTime,
                    localized_format!("Всё время", "All time"),
                    2,
                ),
            ] {
                periods = periods.child(
                    self.settings_button(
                        ("statistics-period", index as usize),
                        &label,
                        self.statistics_period == period,
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.statistics_period = period;
                        app.refresh_statistics(cx);
                        cx.notify();
                    })),
                );
            }
            let scope = match self.statistics_period {
                StatisticsPeriod::Month => d.today.get(..7).unwrap_or("—").to_owned(),
                StatisticsPeriod::Year => d.review.year.to_string(),
                StatisticsPeriod::AllTime => localized_format!("Всё время", "All time"),
            };
            view =
                view.child(div().text_size(px(colors.font_size(14.))).font_weight(FontWeight::SEMIBOLD).child(
                    localized_format!("Рейтинги · {scope}", "Rankings · {scope}"),
                ))
                .child(periods)
                .child(self.statistics_rankings(&d.top_tracks, &d.top_artists));
        }
        let years: Vec<_> = d
            .years
            .iter()
            .map(|(year, ms)| (year.to_string(), *ms))
            .collect();
        view.child(
            div()
                .p(px(colors.spacing(12.)))
                .rounded(px(colors.radius(12.)))
                .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                .border_1()
                .border_color(colors.stroke())
                .child(
                    div()
                        .mb(px(colors.spacing(12.)))
                        .text_size(px(colors.font_size(14.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(localized_format!(
                            "История по годам",
                            "Listening history by year"
                        )),
                )
                .child(
                    div()
                        .id("statistics-years-scroll")
                        .overflow_x_scroll()
                        .child(self.statistics_chart("statistics-years-chart", &years, 76., cx)),
                ),
        )
        .child(
            div()
                .p(px(colors.spacing(12.)))
                .rounded(px(colors.radius(12.)))
                .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                .border_1()
                .border_color(colors.stroke())
                .child(
                    div()
                        .mb(px(colors.spacing(12.)))
                        .text_size(px(colors.font_size(14.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(localized_format!(
                            "По месяцам · {}",
                            "By month · {}",
                            d.review.year
                        )),
                )
                .child(
                    div()
                        .id("statistics-months-scroll")
                        .overflow_x_scroll()
                        .child(self.statistics_chart(
                            "statistics-months-chart",
                            &d.months,
                            70.,
                            cx,
                        )),
                ),
        )
        .into_any_element()
    }
}
