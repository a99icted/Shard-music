use super::*;

/// Sample actual presentation submissions without requesting animation frames.
/// Dropping this view also cancels its sampling task when the setting is off.
pub(super) struct FpsCounter {
    fps: Option<f64>,
    _timer: Task<()>,
}

impl FpsCounter {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut last_frames = window.presented_frame_count();
        let mut last_sample = Instant::now();
        let timer = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this
                    .update_in(cx, |view, window, cx| {
                        let now = Instant::now();
                        let frames = window.presented_frame_count();
                        let elapsed = now.duration_since(last_sample).as_secs_f64();
                        view.fps = Some(frames.wrapping_sub(last_frames) as f64 / elapsed);
                        last_frames = frames;
                        last_sample = now;
                        if window.is_window_active() {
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
            fps: None,
            _timer: timer,
        }
    }
}

impl Render for FpsCounter {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // No hitbox or event listeners: clicks and scrolling pass through.
        div()
            .absolute()
            .top(px(if window.is_fullscreen() { 10. } else { 40. }))
            .right(px(10.))
            .w(px(88.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .bg(rgba(0x10151ee6))
            .text_color(rgb(0xa4f5a4))
            .font_family("Consolas")
            .text_size(px(12.))
            .line_height(px(16.))
            .child(
                self.fps
                    .map_or_else(|| "FPS: —".to_owned(), |fps| format!("FPS: {fps:.0}")),
            )
    }
}
