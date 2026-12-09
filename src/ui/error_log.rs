use super::*;

impl MusicApp {
    pub(super) fn record_error(&mut self, details: String) {
        self.errors.push_front(shard::error_log::ErrorEntry::new(
            self.next_error_id,
            details.clone(),
        ));
        self.next_error_id += 1;
        self.errors.truncate(100);
        self.error = Some(details);
        self.error_details_open = false;
    }

    pub(super) fn copy_error_entry(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(entry) = self.errors.iter().find(|entry| entry.id == id) {
            cx.write_to_clipboard(ClipboardItem::new_string(entry.copy_text()));
            self.message = Some(localized_format!("Ошибка скопирована", "Error copied"));
            cx.notify();
        }
    }

    pub(super) fn error_log_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(8.)))
            .min_w_0();
        if self.errors.is_empty() {
            return view
                .child(localized_format!("Ошибок пока нет", "No errors yet"))
                .into_any_element();
        }
        view = view.child(
            self.button(
                "copy-error-log",
                &localized_format!("Скопировать весь журнал", "Copy entire log"),
                false,
            )
            .on_click(cx.listener(|app, _, _, cx| {
                let text = app
                    .errors
                    .iter()
                    .map(|entry| entry.copy_text())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                app.message = Some(localized_format!("Журнал скопирован", "Log copied"));
                cx.notify();
            })),
        );
        for entry in &self.errors {
            let id = entry.id;
            let mut row = div()
                .flex_shrink_0()
                .min_w_0()
                .p(px(colors.spacing(12.)))
                .rounded(px(colors.radius(8.)))
                .border_1()
                .border_color(colors.stroke())
                .bg(colors.surface(colors.input))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(colors.muted))
                        .child(format!("#{} · {}", id, entry.time_label())),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .min_w_0()
                        .text_size(px(colors.font_size(14.)))
                        .text_color(rgb(colors.error()))
                        .child(entry.summary.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .mt(px(8.))
                        .child(
                            self.button(
                                ("expand-error", id),
                                if entry.expanded {
                                    tr("Свернуть")
                                } else {
                                    tr("Подробнее")
                                },
                                false,
                            )
                            .on_click(cx.listener(
                                move |app, _, _, cx| {
                                    if let Some(entry) =
                                        app.errors.iter_mut().find(|entry| entry.id == id)
                                    {
                                        entry.expanded = !entry.expanded;
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            self.button(
                                ("copy-error", id),
                                &localized_format!("Скопировать", "Copy"),
                                false,
                            )
                            .on_click(cx.listener(
                                move |app, _, _, cx| {
                                    app.copy_error_entry(id, cx);
                                },
                            )),
                        ),
                );
            if entry.expanded {
                row = row.child(
                    div()
                        .id(("error-log-details", id))
                        .mt(px(8.))
                        .min_w_0()
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .font_family("Consolas")
                        .text_size(px(12.))
                        .text_color(rgb(colors.text))
                        .child(entry.details.clone()),
                );
            }
            view = view.child(row);
        }
        view.into_any_element()
    }
}
