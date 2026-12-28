use super::*;

pub(super) const FESTIVE_COLORS: [u32; 6] =
    [0xff657c, 0xffcd63, 0x5aefd0, 0x78c8ff, 0xc89aff, 0xff94c6];

pub(super) fn local_date() -> Option<String> {
    // Use the same local calendar as listening statistics, without opening the library.
    rusqlite::Connection::open_in_memory()
        .and_then(|conn| conn.query_row("SELECT date('now','localtime')", [], |row| row.get(0)))
        .ok()
}

pub(super) fn hat_season(date: &str) -> bool {
    date.split_once('-').is_some_and(|(_, month_day)| {
        ("12-01"..="12-31").contains(&month_day) || ("01-01"..="01-30").contains(&month_day)
    })
}

pub(super) fn holiday_hat() -> Arc<RenderImage> {
    static HAT: std::sync::OnceLock<Arc<RenderImage>> = std::sync::OnceLock::new();
    HAT.get_or_init(|| {
        let tree = resvg::usvg::Tree::from_data(
            include_bytes!("../../assets/holiday-hat.svg"),
            &Default::default(),
        )
        .expect("embedded holiday hat");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(96, 80).expect("holiday hat dimensions");
        resvg::render(&tree, Default::default(), &mut pixmap.as_mut());
        let image = image::RgbaImage::from_fn(96, 80, |x, y| {
            let color = pixmap.pixel(x, y).unwrap().demultiply();
            image::Rgba([color.blue(), color.green(), color.red(), color.alpha()])
        });
        Arc::new(RenderImage::new(vec![image::Frame::new(image)]))
    })
    .clone()
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Config {
    pub garland: bool,
    pub snow: bool,
    pub refresh_inactive: bool,
    pub top: Pixels,
}

pub(super) struct Particles {
    config: Config,
    elapsed: f32,
    _timer: Task<()>,
}

impl Particles {
    pub(super) fn new(config: Config, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut last_tick = Instant::now();
        let timer = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                if this
                    .update_in(cx, |view, window, cx| {
                        let dt = last_tick.elapsed().as_secs_f32().min(0.1);
                        last_tick = Instant::now();
                        if window.is_window_active() || view.config.refresh_inactive {
                            view.elapsed += dt;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            config,
            elapsed: 0.,
            _timer: timer,
        }
    }

    pub(super) fn configure(&mut self, config: Config, cx: &mut Context<Self>) {
        if self.config != config {
            self.config = config;
            cx.notify();
        }
    }
}

impl Render for Particles {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let config = self.config;
        let elapsed = self.elapsed;
        // The paint surface has no hitbox, so drag, scroll and click targets beneath it still work.
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                window.with_content_mask(
                    Some(ContentMask {
                        bounds,
                        ..Default::default()
                    }),
                    |window| {
                        if config.snow {
                            paint_snow(bounds, elapsed, window);
                        }
                        if config.garland {
                            paint_garland(bounds, elapsed, window);
                        }
                    },
                );
            },
        )
        .absolute()
        .inset_0()
        .top(config.top)
    }
}

fn paint_dot(window: &mut Window, center: Point<Pixels>, width: f32, height: f32, color: u32) {
    let bounds = Bounds::new(
        center - point(px(width / 2.), px(height / 2.)),
        size(px(width), px(height)),
    );
    window.paint_quad(fill(bounds, rgba(color)).corner_radii(px(width / 2.)));
}

fn paint_snow(bounds: Bounds<Pixels>, elapsed: f32, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let count = ((width * height / 9600.).round() as u32).clamp(12, 150);
    for index in 0..count {
        let seed = index as f32;
        let depth = (seed * 0.618_034).fract();
        let x = width * (seed * 0.754_878).fract()
            + (elapsed * (0.55 + depth * 0.45) + seed * 1.7).sin() * (7. + depth * 12.);
        let y = ((seed * 0.438_447).fract() * height + elapsed * (19. + depth * 32.))
            .rem_euclid(height + 12.)
            - 6.;
        let center = bounds.origin + point(px(x.rem_euclid(width.max(1.))), px(y));
        let diameter = 1.5 + depth * 2.1;
        let opacity = (85. + depth * 115.) as u32;
        paint_dot(
            window,
            center,
            diameter + 1.4,
            diameter + 1.4,
            0x496c9800 | (opacity / 3),
        );
        paint_dot(window, center, diameter, diameter, 0xf2f8ff00 | opacity);
    }
}

fn paint_garland(bounds: Bounds<Pixels>, elapsed: f32, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let spans = (width / 150.).round().max(1.) as usize;
    let span = width / spans as f32;
    let mut wire = PathBuilder::stroke(px(1.));
    let at = |x, y| bounds.origin + point(px(x), px(y));
    wire.move_to(at(0., 1.));
    for i in 0..spans {
        let x = i as f32 * span;
        wire.curve_to(at(x + span, 1.), at(x + span / 2., 20.));
    }
    if let Ok(path) = wire.build() {
        window.paint_path(path, rgba(0x8d9693c0));
    }
    for i in 0..spans * 6 {
        let t = (i % 6) as f32 / 6. + 1. / 12.;
        let x = (i / 6) as f32 * span + t * span;
        let y = 1. + 38. * t * (1. - t);
        let phase = elapsed * (2.2 + (i % 5) as f32 * 0.23) + i as f32 * 1.91;
        let brightness = (phase.sin() * 0.5 + 0.5).powi(2);
        let color = FESTIVE_COLORS[(i * 5 + i / 6) % FESTIVE_COLORS.len()] << 8;
        paint_dot(
            window,
            at(x, y + 4.),
            13.,
            15.,
            color | (12. + brightness * 34.) as u32,
        );
        paint_dot(
            window,
            at(x, y + 4.),
            8.,
            10.,
            color | (20. + brightness * 45.) as u32,
        );
        paint_dot(window, at(x, y + 1.), 2., 4., 0x697872dd);
        paint_dot(
            window,
            at(x, y + 4.5),
            4.5,
            7.,
            color | (130. + brightness * 125.) as u32,
        );
        paint_dot(
            window,
            at(x - 0.5, y + 4.),
            1.5,
            3.,
            0xfff8ef00 | (65. + brightness * 140.) as u32,
        );
    }
}
