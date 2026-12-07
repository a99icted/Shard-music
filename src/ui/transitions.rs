use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    Library(Option<i64>),
    Search,
    Settings,
    Queue,
    SettingsTab(
        settings::SettingsCategory,
        Option<settings::CustomizationCategory>,
    ),
}

/// The element ID stays fixed when the page changes. Changing an AnimationElement's
/// ID here would also replace descendant IDs and lose scroll/input state.
pub(super) struct PageTransition {
    id: &'static str,
    page: Page,
    child: Option<AnyElement>,
    fill: bool,
}

impl PageTransition {
    pub fn content(page: Page, child: impl IntoElement) -> Self {
        Self {
            id: "page-transition",
            page,
            child: Some(child.into_any_element()),
            fill: true,
        }
    }

    pub fn settings(page: Page, child: impl IntoElement) -> Self {
        Self {
            id: "settings-panel-transition",
            page,
            child: Some(child.into_any_element()),
            fill: false,
        }
    }
}

struct TransitionState {
    page: Page,
    started: Option<Instant>,
}

impl IntoElement for PageTransition {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for PageTransition {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.into())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        window.with_element_state(id.unwrap(), |state: Option<TransitionState>, window| {
            let mut state = state.unwrap_or(TransitionState {
                page: self.page,
                started: None,
            });
            if state.page != self.page {
                state.page = self.page;
                state.started = Some(Instant::now());
            }
            if !window.is_window_active() {
                state.started = None;
            }
            let t = state.started.map_or(1., |started| {
                (started.elapsed().as_secs_f32() / 0.18).min(1.)
            });
            let progress = 1. - (1. - t).powi(3);
            if t < 1. && window.is_window_active() {
                window.request_animation_frame();
            }
            let mut element = div()
                .w_full()
                .min_w_0()
                .relative()
                .top(px(6. * (1. - progress)))
                .opacity(0.35 + 0.65 * progress)
                .when(self.fill, |s| s.h_full().min_h_0().flex().justify_center())
                .when(!self.fill, |s| s.flex_shrink_0())
                .child(self.child.take().expect("transition is laid out once"))
                .into_any_element();
            let layout = element.request_layout(window, cx);
            ((layout, element), state)
        })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}
