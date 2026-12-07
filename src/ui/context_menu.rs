use super::*;

pub(super) struct ContextMenu {
    target: MenuTarget,
    position: Point<Pixels>,
    pub(super) scroll: ScrollHandle,
    #[cfg(debug_assertions)]
    pub(super) bounds: Option<Bounds<Pixels>>,
}

enum MenuTarget {
    Track { track: Track, playlist: Option<i64> },
    Playlist(Playlist),
}

#[derive(Clone, Copy)]
pub(super) enum MenuAction {
    Enqueue,
    AddToPlaylist,
    Select,
    Edit,
    Ignore,
    RemoveFromPlaylist,
    DeleteTrack,
    PickTracks,
    Merge,
    DeletePlaylist,
    Sync,
}

impl MusicApp {
    pub(super) fn open_track_menu(
        &mut self,
        track: Track,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_context_menu(
            MenuTarget::Track {
                track,
                playlist: self.selected_playlist,
            },
            position,
            window,
            cx,
        );
    }

    pub(super) fn open_playlist_menu(
        &mut self,
        playlist: Playlist,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_context_menu(MenuTarget::Playlist(playlist), position, window, cx);
    }

    fn open_context_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Forms own the foreground until they are dismissed.
        if self.modal.is_some() {
            return;
        }
        self.audio_output_menu = None;
        self.commit_playlist_name(cx);
        self.discovery.dismiss_suggestions();
        self.context_menu = Some(ContextMenu {
            target,
            position,
            scroll: ScrollHandle::new(),
            #[cfg(debug_assertions)]
            bounds: None,
        });
        window.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn activate_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        window.focus(&self.focus);
        match (menu.target, action) {
            (MenuTarget::Track { track, .. }, MenuAction::Enqueue) => {
                self.enqueue_track(&track, cx)
            }
            (MenuTarget::Track { track, .. }, MenuAction::AddToPlaylist) => {
                self.open_modal(Modal::AddToPlaylist(track), window, cx);
            }
            (MenuTarget::Track { track, .. }, MenuAction::Select) => {
                self.select_track(track.id, cx)
            }
            (MenuTarget::Track { track, .. }, MenuAction::Edit) => {
                self.open_modal(Modal::EditTrack(track), window, cx);
            }
            (MenuTarget::Track { track, .. }, MenuAction::Ignore) => {
                self.set_track_ignored(track.id, !self.ignored_ids.contains(&track.id), cx);
            }
            (
                MenuTarget::Track {
                    track,
                    playlist: Some(id),
                },
                MenuAction::RemoveFromPlaylist,
            ) => {
                self.remove_from_playlist(id, &track, cx);
            }
            (MenuTarget::Track { track, .. }, MenuAction::DeleteTrack) => {
                self.open_modal(Modal::DeleteTrack(track), window, cx);
            }
            (MenuTarget::Playlist(playlist), MenuAction::PickTracks) => {
                self.open_modal(Modal::PickTracks(playlist.id), window, cx);
            }
            (MenuTarget::Playlist(playlist), MenuAction::Merge) => {
                self.open_modal(Modal::MergePlaylist(playlist), window, cx);
            }
            (MenuTarget::Playlist(playlist), MenuAction::DeletePlaylist)
                if playlist.id != shard::favorites::FAVORITES_ID =>
            {
                self.open_modal(Modal::DeletePlaylist(playlist), window, cx);
            }
            (MenuTarget::Track { track, .. }, MenuAction::Sync) => {
                self.request_sync(shard::sync::SyncSelection::Track(track.id), window, cx);
            }
            (MenuTarget::Playlist(playlist), MenuAction::Sync) => {
                self.request_sync(
                    shard::sync::SyncSelection::Playlist(playlist.id),
                    window,
                    cx,
                );
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn context_menu_view(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.context_menu.as_ref()?;
        let colors = self.colors();
        let mut content = div()
            .id("context-menu")
            .relative()
            .w(px(250.).min((viewport.width - px(16.)).max(px(0.))))
            .max_h((viewport.height - px(16.)).max(px(0.)))
            .overflow_y_scroll()
            .track_scroll(&menu.scroll)
            .p(px(colors.spacing(4.)))
            .rounded(px(colors.radius(8.)))
            .bg(colors.elevated_surface())
            .border_1()
            .border_color(colors.stroke())
            .when(colors.style.is_retro(), |s| s.font_family(colors.retro_font()))
            .when(colors.style == VisualStyle::Winamp, |s| s.child(retro_player::panel_edges(colors)))
            .when(colors.style == VisualStyle::Terminal, |s| s.border_0().pt(px(20.)).pb(px(16.)).px(px(10.)).child(tui::frame("ACTIONS", colors)))
            .when(!colors.style.is_retro() && !colors.is_aero(), |s| s.shadow_lg())
            .when(colors.is_aero(), |s| s.font_family("Consolas").shadow(aero::shadow(false)).child(aero::material(0., false)))
            .occlude()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|app, _, _, cx| {
                app.context_menu = None;
                cx.notify();
            }));

        // Measure the actual anchored bounds for the isolated layout smoke check.
        #[cfg(debug_assertions)]
        {
            let weak = cx.weak_entity();
            content = content.child(
                canvas(
                    move |bounds, _, cx| {
                        let _ = weak.update(cx, |app, _| {
                            if let Some(menu) = &mut app.context_menu {
                                menu.bounds = Some(bounds);
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }

        let mut entries = match &menu.target {
            MenuTarget::Track { track, playlist } => {
                let mut entries = vec![
                    (
                        MenuAction::Enqueue,
                        tr("Добавить в очередь"),
                        "icons/order.svg",
                        false,
                        false,
                    ),
                    (
                        MenuAction::AddToPlaylist,
                        tr("Добавить в плейлист"),
                        "icons/playlist.svg",
                        false,
                        false,
                    ),
                    (
                        MenuAction::Select,
                        tr("Выбрать"),
                        "icons/list-filter.svg",
                        false,
                        false,
                    ),
                    (
                        MenuAction::Edit,
                        tr("Изменить название и исполнителя"),
                        "icons/edit.svg",
                        true,
                        false,
                    ),
                    (
                        MenuAction::Ignore,
                        if self.ignored_ids.contains(&track.id) {
                            tr("Убрать из игнора")
                        } else {
                            tr("Игнорировать трек")
                        },
                        "icons/ban.svg",
                        false,
                        false,
                    ),
                ];
                if playlist.is_some() {
                    entries.push((
                        MenuAction::RemoveFromPlaylist,
                        tr("Убрать из этого плейлиста"),
                        "icons/close.svg",
                        true,
                        false,
                    ));
                }
                entries.push((
                    MenuAction::DeleteTrack,
                    tr("Удалить из хранилища…"),
                    "icons/trash.svg",
                    playlist.is_none(),
                    true,
                ));
                entries
            }
            MenuTarget::Playlist(playlist) => {
                let mut entries = vec![
                    (
                        MenuAction::PickTracks,
                        tr("+  Треки"),
                        "icons/music.svg",
                        false,
                        false,
                    ),
                    (
                        MenuAction::Merge,
                        tr("Объединить плейлисты"),
                        "icons/copy.svg",
                        false,
                        false,
                    ),
                ];
                if playlist.id != shard::favorites::FAVORITES_ID {
                    entries.push((
                        MenuAction::DeletePlaylist,
                        tr("Удалить плейлист"),
                        "icons/trash.svg",
                        true,
                        true,
                    ));
                }
                entries
            }
        };
        if self.sync_service.is_some()
            && !matches!(&menu.target, MenuTarget::Playlist(p) if p.mix_type.is_some()) {
            // Keep the existing synchronization feature reachable in either menu.
            let label = match menu.target {
                MenuTarget::Track { .. } => tr("Синхронизировать трек"),
                MenuTarget::Playlist(_) => tr("Синхронизировать плейлист"),
            };
            let group_end = entries
                .iter()
                .position(|entry| entry.3)
                .unwrap_or(entries.len());
            entries.insert(
                group_end,
                (
                    MenuAction::Sync,
                    label,
                    "icons/refresh-cw.svg",
                    false,
                    false,
                ),
            );
        }
        for (index, (action, label, icon, separator, danger)) in entries.into_iter().enumerate() {
            if separator {
                content = content.child(div().h(px(1.)).flex_shrink_0().my(px(colors.spacing(4.))).bg(colors.stroke()));
            }
            if colors.style.is_retro() {
                content = content.child(self.retro_button(("context-menu-item", index), label, false)
                    .w_full().h(px(27.)).justify_start()
                    .when(danger, |s| s.text_color(rgb(if colors.winamp_classic() || colors.is_aero() { 0x800000 } else { 0xe59686 })))
                    .on_click(cx.listener(move |app, _, window, cx| {
                        cx.stop_propagation(); app.activate_menu_action(action, window, cx);
                    })));
                continue;
            }
            content = content.child(
                div()
                    .id(("context-menu-item", index))
                    .h(px(35.))
                    .w_full()
                    .flex_shrink_0()
                    .px(px(colors.spacing(8.)))
                    .rounded(px(colors.radius(2.)))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .text_size(px(12.))
                    .text_color(rgb(if danger { 0xf1aaa0 } else { colors.text }))
                    .cursor_pointer()
                    .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                    .child(
                        svg()
                            .path(self.style_icon(icon))
                            .size(px(14.))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(label),
                    )
                    .on_click(cx.listener(move |app, _, window, cx| {
                        cx.stop_propagation();
                        app.activate_menu_action(action, window, cx);
                    })),
            );
        }
        Some(
            anchored()
                .position(menu.position + point(px(4.), px(4.)))
                .snap_to_window_with_margin(px(8.))
                .child(content)
                .into_any_element(),
        )
    }
}
