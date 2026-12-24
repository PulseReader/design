use std::rc::Rc;

use gpui::{
    Along, App, Axis, Bounds, DispatchPhase, ElementId, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, ScrollHandle, Window, canvas,
    fill, point, prelude::*, px, size,
};

use crate::ActiveTheme;

type OnDrag = Rc<dyn Fn(f32, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    source: Source,
    axis: Axis,
    on_drag: Option<OnDrag>,
}

#[derive(Clone)]
enum Source {
    Handle(ScrollHandle),
    Counted { at: f32, shown: f32 },
}

impl Scrollbar {
    pub const WIDTH: Pixels = px(12.);

    pub fn new(id: impl Into<ElementId>, handle: ScrollHandle) -> Self {
        Self::from(id, Source::Handle(handle))
    }

    pub fn counted(id: impl Into<ElementId>, at: f32, shown: f32) -> Self {
        Self::from(id, Source::Counted { at, shown })
    }

    fn from(id: impl Into<ElementId>, source: Source) -> Self {
        Self {
            id: id.into(),
            source,
            axis: Axis::Vertical,
            on_drag: None,
        }
    }

    pub fn on_drag(mut self, on_drag: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag = Some(Rc::new(on_drag));
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let grab = window.use_keyed_state(self.id, cx, |_, _| None::<Pixels>);
        let (color, track) = (cx.theme().muted, cx.theme().chrome);
        let (source, axis, on_drag) = (self.source, self.axis, self.on_drag);
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                let (start, room) = (bounds.origin.along(axis), bounds.size.along(axis));
                let (position, shown) = match &source {
                    Source::Handle(handle) => {
                        let range = handle.max_offset().along(axis);
                        if range <= px(1.) {
                            return;
                        }
                        let position = -handle.offset().along(axis) / range;
                        (position, room / (room + range))
                    }
                    Source::Counted { at, shown } => {
                        if *shown >= 1. {
                            return;
                        }
                        (*at, *shown)
                    }
                };
                window.paint_quad(fill(bounds, track));
                let length = (room * shown).max(px(32.)).min(room);
                let travel = room - length;
                let at = start + travel * position.clamp(0., 1.);
                let (thumb, bar) = match axis {
                    Axis::Vertical => (
                        Bounds::new(point(bounds.left(), at), size(bounds.size.width, length)),
                        Bounds::new(
                            point(bounds.left() + px(3.), at + px(2.)),
                            size(px(6.), length - px(4.)),
                        ),
                    ),
                    Axis::Horizontal => (
                        Bounds::new(point(at, bounds.top()), size(length, bounds.size.height)),
                        Bounds::new(
                            point(at + px(2.), bounds.top() + px(3.)),
                            size(length - px(4.), px(6.)),
                        ),
                    ),
                };
                let held = grab.read(cx).is_some();
                window.paint_quad(
                    fill(bar, if held { color } else { color.opacity(0.8) }).corner_radii(px(3.)),
                );
                let scroll = {
                    let source = source.clone();
                    move |to: Pixels, grabbed: Pixels, window: &mut Window, cx: &mut App| {
                        let part = ((to - grabbed - start) / travel.max(px(1.))).clamp(0., 1.);
                        if let Source::Handle(handle) = &source {
                            let range = handle.max_offset().along(axis);
                            handle.set_offset(handle.offset().apply_along(axis, |_| -range * part));
                        }
                        if let Some(on_drag) = &on_drag {
                            on_drag(part, window, cx);
                        }
                        window.refresh();
                    }
                };
                window.on_mouse_event({
                    let (grab, scroll) = (grab.clone(), scroll.clone());
                    move |event: &MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture
                            || event.button != MouseButton::Left
                            || !hitbox.is_hovered(window)
                        {
                            return;
                        }
                        let grabbed = if thumb.contains(&event.position) {
                            event.position.along(axis) - at
                        } else {
                            length / 2.
                        };
                        grab.update(cx, |grab, _| *grab = Some(grabbed));
                        scroll(event.position.along(axis), grabbed, window, cx);
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event({
                    let grab = grab.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture
                            && let Some(grabbed) = *grab.read(cx)
                        {
                            scroll(event.position.along(axis), grabbed, window, cx);
                            cx.stop_propagation();
                        }
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && grab.read(cx).is_some() {
                        grab.update(cx, |grab, _| *grab = None);
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .right_0()
        .bottom_0()
        .map(|this| match axis {
            Axis::Vertical => this.top_0().w(Self::WIDTH),
            Axis::Horizontal => this.left_0().h(Self::WIDTH),
        })
    }
}
