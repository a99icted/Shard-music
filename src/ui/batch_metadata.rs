use super::*;
use shard::services::{MetadataEdit, TitleEdit};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum TitleMode {
    #[default]
    Keep,
    Set,
    Replace,
}

pub(super) struct BatchMetadataEditor {
    pub artist_enabled: bool,
    pub mode: TitleMode,
    pub artist: Entity<TextInput>,
    pub title: Entity<TextInput>,
    pub find: Entity<TextInput>,
    pub replacement: Entity<TextInput>,
}

impl BatchMetadataEditor {
    pub fn new(tracks: &[Track], cx: &mut Context<MusicApp>) -> Self {
        let artist = cx.new(|cx| TextInput::new(tr("Исполнитель для всех выбранных треков"), cx));
        if let Some(first) = tracks.first()
            && tracks.iter().all(|track| track.artist == first.artist)
        {
            artist.update(cx, |input, _| input.set_value(&first.artist));
        }
        let title = cx.new(|cx| TextInput::new(tr("Новое название для всех выбранных треков"), cx));
        let find = cx.new(|cx| TextInput::new(tr("Фрагмент названия для замены"), cx));
        let replacement =
            cx.new(|cx| TextInput::new(tr("Оставьте пустым, чтобы удалить фрагмент"), cx));
        for input in [&artist, &title, &find, &replacement] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        Self {
            artist_enabled: false,
            mode: TitleMode::Keep,
            artist,
            title,
            find,
            replacement,
        }
    }

    pub fn edit(&self, cx: &App) -> MetadataEdit {
        MetadataEdit {
            artist: self.artist_enabled.then(|| self.artist.read(cx).value()),
            title: match self.mode {
                TitleMode::Keep => TitleEdit::Keep,
                TitleMode::Set => TitleEdit::Set(self.title.read(cx).value()),
                TitleMode::Replace => TitleEdit::Replace {
                    find: self.find.read(cx).value(),
                    replacement: self.replacement.read(cx).value(),
                },
            },
        }
    }
}

impl MusicApp {
    pub(super) fn save_batch_metadata(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        if tracks.is_empty() || self.busy.is_some() || self.storage_moving || self.storage_clearing
        {
            return;
        }
        let Some(editor) = &self.batch_metadata else {
            return;
        };
        let edit = editor.edit(cx);
        let service = self.tracks_service.clone();
        let ids = tracks.iter().map(|track| track.id).collect::<Vec<_>>();
        self.run_job(
            tr("Сохраняем изменения треков…"),
            move || service.edit_selected_metadata(&ids, &edit),
            |app, report, cx| {
                app.modal = None;
                app.batch_metadata = None;
                app.message = Some(localized_format!(
                    "Обновлено треков: {}. Без изменений: {}.",
                    "Tracks updated: {}. Unchanged: {}.",
                    report.updated,
                    report.unchanged
                ));
                app.refresh_statistics(cx);
            },
            cx,
        );
    }

    pub(super) fn batch_metadata_content(&self, tracks: &[Track], cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let Some(editor) = &self.batch_metadata else {
            return div();
        };
        let mut content = div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(12.))).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(colors.spacing(12.)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Общий исполнитель")),
                )
                .child(
                    self.settings_switch("batch-artist-enabled", editor.artist_enabled)
                        .on_click(cx.listener(|app, _, _, cx| {
                            if let Some(editor) = &mut app.batch_metadata {
                                editor.artist_enabled = !editor.artist_enabled;
                            }
                            cx.notify();
                        })),
                ),
        );
        if editor.artist_enabled {
            content = content.child(editor.artist.clone());
        }
        content = content.child(
            div()
                .mt(px(colors.spacing(8.)))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("Название треков")),
        );
        let mut modes = div().flex().flex_wrap().gap(px(colors.spacing(8.)));
        for (index, mode, label) in [
            (0, TitleMode::Keep, tr("Не менять")),
            (1, TitleMode::Set, tr("Полное изменение")),
            (2, TitleMode::Replace, tr("Заменить часть")),
        ] {
            modes = modes.child(
                self.button(
                    ("batch-title-mode", index as u64),
                    label,
                    editor.mode == mode,
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    if let Some(editor) = &mut app.batch_metadata {
                        editor.mode = mode;
                    }
                    cx.notify();
                })),
            );
        }
        content = content.child(modes);
        match editor.mode {
            TitleMode::Keep => {}
            TitleMode::Set => {
                content = content.child(editor.title.clone()).child(
                    div()
                        .text_size(px(colors.font_size(12.)))
                        .text_color(rgb(colors.muted))
                        .child(tr("Все выбранные треки получат одинаковое название.")),
                );
            }
            TitleMode::Replace => {
                content = content.child(div().text_size(px(colors.font_size(14.))).child(tr("Найти в названии")))
                    .child(editor.find.clone())
                    .child(div().text_size(px(colors.font_size(14.))).child(tr("Заменить на")))
                    .child(editor.replacement.clone())
                    .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted))
                        .child(tr("Учитываются регистр, пробелы и знаки. Пустая замена удаляет все вхождения фрагмента.")));
            }
        }
        let edit = editor.edit(cx);
        let preview = tracks
            .iter()
            .map(|track| {
                let (title, artist) = edit
                    .apply(&track.title, &track.artist)
                    .map_err(|error| anyhow::anyhow!("{}: {error}", track.title))?;
                Ok((track, title, artist))
            })
            .collect::<Result<Vec<_>>>();
        let mut can_save = false;
        let mut preview_card = div()
            .mt(px(colors.spacing(8.)))
            .p(px(colors.spacing(12.)))
            .rounded(px(colors.radius(8.)))
            .border_1()
            .border_color(colors.stroke())
            .flex()
            .flex_col()
            .gap(px(colors.spacing(8.)))
            .child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Предпросмотр")),
            );
        match preview {
            Ok(rows) => {
                let changed = rows
                    .into_iter()
                    .filter(|(track, title, artist)| {
                        track.title != *title || track.artist != *artist
                    })
                    .collect::<Vec<_>>();
                can_save = !changed.is_empty() && self.busy.is_none();
                preview_card =
                    preview_card.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                        localized_format!(
                            "Изменится треков: {} из {}",
                            "Tracks to change: {} of {}",
                            changed.len(),
                            tracks.len()
                        ),
                    ));
                if changed.is_empty() {
                    preview_card = preview_card.child(
                        div()
                            .text_size(px(colors.font_size(14.)))
                            .text_color(rgb(colors.muted))
                            .child(tr("Выберите изменения или введите другой текст.")),
                    );
                } else {
                    preview_card = preview_card.child(
                        div()
                            .id("batch-metadata-preview")
                            .max_h(px(180.))
                            .overflow_y_scroll()
                            .children(changed.iter().take(5).map(|(track, title, artist)| {
                                div()
                                    .py(px(colors.spacing(8.)))
                                    .flex()
                                    .flex_col()
                                    .gap(px(colors.spacing(4.)))
                                    .child(
                                        div()
                                            .text_size(px(colors.font_size(12.)))
                                            .text_color(rgb(colors.muted))
                                            .child(format!("{} — {}", track.title, track.artist)),
                                    )
                                    .child(div().text_size(px(colors.font_size(14.))).child(format!("→ {title} — {artist}")))
                            })),
                    );
                }
            }
            Err(error) => {
                preview_card = preview_card.child(
                    div()
                        .text_size(px(colors.font_size(14.)))
                        .text_color(rgb(colors.error()))
                        .child(format!("{error:#}")),
                );
            }
        }
        let tracks = tracks.to_vec();
        content.child(preview_card).child(
            self.button(
                "save-batch-metadata",
                tr("Применить к выбранным трекам"),
                true,
            )
            .when(!can_save, |style| style.opacity(0.4).cursor_default())
            .on_click(cx.listener(move |app, _, _, cx| {
                if can_save {
                    app.save_batch_metadata(tracks.clone(), cx);
                }
            })),
        )
    }
}
