use super::*;
use shard::discord::{Snapshot, Status};

impl MusicApp {
    /// Also runs while minimized: Discord playback stays current independently
    /// of the visual refresh preference and the selected settings category.
    pub(super) fn refresh_discord(&mut self) -> bool {
        let state = self.player.state();
        let mut track = if self.preferences.discord.enabled {
            state
                .track_id
                .and_then(|id| self.find_playback_track(id))
                .cloned()
        } else {
            None
        };
        if let Some(track) = &mut track
            && let Some(duration) = state.duration_ms.and_then(|ms| i64::try_from(ms).ok())
        {
            track.duration_ms = Some(duration);
        }
        let artwork_url = track
            .as_ref()
            .and_then(|track| self.discovery.previews.get(&track.id))
            .and_then(|(_, item)| item.thumbnail.clone());
        self.discord.update(Snapshot {
            settings: self.preferences.discord.clone(),
            track,
            artwork_url,
            paused: state.paused,
            position_ms: state.position_ms,
        });
        let status = self.discord.status();
        let changed = status != self.discord_status;
        self.discord_status = status;
        changed
    }

    pub(super) fn integrations_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let preferences = &self.preferences.discord;
        let status = match &self.discord_status {
            Status::Disabled => localized_format!("Интеграция выключена", "Integration is off"),
            Status::MissingApplicationId => localized_format!(
                "Укажите корректный Application ID",
                "Enter a valid Application ID"
            ),
            Status::WaitingForDiscord => localized_format!(
                "Ожидаем Discord. Откройте настольное приложение — подключимся автоматически.",
                "Waiting for Discord. Open the desktop app to connect automatically."
            ),
            Status::Connecting => {
                localized_format!("Подключаемся к Discord…", "Connecting to Discord…")
            }
            Status::Ready => localized_format!(
                "Discord подключён · ждём воспроизведения",
                "Discord connected · waiting for playback"
            ),
            Status::Sharing => localized_format!(
                "Текущий трек отображается в Discord",
                "Sharing the current track on Discord"
            ),
            Status::Unsupported => localized_format!(
                "Интеграция пока доступна только в Windows",
                "Integration is currently available on Windows only"
            ),
            Status::Error(error) => localized_format!(
                "Discord: {error}. Повторим подключение автоматически.",
                "Discord: {error}. Reconnecting automatically."
            ),
        };
        let mut card = div().flex_shrink_0().p(px(colors.spacing(16.))).rounded(px(colors.radius(12.))).bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .border_1().border_color(colors.stroke()).flex().flex_col().gap(px(colors.spacing(12.)))
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD).child("Discord Rich Presence"))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Показывает друзьям, что вы слушаете в SHARD. Нужен запущенный Discord на компьютере и включённое отображение активности в Discord.",
                "Let friends see what you listen to in SHARD. Requires the Discord desktop app and activity sharing enabled in Discord."
            )))
            .child(self.settings_row(tr("Интеграция с Discord"), tr("Показывать прослушивание в профиле Discord"),
                self.settings_switch("discord-enabled", preferences.enabled)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.preferences.discord.enabled = !app.preferences.discord.enabled;
                    app.save_preferences();
                    cx.notify();
                }))))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(status))
            .child(self.discord_application_settings(cx))
            .child(div().mt(px(colors.spacing(8.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Что показывать", "What to share")));
        for (index, label, active) in [
            (
                0,
                localized_format!("Название трека", "Track title"),
                preferences.show_title,
            ),
            (
                1,
                localized_format!("Исполнитель", "Artist"),
                preferences.show_artist,
            ),
            (
                2,
                localized_format!("Время и длительность трека", "Track progress and duration"),
                preferences.show_time,
            ),
            (
                3,
                localized_format!("Кнопка «Слушать SHARD»", "Listen to SHARD button"),
                preferences.show_button,
            ),
            (
                4,
                localized_format!(
                    "Оставлять карточку на паузе",
                    "Keep activity visible when paused"
                ),
                preferences.show_paused,
            ),
            (
                5,
                localized_format!("Обложка трека", "Track artwork"),
                preferences.show_artwork,
            ),
        ] {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(colors.spacing(16.)))
                    .py(px(colors.spacing(8.)))
                    .child(div().text_size(px(colors.font_size(14.))).child(label))
                    .child(
                        self.settings_switch(("discord-element", index as u64), active)
                            .on_click(cx.listener(move |app, _, _, cx| {
                                let preferences = &mut app.preferences.discord;
                                let selected = match index {
                                    0 => &mut preferences.show_title,
                                    1 => &mut preferences.show_artist,
                                    2 => &mut preferences.show_time,
                                    3 => &mut preferences.show_button,
                                    4 => &mut preferences.show_paused,
                                    _ => &mut preferences.show_artwork,
                                };
                                *selected = !*selected;
                                app.save_preferences();
                                cx.notify();
                            })),
                    ),
            );
        }
        card = card.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
            "Кнопку «Слушать SHARD» видят другие пользователи; в собственном профиле Discord её скрывает. Она открывает трек в Spotify; для других источников — поиск в Spotify.",
            "Other users can see the Listen to SHARD button; Discord hides it on your own profile. It opens the Spotify track, or Spotify search for other sources."
        )))
        .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
            "Обложка трека заменяет значок SHARD, если доступна публичная ссылка на изображение. Для локальных файлов без такой ссылки остаётся значок приложения. На паузе карточка по умолчанию исчезает.",
            "Track artwork replaces the SHARD icon when a public image URL is available. Local files without one keep the application icon. Activity is hidden while paused by default."
        )));
        card.into_any_element()
    }

    fn discord_application_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut editor = div().flex().flex_col().gap(px(colors.spacing(12.))).mt(px(colors.spacing(8.)))
        .child(div().text_size(px(colors.font_size(14.))).font_weight(FontWeight::SEMIBOLD).child("Discord Application ID"))
        .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
            "Уже настроен для SHARD. Меняйте только если используете своё приложение Discord. Это публичный ID, не токен аккаунта.",
            "Already configured for SHARD. Change only for your own Discord application. This is a public ID, not an account token."
        )))
        .child(self.discord_id_input.clone())
        .child(self.settings_button("discord-save-id", &localized_format!("Применить ID", "Apply ID"),false)
            .on_click(cx.listener(|app, _, _, cx| {
                let id=app.discord_id_input.read(cx).value().trim().to_string();
                app.discord_id_error = !shard::discord::valid_application_id(&id);
                if !app.discord_id_error {
                    app.preferences.discord.application_id=id;
                    app.save_preferences();
                }
                cx.notify();
            })));
        if self.discord_id_error {
            editor = editor.child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.error())).child(
                localized_format!(
                    "Application ID должен состоять из 17–20 цифр. Не вставляйте токен.",
                    "Application ID must contain 17–20 digits. Do not enter a token."
                ),
            ));
        }
        editor.into_any_element()
    }
}
