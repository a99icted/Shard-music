use super::components::SliderKind;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsCategory {
    Customization,
    Performance,
    Updates,
    Audio,
    Storage,
    Ignoring,
    Language,
    Synchronization,
    ConnectedDevices,
    Statistics,
    Integrations,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CustomizationCategory {
    Themes,
    Backgrounds,
    Pets,
    Cursor,
    Particles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AudioDevicePicker {
    LocalOutput,
    Microphone,
    SoundpadOutput,
}

impl AudioDevicePicker {
    fn key(self) -> &'static str {
        match self {
            Self::LocalOutput => "audio-output-select",
            Self::Microphone => "soundpad-microphone",
            Self::SoundpadOutput => "soundpad-output",
        }
    }

    fn value(self, preferences: &Preferences) -> &Option<String> {
        match self {
            Self::LocalOutput => &preferences.audio_output,
            Self::Microphone => &preferences.soundpad_input,
            Self::SoundpadOutput => &preferences.soundpad_output,
        }
    }

    fn empty_label(self) -> String {
        match self {
            Self::LocalOutput => localized_format!("Системное по умолчанию", "System default"),
            Self::Microphone => localized_format!("Выберите микрофон", "Select microphone"),
            Self::SoundpadOutput => localized_format!("Выберите выход кабеля", "Select cable output"),
        }
    }
}

impl SettingsCategory {
    fn icon(self) -> &'static str {
        match self {
            Self::Customization => "icons/palette.svg",
            Self::Performance => "icons/gauge.svg",
            Self::Updates => "icons/download.svg",
            Self::Audio => "icons/volume.svg",
            Self::Storage => "icons/hard-drive.svg",
            Self::Ignoring => "icons/ban.svg",
            Self::Language => "icons/globe.svg",
            Self::Synchronization => "icons/refresh-cw.svg",
            Self::ConnectedDevices => "icons/smartphone.svg",
            Self::Statistics => "icons/statistics.svg",
            Self::Integrations => "icons/external-link.svg",
        }
    }
    fn label(self) -> String {
        match self {
            Self::Customization => tr("Кастомизация").to_owned(),
            Self::Performance => localized_format!("Производительность", "Performance"),
            Self::Updates => localized_format!("Обновление", "Updates"),
            Self::Audio => localized_format!("Звук", "Audio"),
            Self::Storage => localized_format!("Хранилище", "Storage"),
            Self::Ignoring => tr("Игнорирование").to_owned(),
            Self::Language => tr("Язык").to_owned(),
            Self::Synchronization => tr("Синхронизация").to_owned(),
            Self::ConnectedDevices => tr("Подключённые устройства").to_owned(),
            Self::Statistics => localized_format!("Статистика", "Statistics"),
            Self::Integrations => tr("Интеграции").to_owned(),
        }
    }
}

impl MusicApp {
    fn retro_settings_sidebar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = self.colors();
        div().id("retro-settings-categories").w(px(184.)).min_w(px(150.)).h_full().min_h_0().flex_shrink_0()
            .flex().flex_col().p(px(5.)).bg(rgb(colors.panel))
            .relative()
            .child(retro_player::panel_edges(colors))
                .child(div().py(px(5.)).text_size(px(11.)).text_color(rgb(colors.accent))
                    .when(colors.winamp_classic(), |s| s.bg(rgb(0x000080)).text_color(rgb(0xffffff)).px(px(3.)))
                    .child("≡  PREFERENCES"))
            .child(div().id("retro-settings-category-scroll").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(3.))
            .children([
                SettingsCategory::Customization, SettingsCategory::Audio, SettingsCategory::Language,
                SettingsCategory::Performance, SettingsCategory::Storage, SettingsCategory::Statistics,
                SettingsCategory::Integrations, SettingsCategory::Synchronization,
                SettingsCategory::ConnectedDevices, SettingsCategory::Ignoring, SettingsCategory::Updates,
            ].into_iter().enumerate().map(|(index, category)| {
                self.retro_button(("retro-setting", index), category.label(), self.settings_category == category)
                    .w_full().min_w_0().h_auto().min_h(px(26.)).py(px(4.)).justify_start()
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.audio_output_menu = None; app.settings_category = category;
                        if category == SettingsCategory::Audio { app.player.refresh_output_devices(); }
                        if category == SettingsCategory::Statistics { app.refresh_statistics(cx); }
                        window.focus(&app.focus); cx.notify();
                    }))
            })))
    }

    fn settings_sidebar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.preferences.visual_style.is_retro() { return self.retro_settings_sidebar(cx); }
        let colors = self.colors();
        let mut sidebar = div()
            .id("settings-sidebar")
            .w(px(216.))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pr(px(colors.spacing(12.)))
            .border_r_1()
            .border_color(colors.stroke())
            .when(!colors.is_aero(), |s| s.child(
                div()
                    .px(px(colors.spacing(8.)))
                    .mb(px(colors.spacing(20.)))
                    .text_size(px(colors.font_size(24.)))
                    .font_weight(FontWeight::BOLD)
                    .child(tr("Настройки")),
            ));
        let groups: [(String, &[SettingsCategory]); 3] = [
            (
                localized_format!("Внешний вид и интерфейс", "Appearance and interface"),
                &[
                    SettingsCategory::Customization,
                    SettingsCategory::Audio,
                    SettingsCategory::Language,
                ],
            ),
            (
                localized_format!("Система и данные", "System and data"),
                &[
                    SettingsCategory::Performance,
                    SettingsCategory::Storage,
                    SettingsCategory::Statistics,
                    SettingsCategory::Integrations,
                    SettingsCategory::Synchronization,
                    SettingsCategory::ConnectedDevices,
                ],
            ),
            (
                localized_format!("Прочее", "Other"),
                &[SettingsCategory::Ignoring, SettingsCategory::Updates],
            ),
        ];
        for (index, (label, categories)) in groups.into_iter().enumerate() {
            sidebar = sidebar.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(colors.spacing(4.)))
                    .when(index > 0, |s| {
                        s.mt(px(colors.spacing(12.))).pt(px(colors.spacing(12.))).border_t_1().border_color(colors.stroke())
                    })
                    .child(
                        div()
                            .px(px(colors.spacing(8.)))
                            .mb(px(colors.spacing(4.)))
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(label),
                    )
                    .children(
                        categories
                            .iter()
                            .copied()
                            .filter(|category| {
                                *category != SettingsCategory::ConnectedDevices
                                    || self.sync_service.is_some()
                            })
                            .map(|category| {
                                let active = self.settings_category == category;
                                div()
                                    .id(("settings-category", category as u64))
                                    .flex()
                                    .items_center()
                                    .gap(px(colors.spacing(8.)))
                                    .px(px(colors.spacing(8.)))
                                    .py(px(colors.spacing(8.)))
                                    .rounded(px(colors.radius(8.)))
                                    .cursor_pointer()
                                    .text_size(px(13.))
                                    .text_color(rgb(if active {
                                        colors.accent
                                    } else {
                                        colors.text
                                    }))
                                    .when(active, |s| {
                                        s.bg(rgba((colors.accent << 8) | 0x18))
                                            .font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .hover(move |s| {
                                        s.bg(rgba(
                                            (colors.accent << 8) | if active { 0x24 } else { 0x10 },
                                        ))
                                    })
                                    .child(
                                        svg()
                                            .path(self.style_icon(category.icon()))
                                            .size_4()
                                            .flex_shrink_0(),
                                    )
                                    .child(div().min_w_0().child(category.label()))
                                    .when(colors.is_aero() && active, |s| s.relative().rounded(px(0.)).bg(aero::gel(colors, true))
                                        .text_color(rgb(colors.text)).child(aero::material(12., true)))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.audio_output_menu = None;
                                        app.settings_category = category;
                                        if category == SettingsCategory::Audio {
                                            app.player.refresh_output_devices();
                                        }
                                        if category == SettingsCategory::Statistics {
                                            app.refresh_statistics(cx);
                                        }
                                        cx.notify();
                                    }))
                            }),
                    ),
            );
        }
        if colors.is_aero() {
            // Keep chrome outside the scroll content; an absolute frame inside
            // a scroller moves with the rows and exposes them below its border.
            div().id("settings-sidebar-window").relative().w(px(216.)).h_full().min_h_0().flex_shrink_0()
                .p(px(3.)).flex().flex_col().overflow_hidden().bg(colors.panel_surface())
                .shadow(aero::shadow(false)).child(aero::material(0., false))
                .child(aero::titlebar(tr("Настройки"), colors))
                .child(sidebar.w_full().h_auto().flex_1().min_h_0().overflow_x_hidden().border_0().p(px(9.)))
        } else { sidebar }
    }

    pub(super) fn settings_button(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        primary: bool,
    ) -> Stateful<Div> {
        let colors = self.colors();
        self.button(id, label, primary)
            .px(px(colors.spacing(12.)))
            .py(px(colors.spacing(8.)))
            .map(|mut button| {
                button.style().align_self = Some(AlignSelf::FlexStart);
                button
            })
    }

    pub(super) fn settings_row(
        &self,
        title: &str,
        description: &str,
        control: impl IntoElement,
    ) -> Div {
        let colors = self.colors();
        div()
            .flex()
            .items_center()
            .gap(px(colors.spacing(16.)))
            .py(px(colors.spacing(12.)))
            .border_b_1()
            .border_color(colors.stroke())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(colors.font_size(14.)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_owned()),
                    )
                    .child(
                        div()
                            .mt(px(colors.spacing(4.)))
                            .text_size(px(colors.font_size(12.)))
                            .text_color(rgb(colors.muted))
                            .child(description.to_owned()),
                    ),
            )
            .child(control)
    }

    pub(super) fn settings_switch(&self, id: impl Into<ElementId>, enabled: bool) -> Stateful<Div> {
        if self.preferences.visual_style.is_retro() || self.colors().is_aero() {
            return self.retro_button(id, if enabled { "[X] ON" } else { "[ ] OFF" }, enabled);
        }
        let colors = self.colors();
        div()
            .id(id)
            .w(px(42.))
            .h(px(24.))
            .flex_shrink_0()
            .rounded(px(colors.radius(999.)))
            .p(px(3.))
            .flex()
            .items_center()
            .cursor_pointer()
            .bg(rgb(if enabled {
                colors.accent
            } else {
                colors.border
            }))
            .when(enabled, |s| s.justify_end())
            .hover(|s| s.opacity(0.85))
            .child(div().size(px(18.)).rounded(px(colors.radius(999.))).bg(rgb(if enabled {
                colors.bg
            } else {
                colors.text
            })))
    }

    pub(super) fn audio_output_menu_view(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (picker, position) = self.audio_output_menu?;
        if !self.settings_open
            || self.settings_category != SettingsCategory::Audio
            || self.modal.is_some()
        {
            return None;
        }
        let colors = self.colors();
        let state = self.player.state();
        let devices = if picker == AudioDevicePicker::Microphone {
            &state.input_devices
        } else {
            &state.output_devices
        };
        let selected = picker.value(&self.preferences);
        let mut choices = vec![(None, picker.empty_label())];
        choices.extend(devices.iter().map(|name| (Some(name.clone()), name.clone())));
        if let Some(name) = selected
            && !devices.contains(name)
        {
            choices.push((
                Some(name.clone()),
                localized_format!("{name} (недоступно)", "{name} (unavailable)"),
            ));
        }
        let menu = div()
            .id("audio-output-dropdown")
            .w(px(320.).min(viewport.width - px(16.)))
            .max_h(px(280.).min(viewport.height - px(16.)))
            .overflow_y_scroll()
            .p(px(colors.spacing(4.)))
            .rounded(px(colors.radius(8.)))
            .bg(colors.elevated_surface())
            .border_1()
            .border_color(colors.stroke())
            .when(!colors.style.is_retro(), |s| s.shadow_lg())
            .occlude()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                if !app.audio_output_bounds[picker as usize].is_some_and(|bounds| bounds.contains(&event.position))
                {
                    app.audio_output_menu = None;
                    cx.notify();
                }
            }))
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .map(|(index, (device, label))| {
                        let active = selected == &device;
                        div()
                            .id(("audio-output", index as u64))
                            .min_h(px(36.))
                            .flex_shrink_0()
                            .px(px(colors.spacing(12.)))
                            .py(px(colors.spacing(8.)))
                            .flex()
                            .items_center()
                            .gap(px(colors.spacing(8.)))
                            .rounded(px(colors.radius(2.)))
                            .text_size(px(colors.font_size(14.)))
                            .cursor_pointer()
                            .text_color(rgb(if active { colors.accent } else { colors.text }))
                            .hover(move |s| s.bg(colors.surface(colors.button_hover)))
                            .child(div().flex_1().min_w_0().child(label))
                            .child(div().w_4().child(if active { "✓" } else { "" }))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.audio_output_menu = None;
                                app.select_audio_device(picker, device.clone());
                                app.save_preferences();
                                cx.notify();
                            }))
                    }),
            );
        Some(
            anchored()
                .position(position + point(px(0.), px(4.)))
                .snap_to_window_with_margin(px(8.))
                .child(menu)
                .into_any_element(),
        )
    }

    fn select_audio_device(&mut self, picker: AudioDevicePicker, device: Option<String>) {
        let active = self.player.state().soundpad_active;
        match picker {
            AudioDevicePicker::LocalOutput => {
                self.preferences.audio_output = device.clone();
                self.player.set_output_device(device);
                if !self.preferences.audio_monitoring {
                    self.preferences.audio_monitoring = true;
                    self.player.set_monitoring(true);
                }
            }
            AudioDevicePicker::Microphone => self.preferences.soundpad_input = device,
            AudioDevicePicker::SoundpadOutput => self.preferences.soundpad_output = device,
        }
        if active && picker != AudioDevicePicker::LocalOutput {
            self.update_soundpad(
                self.preferences.soundpad_input.is_some() && self.preferences.soundpad_output.is_some(),
            );
        }
    }

    fn update_soundpad(&mut self, enabled: bool) {
        let route = enabled.then(|| shard::soundpad::Route {
            microphone: self.preferences.soundpad_input.clone(),
            output: self.preferences.soundpad_output.clone(),
        });
        self.player.set_soundpad(route, self.preferences.soundpad_volume);
    }

    fn audio_device_picker(&self, picker: AudioDevicePicker, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = self.colors();
        let weak = cx.weak_entity();
        div().id(picker.key()).relative().w(px(320.)).max_w_full().min_w_0()
            .px(px(colors.spacing(12.))).py(px(colors.spacing(8.))).rounded(px(colors.radius(8.)))
            .border_1().border_color(colors.stroke()).bg(colors.surface(colors.button))
            .flex().items_center().gap(px(colors.spacing(8.))).cursor_pointer()
            .child(div().flex_1().min_w_0().text_size(px(colors.font_size(14.))).overflow_hidden().text_ellipsis()
                .child(picker.value(&self.preferences).clone().unwrap_or_else(|| picker.empty_label())))
            .child(div().text_color(rgb(colors.muted)).child("⌄"))
            .child(canvas(move |bounds, _, cx| {
                let _ = weak.update(cx, |app, _| app.audio_output_bounds[picker as usize] = Some(bounds));
            }, |_, _, _, _| {}).absolute().inset_0())
            .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                app.audio_output_menu = if app.audio_output_menu.is_some_and(|(open, _)| open == picker) {
                    None
                } else {
                    app.player.refresh_output_devices();
                    Some((picker, app.audio_output_bounds[picker as usize]
                        .map_or(event.position(), |bounds| bounds.bottom_left())))
                };
                window.focus(&app.focus);
                cx.notify();
            }))
    }

    fn soundpad_settings(&self, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let state = self.player.state();
        let active = state.soundpad_active;
        let ready = self.preferences.soundpad_input.is_some() && self.preferences.soundpad_output.is_some();
        let toggle = self.settings_switch("soundpad-enabled", active)
            .when(!ready, |s| s.opacity(0.45))
            .on_click(cx.listener(move |app, _, _, cx| {
                if ready {
                    if !active && !app.preferences.audio_monitoring {
                        app.preferences.audio_monitoring = true;
                        app.player.set_monitoring(true);
                        app.save_preferences();
                    }
                    app.update_soundpad(!active);
                    cx.notify();
                }
            }));
        let volumes = [
            ("soundpad-local-volume", localized_format!("Музыка в наушниках", "Music in headphones"), SliderKind::Volume, self.preferences.volume),
            ("soundpad-send-volume", localized_format!("Музыка в микрофоне", "Music sent to microphone"), SliderKind::SoundpadVolume, self.preferences.soundpad_volume),
        ];

        div().flex().flex_col().flex_shrink_0().gap(px(colors.spacing(10.)))
            .p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).bg(self.panel_surface())
            .when(colors.is_aero(), |s| s.group("webcore-control").relative().shadow(aero::shadow(false)).child(aero::material(14., false)))
            .when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_1().border_color(colors.stroke())
            .child(self.settings_row(
                &localized_format!("Саундпад", "Soundpad"),
                &localized_format!("Смешивает голос и музыку Shard в одном микрофоне для Discord и игр.", "Mixes your voice and Shard music into one microphone for Discord and games."),
                toggle,
            ))
            .child(div().text_size(px(colors.font_size(13.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Нужен установленный виртуальный аудиокабель. Здесь выберите физический микрофон и устройство воспроизведения кабеля (например, CABLE Input). В Discord или игре выберите устройство записи этого же кабеля (CABLE Output).",
                "An installed virtual audio cable is required. Select your physical microphone and the cable playback device here (for example, CABLE Input). In Discord or the game, select the matching cable recording device (CABLE Output)."
            )))
            .child(self.settings_row(
                &localized_format!("Микрофон", "Microphone"),
                &localized_format!("Устройство, с которого Shard берёт ваш голос.", "The device Shard captures your voice from."),
                self.audio_device_picker(AudioDevicePicker::Microphone, cx).w(px(250.)),
            ))
            .child(self.settings_row(
                &localized_format!("Выход саундпада", "Soundpad output"),
                &localized_format!("Куда Shard отправляет голос вместе с музыкой.", "Where Shard sends your voice and music."),
                self.audio_device_picker(AudioDevicePicker::SoundpadOutput, cx).w(px(250.)),
            ))
            .children(active.then(|| {
                div().children(volumes.into_iter().map(|(id, label, kind, volume)| {
                    div().flex().flex_col().gap(px(6.)).py(px(colors.spacing(6.)))
                        .child(div().flex().justify_between().gap(px(8.))
                            .child(label)
                            .child(format!("{}%", (volume * 100.).round() as u32)))
                        .child(self.slider(id, kind, volume, cx))
                }))
            }))
            .children(state.soundpad_error.map(|error| div().text_size(px(colors.font_size(13.))).child(error)))
    }

    fn audio_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let state = self.player.state();
        let monitoring = self.preferences.audio_monitoring;
        let streaming = self.preferences.obs_stream;
        let mut view = div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(12.))).p(px(colors.spacing(16.))).rounded(px(colors.radius(12.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).border_1().border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD)
                .child(localized_format!("Аудиовыход и OBS", "Audio output and OBS")))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Без устройств вывода музыка продолжает играть. При подключении устройства звук возвращается на текущей позиции.",
                "Music keeps playing without an output device. Reconnecting a device restores sound at the current position."
            )))
            .child(self.settings_row(
                &localized_format!("Звук на этом компьютере", "Local playback"),
                &localized_format!("Воспроизводить музыку через выбранное устройство вывода.", "Play music through the selected output device."),
                self.settings_switch("audio-monitoring", monitoring)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.preferences.audio_monitoring = !app.preferences.audio_monitoring;
                    app.player.set_monitoring(app.preferences.audio_monitoring);
                    app.save_preferences();
                    cx.notify();
                }))))
            .children(state.active_output.as_ref().map(|name| div().text_size(px(colors.font_size(14.)))
                .text_color(rgb(colors.muted)).child(localized_format!("Сейчас используется: {name}", "Currently using: {name}"))))
            .children(state.device_less.then(|| div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted))
                .child(localized_format!("Воспроизведение без локального аудиовыхода", "Playing without a local audio output"))))
            .child(div().flex().items_center().gap(px(colors.spacing(8.)))
                .child(self.audio_device_picker(AudioDevicePicker::LocalOutput, cx))
                .child(self.settings_button("refresh-audio-outputs", &localized_format!("Обновить список", "Refresh devices"), false)
                    .flex().items_center().gap(px(colors.spacing(8.)))
                    .child(svg().path(self.style_icon("icons/refresh-cw.svg")).size_4())
                    .on_click(cx.listener(|app, _, _, _| app.player.refresh_output_devices()))))
            .child(div().mt(px(colors.spacing(12.))).font_weight(FontWeight::SEMIBOLD)
                .child(localized_format!("Захват в OBS", "OBS capture")))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Захват аудио приложения: выберите Shard в OBS. Для этого нужен активный выход Windows — колонки, HDMI или виртуальный кабель. Уже установленный виртуальный выход можно выбрать в списке выше.",
                "Application audio capture: select Shard in OBS. This requires an active Windows output: speakers, HDMI or a virtual cable. An installed virtual output can be selected above."
            )))
            .child(self.settings_row(
                &localized_format!("Аудиопоток для OBS", "Audio stream for OBS"),
                &localized_format!("Передавать звук в OBS даже без локального аудиовыхода.", "Send audio to OBS even without a local output device."),
                self.settings_switch("obs-stream", streaming)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.preferences.obs_stream = !app.preferences.obs_stream;
                    app.player.set_obs_stream(app.preferences.obs_stream);
                    app.save_preferences();
                    cx.notify();
                }))))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Аудиопоток работает даже без устройств вывода. В OBS добавьте «Источник медиа», отключите «Локальный файл» и вставьте адрес ниже. Формат входа: wav. Для стабильного подключения отключите «Закрывать файл при неактивности». Громкость Shard влияет и на поток; чтобы слушали только зрители, выключите «Звук на этом компьютере».",
                "The audio stream works without output devices. In OBS add a Media Source, uncheck Local File and paste the address below. Input format: wav. Uncheck Close file when inactive to keep the connection open. Shard volume also affects the stream; turn off Local playback if only viewers should hear it."
            )));
        if let Some(url) = state.obs_url {
            let copy = url.clone();
            view = view.child(div().text_size(px(colors.font_size(14.))).child(url)).child(
                self.settings_button(
                    "copy-obs-url",
                    &localized_format!("Копировать адрес OBS", "Copy OBS address"),
                    false,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                })),
            );
        } else if streaming {
            view = view.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Запуск потока… Если адрес не появился, проверьте сообщение об ошибке и попробуйте выключить и включить поток.",
                "Starting stream… If no address appears, check the error message and toggle the stream off and on."
            )));
        }
        view.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
            "Используйте один способ захвата Shard в каждой сцене OBS, чтобы звук не дублировался. Поток доступен только на этом компьютере.",
            "Use one Shard capture method per OBS scene to avoid duplicate audio. The stream is accessible only on this computer."
        ))).into_any_element()
    }

    pub(super) fn header_color_controls(&self, id: i64, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let playlist = self.playlists.iter().find(|p| p.id == id);
        let custom = playlist.and_then(|p| p.header_color);
        let inherited = playlist.and_then(|p| p.cover_color).unwrap_or(colors.hero);
        let active = custom.is_some();
        let mut controls = div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(12.))).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(colors.spacing(12.)))
                .child(
                    div()
                        .text_size(px(colors.font_size(14.)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Цвет шапки")),
                )
                .child(
                    div()
                        .id("header-color-mode")
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .cursor_pointer()
                        .child(
                            div()
                                .text_size(px(colors.font_size(14.)))
                                .text_color(rgb(colors.muted))
                                .child(if active {
                                    tr("Свой цвет")
                                } else {
                                    tr("Цвет обложки")
                                }),
                        )
                        .child(
                            div()
                                .relative()
                                .w(px(44.))
                                .h(px(26.))
                                .rounded(px(colors.radius(999.)))
                                .bg(rgb(if active {
                                    colors.accent
                                } else {
                                    colors.button_hover
                                }))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(3.))
                                        .left(px(if active { 21. } else { 3. }))
                                        .size(px(20.))
                                        .rounded(px(colors.radius(999.)))
                                        .bg(rgb(if active { colors.bg } else { colors.text })),
                                ),
                        )
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.set_playlist_color(
                                id,
                                if active { None } else { Some(inherited) },
                                cx,
                            )
                        })),
                ),
        );
        if active {
            let color = self.header_color_state(id);
            controls = controls
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .child(
                            div()
                                .size_8()
                                .flex_shrink_0()
                                .rounded(px(colors.radius(8.)))
                                .bg(rgb(Self::header_color_value(color))),
                        )
                        .child(div().flex_1().min_w_0().child(self.input.clone())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .child(
                            div()
                                .w(px(92.))
                                .text_size(px(colors.font_size(12.)))
                                .text_color(rgb(colors.muted))
                                .child(tr("Оттенок")),
                        )
                        .child(self.slider("header-hue", SliderKind::HeaderHue, color.h, cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .child(
                            div()
                                .w(px(92.))
                                .text_size(px(colors.font_size(12.)))
                                .text_color(rgb(colors.muted))
                                .child(tr("Насыщенность")),
                        )
                        .child(self.slider(
                            "header-saturation",
                            SliderKind::HeaderSaturation,
                            color.s,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(colors.spacing(12.)))
                        .child(
                            div()
                                .w(px(92.))
                                .text_size(px(colors.font_size(12.)))
                                .text_color(rgb(colors.muted))
                                .child(tr("Яркость")),
                        )
                        .child(self.slider(
                            "header-lightness",
                            SliderKind::HeaderLightness,
                            color.l,
                            cx,
                        )),
                )
                .child(
                    self.button("apply-header-color", tr("Применить свой цвет"), false)
                        .on_click(
                            cx.listener(|app, _, window, cx| app.submit(&Submit, window, cx)),
                        ),
                );
        }
        controls.into_any_element()
    }

    pub(super) fn background_scope(&self) -> i64 {
        if let Some(Modal::PlaylistAppearance(id)) = self.modal {
            id
        } else {
            0
        }
    }
    pub(super) fn active_background(&self) -> Option<&Background> {
        if self.is_glass() || self.colors().is_aero() || self.preferences.visual_style.is_retro() {
            return None;
        }
        let scope = if self.home_open || self.settings_open {
            0
        } else {
            self.selected_playlist.unwrap_or(0)
        };
        self.backgrounds
            .iter()
            .find(|b| b.scope == scope)
            .or_else(|| self.backgrounds.iter().find(|b| b.scope == 0))
    }
    pub(super) fn panel_surface(&self) -> Hsla {
        if self.is_glass() { self.colors().panel_surface() } else { self.surface(self.colors().panel) }
    }

    pub(super) fn surface(&self, color: u32) -> Hsla {
        if self.is_glass() || self.colors().is_aero() {
            self.colors().surface(color)
        } else if self.active_background().is_some() {
            rgba((color << 8) | 0xd9).into()
        } else {
            rgb(color).into()
        }
    }
    pub(super) fn choose_background(&mut self, scope: i64, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            self.message = Some(tr("Дождитесь завершения текущей операции").into());
            cx.notify();
            return;
        }
        let service = self.background_service.clone();
        let video = self.background_animation.suspend(cx);
        self.run_job(
            tr("Готовим фон…"),
            move || {
                if let Some(video) = video {
                    video.stop();
                }
                let path = std::thread::Builder::new()
                    .name("shard-background-picker".into())
                    .spawn(|| {
                        rfd::FileDialog::new()
                            .set_title(tr("Фон Shard"))
                            .add_filter(
                                &localized_format!(
                                    "Фон: изображение, GIF или видео",
                                    "Background: image, GIF or video"
                                ),
                                &[
                                    "png", "jpg", "jpeg", "webp", "gif", "mp4", "webm", "mkv",
                                    "mov", "avi", "m4v",
                                ],
                            )
                            .pick_file()
                    })?
                    .join()
                    .map_err(|_| anyhow::anyhow!(tr("Не удалось открыть выбор изображения")))?;
                if let Some(path) = path {
                    service.set_media(scope, &path)?;
                }
                Ok(())
            },
            |_, (), _| {},
            cx,
        );
    }
    pub(super) fn apply_background_blur(&mut self, scope: i64, blur: u8, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            self.blur_preview = None;
            self.message = Some(tr("Дождитесь завершения текущей операции").into());
            cx.notify();
            return;
        }
        let service = self.background_service.clone();
        let video = self.background_animation.suspend(cx);
        self.run_job(
            tr("Применяем размытие…"),
            move || {
                if let Some(video) = video {
                    video.stop();
                }
                service.set_blur(scope, blur)
            },
            |_, (), _| {},
            cx,
        );
        self.blur_preview = None;
    }
    pub(super) fn background_controls(&self, scope: i64, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let background = self.backgrounds.iter().find(|b| b.scope == scope);
        let mut section=div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(12.))).p(px(colors.spacing(16.))).rounded(px(colors.radius(12.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).border_1().border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD).child(if scope==0 {tr("Фон приложения")}else{tr("Фон плейлиста")}))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "PNG, JPEG, WebP — до 25 МБ; GIF и видео — до 250 МБ. Анимация зациклена и воспроизводится без звука.",
                "PNG, JPEG, WebP up to 25 MB; GIF and video up to 250 MB. Animation loops silently.")))
            .child(self.button("choose-background", &localized_format!("Выбрать изображение, GIF или видео…", "Choose image, GIF or video…"),true)
                .on_click(cx.listener(move |app,_,_,cx|app.choose_background(scope,cx))));
        if let Some(background) = background {
            let blur = self.blur_preview.unwrap_or(background.blur);
            section = section
                .child(
                    div()
                        .h(px(120.))
                        .flex_shrink_0()
                        .rounded(px(colors.radius(8.)))
                        .overflow_hidden()
                        .child(
                            img(self.background_image(background))
                                .image_cache(&self.images)
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(colors.font_size(14.)))
                        .child(tr("Размытие"))
                        .child(format!("{blur} / 40")),
                )
                .child(self.slider(
                    "background-blur",
                    SliderKind::BackgroundBlur,
                    f32::from(blur) / 40.,
                    cx,
                ))
                .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(tr(
                    "Перетащите ползунок — размытие применится после отпускания.",
                )))
                .child(
                    self.button(
                        "remove-background",
                        if scope == 0 {
                            tr("Убрать фон")
                        } else {
                            tr("Использовать общий фон")
                        },
                        false,
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if app.busy.is_some() {
                            return;
                        }
                        let service = app.background_service.clone();
                        let video = app.background_animation.suspend(cx);
                        app.run_job(
                            tr("Убираем фон…"),
                            move || {
                                if let Some(video) = video {
                                    video.stop();
                                }
                                service.remove(scope)
                            },
                            |app, (), _| app.blur_preview = None,
                            cx,
                        );
                    })),
                );
        } else {
            section = section.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(
                if scope == 0 {
                    tr("Сейчас используется фон выбранной темы.")
                } else {
                    tr("Сейчас используется общий фон приложения.")
                },
            ));
        }
        section.into_any_element()
    }
    fn storage_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        div().flex().flex_col().gap(px(colors.spacing(20.)))
            .child(div().flex().flex_wrap().gap(px(colors.spacing(8.)))
                .child(self.settings_button("storage-general-tab", &localized_format!("Хранилище", "Storage"), !self.storage_exchange_open)
                    .on_click(cx.listener(|app, _, _, cx| { app.storage_exchange_open = false; cx.notify(); })))
                .child(self.settings_button("storage-exchange-tab", &localized_format!("Импорт и экспорт", "Import and export"), self.storage_exchange_open)
                    .on_click(cx.listener(|app, _, _, cx| { app.storage_exchange_open = true; cx.notify(); }))))
            .child(if self.storage_exchange_open { self.track_exchange_settings(cx) } else { self.storage_general_settings(cx) })
            .into_any_element()
    }

    fn storage_general_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let storage_path = self.data_directory.to_string_lossy().into_owned();
        div().flex().flex_col().gap(px(colors.spacing(20.)))
            .child(div().flex_shrink_0().p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
                .border_1().border_color(colors.stroke()).when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
                .child(div().text_size(px(colors.font_size(14.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Хранилище музыки", "Music storage")))
                .child(div().mt(px(colors.spacing(12.))).flex().items_center().gap(px(colors.spacing(8.)))
                    .child(div().id("storage-path").flex_1().min_w_0().px(px(colors.spacing(12.))).py(px(colors.spacing(8.))).rounded(px(colors.radius(8.))).border_1().border_color(colors.stroke())
                        .bg(colors.surface(colors.button)).text_size(px(colors.font_size(14.))).overflow_hidden().text_ellipsis()
                        .child(storage_path.clone())
                        .tooltip(move |_, cx| cx.new(|_| super::sidebar::SidebarTooltip(storage_path.clone())).into()))
                    .child(self.settings_button("change-library-folder", &localized_format!("Изменить", "Change"), false)
                        .on_click(cx.listener(|app, _, _, cx| app.choose_storage(cx))))
                    .child(self.settings_button("open-library-folder", &localized_format!("Открыть папку", "Open folder"), false)
                        .flex().items_center().gap(px(colors.spacing(8.))).child(svg().path(self.style_icon("icons/folder.svg")).size_4())
                            .on_click(cx.listener(|app, _, _, cx| {
                                #[cfg(windows)]
                                let result = std::process::Command::new("explorer.exe")
                                    .arg(&app.data_directory)
                                    .spawn();
                                #[cfg(not(windows))]
                                let result = std::process::Command::new("xdg-open")
                                    .arg(&app.data_directory)
                                    .spawn();
                                if let Err(error) = result {
                                    app.record_error(format!("{error:#}"));
                                    cx.notify();
                                }
                            })))))
            .child(self.settings_row(
                tr("Проверка треков"),
                &localized_format!("Проверить аудиофайлы и убрать записи отсутствующих треков из библиотеки.", "Check audio files and remove library entries for missing tracks."),
                self.settings_button("check-storage-tracks", &localized_format!("Проверить", "Check"), false)
                    .when(self.storage_is_busy(), |s| s.opacity(0.5))
                    .on_click(cx.listener(|app, _, _, cx| app.check_storage_tracks(cx)))))
            .child(self.settings_row(
                &localized_format!("Обложки треков из Spotify", "Track covers from Spotify"),
                &localized_format!("Найти обложки в Spotify, в том числе вместо старых миниатюр YouTube. Если совпадения нет, текущая обложка сохранится.", "Find Spotify covers, including replacements for old YouTube thumbnails. If no match is found, keep the current cover."),
                self.settings_button(
                    "refresh-artwork",
                    &if self.artwork_cancel.is_some() {
                        tr("Обновляем обложки…").to_owned()
                    } else {
                        localized_format!("Обновить обложки", "Refresh artwork")
                    },
                    false,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    if app.artwork_cancel.is_some() || app.storage_clearing || app.storage_moving {
                        return;
                    }
                    let token = Arc::new(AtomicBool::new(false));
                    app.artwork_cancel = Some(token.clone());
                    let service = app.tracks_service.clone();
                    let task = cx
                        .background_executor()
                        .spawn(async move { service.refresh_artwork(&token) });
                    cx.spawn(async move |this, cx| {
                        let result = task.await;
                        let _ = this.update(cx, |app, cx| {
                            app.artwork_cancel = None;
                            app.image_cache_dirty = true;
                            match result {
                                Ok(count) => {
                                    app.message = Some(localized_format!(
                                        "Обновлено обложек треков: {count}",
                                        "Track covers updated: {count}"
                                    ))
                                }
                                Err(error) => app.record_error(format!("{error:#}")),
                            }
                            app.refresh(cx);
                        });
                    })
                    .detach();
                    cx.notify();
                })),
            ))
            .child(div().flex().flex_col().p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).border_1().border_color(rgba(0xe8787855))
                .child(div().text_size(px(colors.font_size(14.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Очистка музыки", "Clear music")))
                .child(div().mt(px(colors.spacing(8.))).text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!("Удалить все треки и их обложки из этого хранилища. Плейлисты останутся пустыми; оформление, настройки и статистика сохранятся.", "Delete all tracks and their covers from this storage. Playlists become empty; appearance, settings and listening totals are kept.")))
                .child(self.settings_button("clear-storage", &localized_format!("Очистить хранилище…", "Clear storage…"), false).mt(px(colors.spacing(12.))).text_color(rgb(colors.error()))
                    .on_click(cx.listener(|app,_,window,cx|app.open_modal(Modal::ClearStorage,window,cx)))))
            .into_any_element()
    }

    pub(super) fn settings_view(&self, horizontal_padding: f32, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut view = div()
            .id("settings-scroll")
            .h_full()
            .flex_1()
            .min_h_0()
            .when(colors.glass, |mut s| {
                s.style().overflow_fade = Some(px(40.));
                s
            })
            .min_w_0()
            .overflow_y_scroll()
            .pr(px(colors.spacing(8.)))
            .pb(px(colors.spacing(20.)))
            .flex()
            .flex_col()
            .gap(px(colors.spacing(20.)))
            .when(!colors.is_aero(), |s| s.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(colors.font_size(24.)))
                    .font_weight(FontWeight::BOLD)
                    .when(colors.winamp_classic(), |s| s.bg(rgb(0x000080)).text_color(rgb(0xffffff)).px(px(5.)).py(px(3.)))
                    .child(if colors.style.is_retro() { format!("[ {} ]", self.settings_category.label()) } else { self.settings_category.label() }),
            ));
        let mut panel = div().w_full().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(20.)));
        match self.settings_category {
            SettingsCategory::Integrations => {
                panel = panel.child(self.integrations_settings(cx));
            }
            SettingsCategory::Statistics => {
                panel = panel.child(self.statistics_settings(cx));
            }
            SettingsCategory::Updates => {
                panel = panel.child(self.update_settings(cx));
            }
            SettingsCategory::Performance => {
                panel = panel.child(self.performance_settings(cx));
            }
            SettingsCategory::Audio => {
                panel = panel.child(self.soundpad_settings(cx)).child(self.audio_settings(cx));
            }
            SettingsCategory::ConnectedDevices => {
                panel = panel.child(self.connected_devices_view(cx));
            }
            SettingsCategory::Ignoring => {
                panel = panel.child(self.ignored_settings(cx));
            }
            SettingsCategory::Storage => {
                panel = panel.child(self.storage_settings(cx));
            }
            SettingsCategory::Synchronization => {
                panel = panel.child(self.sync_settings(cx));
            }
            SettingsCategory::Language => {
                panel = panel.child(
                    div()
                        .flex_shrink_0()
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
                                .child(tr("Язык приложения")),
                        )
                        .child(
                            div()
                                .mt(px(colors.spacing(12.)))
                                .flex()
                                .gap(px(colors.spacing(12.)))
                                .child(
                                    self.button(
                                        "language-russian",
                                        "Русский",
                                        self.preferences.language == shard::i18n::Language::Russian,
                                    )
                                    .on_click(cx.listener(
                                        |app, _, _, cx| {
                                            app.set_language(shard::i18n::Language::Russian, cx)
                                        },
                                    )),
                                )
                                .child(
                                    self.button(
                                        "language-english",
                                        "English",
                                        self.preferences.language == shard::i18n::Language::English,
                                    )
                                    .on_click(cx.listener(
                                        |app, _, _, cx| {
                                            app.set_language(shard::i18n::Language::English, cx)
                                        },
                                    )),
                                ),
                        ),
                );
            }
            SettingsCategory::Customization => {
                view = view.child(
                    div()
                        .id("customization-tabs")
                        .flex()
                        .flex_shrink_0()
                        .overflow_x_scroll()
                        .border_b_1()
                        .border_color(colors.stroke())
                        .children(
                            [
                                (
                                    CustomizationCategory::Themes,
                                    localized_format!("Темы", "Themes"),
                                ),
                                (
                                    CustomizationCategory::Backgrounds,
                                    localized_format!("Фоны", "Backgrounds"),
                                ),
                                (
                                    CustomizationCategory::Pets,
                                    localized_format!("Питомцы", "Pets"),
                                ),
                                (
                                    CustomizationCategory::Cursor,
                                    localized_format!("Курсор", "Cursor"),
                                ),
                                (
                                    CustomizationCategory::Particles,
                                    localized_format!("Партиклы", "Particles"),
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (category, label))| {
                                let active = self.customization_category == category;
                                if colors.style.is_retro() {
                                    return self.retro_button(("customization-tab", i as u64), label, active)
                                        .on_click(cx.listener(move |app, _, _, cx| { app.customization_category = category; cx.notify(); }));
                                }
                                div()
                                    .id(("customization-tab", i as u64))
                                    .flex_shrink_0()
                                    .px(px(colors.spacing(12.)))
                                    .py(px(colors.spacing(12.)))
                                    .text_size(px(colors.font_size(14.)))
                                    .cursor_pointer()
                                    .border_b_2()
                                    .border_color(rgba(if active {
                                        (colors.accent << 8) | 0xff
                                    } else {
                                        0
                                    }))
                                    .text_color(rgb(if active {
                                        colors.accent
                                    } else {
                                        colors.muted
                                    }))
                                    .when(active, |s| s.font_weight(FontWeight::SEMIBOLD))
                                    .when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).border_1().border_color(colors.stroke())
                                        .bg(aero::gel(colors, active)).text_color(rgb(colors.text)).child(aero::material(12., true)))
                                    .hover(move |s| s.text_color(rgb(colors.accent)))
                                    .child(label)
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.customization_category = category;
                                        cx.notify();
                                    }))
                            }),
                        ),
                );
                match self.customization_category {
                    CustomizationCategory::Backgrounds => {
                        if self.is_glass() || colors.is_aero() || colors.style.is_retro() {
                            panel = panel.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                                "Сохранённые фоны применяются в классическом стиле. Текущий стиль использует собственный фон.",
                                "Saved backgrounds apply to Classic. The current style uses its own background.")));
                        }
                        panel = panel.child(self.background_controls(0, cx));
                    }
                    CustomizationCategory::Pets => {
                        if colors.style.is_retro() {
                            panel = panel.child(div().text_size(px(11.)).text_color(rgb(colors.muted)).child(localized_format!(
                                "В этом стиле дисплей показывает визуализацию аудио. Выбор питомца сохранится для классического и стеклянного оформления.",
                                "This style uses an audio visualization. Your pet selection is saved for Classic and Glassmorphism.")));
                        }
                        panel = panel.child(self.pet_settings(cx));
                    }
                    CustomizationCategory::Cursor => {
                        if colors.style.is_retro() {
                            panel = panel.child(div().text_size(px(11.)).text_color(rgb(colors.muted)).child(localized_format!(
                                "Ретростили используют обычный указатель. Выбор питомца сохранится для классического и стеклянного оформления.",
                                "Retro styles use the standard pointer. Your pet selection is saved for Classic and Glassmorphism.")));
                        }
                        panel = panel.child(self.cursor_settings(cx));
                    }
                    CustomizationCategory::Themes => {
                        panel = panel.child(self.theme_settings(cx));
                    }
                    CustomizationCategory::Particles => {
                        panel = panel
                            .child(self.settings_row(
                                &localized_format!("Гирлянда", "Garland"),
                                &localized_format!(
                                    "Разноцветные огоньки в верхней части окна.",
                                    "Twinkling multicolored lights along the top of the window."
                                ),
                                self.settings_switch("particle-garland", self.preferences.particle_garland)
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.preferences.particle_garland = !app.preferences.particle_garland;
                                        app.save_preferences();
                                        cx.notify();
                                    })),
                            ))
                            .child(self.settings_row(
                                &localized_format!("Снег", "Snow"),
                                &localized_format!("Снег падает внутри окна плеера.", "Snow falls inside the player window."),
                                self.settings_switch("particle-snow", self.preferences.particle_snow)
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.preferences.particle_snow = !app.preferences.particle_snow;
                                        app.save_preferences();
                                        cx.notify();
                                    })),
                            ));
                    }
                }
            }
        }
        view = view
            .child(self.settings_button("settings-error-log", tr("Журнал ошибок"), false)
                .on_click(cx.listener(|app, _, window, cx| app.open_modal(Modal::ErrorLog, window, cx))))
            .children(self.notifications(cx))
            .children(self.busy.as_ref().map(|label| {
                div()
                    .flex_shrink_0()
                    .text_size(px(colors.font_size(14.)))
                    .text_color(rgb(colors.accent))
                    .child(label.clone())
            }))
            .child(if colors.style.is_retro() { panel.into_any_element() } else { transitions::PageTransition::settings(
                transitions::Page::SettingsTab(
                    self.settings_category,
                    (self.settings_category == SettingsCategory::Customization)
                        .then_some(self.customization_category),
                ),
                panel,
            ).into_any_element() });
        // Content and navigation scroll independently, keeping categories within reach.
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .max_w(px(1200.))
            .when(colors.style.is_retro(), |s| s.max_w_full().p(px(4.)))
            .py(px(colors.spacing(20.)))
            .flex()
            .gap(px(colors.spacing(20.)))
            .when(colors.glass, |s| s.px(px(horizontal_padding)))
            .child(self.settings_sidebar(cx))
            .child(if colors.is_aero() {
                div().id("settings-content-window").relative().flex_1().h_full().min_w_0().min_h_0()
                    .p(px(3.)).flex().flex_col().overflow_hidden().bg(colors.panel_surface())
                    .shadow(aero::shadow(false)).child(aero::material(0., false))
                    .child(aero::titlebar(self.settings_category.label(), colors))
                    .child(view.h_auto().flex_1().min_h_0().overflow_x_hidden().p(px(12.))).into_any_element()
            } else { view.into_any_element() })
            .into_any_element()
    }

    pub(super) fn header_color_state(&self, id: i64) -> Hsla {
        self.header_color_draft
            .filter(|(draft_id, _)| *draft_id == id)
            .map(|(_, color)| color)
            .unwrap_or_else(|| {
                rgb(self
                    .playlists
                    .iter()
                    .find(|p| p.id == id)
                    .and_then(|p| p.header_color.or(p.cover_color))
                    .unwrap_or(self.colors().hero))
                .into()
            })
    }
    pub(super) fn header_color_value(color: Hsla) -> u32 {
        let color = color.to_rgb();
        ((color.r * 255.).round() as u32) << 16
            | ((color.g * 255.).round() as u32) << 8
            | (color.b * 255.).round() as u32
    }
}

impl MusicApp {
    fn performance_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let active = self.preferences.refresh_inactive;
        div().flex_shrink_0().p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).border_1().border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Обновление в неактивном окне", "Refresh while window is inactive")))
            .child(div().mt(px(colors.spacing(12.))).text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Обновляет время, питомца и видеофон, когда фокус находится в другом приложении. При выключении анимации приостанавливаются для экономии ресурсов. Музыка продолжает играть.",
                "Updates time, pets and video backgrounds while another app has focus. When disabled, animations pause to save resources. Music keeps playing.")))
            .child(self.button("refresh-inactive", &localized_format!("Обновление в неактиве: {}", "Refresh while inactive: {}", if active { tr("Включено") } else { tr("Выключено") }), active)
                .mt(px(colors.spacing(12.))).on_click(cx.listener(|app, _, _, cx| { app.preferences.refresh_inactive = !app.preferences.refresh_inactive; app.save_preferences(); cx.notify(); })))
            .child(div().mt(px(colors.spacing(24.))).child(self.settings_row(
                &localized_format!("Счётчик FPS", "FPS counter"),
                &localized_format!(
                    "Показывает частоту отрисовки в правом верхнем углу окна. В неподвижном интерфейсе FPS может снижаться.",
                    "Shows the frame rate in the upper-right corner of the window. FPS may decrease while the interface is still."),
                self.settings_switch("show-fps", self.preferences.show_fps)
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.preferences.show_fps = !app.preferences.show_fps;
                        app.save_preferences();
                        cx.notify();
                    })))))
            .into_any_element()
    }
    fn pet_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        use shard::pets::ProgressPet;
        let colors = self.colors();
        let selected = self.preferences.active_progress_pet();
        let mut view = div().flex_shrink_0().p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).border_1().border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.)))).flex().flex_col().gap(px(colors.spacing(16.)))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Питомец на полосе воспроизведения", "Pet on the playback bar")))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!("Компактная анимация справа над прогрессом. Вариант анимации запоминается отдельно для каждого питомца.", "A compact animation at the right end of the progress bar. Each pet remembers its own animation variant.")))
            .child(div().flex().flex_wrap().gap(px(colors.spacing(12.))).children(ProgressPet::ALL.into_iter().enumerate()
                .filter(|(_, pet)| pet.available_in(self.preferences.visual_style)).map(|(i, pet)| {
                self.button(("pet-choice", i as u64), pet.label(), pet == selected)
                    .on_click(cx.listener(move |app, _, _, cx| { app.preferences.progress_pet = pet; app.save_preferences(); cx.notify(); }))
            })));
        if let Some(picker) = &self.pet_picker {
            view = view.child(picker.clone());
        }
        view.child(
            div()
                .text_size(px(colors.font_size(14.)))
                .text_color(rgb(colors.muted))
                .child(localized_format!(
                    "Полный экран трека: кнопка ⛶ в плеере или F11. Выход — Escape.",
                    "Fullscreen track: the ⛶ player button or F11. Press Escape to exit."
                )),
        )
        .into_any_element()
    }
    fn cursor_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        use shard::pets::CursorPet;
        let colors = self.colors();
        let selected = self.preferences.cursor_pet;
        div().flex_shrink_0().flex().flex_col().gap(px(colors.spacing(16.))).p(px(colors.spacing(16.))).rounded(px(colors.radius(12.)))
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).border_1().border_color(colors.stroke())
            .when(colors.glass, |s| s.border_0().px(px(colors.spacing(0.))))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD)
                .child(localized_format!("Курсор", "Cursor")))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Котёнок, жабка или поросёнок будут догонять указатель внутри окна приложения. Когда мышь останавливается, питомец подходит ближе и замирает. Он не мешает нажимать кнопки и перематывать музыку.",
                "A kitten, frog or piglet follows the pointer inside the app window. When the pointer stops, your companion catches up and rests. Buttons and seeking work through the pet."
            )))
            .child(div().flex().flex_wrap().gap(px(colors.spacing(12.))).children(CursorPet::ALL.into_iter().enumerate().map(|(i, pet)| {
                self.button(("cursor-pet-choice", i as u64), pet.label(), pet == selected)
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.preferences.cursor_pet = pet;
                        app.save_preferences();
                        cx.notify();
                    }))
            })))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Выбор запоминается отдельно от питомца на полосе воспроизведения. В неактивном окне погоня приостанавливается.",
                "This choice is saved separately from the progress-bar pet. Chasing pauses while the window is inactive."
            )))
            .child(div().flex().items_center().justify_between()
                .child(localized_format!("Скорость питомца", "Companion speed"))
                .child(format!("{}%", self.preferences.cursor_pet_speed)))
            .child(self.slider("cursor-pet-speed", SliderKind::CursorPetSpeed,
                (f32::from(self.preferences.cursor_pet_speed) - 20.) / 130., cx))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "От 20% до 150%. По умолчанию — 50%. Скорость перемещения меняется плавно, частота кадров анимации остаётся прежней.",
                "20% to 150%. Default: 50%. Movement speed changes smoothly; the animation frame rate stays the same."
            )))
            .into_any_element()
    }
}
