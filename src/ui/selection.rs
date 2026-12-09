use super::*;

#[derive(Default)]
pub(super) struct TrackSelection {
    pub active: bool,
    ids: Vec<i64>,
    pub bounds: Option<Bounds<Pixels>>,
}

impl TrackSelection {
    fn replace_with(&mut self, tracks: &[Track]) {
        let mut seen = std::collections::HashSet::new();
        self.ids = tracks
            .iter()
            .map(|track| track.id)
            .filter(|id| seen.insert(*id))
            .collect();
        self.active = !self.ids.is_empty();
        self.bounds = None;
    }
    pub fn contains(&self, id: i64) -> bool {
        self.ids.contains(&id)
    }

    fn select(&mut self, id: i64) {
        self.active = true;
        if !self.contains(id) {
            self.ids.push(id);
        }
    }

    fn remove(&mut self, id: i64) {
        self.ids.retain(|selected| *selected != id);
    }

    pub fn clear(&mut self) {
        self.active = false;
        self.ids.clear();
        self.bounds = None;
    }

    pub fn retain_tracks(&mut self, tracks: &[Track]) {
        let existing: std::collections::HashSet<_> = tracks.iter().map(|track| track.id).collect();
        self.ids.retain(|id| existing.contains(id));
    }
}

#[derive(Default)]
struct BatchResult {
    changed: Vec<i64>,
    skipped: usize,
    failures: Vec<String>,
}

impl BatchResult {
    fn record(&mut self, track: &Track, result: Result<bool>) {
        match result {
            Ok(true) => self.changed.push(track.id),
            Ok(false) => self.skipped += 1,
            Err(error) => self.failures.push(format!("{}: {error:#}", track.title)),
        }
    }
}

impl MusicApp {
    pub(super) fn select_all_tracks(
        &mut self,
        _: &SelectAllTracks,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal.is_some()
            || self.settings_open
            || self.home_open
            || self.now_playing_open
            || self.discovery.online
            || self.library_loading
            || self.busy.is_some()
        {
            return;
        }
        self.context_menu = None;
        self.selection.replace_with(&self.filtered_tracks(cx));
        cx.notify();
    }
    pub(super) fn selected_tracks(&self) -> Vec<Track> {
        self.selection
            .ids
            .iter()
            .filter_map(|id| {
                self.track_index
                    .get(id)
                    .and_then(|index| self.tracks.get(*index))
                    .cloned()
            })
            .collect()
    }

    pub(super) fn select_track(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.track_index.contains_key(&id) {
            self.selection.select(id);
            cx.notify();
        }
    }

    pub(super) fn toggle_track_selection(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.selection.contains(id) {
            self.selection.remove(id);
        } else {
            self.select_track(id, cx);
        }
        cx.notify();
    }

    fn finish_selection_job(&mut self, result: BatchResult, message: String, remove: bool) {
        if remove {
            for id in &result.changed {
                self.selection.remove(*id);
            }
        }
        self.modal = None;
        self.message = Some(message);
        if !result.failures.is_empty() {
            self.record_error(result.failures.join("\n"));
        }
    }

    pub(super) fn add_selection_to_playlist(
        &mut self,
        tracks: Vec<Track>,
        playlist: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if tracks.is_empty() || self.busy.is_some() || self.storage_clearing || self.storage_moving
        {
            return;
        }
        let service = self.playlists_service.clone();
        let name = self.input.read(cx).value();
        self.run_job(
            tr("Добавляем треки в плейлист…"),
            move || {
                let playlist = match playlist {
                    Some(id) => id,
                    None => service.create_playlist(&name)?,
                };
                let mut result = BatchResult::default();
                for track in tracks {
                    result.record(&track, service.add_track(playlist, track.id));
                }
                Ok(result)
            },
            |app, result, _| {
                let message = localized_format!(
                    "Добавлено в плейлист: {}. Уже в плейлисте: {}. Ошибок: {}.",
                    "Added to playlist: {}. Already in playlist: {}. Errors: {}.",
                    result.changed.len(),
                    result.skipped,
                    result.failures.len()
                );
                app.finish_selection_job(result, message, false);
            },
            cx,
        );
    }

    pub(super) fn remove_selection_from_playlist(
        &mut self,
        tracks: Vec<Track>,
        playlist: i64,
        cx: &mut Context<Self>,
    ) {
        if tracks.is_empty() || self.busy.is_some() || self.storage_clearing || self.storage_moving
        {
            return;
        }
        let service = self.playlists_service.clone();
        self.run_job(
            tr("Убираем треки из плейлиста…"),
            move || {
                let mut result = BatchResult::default();
                for track in tracks {
                    result.record(&track, service.remove_track(playlist, track.id));
                }
                Ok(result)
            },
            move |app, result, _| {
                if app.playback_playlist == Some(playlist) {
                    for id in &result.changed {
                        app.player.remove(*id);
                    }
                }
                let message = localized_format!(
                    "Убрано из плейлиста: {}. Треки сохранены в библиотеке. Ошибок: {}.",
                    "Removed from playlist: {}. Tracks remain in the library. Errors: {}.",
                    result.changed.len(),
                    result.failures.len()
                );
                app.finish_selection_job(result, message, true);
            },
            cx,
        );
    }

    pub(super) fn delete_selection(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        if tracks.is_empty() || self.busy.is_some() || self.storage_clearing || self.storage_moving
        {
            return;
        }
        let service = self.tracks_service.clone();
        let player = self.player.clone();
        self.run_job(
            tr("Удаляем выбранные треки…"),
            move || {
                let mut result = BatchResult::default();
                for track in tracks {
                    let deleted = player
                        .remove_and_wait(track.id)
                        .and_then(|()| service.delete_track(track.id))
                        .map(|()| true);
                    result.record(&track, deleted);
                }
                Ok(result)
            },
            |app, result, _| {
                let message = localized_format!(
                    "Удалено из хранилища: {}. Ошибок: {}.",
                    "Deleted from storage: {}. Errors: {}.",
                    result.changed.len(),
                    result.failures.len()
                );
                app.finish_selection_job(result, message, true);
            },
            cx,
        );
    }

    pub(super) fn enqueue_selection(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        if tracks.is_empty() || self.busy.is_some() || self.storage_clearing || self.storage_moving
        {
            return;
        }
        let service = self.tracks_service.clone();
        let player = self.player.clone();
        let ignored = self.ignored_ids.clone();
        self.run_job(
            tr("Добавляем треки в очередь…"),
            move || {
                let queue = player.state().queue;
                let mut result = BatchResult::default();
                for track in tracks {
                    if ignored.contains(&track.id) || queue.contains(track.id) {
                        result.skipped += 1;
                        continue;
                    }
                    let added = service.audio_path(&track).map(|path| {
                        player.enqueue(PlaybackTrack { id: track.id, path });
                        true
                    });
                    result.record(&track, added);
                }
                Ok(result)
            },
            |app, result, _| {
                let message = localized_format!(
                    "Добавлено в очередь: {}. Уже в очереди или игнорируются: {}. Ошибок: {}.",
                    "Added to queue: {}. Already queued or ignored: {}. Errors: {}.",
                    result.changed.len(),
                    result.skipped,
                    result.failures.len()
                );
                app.finish_selection_job(result, message, false);
            },
            cx,
        );
    }

    pub(super) fn selection_checkbox(&self, id: i64, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = self.colors();
        let selected = self.selection.contains(id);
        div()
            .id(("select-checkbox", id as u64))
            .size_7()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                div()
                    .size(px(18.))
                    .rounded(px(colors.radius(2.)))
                    .border_1()
                    .border_color(rgb(if selected {
                        colors.accent
                    } else {
                        colors.muted
                    }))
                    .bg(if selected {
                        colors.surface(colors.active)
                    } else {
                        rgba(0).into()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.accent))
                    .child(if selected { "✓" } else { "" }),
            )
            .on_click(cx.listener(move |app, _, window, cx| {
                cx.stop_propagation();
                window.focus(&app.focus);
                app.toggle_track_selection(id, cx);
            }))
    }

    pub(super) fn selection_panel(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let tracks = Rc::new(self.selected_tracks());
        let count = tracks.len();
        let weak = cx.weak_entity();
        let mut panel = div()
            .id("selection-panel")
            .relative()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .border_l_1()
            .border_color(colors.stroke())
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .when(colors.glass, |s| s.bg(rgba(0)).border_0())
            .p(px(colors.spacing(12.)))
            .flex()
            .flex_col()
            .gap(px(colors.spacing(12.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(4.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(colors.font_size(14.)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(localized_format!("Выбрано · {count}", "Selected · {count}")),
                    )
                    .child(
                        self.icon_button("selection-menu", "⋯", false)
                            .when(count == 0 || self.busy.is_some(), |s| {
                                s.opacity(0.4).cursor_default()
                            })
                            .on_click(cx.listener(|app, _, window, cx| {
                                let tracks = app.selected_tracks();
                                if !tracks.is_empty() && app.busy.is_none() {
                                    let playlist = app
                                        .selected_playlist
                                        .and_then(|id| app.playlists.iter().find(|p| p.id == id))
                                        .cloned();
                                    app.open_modal(
                                        Modal::SelectionActions(tracks, playlist),
                                        window,
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        self.icon_button("close-selection", "×", false)
                            .tooltip(|_, cx| {
                                cx.new(|_| sidebar::SidebarTooltip(tr("Отменить выделение").into()))
                                    .into()
                            })
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.selection.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let _ = weak.update(cx, |app, _| app.selection.bounds = Some(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        if count == 0 {
            panel = panel.child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.muted))
                    .child(tr("Отмечайте треки галочками в списке.")),
            );
        } else {
            panel = panel.child(
                uniform_list(
                    "selected-tracks",
                    count,
                    cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| {
                                let track = &tracks[index];
                                let id = track.id;
                                div()
                                    .id(("selected-track", id as u64))
                                    .h(px(64.))
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(colors.spacing(8.)))
                                    .px(px(colors.spacing(4.)))
                                    .child(app.track_artwork(track, 32.))
                                    .child(app.track_caption(track, false))
                                    .child(
                                        app.icon_button(("unselect", id as u64), "×", false)
                                            .on_click(cx.listener(move |app, _, _, cx| {
                                                app.selection.remove(id);
                                                cx.notify();
                                            })),
                                    )
                            })
                            .collect()
                    }),
                )
                .flex_1()
                .min_h_0(),
            );
        }
        panel.into_any_element()
    }

    pub(super) fn selection_modal_content(&self, modal: Modal, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let mut content = div().flex().flex_col().gap(px(colors.spacing(12.)));
        match modal {
            Modal::SelectionActions(tracks, playlist) => {
                let queued = tracks.clone();
                let add = tracks.clone();
                let edit = tracks.clone();
                content = content
                    .child(
                        self.button("enqueue-selected", tr("Добавить в очередь"), false)
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.enqueue_selection(queued.clone(), cx)
                            })),
                    )
                    .child(
                        self.button("add-selected-playlist", tr("Добавить в плейлист"), false)
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.open_modal(
                                    Modal::AddSelectionToPlaylist(add.clone()),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        self.button(
                            "edit-selected-metadata",
                            tr("Изменить название и исполнителя…"),
                            false,
                        )
                        .on_click(cx.listener(
                            move |app, _, window, cx| {
                                app.open_modal(Modal::EditSelection(edit.clone()), window, cx);
                            },
                        )),
                    );
                if let Some(playlist) = playlist {
                    let remove = tracks.clone();
                    content = content.child(
                        self.button(
                            "remove-selected-playlist",
                            &localized_format!(
                                "Убрать из плейлиста «{}»",
                                "Remove from playlist “{}”",
                                playlist.name
                            ),
                            false,
                        )
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.remove_selection_from_playlist(remove.clone(), playlist.id, cx);
                        })),
                    );
                }
                content = content.child(
                    self.button(
                        "delete-selected-storage",
                        tr("Удалить из хранилища…"),
                        false,
                    )
                    .text_color(rgb(colors.error()))
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.open_modal(Modal::DeleteSelection(tracks.clone()), window, cx);
                    })),
                );
            }
            Modal::AddSelectionToPlaylist(tracks) => {
                let create = tracks.clone();
                content = content
                    .child(
                        self.button("create-selected-playlist", tr("+  Новый плейлист"), false)
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.open_modal(
                                    Modal::CreateSelectionPlaylist(create.clone()),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("selection-playlists")
                            .max_h(px(280.))
                            .overflow_y_scroll()
                            .children(self.playlists.iter().map(|playlist| {
                                let id = playlist.id;
                                let tracks = tracks.clone();
                                self.button(
                                    ("selection-playlist", id as u64),
                                    &playlist.name,
                                    false,
                                )
                                .w_full()
                                .mb(px(colors.spacing(4.)))
                                .on_click(cx.listener(
                                    move |app, _, _, cx| {
                                        app.add_selection_to_playlist(tracks.clone(), Some(id), cx);
                                    },
                                ))
                            })),
                    );
            }
            Modal::CreateSelectionPlaylist(tracks) => {
                content = content.child(self.input.clone()).child(
                    self.button(
                        "confirm-create-selected-playlist",
                        tr("Создать и добавить треки"),
                        true,
                    )
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.add_selection_to_playlist(tracks.clone(), None, cx);
                        window.focus(&app.focus);
                    })),
                );
            }
            Modal::DeleteSelection(tracks) => {
                content = content
                    .child(
                        self.button(
                            "confirm-delete-selected",
                            tr("Удалить выбранные треки"),
                            false,
                        )
                        .text_color(rgb(colors.error()))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.delete_selection(tracks.clone(), cx)
                        })),
                    )
                    .child(
                        self.button("cancel-delete-selected", tr("Отмена"), false)
                            .on_click(
                                cx.listener(|app, _, window, cx| app.dismiss(&Dismiss, window, cx)),
                            ),
                    );
            }
            _ => {}
        }
        content
    }
}

#[cfg(test)]
mod tests {
    use super::{Track, TrackSelection};

    #[test]
    fn selection_preserves_order_without_duplicates_and_allows_empty_mode() {
        let mut selection = TrackSelection::default();
        for id in [3, 1, 3, 2] {
            selection.select(id);
        }
        assert_eq!(selection.ids, [3, 1, 2]);
        for id in [3, 1, 2] {
            selection.remove(id);
        }
        assert!(selection.active);
        assert!(selection.ids.is_empty());
        selection.clear();
        assert!(!selection.active);
    }

    #[test]
    fn pruning_deleted_tracks_preserves_survivor_order() {
        let track = Track {
            id: 1,
            title: "Track".into(),
            artist: String::new(),
            source_url: None,
            file_path: "audio/1.wav".into(),
            duration_ms: None,
            created_at: String::new(),
        };
        let mut other = track.clone();
        other.id = 3;
        let mut selection = TrackSelection::default();
        for id in [3, 2, 1] {
            selection.select(id);
        }
        selection.retain_tracks(&[track, other]);
        assert_eq!(selection.ids, [3, 1]);
        assert!(selection.active);
    }

    #[test]
    fn selecting_the_current_list_replaces_other_selections_and_keeps_unique_order() {
        let track = Track {
            id: 2,
            title: "Title".into(),
            artist: "Artist".into(),
            source_url: None,
            file_path: "audio/2.wav".into(),
            duration_ms: None,
            created_at: String::new(),
        };
        let mut other = track.clone();
        other.id = 1;
        let mut selection = TrackSelection::default();
        selection.select(99);
        selection.replace_with(&[track.clone(), other, track]);
        assert_eq!(selection.ids, [2, 1]);
        assert!(selection.active);
        selection.replace_with(&[]);
        assert!(selection.ids.is_empty());
        assert!(!selection.active);
    }
}
