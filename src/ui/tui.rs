use super::*;

fn line(text: String, color: u32, window: &Window) -> ShapedLine {
    let len = text.len();
    window.text_system().shape_line(
        text.into(),
        px(11.),
        &[TextRun {
            len,
            font: font("Consolas"),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }],
        None,
    )
}

/// Paint and measure the same shaped line. Only the block glyphs are interactive;
/// brackets, the percentage, unused width and parent padding never enter the ratio.
pub(super) fn gauge(
    value: f32,
    color: u32,
    measured: impl 'static + FnOnce(Bounds<Pixels>, &mut App),
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            // Consolas' light shade glyph can fall back to a taller bitmap font on
            // Windows. Box drawing stays on the same monospace grid as the fill.
            let cell = line("─".into(), color, window).width.max(px(1.));
            let reserved = line("[] 100%".into(), color, window).width;
            let cells = ((bounds.size.width - reserved) / cell).floor().max(1.) as usize;
            let value = value.clamp(0., 1.);
            let filled = (value * cells as f32).round() as usize;
            let blocks = format!("{}{}", "█".repeat(filled), "─".repeat(cells - filled));
            let shaped = line(
                format!("[{blocks}] {:3}%", (value * 100.).round() as u32),
                color,
                window,
            );
            let start = shaped.x_for_index(1);
            let end = shaped.x_for_index(1 + blocks.len());
            measured(
                Bounds::new(
                    point(bounds.left() + start, bounds.top()),
                    size(end - start, bounds.size.height),
                ),
                cx,
            );
            shaped
        },
        |bounds, shaped, window, cx| {
            let _ = shaped.paint(bounds.origin, px(18.), window, cx);
        },
    )
    .w_full()
    .h(px(18.))
}

/// A passive text frame: it paints no hitbox over its interactive contents.
pub(super) fn frame(title: impl Into<String>, colors: Palette) -> impl IntoElement {
    let title = title.into();
    canvas(
        move |bounds, window, _| {
            let cell = line("─".into(), colors.border, window).width.max(px(1.));
            let columns = (bounds.size.width / cell).floor().max(2.) as usize;
            let mut title = format!("─ [ {title} ] ");
            while line(title.clone(), colors.accent, window).width > cell * (columns - 2) as f32 {
                if title.pop().is_none() {
                    break;
                }
            }
            let used = (line(title.clone(), colors.accent, window).width / cell).ceil() as usize;
            let top = line(
                format!("┌{title}{}┐", "─".repeat(columns.saturating_sub(used + 2))),
                colors.accent,
                window,
            );
            let bottom = line(
                format!("└{}┘", "─".repeat(columns - 2)),
                colors.border,
                window,
            );
            let sides = line(
                format!("│{}│", " ".repeat(columns - 2)),
                colors.border,
                window,
            );
            (top, bottom, sides)
        },
        |bounds, (top, bottom, sides), window, cx| {
            let _ = top.paint(bounds.origin, px(14.), window, cx);
            let bottom_y = (bounds.bottom() - px(14.)).max(bounds.top());
            let mut y = bounds.top() + px(7.);
            window.with_content_mask(
                Some(ContentMask {
                    bounds: Bounds::new(
                        point(bounds.left(), y),
                        size(bounds.size.width, (bottom_y + px(7.) - y).max(px(0.))),
                    ),
                    ..Default::default()
                }),
                |window| {
                    while y < bottom_y + px(7.) {
                        let _ = sides.paint(point(bounds.left(), y), px(11.), window, cx);
                        y += px(11.);
                    }
                },
            );
            let _ = bottom.paint(point(bounds.left(), bottom_y), px(14.), window, cx);
        },
    )
    .absolute()
    .inset_0()
}
