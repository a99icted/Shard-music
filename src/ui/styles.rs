use super::*;

pub(super) fn glass_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x00000014).into(),
        offset: point(px(0.), px(2.)),
        blur_radius: px(5.),
        spread_radius: px(-2.),
    }]
}

/// Optical treatment painted entirely by GPUI. It adds no hitboxes, images,
/// background-capture loop or permanent animation timer. Windows Composition supplies
/// the desktop blur; these highlights simulate the curved glass edge, not refraction.
pub(super) fn glass_material(radius: f32, raised: bool) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let strength = cx.try_global::<UiTheme>()
                        .map_or_else(|| GlassSettings::default().highlights, |theme| theme.palette().glass_settings.highlights) as f32 / 25.;
                    let tint = |color: u32| rgba((color & 0xffffff00)
                        | (((color & 255) as f32 * strength).round().min(255.) as u32));
                    let radius = radius
                        .min(f32::from(bounds.size.height) / 2.)
                        .min(f32::from(bounds.size.width) / 2.);
                    let wash = linear_gradient(
                        165.,
                        linear_color_stop(tint(if raised { 0xffffff0a } else { 0xffffff04 }), 0.),
                        linear_color_stop(tint(0xffffff01), 1.),
                    );
                    window.paint_quad(fill(bounds, wash).corner_radii(px(radius)));
                    // Rounded quads stay in the normal GPU batch. Tessellated paths
                    // required a full-window MSAA pass for every scrolling frame.
                    let mut edge = outline(bounds.inset(px(0.65)),
                        tint(if raised { 0xffffff24 } else { 0xffffff16 }), BorderStyle::default());
                    edge.corner_radii = px((radius - 0.65).max(0.)).into();
                    window.paint_quad(edge);

                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl MusicApp {
    pub(super) fn set_terminal_color(&mut self, index: usize, color: Hsla, cx: &mut Context<Self>) {
        self.terminal_color_drafts[index] = color;
        let value = Self::header_color_value(color);
        if index == 0 { self.preferences.terminal_colors.background = value; }
        else { self.preferences.terminal_colors.accent = value; }
        self.terminal_color_inputs[index].update(cx, |input, cx| {
            input.set_value(&format!("#{value:06X}")); cx.notify();
        });
        self.terminal_color_error = None;
        self.refresh_visual_preferences(cx);
    }

    pub(super) fn apply_terminal_hex(&mut self, index: usize, cx: &mut Context<Self>) {
        match shard::appearance::parse_color(&self.terminal_color_inputs[index].read(cx).value()) {
            Ok(value) => { self.set_terminal_color(index, rgb(value).into(), cx); self.save_preferences(); }
            Err(_) => {
                self.terminal_color_error = Some(localized_format!("Введите цвет в формате #RRGGBB, например #FFB454.", "Enter a color as #RRGGBB, for example #FFB454."));
                cx.notify();
            }
        }
    }

    fn terminal_color_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        use super::components::SliderKind::*;
        let colors = self.colors();
        div().flex().flex_col().gap(px(8.)).flex_shrink_0()
            .child(localized_format!("Свои цвета терминала", "Custom terminal colors"))
            .child(div().text_size(px(11.)).text_color(rgb(colors.muted)).child(localized_format!(
                "Выберите любой цвет ползунками или введите HEX и нажмите Enter. Изменения видны сразу.",
                "Choose any color with the sliders, or enter HEX and press Enter. Changes preview immediately.")))
            .child(div().flex().flex_wrap().gap(px(10.)).children((0..2).map(|index| {
                let color = self.terminal_color_drafts[index];
                let value = if index == 0 { self.preferences.terminal_colors.background } else { self.preferences.terminal_colors.accent };
                let title = if index == 0 { localized_format!("Фон", "Background") } else { localized_format!("Ключевой цвет", "Accent color") };
                let kinds = if index == 0 { [TerminalBackgroundHue, TerminalBackgroundSaturation, TerminalBackgroundLightness] }
                    else { [TerminalAccentHue, TerminalAccentSaturation, TerminalAccentLightness] };
                let ids = if index == 0 { ["terminal-bg-hue", "terminal-bg-saturation", "terminal-bg-lightness"] }
                    else { ["terminal-accent-hue", "terminal-accent-saturation", "terminal-accent-lightness"] };
                div().w(px(340.)).max_w_full().min_w_0().relative().pt(px(20.)).pb(px(16.)).px(px(12.)).flex().flex_col().gap(px(6.))
                    .child(tui::frame(title, colors))
                    .child(div().flex().items_center().gap(px(6.))
                        .child(div().size(px(24.)).flex_shrink_0().border_1().border_color(rgb(colors.text)).bg(rgb(value)))
                        .child(div().flex_1().min_w_0().child(self.terminal_color_inputs[index].clone()))
                        .child(self.retro_button(("terminal-hex-apply", index), localized_format!("OK", "OK"), false)
                            .on_click(cx.listener(move |app, _, _, cx| app.apply_terminal_hex(index, cx)))))
                    .children([
                        (localized_format!("Оттенок", "Hue"), color.h),
                        (localized_format!("Насыщенность", "Saturation"), color.s),
                        (localized_format!("Яркость", "Lightness"), color.l),
                    ].into_iter().enumerate().map(|(channel, (label, value))| {
                        div().flex().items_center().gap(px(6.))
                            .child(div().w(px(84.)).flex_shrink_0().text_size(px(11.)).text_color(rgb(colors.muted)).child(label))
                            .child(div().flex_1().min_w_0().child(self.slider(ids[channel], kinds[channel], value, cx)))
                    }))
            })))
            .children(self.terminal_color_error.as_ref().map(|error| div().text_size(px(11.)).child(error.clone())))
            .child(self.retro_button("terminal-colors-reset", localized_format!("СБРОСИТЬ ЦВЕТА", "RESET COLORS"), false)
                .on_click(cx.listener(|app, _, _, cx| {
                    let defaults = shard::theme::TerminalColors::default();
                    app.set_terminal_color(0, rgb(defaults.background).into(), cx);
                    app.set_terminal_color(1, rgb(defaults.accent).into(), cx);
                    app.save_preferences();
                })))
            .into_any_element()
    }

    pub(super) fn is_glass(&self) -> bool {
        self.preferences.visual_style == VisualStyle::Glassmorphism
    }

    pub(super) fn style_icon(&self, path: &'static str) -> &'static str {
        self.colors().icon(path)
    }

    pub(super) fn set_visual_style(
        &mut self,
        style: VisualStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.visual_style == style {
            return;
        }
        self.preferences.visual_style = style;
        self.applied_glass_blur = None;
        cx.set_global(UiTheme(self.colors()));
        window.set_background_appearance(self.preferences.window_background_appearance());
        // Returning to Classic reuses the saved theme and media without altering either.
        self.background_animation.clear(window, cx);
        self.background_animation.resume();
        self.collection_dirty = true;
        self.pet_picker = None;
        self.search.update(cx, |input, cx| { input.set_corner_radius(if style.is_retro() || style == VisualStyle::FrutigerAero { 0. } else { 12. }); cx.notify(); });
        self.input.update(cx, |_, cx| cx.notify());
        self.artist_input.update(cx, |_, cx| cx.notify());
        self.track_export.query.update(cx, |_, cx| cx.notify());
        self.track_export.link.update(cx, |_, cx| cx.notify());
        self.playlist_name.update(cx, |_, cx| cx.notify());
        self.save_preferences();
        cx.notify();
    }

    /// One shared material under the whole interface. Child layout regions
    /// stay transparent, as in Zed's blurred theme background/panel split.
    pub(super) fn glass_backdrop(&self) -> Div {
        // DWM owns the outer window frame and rounded corners. An inset optical
        // edge here produces a second frame, especially visible in the mini player.
        div().absolute().inset_0()
            .child(div().absolute().inset_0().bg(rgba(self.preferences.glass_settings.shading.min(100) as u32 * 255 / 100)))
    }

    pub(super) fn sync_glass_blur(&mut self, window: &Window) {
        if !self.is_glass() { self.applied_glass_blur = None; return; }
        let radius = self.preferences.glass_settings.blur.min(40);
        if self.applied_glass_blur == Some(radius) { return; }
        if self.applied_glass_blur.is_none() {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
        }
        if !window.set_background_blur(radius as f32) && radius > 0 {
            window.set_background_appearance(WindowBackgroundAppearance::Blurred);
            self.record_error(localized_format!(
                "Windows не поддерживает регулируемое размытие фона на этом устройстве.",
                "Windows does not support adjustable backdrop blur on this device."));
        }
        self.applied_glass_blur = Some(radius);
    }

    pub(super) fn refresh_visual_preferences(&mut self, cx: &mut Context<Self>) {
        cx.set_global(UiTheme(self.colors()));
        self.collection_dirty = true;
        self.search.update(cx, |_, cx| cx.notify());
        self.input.update(cx, |_, cx| cx.notify());
        self.artist_input.update(cx, |_, cx| cx.notify());
        self.track_export.query.update(cx, |_, cx| cx.notify());
        self.track_export.link.update(cx, |_, cx| cx.notify());
        self.playlist_name.update(cx, |_, cx| cx.notify());
        for input in &self.terminal_color_inputs { input.update(cx, |_, cx| cx.notify()); }
        cx.notify();
    }

    pub(super) fn set_glass_theme(&mut self, theme: GlassTheme, cx: &mut Context<Self>) {
        self.preferences.glass_theme = theme;
        self.refresh_visual_preferences(cx);
        self.save_preferences();
    }

    pub(super) fn reset_glass_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.glass_settings = GlassSettings::default();
        self.applied_glass_blur = None;
        window.set_background_appearance(self.preferences.window_background_appearance());
        self.dragging_slider = None;
        self.refresh_visual_preferences(cx);
        self.save_preferences();
    }

    pub(super) fn theme_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        use super::components::SliderKind;
        let colors = self.colors();
        let mut view = div().flex().flex_col().gap(px(colors.spacing(16.))).flex_shrink_0()
            .child(div().text_size(px(colors.font_size(18.))).font_weight(FontWeight::SEMIBOLD).child(tr("Темы")))
            .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Выберите стиль и его цветовую гамму. Выбор каждого стиля сохраняется отдельно.",
                "Choose a style and its color palette. Each style remembers its own selection.")))
            .child(div().flex().flex_wrap().max_w_full().p(px(colors.spacing(4.))).gap(px(colors.spacing(4.)))
                .rounded(px(colors.radius(8.))).border_1().border_color(colors.stroke()).bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors))).children(
                [VisualStyle::Classic, VisualStyle::Glassmorphism, VisualStyle::Winamp, VisualStyle::Terminal, VisualStyle::FrutigerAero].into_iter().enumerate().map(|(index, style)| {
                    let title = match style {
                        VisualStyle::Classic => localized_format!("Классический", "Classic"),
                        VisualStyle::Glassmorphism => "Glassmorphism".into(),
                        VisualStyle::FrutigerAero => "Webcore / Dreamcore".into(),
                        VisualStyle::Winamp => "Winamp".into(),
                        VisualStyle::Terminal => "Terminal / CLI".into(),
                    };
                    let active = self.preferences.visual_style == style;
                    if colors.style.is_retro() {
                        return self.retro_nav_button(("visual-style", index as u64), title, active)
                            .on_click(cx.listener(move |app, _, window, cx| app.set_visual_style(style, window, cx)));
                    }
                    div().id(("visual-style", index as u64)).w(px(155.)).min_w_0()
                        .py(px(colors.spacing(8.))).px(px(colors.spacing(8.))).rounded(px(colors.radius(6.))).text_size(px(colors.font_size(14.))).text_center().cursor_pointer()
                        .text_color(rgb(if active { colors.accent } else { colors.muted }))
                        .when(active, |s| s.bg(rgba((colors.accent << 8) | 0x20)).font_weight(FontWeight::SEMIBOLD))
                        .hover(move |s| {
                            let s = s.bg(rgba((colors.accent << 8) | if active { 0x28 } else { 0x10 }));
                            if colors.is_aero() { s.shadow(aero::shadow(true)) } else { s }
                        })
                        .when(colors.is_aero(), |s| s.group("webcore-control").relative().bg(aero::gel(colors, active)).text_color(rgb(colors.text))
                            .border_1().border_color(colors.stroke()).child(aero::material(6., true)))
                        .child(title)
                        .on_click(cx.listener(move |app, _, window, cx| app.set_visual_style(style, window, cx)))
                })))
            ;
        if self.preferences.visual_style.is_retro() {
            if self.preferences.visual_style == VisualStyle::Winamp {
                use shard::theme::WinampTheme;
                view = view.child(div().flex().flex_col().gap(px(6.))
                    .child(localized_format!("Оформление Winamp", "Winamp appearance"))
                    .child(div().flex().gap(px(4.)).children(
                        [WinampTheme::Modern, WinampTheme::Classic].into_iter().enumerate().map(|(index, theme)| {
                            self.retro_nav_button(("winamp-theme", index as u64),
                                if theme == WinampTheme::Classic { "Classic" } else { "Modern" },
                                self.preferences.winamp_theme == theme)
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.preferences.winamp_theme = theme;
                                    app.refresh_visual_preferences(cx);
                                    app.save_preferences();
                                }))
                        })
                    ))
                    .child(div().text_color(rgb(colors.muted)).child(localized_format!(
                        "Classic — серые панели, синие заголовки и объёмные грани Windows 95/98. Modern — тёмные панели и зелёный акцент.",
                        "Classic: gray panels, blue title bars and Windows 95/98 bevels. Modern: dark panels and a green accent."))));
            }
            if self.preferences.visual_style == VisualStyle::Terminal {
                view = view.child(self.terminal_color_settings(cx));
            }
            return view.child(self.retro_style_preview())
                .child(div().text_size(px(colors.font_size(14.))).text_color(rgb(colors.muted)).child(if self.preferences.visual_style == VisualStyle::Winamp {
                    localized_format!("Плотные модули, металлические кнопки, зелёный дисплей и мини-визуализатор аудио. Громкость и стереобаланс регулируются отдельно.",
                        "Dense modules, metal buttons, a green display and a mini audio visualizer. Volume and stereo balance have separate controls.")
                } else {
                    localized_format!("Моноширинный интерфейс без обложек. Space — воспроизведение/пауза, Ctrl+←/→ — треки, Ctrl+↑/↓ — громкость, Ctrl+Q — очередь, F11 — полный экран.",
                        "Monospace interface without artwork. Space: play/pause, Ctrl+Left/Right: tracks, Ctrl+Up/Down: volume, Ctrl+Q: queue, F11: full screen.")
                })).into_any_element();
        }
        view = view.child(div().mt(px(colors.spacing(8.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Цветовая гамма", "Color palette")));
        let mut schemes = div().flex().flex_wrap().gap(px(colors.spacing(12.)));
        let swatches = |palette: Palette| div().flex().gap(px(colors.spacing(8.))).children(
            [palette.bg, if palette.glass || palette == Theme::Minimal.palette() { palette.muted } else { palette.button }, palette.accent]
                .into_iter().map(|color| div().size_5().rounded(px(colors.radius(999.))).border_1().border_color(colors.stroke()).bg(rgb(color))));
        if colors.is_aero() {
            use shard::theme::AeroTheme;
            for (index, theme) in [AeroTheme::Sky, AeroTheme::Ocean, AeroTheme::Aurora].into_iter().enumerate() {
                let palette = theme.palette();
                let selected = self.preferences.aero_theme == theme;
                schemes = schemes.child(div().id(("aero-theme", index as u64)).relative()
                    .w(px(188.)).p(px(16.)).rounded(px(0.)).border_1()
                    .border_color(if selected { rgb(colors.accent).into() } else { colors.stroke() })
                    .bg(aero::gel(palette, selected)).shadow(aero::shadow(false))
                    .cursor_pointer().hover(|s| s.shadow(aero::shadow(true)))
                    .child(aero::material(16., true))
                    .child(div().flex().gap(px(8.)).children([palette.aero_water(), palette.aero_secondary(), palette.bg]
                        .into_iter().map(|color| div().size_5().bg(rgb(color)).border_1().border_color(rgb(0x808080)))))
                    .child(div().mt(px(12.)).text_color(rgb(colors.text)).child(theme.name()))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.preferences.aero_theme = theme;
                        app.refresh_visual_preferences(cx);
                        app.save_preferences();
                    })));
            }
        } else if self.is_glass() {
            for (index, theme) in [GlassTheme::Neutral, GlassTheme::Minimal, GlassTheme::Frost].into_iter().enumerate() {
                let palette = theme.palette(self.preferences.glass_settings);
                let selected = self.preferences.glass_theme == theme;
                schemes = schemes.child(div().id(("glass-theme", index as u64)).relative()
                    .w(px(166.)).p(px(colors.spacing(12.))).rounded(px(colors.radius(12.))).border_1()
                    .border_color(if selected { rgb(colors.accent).into() } else { colors.stroke() })
                    .bg(if selected { colors.surface(colors.active) } else { self.panel_surface() })
                    .cursor_pointer().hover(move |s| s.border_color(rgb(colors.accent)))
                    .child(swatches(palette)).child(div().mt(px(colors.spacing(12.))).text_size(px(colors.font_size(14.))).child(theme.name()))
                    .child(self.button_feedback(12.))
                    .on_click(cx.listener(move |app, _, _, cx| app.set_glass_theme(theme, cx))));
            }
        } else {
            for (index, theme) in [Theme::Forest, Theme::Onyx, Theme::PickMe, Theme::Cosmic, Theme::Minimal].into_iter().enumerate() {
                let palette = theme.palette();
                let selected = self.preferences.theme == theme;
                schemes = schemes.child(div().id(("classic-theme", index as u64)).relative()
                    .w(px(166.)).p(px(colors.spacing(12.))).rounded(px(colors.radius(12.))).border_1()
                    .border_color(if selected { rgb(colors.accent).into() } else { colors.stroke() })
                    .bg(rgb(palette.panel)).cursor_pointer()
                    .hover(move |s| s.border_color(rgb(colors.accent)))
                    .child(swatches(palette)).child(div().mt(px(colors.spacing(12.))).text_size(px(colors.font_size(14.))).text_color(rgb(palette.text)).child(theme.name()))
                    .child(self.button_feedback(12.))
                    .on_click(cx.listener(move |app, _, _, cx| app.set_theme(theme, cx))));
            }
        }
        view = view.child(schemes);
        let minimal = !colors.is_aero() && if self.is_glass() { self.preferences.glass_theme == GlassTheme::Minimal } else { self.preferences.theme == Theme::Minimal };
        if minimal {
            view = view.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Три основных цвета: графитовый фон, серые элементы и белый текст.",
                "Three base colors: graphite background, gray controls and white text.")));
        }
        if self.is_glass() {
            let settings = self.preferences.glass_settings;
            view = view.child(div().mt(px(colors.spacing(12.))).font_weight(FontWeight::SEMIBOLD).child(localized_format!("Настройки стекла", "Glass settings")));
            for (id, label, kind, value) in [
                ("glass-blur", localized_format!("Размытие фона", "Background blur"), SliderKind::GlassBlur, settings.blur),
                ("glass-transparency", localized_format!("Прозрачность", "Transparency"), SliderKind::GlassTransparency, settings.transparency),
                ("glass-shading", localized_format!("Затенение", "Shading"), SliderKind::GlassShading, settings.shading),
                ("glass-highlights", localized_format!("Блики", "Highlights"), SliderKind::GlassHighlights, settings.highlights),
            ] {
                view = view.child(div().flex().flex_col().gap(px(colors.spacing(8.))).max_w(px(560.))
                    .child(div().flex().justify_between().text_size(px(colors.font_size(14.))).child(label)
                        .child(div().text_color(rgb(colors.muted)).child(if matches!(kind, SliderKind::GlassBlur) { format!("{}%", value as u32 * 100 / 40) } else { format!("{value}%") })))
                    .child(self.slider(id, kind, value as f32 / if matches!(kind, SliderKind::GlassBlur) { 40. } else { 100. }, cx)));
            }
            view = view.child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(localized_format!(
                "Изменения видны сразу. Чем выше прозрачность, тем сильнее просвечивает содержимое за окном.",
                "Changes appear immediately. Higher transparency reveals more of what is behind the window.")))
                .child(div().flex().child(self.button("reset-glass-settings", &localized_format!("Сбросить настройки стекла", "Reset glass settings"), false)
                    .on_click(cx.listener(|app, _, window, cx| app.reset_glass_settings(window, cx)))))
                .child(div().text_size(px(colors.font_size(12.))).text_color(rgb(colors.muted)).child(localized_format!(
                    "Сброс: размытие 60%, прозрачность 75%, затенение 0%, блики 5%. Цветовая гамма сохраняется.",
                    "Defaults: blur 60%, transparency 75%, shading 0%, highlights 5%. The color palette is preserved.")));
        }
        view.into_any_element()
    }

    pub(super) fn window_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.preferences.visual_style.is_retro() || self.colors().is_aero() { return self.retro_titlebar(window, cx); }
        let colors = self.colors();
        let button = |id: &'static str, command, path: &'static str| {
            let close = id == "window-close";
            div()
                .id(id)
                .relative()
                .h_full()
                .w(px(46.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                // Client-area clicks must not depend on NC mouse handling: root
                // slider listeners can consume those messages before GPUI's NC action.
                .cursor_pointer()
                .when(colors.glass, |s| {
                    s.w(px(34.))
                        .h(px(30.))
                        .rounded(px(colors.radius(999.)))
                        .bg(rgba(0xffffff0a))
                        .child(glass_material(15., true))
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    crate::desktop::window_command(window, command);
                })
                .text_color(rgb(colors.muted))
                .hover(move |s| {
                    s.bg(if close {
                        rgba(0xd9596599).into()
                    } else {
                        colors.surface(colors.button_hover)
                    })
                    .text_color(rgb(if close {
                        0xffffff
                    } else {
                        colors.text
                    }))
                })
                .child(svg().path(path).size(px(14.)))
        };
        div()
            .h(px(40.))
            // Leave the native top resize strip outside the caption/control hitboxes.
            .pt(px(5.))
            .w_full()
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(colors.stroke())
            .bg(self.panel_surface()).when(colors.is_aero(), |s| s.group("webcore-control").relative().rounded(px(0.)).shadow(aero::shadow(false)).child(aero::material(14., false))).when(colors.style.is_retro(), |s| s.relative().child(retro_player::panel_edges(colors)))
            .when(colors.glass, |s| {
                s.h(px(46.)).px(px(colors.spacing(8.))).gap(px(colors.spacing(4.))).bg(rgba(0)).border_0()
            })
            .children(mini_player::is_mini(window.viewport_size()).then(|| self.mini_player_pin(cx)))
            .child(
                div()
                    .id("window-drag-region")
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .window_control_area(WindowControlArea::Drag)
                    .px(px(colors.spacing(16.)))
                    .flex()
                    .items_center()
                    .gap(px(colors.spacing(8.)))
                    .child(self.brand_mark(18.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.muted))
                            .child(shard::app_identity::HEADER),
                    ),
            )
            .child(button(
                "window-minimize",
                crate::desktop::WindowCommand::Minimize,
                "window/minimize.svg",
            ))
            .child(button(
                "window-maximize",
                crate::desktop::WindowCommand::ToggleMaximize,
                if window.is_maximized() {
                    "window/restore.svg"
                } else {
                    "window/maximize.svg"
                },
            ))
            .child(button(
                "window-close",
                crate::desktop::WindowCommand::Close,
                "window/close.svg",
            ))
            .into_any_element()
    }
}
