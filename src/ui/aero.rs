use super::*;

// Retain the saved FrutigerAero key so existing selections migrate to Webcore.
fn landscape() -> Arc<RenderImage> {
    static IMAGE: std::sync::OnceLock<Arc<RenderImage>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(|| {
        let mut pixels = image::load_from_memory(include_bytes!("../../assets/webcore-landscape.jpg"))
            .expect("embedded desktop landscape")
            .to_rgba8();
        // GPUI's RenderImage consumes BGRA pixels.
        for pixel in pixels.pixels_mut() { pixel.0.swap(0, 2); }
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    }).clone()
}

pub(super) fn backdrop(colors: Palette) -> AnyElement {
    canvas(|_, _, _| (), move |_, _, window, _| {
        let viewport = window.viewport_size();
        let image = landscape();
        let image_size = image.size(0);
        let width = px(image_size.width.0 as f32);
        let height = px(image_size.height.0 as f32);
        let scale = (viewport.width / width).max(viewport.height / height);
        let size = size(width * scale, height * scale);
        let bounds = Bounds::new(point((viewport.width - size.width) / 2., (viewport.height - size.height) / 2.), size);
        let _ = window.paint_image(bounds, px(0.).into(), image, 0, false);
        if colors.aero_theme != shard::theme::AeroTheme::Sky {
            window.paint_quad(fill(Bounds::new(Point::default(), viewport), rgba(if colors.aero_theme == shard::theme::AeroTheme::Ocean { 0x51bda51a } else { 0xa081c82a })));
        }
    }).absolute().inset_0().into_any_element()
}

/// Paint only: no hit boxes, focus handlers, animation or flickering.
pub(super) fn crt_overlay() -> AnyElement {
    static VIGNETTE: std::sync::OnceLock<Arc<RenderImage>> = std::sync::OnceLock::new();
    let vignette = VIGNETTE.get_or_init(|| {
        let pixels = image::RgbaImage::from_fn(512, 512, |x, y| {
            let nx = (x as f32 / 511. * 2. - 1.).abs();
            let ny = (y as f32 / 511. * 2. - 1.).abs();
            let edge = ((nx * nx + ny * ny) / 2.).powf(2.1);
            image::Rgba([0, 0, 0, (edge * 62.).round() as u8])
        });
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    }).clone();
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let _ = window.paint_image(bounds, px(0.).into(), vignette.clone(), 0, false);
        // The stripes never overlap each other. Resolve their stacking order
        // against the interface once, rather than once per screen-wide stripe.
        // Keep the vignette outside this layer so the stripes stay above it.
        window.paint_layer(bounds, |window| {
            let rows = (bounds.size.height / px(3.)).ceil() as usize;
            for row in 0..rows {
                let line = Bounds::new(bounds.origin + point(px(0.), px(row as f32 * 3.)), size(bounds.size.width, px(1.)));
                window.paint_quad(fill(line, rgba(0x08051810)));
            }
        });
    }).absolute().inset_0().into_any_element()
}

pub(super) fn player_palette(colors: Palette) -> Palette { colors }
pub(super) fn player_chrome() -> gpui::Background { rgb(0xc0c0c0).into() }

pub(super) fn shadow(hover: bool) -> Vec<BoxShadow> {
    vec![BoxShadow { color: rgba(if hover { 0x00008032 } else { 0x00000045 }).into(),
        offset: point(px(3.), px(3.)), blur_radius: px(0.), spread_radius: px(0.) }]
}

/// Common control API, now with Windows 98 square chrome instead of gel.
pub(super) fn gel(colors: Palette, selected: bool) -> gpui::Background {
    rgb(if selected { colors.active } else { colors.button }).into()
}

pub(super) fn titlebar(title: impl Into<SharedString>, colors: Palette) -> Div {
    div().h(px(22.)).w_full().min_w_0().flex_shrink_0().flex().items_center().gap(px(3.))
        .px(px(4.)).bg(linear_gradient(90., linear_color_stop(rgb(colors.accent), 0.),
            linear_color_stop(rgb(match colors.aero_theme { shard::theme::AeroTheme::Sky => 0x5870ba,
                shard::theme::AeroTheme::Ocean => 0x338b89, shard::theme::AeroTheme::Aurora => 0xa68acb }), 1.)))
        .text_color(rgb(0xffffff)).font_family("Consolas").text_size(px(12.)).font_weight(FontWeight::BOLD)
        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(title.into()))
}

pub(super) fn window_header(title: impl Into<SharedString>, colors: Palette) -> Div {
    div().absolute().top(px(4.)).left(px(4.)).right(px(4.)).child(titlebar(title, colors))
}

fn paint_material_edges(window: &mut Window, bounds: Bounds<Pixels>) {
    for (inset, light, dark) in [(0., 0xffffff, 0x202020), (1., 0xdfdfdf, 0x808080)] {
        let b = bounds.inset(px(inset));
        window.paint_quad(fill(Bounds::new(b.origin, size(b.size.width, px(1.))), rgb(light)));
        window.paint_quad(fill(Bounds::new(b.origin, size(px(1.), b.size.height)), rgb(light)));
        window.paint_quad(fill(Bounds::new(point(b.left(), b.bottom() - px(1.)), size(b.size.width, px(1.))), rgb(dark)));
        window.paint_quad(fill(Bounds::new(point(b.right() - px(1.), b.top()), size(px(1.), b.size.height)), rgb(dark)));
    }
}

/// Paint decorative edges without eight layout nodes per panel. Only buttons
/// need an interactive layer to invert the edges while their group is pressed.
pub(super) fn material(_radius: f32, raised: bool) -> AnyElement {
    if !raised {
        return canvas(|_, _, _| (), |bounds, _, window, _| {
            paint_material_edges(window, bounds);
        }).absolute().inset_0().into_any_element();
    }
    let mut frame = div().absolute().inset_0();
    for (inset, light, dark) in [(0., 0xffffff, 0x202020), (1., 0xdfdfdf, 0x808080)] {
        for (side, color, pressed) in [(0, light, dark), (1, light, dark), (2, dark, light), (3, dark, light)] {
            let edge = div().id(("webcore-edge", inset as u64 * 4 + side as u64)).absolute().bg(rgb(color))
                .group_active("webcore-control", move |s| s.bg(rgb(pressed)));
            let edge = match side {
                0 => edge.top(px(inset)).left(px(inset)).right(px(inset)).h(px(1.)),
                1 => edge.top(px(inset)).left(px(inset)).bottom(px(inset)).w(px(1.)),
                2 => edge.bottom(px(inset)).left(px(inset)).right(px(inset)).h(px(1.)),
                _ => edge.top(px(inset)).right(px(inset)).bottom(px(inset)).w(px(1.)),
            };
            frame = frame.child(edge);
        }
    }
    frame.into_any_element()
}

pub(super) fn player_material() -> AnyElement { material(0., false) }

fn paint_bevel(window: &mut Window, bounds: Bounds<Pixels>, inset: bool) {
    for (step, light, dark) in [(0., 0xffffff, 0x404040), (1., 0xdfdfdf, 0x808080)] {
        let (top, bottom) = if inset { (dark, light) } else { (light, dark) };
        let b = bounds.inset(px(step));
        window.paint_quad(fill(Bounds::new(b.origin, size(b.size.width, px(1.))), rgb(top)));
        window.paint_quad(fill(Bounds::new(b.origin, size(px(1.), b.size.height)), rgb(top)));
        window.paint_quad(fill(Bounds::new(point(b.left(), b.bottom() - px(1.)), size(b.size.width, px(1.))), rgb(bottom)));
        window.paint_quad(fill(Bounds::new(point(b.right() - px(1.), b.top()), size(px(1.), b.size.height)), rgb(bottom)));
    }
}

/// Painted endpoints and interactive coordinates share one measured rectangle.
pub(super) fn liquid(value: f32, colors: Palette,
    measured: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> AnyElement {
    canvas(move |bounds, _, cx| {
        let track = Bounds::new(bounds.origin + point(px(6.), (bounds.size.height - px(12.)) / 2.),
            size((bounds.size.width - px(12.)).max(px(1.)), px(12.)));
        measured(track, cx); track
    }, move |_, track, window, _| {
        let trough = Bounds::new(track.origin - point(px(2.), px(2.)), track.size + size(px(4.), px(4.)));
        window.paint_quad(fill(trough, rgb(0xd4d0c8)));
        paint_bevel(window, trough, true);
        let width = track.size.width * value.clamp(0., 1.);
        let fill_color = match colors.aero_theme { shard::theme::AeroTheme::Sky => 0x000080,
            shard::theme::AeroTheme::Ocean => 0x007e79, shard::theme::AeroTheme::Aurora => 0xb42c8b };
        let count = (width / px(8.)).ceil() as usize;
        for index in 0..count {
            let left = px(index as f32 * 8.);
            let block_width = (width - left).clamp(px(0.), px(6.));
            window.paint_quad(fill(Bounds::new(track.origin + point(left, px(1.)), size(block_width, px(10.))), rgb(fill_color)));
        }
        let thumb = Bounds::new(track.origin + point(width - px(5.), px(-3.)), size(px(10.), px(18.)));
        window.paint_quad(fill(thumb, rgb(0xc0c0c0)));
        paint_bevel(window, thumb, false);
        window.paint_quad(fill(Bounds::new(thumb.origin + point(px(4.), px(4.)), size(px(1.), px(10.))), rgb(0x808080)));
    }).size_full().into_any_element()
}

impl MusicApp {
    pub(super) fn player_caption(&self, track: &Track) -> AnyElement {
        self.track_caption(track, false).into_any_element()
    }

    pub(super) fn aero_slider(&self, id: &'static str, kind: components::SliderKind, value: f32, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let weak = cx.weak_entity();
        div().id(id).relative().h(px(20.)).w_full().min_w_0().cursor_pointer()
            .child(liquid(value, colors, move |bounds, cx| {
                let _ = weak.update(cx, |app, _| app.slider_bounds[kind.index()] = Some(bounds));
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation(); app.dragging_slider = Some(kind);
                app.change_slider(kind, event.position, cx);
            }))
            .on_scroll_wheel(cx.listener(move |app, event: &ScrollWheelEvent, _, cx| {
                if matches!(kind, components::SliderKind::Volume) {
                    let delta = event.delta.pixel_delta(px(20.)).y / px(20.);
                    if delta != 0. {
                        app.set_volume(app.preferences.volume + delta.signum() * if event.modifiers.shift { 0.001 } else { 0.01 }, cx);
                        app.save_preferences();
                    }
                    cx.stop_propagation();
                }
            })).into_any_element()
    }
}
