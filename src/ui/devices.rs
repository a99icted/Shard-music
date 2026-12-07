use super::*;

impl MusicApp {
    pub(super) fn connected_devices_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(colors.spacing(16.)))
            .p(px(colors.spacing(16.)))
            .rounded(px(colors.radius(12.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_1()
            .border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
            .child(
                div()
                    .text_size(px(colors.font_size(18.)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Подключённые устройства")),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.muted))
                    .child(tr("Это устройство")),
            )
            .child(
                div()
                    .text_size(px(colors.font_size(14.)))
                    .child(self.preferences.sync_device_name.clone()),
            );
        let Some(service) = &self.sync_service else {
            return view
                .child(div().text_size(px(colors.font_size(14.))).child(tr("Синхронизация выключена")))
                .into_any_element();
        };
        let status = service.status();
        if let Some(device) = status.paired_device {
            view = view.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(colors.spacing(12.)))
                    .p(px(colors.spacing(16.)))
                    .rounded(px(colors.radius(8.)))
                    .bg(colors.surface(colors.input))
                    .border_1()
                    .border_color(colors.stroke())
                    .child(
                        div()
                            .text_size(px(colors.font_size(18.)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(device.name),
                    )
                    .child(
                        div()
                            .text_size(px(colors.font_size(14.)))
                            .text_color(rgb(colors.accent))
                            .child(tr("Сопряжено в текущем сеансе")),
                    )
                    .child(div().text_size(px(colors.font_size(14.))).child(localized_format!(
                        "Адрес: {}",
                        "Address: {}",
                        device.address
                    )))
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(format!("ID: {}", device.device_id)),
                    )
                    .child(
                        div()
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(localized_format!(
                                "Протокол: {} · ручная передача",
                                "Protocol: {} · manual transfer",
                                device.protocol_version
                            )),
                    )
                    .child(
                        self.button(
                            "devices-send-library",
                            tr("Синхронизировать все треки"),
                            false,
                        )
                        .on_click(cx.listener(|app, _, window, cx| {
                            app.request_sync(shard::sync::SyncSelection::Library, window, cx)
                        })),
                    ),
            );
            view = view.children(self.sync_progress_card());
        } else {
            view = view.child(div().py(px(colors.spacing(16.))).text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted))
                .child(tr("Пока нет подключённых устройств. Подключите другое устройство по коду в разделе «Синхронизация».")));
        }
        view
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(tr("Сейчас поддерживается одно сопряжённое устройство. Постоянное соединение и live-управление ещё не включены; доступность проверяется при передаче. После перезапуска синхронизации подключитесь заново.")))
            .child(self.button("devices-open-sync", tr("Настроить подключение"), false)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.settings_category = super::settings::SettingsCategory::Synchronization;
                    cx.notify();
                })))
            .into_any_element()
    }
}
