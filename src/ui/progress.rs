use super::*;
use shard::pets::{PetColor, ProgressPet};

// A tiny GPU-painted light; no blur buffers, textures or independent timer.
fn ember(seconds: f32) -> Div {
    let pulse = 0.7 + 0.3 * (seconds * std::f32::consts::TAU / 2.4).sin();
    div()
        .absolute()
        .left(px(51.))
        .top(px(28.))
        .size(px(3.))
        .rounded_full()
        .bg(rgb(0xffc07b))
        .opacity(pulse)
        .shadow(vec![BoxShadow {
            color: rgba(0xff8c4090).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(5.),
            spread_radius: px(1.5),
        }])
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ProgressConfig {
    pub duration: u64,
    pub track: Option<i64>,
    pub palette: Palette,
    pub pet: ProgressPet,
    pub color: PetColor,
    pub inactive: bool,
    pub style: VisualStyle,
    pub title: String,
}

pub(super) struct PlaybackProgress {
    player: Player,
    config: ProgressConfig,
    pub(super) frames: Vec<Arc<RenderImage>>,
    pub(super) bounds: Option<Bounds<Pixels>>,
    preview: Option<u64>,
    position: u64,
    // Debug smoke checks compare the rendered timeline with the engine clock.
    #[cfg(debug_assertions)]
    pub(super) rendered_position: u64,
    phase: u64,
    _timer: Task<()>,
}

impl PlaybackProgress {
    fn render_retro(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let terminal = self.config.style == VisualStyle::Terminal;
        let colors = self.config.palette;
        let state = self.player.state();
        let playing = state.track_id.is_some() && !state.paused && !state.buffering;
        let duration = self.config.duration;
        let position = self.preview.unwrap_or_else(|| self.player.progress().2);
        let position = if duration > 0 { position.min(duration) } else { position };
        let value = if duration > 0 { position as f32 / duration as f32 } else { 0. };
        let (levels, rate, bitrate) = self.player.visualization();
        let status = if state.buffering { "BUFFERING" } else if state.track_id.is_none() { "STOPPED" }
            else if state.paused { "PAUSED" } else { "PLAYING" };
        let mut panel = if terminal { div() } else { super::retro_player::bevel(true, colors) };
        panel = panel.w_full().min_w_0().bg(rgb(colors.display_background())).text_color(rgb(colors.display_foreground()))
            .px(px(7.)).py(px(3.)).flex().flex_col().gap(px(2.))
            .font_family("Consolas").text_size(px(11.)).line_height(px(16.));
        let title = if terminal { if compact { self.config.title.clone() } else { format!("NOW PLAYING: {}", self.config.title) } } else {
            let chars: Vec<_> = format!("{}    •    ", self.config.title).chars().collect();
            if chars.len() > 36 && playing {
                let offset = self.phase as usize / 2 % chars.len();
                chars.iter().cycle().skip(offset).take(chars.len() + 36).collect()
            } else { self.config.title.clone() }
        };
        panel = panel.child(div().h(px(17.)).w_full().overflow_hidden().whitespace_nowrap().child(title));
        let mut information = div().h(px(if terminal { 18. } else { 29. })).flex().items_center().gap(px(10.)).overflow_hidden()
            .child(div().flex_shrink_0().text_size(px(if terminal { 13. } else { 26. })).line_height(px(28.))
                .child(format_duration(Some(position as i64))));
        if terminal {
            const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            let wave: String = levels.iter().map(|level| BLOCKS[if playing { (level.sqrt() * 1.4 * 8.).round().clamp(0., 8.) as usize } else { 0 }]).collect();
            information = information.child(div().text_color(rgb(colors.muted)).child(format!("/ {}", format_duration(Some(duration as i64)))))
                .child(div().flex_1().min_w_0().overflow_hidden().child(wave))
                .child(div().flex_shrink_0().child(if (self.phase / 3).is_multiple_of(2) { "█" } else { " " }));
        } else {
            information = information.child(div().h(px(26.)).flex().items_end().gap(px(2.)).flex_shrink_0()
                .children(levels.into_iter().map(|level| div().w(px(4.)).h(px(if playing { 2. + (level.sqrt() * 1.4).min(1.) * 24. } else { 2. }))
                    .bg(linear_gradient(0., linear_color_stop(rgb(0x65b944), 0.), linear_color_stop(rgb(0xddec76), 1.)))
                    .when(colors.winamp_classic(), |s| s.bg(rgb(colors.display_foreground()))))))
                .child(div().min_w_0().text_size(px(9.)).text_color(rgb(0x8d9f83)).overflow_hidden()
                    .child(if state.track_id.is_none() { "-- kbps / -- kHz".into() }
                        else { format!("{} kbps / {:.1} kHz", if bitrate == 0 { "--".into() } else { format!("~{bitrate}") }, rate as f32 / 1000.) }));
        }
        panel = panel.child(information);
        let weak = cx.weak_entity();
        let mut seek = div().id("retro-seek").relative().h(px(18.)).flex_1().min_w_0().cursor_pointer().flex().items_center();
        if terminal {
            let weak = weak.clone();
            seek = seek.child(tui::gauge(value, colors.accent, move |bounds, cx| {
                let _ = weak.update(cx, |view, _| {
                    view.bounds = Some(bounds);
                    #[cfg(debug_assertions)] { view.rendered_position = position; }
                });
            }));
        } else {
            seek = seek.child(super::retro_player::bevel(true, colors).w_full().h(px(7.)).bg(rgb(if colors.winamp_classic() { 0x808080 } else { 0x1a1a23 })))
                .child(div().absolute().left(px(5.)).right(px(5.)).h(px(12.))
                    .child(super::retro_player::bevel(false, colors).absolute().left(relative(value)).ml(px(-5.)).w(px(10.)).h(px(12.)).bg(rgb(if colors.winamp_classic() { colors.button } else { 0xa8a8bc }))));
        }
        seek = seek.when(!terminal, |s| s.child(canvas(move |bounds, _, cx| {
            let _ = weak.update(cx, |view, _| {
                view.bounds = Some(bounds);
                #[cfg(debug_assertions)] { view.rendered_position = position; }
            });
        }, |_, _, _, _| {}).absolute().inset_0()))
            .on_mouse_down(MouseButton::Left, cx.listener(|view, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if view.config.style == VisualStyle::Terminal && !view.bounds.is_some_and(|bounds| bounds.contains(&event.position)) { return; }
                view.drag(event.position, cx);
            }));
        div().id("retro-display").w_full().min_w_0()
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| { if view.preview.is_some() { view.drag(event.position, cx); } }))
            .on_mouse_up(MouseButton::Left, cx.listener(|view, _, _, cx| view.finish(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|view, _, _, cx| view.finish(cx)))
            .child(panel.child(div().flex().items_center().gap(px(8.)).child(seek)
                .child(div().flex_shrink_0().text_size(px(9.)).child(status))))
            .into_any_element()
    }

    pub fn new(player: Player, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let timer = cx.spawn_in(window, async move |this, cx| {
            loop {
                let delay = this
                    .read_with(cx, |view, _| {
                        if view.config.pet == ProgressPet::None {
                            200
                        } else {
                            80
                        }
                    })
                    .unwrap_or(500);
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                if this
                    .update_in(cx, |view, window, cx| {
                        if !window.is_window_active() && !view.config.inactive {
                            return;
                        }
                        let (track, position, duration) = view.player.timing();
                        if track != view.config.track {
                            return;
                        }
                        let animated = view.config.pet != ProgressPet::None || view.config.style.is_retro();
                        if animated {
                            view.phase = (view.phase + 1) % 840;
                        }
                        let duration_changed = duration.is_some_and(|d| d != view.config.duration);
                        if let Some(duration) = duration {
                            view.config.duration = duration;
                        }
                        if (position / 100 != view.position / 100) || animated || duration_changed {
                            view.position = position;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        cx.on_release(|view, cx| {
            for image in view.frames.drain(..) {
                cx.drop_image(image, None);
            }
        })
        .detach();
        Self {
            player,
            config: ProgressConfig {
                duration: 0,
                track: None,
                palette: Theme::Forest.palette(),
                pet: ProgressPet::None,
                color: PetColor::Original,
                inactive: false,
                style: VisualStyle::Classic,
                title: String::new(),
            },
            frames: vec![],
            bounds: None,
            preview: None,
            position: 0,
            #[cfg(debug_assertions)]
            rendered_position: 0,
            phase: 0,
            _timer: timer,
        }
    }
    pub fn configure(
        &mut self,
        config: ProgressConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if config == self.config {
            return;
        }
        if (config.pet, config.color) != (self.config.pet, self.config.color) {
            for image in self.frames.drain(..) {
                cx.drop_image(image, Some(window));
            }
            self.frames = pet_frames(config.pet, config.color);
        }
        if config.track != self.config.track {
            self.preview = None;
        }
        self.config = config;
        self.position = self.player.progress().2;
        cx.notify();
    }
    pub(super) fn is_dragging(&self) -> bool {
        self.preview.is_some()
    }
    pub(super) fn drag(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.config.duration == 0 {
            return;
        }
        if let Some(bounds) = self.bounds {
            if bounds.size.width <= px(0.) {
                return;
            }
            let value = ((position.x - bounds.left()) / bounds.size.width).clamp(0., 1.);
            self.preview = Some((value as f64 * self.config.duration as f64) as u64);
            cx.notify();
        }
    }
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.preview.take() {
            if self.player.progress().0 == self.config.track {
                self.player.seek(target);
                self.position = target;
            }
            cx.notify();
        }
    }
}

impl Render for PlaybackProgress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.config.style.is_retro() { return self.render_retro(mini_player::is_mini(window.viewport_size()), cx); }
        let colors = self.config.palette;
        let position = self.preview.unwrap_or_else(|| self.player.progress().2);
        let position = if self.config.duration > 0 {
            position.min(self.config.duration)
        } else {
            position
        };
        let value = if self.config.duration > 0 {
            position as f32 / self.config.duration as f32
        } else {
            0.
        };
        #[cfg(debug_assertions)]
        {
            self.rendered_position = position;
        }
        let weak = cx.weak_entity();
        let pet = !self.frames.is_empty();
        let nnka = pet && self.config.pet == ProgressPet::SleepingGirl;
        let nnka_scale = if mini_player::is_mini(window.viewport_size()) { 0.75 } else { 1. };
        let mut bar = if colors.is_aero() {
            let weak = weak.clone();
            div().relative().h(px(22.)).flex_1().min_w_0().cursor_pointer()
                .child(aero::liquid(value, colors, move |bounds, cx| {
                    let _ = weak.update(cx, |view, _| view.bounds = Some(bounds));
                }))
        } else { div()
            .relative()
            .h(px(22.))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .child(
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded_full()
                    .bg(colors.surface(colors.border))
                    .child(
                        div()
                            .h_full()
                            .w(relative(value))
                            .rounded_full()
                            .bg(rgb(colors.accent)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left(relative(value))
                    .ml(px(-4.))
                    .size_2()
                    .rounded_full()
                    .bg(rgb(colors.text)),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let _ = weak.update(cx, |view, _| view.bounds = Some(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            ) };
        if pet {
            let index = self.config.pet.frame_index(self.phase as usize);
            let (width, height) = self.config.pet.display_size();
            let scale = if nnka { nnka_scale } else { 1. };
            let width = width as f32 * scale;
            let height = height as f32 * scale;
            let mut animal = div()
                .absolute()
                .right_0()
                .bottom(px(if nnka { 16. } else { 12. }))
                .w(px(width))
                .h(px(height))
                .child(img(self.frames[index].clone()).w(px(width)).h(px(height)));
            let listening = self.config.pet.listening(self.config.color);
            if self.config.pet.sleeping(self.config.color) || listening {
                for i in 0..3 {
                    let t = ((self.phase as f32 * 0.08 / 2.8) + i as f32 / 3.).fract();
                    let alpha = (std::f32::consts::PI * t).sin() * 0.8;
                    animal = animal.child(
                        div()
                            .absolute()
                            .when(self.config.pet == ProgressPet::SleepingGirl, |s| s.left(px(8. - t * 4.)))
                            .when(self.config.pet != ProgressPet::SleepingGirl, |s| s.right(px(5. - t * 6.)))
                            .bottom(px(20. + t * 22.))
                            .text_size(px(8. + t * 3.))
                            .text_color(rgb(if listening {
                                colors.accent
                            } else {
                                colors.text
                            }))
                            .opacity(alpha)
                            .child(if listening {
                                if i % 2 == 0 { "♪" } else { "♫" }
                            } else {
                                "z"
                            }),
                    );
                }
            }
            if self.config.pet.smoking(self.config.color) {
                animal = animal.child(ember(self.phase as f32 * 0.08));
                for i in 0..3 {
                    let t = ((self.phase as f32 * 0.08 / 3.2) + i as f32 / 3.).fract();
                    animal = animal.child(
                        div()
                            .absolute()
                            .right(px(11. - (t * std::f32::consts::PI).sin() * 5.))
                            .bottom(px(21. + t * 24.))
                            .w(px(3. + t * 4.))
                            .h(px(5. + t * 7.))
                            .rounded_full()
                            .border_l_1()
                            .border_color(rgb(colors.muted))
                            .opacity((std::f32::consts::PI * t).sin() * 0.4),
                    );
                }
            }
            bar = bar.child(animal);
        }
        div()
            .id("playback-progress")
            .w_full()
            .min_w_0()
            .relative()
            .when(nnka, |s| s.mt(px(48. * nnka_scale)))
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                if view.preview.is_some() {
                    view.drag(event.position, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.finish(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.finish(cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(colors.muted))
                    .child(div().w_10().child(format_duration(Some(position as i64))))
                    .child(bar.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|view, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            view.drag(event.position, cx);
                        }),
                    ))
                    .child(
                        div()
                            .w_10()
                            .child(format_duration(Some(self.config.duration as i64))),
                    ),
            ).into_any_element()
    }
}

// BGRA frames loaded once per selected variant: 96 KiB normally, 192 KiB
// for the girl's four unique poses. Animation reuses uploaded frames without decoding.
fn pet_frames(pet: ProgressPet, color: PetColor) -> Vec<Arc<RenderImage>> {
    let Some(bytes) = pet.variant_asset(color) else {
        return vec![];
    };
    let Ok(image) = image::load_from_memory(bytes) else {
        return vec![];
    };
    let mut atlas = image.into_rgba8();
    for p in atlas.pixels_mut() {
        let [r, g, b, a] = p.0;
        // Recolor warm fur/feathers; preserve dark outlines, pink details and the nest.
        let fur = r > 75
            && g > 40
            && r >= g
            && g > b.saturating_add(12)
            && (pet != ProgressPet::Bird || r as u16 > g as u16 + 35);
        if !matches!(
            pet,
            ProgressPet::Bird | ProgressPet::Frog | ProgressPet::Pig | ProgressPet::SleepingGirl
        ) && matches!(color, PetColor::Gray | PetColor::White | PetColor::Black)
            && fur
            && a > 0
        {
            let l = (r as f32 * 0.3 + g as f32 * 0.59 + b as f32 * 0.11) / 255.;
            let v = match color {
                PetColor::Gray => 40. + l * 150.,
                PetColor::White => 125. + l * 130.,
                PetColor::Black => 12. + l * 65.,
                _ => l * 255.,
            } as u8;
            p.0 = [v, v, v, a];
        }
        p.0.swap(0, 2);
    }
    (0..pet.frame_count())
        .map(|i| {
            let tile = image::imageops::crop_imm(&atlas, i as u32 * 128, 0, 128, 96).to_image();
            let filter =
                if matches!(pet, ProgressPet::Frog | ProgressPet::Pig | ProgressPet::SleepingGirl) || pet.listening(color) {
                    image::imageops::FilterType::Nearest
                } else {
                    image::imageops::FilterType::Triangle
                };
            let (width, height) = pet.display_size();
            let frame = if tile.dimensions() == (width, height) {
                tile
            } else {
                image::imageops::resize(&tile, width, height, filter)
            };
            Arc::new(RenderImage::new(vec![image::Frame::new(frame)]))
        })
        .collect()
}

impl MusicApp {
    pub(super) fn progress_view(&self) -> AnyView {
        self.progress.clone().into()
    }
    pub(super) fn configure_progress(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.player.progress();
        let duration = self.player.timing().2.unwrap_or_else(|| {
            state
                .0
                .and_then(|id| self.find_playback_track(id))
                .and_then(|t| t.duration_ms)
                .unwrap_or(0)
                .max(0) as u64
        });
        let pet = self.preferences.active_progress_pet();
        let color = match pet {
            ProgressPet::Cat => self.preferences.cat_color,
            ProgressPet::Bird => self.preferences.bird_color,
            ProgressPet::DancingCats => self.preferences.dancing_cats_color,
            ProgressPet::Frog => self.preferences.frog_variant,
            ProgressPet::Pig => self.preferences.pig_variant,
            ProgressPet::None | ProgressPet::SleepingGirl => PetColor::Original,
        };
        self.progress.update(cx, |view, cx| {
            view.configure(
                ProgressConfig {
                    duration,
                    track: state.0,
                    palette: aero::player_palette(self.colors()),
                    pet: if self.preferences.visual_style.is_retro() || pet != ProgressPet::SleepingGirl
                        && (window.viewport_size().width < px(1100.) && !self.now_playing_open
                            || mini_player::is_mini(window.viewport_size())) {
                        ProgressPet::None
                    } else { pet },
                    color: pet.normalize_color(color),
                    inactive: self.preferences.refresh_inactive,
                    style: self.preferences.visual_style,
                    title: state.0.and_then(|id| self.find_playback_track(id))
                        .map(|track| format!("{} - {}", track.artist, track.title))
                        .unwrap_or_else(|| localized_format!("Выберите трек в библиотеке", "Select a track in the library")),
                },
                window,
                cx,
            )
        });
    }
}

// Previews exist only in the open pet settings. They use at most 672 KiB of
// decoded sprite pixels and share one animation timer (2.5 Hz for the girl,
// 12.5 Hz for the other pets).
pub(super) struct PetPicker {
    parent: WeakEntity<MusicApp>,
    pet: ProgressPet,
    variants: Vec<(PetColor, Vec<Arc<RenderImage>>)>,
    theme: Theme,
    selected: PetColor,
    inactive: bool,
    frame: usize,
    _timer: Task<()>,
}
impl PetPicker {
    pub fn new(
        parent: WeakEntity<MusicApp>,
        pet: ProgressPet,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let variants = pet
            .variants()
            .iter()
            .map(|color| (*color, pet_frames(pet, *color)))
            .collect();
        let timer = cx.spawn_in(window, async move |this, cx| {
            let ticks = if pet == ProgressPet::SleepingGirl { 5 } else { 1 };
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80 * ticks as u64))
                    .await;
                if this
                    .update_in(cx, |view, window, cx| {
                        if window.is_window_active() || view.inactive {
                            view.frame = (view.frame + ticks) % 240;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        cx.on_release(|view, cx| {
            for (_, frames) in &mut view.variants {
                for image in frames.drain(..) {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        Self {
            parent,
            pet,
            variants,
            theme,
            selected: PetColor::Original,
            inactive: false,
            frame: 0,
            _timer: timer,
        }
    }
}
impl Render for PetPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.global::<UiTheme>().palette();
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .children(
                self.variants
                    .iter()
                    .enumerate()
                    .map(|(i, (color, frames))| {
                        let color = *color;
                        let parent = self.parent.clone();
                        let pet = self.pet;
                        let (width, height) = pet.display_size();
                        div()
                            .id(("pet-animation-variant", i as u64))
                            .relative()
                            .w(px(if pet == ProgressPet::SleepingGirl { 156. } else if colors.style.is_retro() { 140. } else { 112. }))
                            .h(px(if colors.style == VisualStyle::Terminal { 28. } else if pet == ProgressPet::SleepingGirl { 128. } else { 88. }))
                            .rounded(px(colors.radius(8.)))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_1()
                            .cursor_pointer()
                            .border_2()
                            .border_color(rgb(if color == self.selected {
                                colors.accent
                            } else {
                                colors.border
                            }))
                            .bg(colors.surface(colors.bg))
                            .hover(move |s| s.border_color(rgb(colors.accent)))
                            .children(frames.get(pet.frame_index(self.frame)).filter(|_| colors.style != VisualStyle::Terminal).map(|image| {
                                div()
                                    .relative()
                                    .w(px(width as f32))
                                    .h(px(height as f32))
                                    .child(img(image.clone()).w(px(width as f32)).h(px(height as f32)))
                                    .children(
                                        pet.smoking(color).then(|| ember(self.frame as f32 * 0.08)),
                                    )
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(colors.muted))
                                    .child(pet.variant_label(color)),
                            )
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.selected = color;
                                let _ = parent.update(cx, |app, cx| {
                                    match pet {
                                        ProgressPet::Cat => app.preferences.cat_color = color,
                                        ProgressPet::Bird => app.preferences.bird_color = color,
                                        ProgressPet::DancingCats => {
                                            app.preferences.dancing_cats_color = color
                                        }
                                        ProgressPet::Frog => app.preferences.frog_variant = color,
                                        ProgressPet::Pig => app.preferences.pig_variant = color,
                                        ProgressPet::None | ProgressPet::SleepingGirl => {}
                                    }
                                    app.save_preferences();
                                    cx.notify();
                                });
                                cx.notify();
                            }))
                    }),
            )
    }
}
impl MusicApp {
    pub(super) fn configure_pet_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let show = self.settings_open
            && self.settings_category == settings::SettingsCategory::Customization
            && self.customization_category == settings::CustomizationCategory::Pets
            && !self.now_playing_open
            && self.preferences.active_progress_pet() != ProgressPet::None;
        if !show {
            self.pet_picker = None;
            return;
        }
        let pet = self.preferences.active_progress_pet();
        if self
            .pet_picker
            .as_ref()
            .is_none_or(|picker| picker.read(cx).pet != pet)
        {
            let parent = cx.weak_entity();
            let theme = self.preferences.theme;
            self.pet_picker = Some(cx.new(|cx| PetPicker::new(parent, pet, theme, window, cx)));
        }
        let color = match pet {
            ProgressPet::Cat => self.preferences.cat_color,
            ProgressPet::Bird => self.preferences.bird_color,
            ProgressPet::DancingCats => self.preferences.dancing_cats_color,
            ProgressPet::Frog => self.preferences.frog_variant,
            ProgressPet::Pig => self.preferences.pig_variant,
            ProgressPet::None | ProgressPet::SleepingGirl => PetColor::Original,
        };
        self.pet_picker.as_ref().unwrap().update(cx, |view, cx| {
            if view.theme != self.preferences.theme
                || view.selected != color
                || view.inactive != self.preferences.refresh_inactive
            {
                view.theme = self.preferences.theme;
                view.selected = color;
                view.inactive = self.preferences.refresh_inactive;
                cx.notify();
            }
        });
    }
}
