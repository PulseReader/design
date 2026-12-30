use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Along, App, Axis, Bounds, DispatchPhase, ElementId, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, ScrollHandle,
    Task, Window, canvas, fill, point, prelude::*, px, size,
};

use crate::ActiveTheme;

type OnDrag = Rc<dyn Fn(f32, &mut Window, &mut App)>;

const LINGER: Duration = Duration::from_millis(900);
const FADE: Duration = Duration::from_millis(250);

#[derive(Default)]
struct State {
    grabbed: Option<Pixels>,
    hovered: bool,
    mark: Option<f64>,
    moved: Option<Instant>,
    waiting: Option<Task<()>>,
}

impl State {
    fn notice(&mut self, mark: f64, now: Instant) {
        if self.mark.replace(mark).is_some_and(|seen| seen != mark) {
            self.moved = Some(now);
        }
        if self.grabbed.is_some() || self.hovered {
            self.moved = Some(now);
        }
    }

    fn strength(&self, now: Instant) -> f32 {
        let Some(moved) = self.moved else {
            return 0.;
        };
        let fading = now.saturating_duration_since(moved).saturating_sub(LINGER);
        (1. - fading.as_secs_f32() / FADE.as_secs_f32()).max(0.)
    }

    fn resting(&self, now: Instant) -> Option<Duration> {
        if self.grabbed.is_some() || self.hovered {
            return None;
        }
        LINGER.checked_sub(now.saturating_duration_since(self.moved?))
    }
}

#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    source: Source,
    axis: Axis,
    mark: Option<f64>,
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
            mark: None,
            on_drag: None,
        }
    }

    pub fn on_drag(mut self, on_drag: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag = Some(Rc::new(on_drag));
        self
    }

    pub fn moved_by(mut self, mark: f64) -> Self {
        self.mark = Some(mark);
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id, cx, |_, _| State::default());
        let (color, track) = (cx.theme().muted, cx.theme().chrome);
        let (source, axis, on_drag) = (self.source, self.axis, self.on_drag);
        let mark = self.mark;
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
                let by_position = match &source {
                    Source::Handle(handle) => f64::from(f32::from(handle.offset().along(axis))),
                    Source::Counted { at, .. } => f64::from(*at),
                };
                let now = Instant::now();
                let (strength, resting, held) = state.update(cx, |state, _| {
                    state.notice(mark.unwrap_or(by_position), now);
                    (
                        state.strength(now),
                        state.resting(now),
                        state.grabbed.is_some(),
                    )
                });
                if let Some(rest) = resting {
                    let wake = window.spawn(cx, async move |cx| {
                        cx.background_executor().timer(rest).await;
                        cx.update(|window, _| window.refresh()).ok();
                    });
                    state.update(cx, |state, _| state.waiting = Some(wake));
                } else if strength > 0. && strength < 1. {
                    window.request_animation_frame();
                }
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
                if strength > 0. {
                    let color = color.opacity(if held { strength } else { 0.8 * strength });
                    window.paint_quad(fill(bounds, track.opacity(strength)));
                    window.paint_quad(fill(bar, color).corner_radii(px(3.)));
                }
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
                    let (state, hitbox) = (state.clone(), hitbox.clone());
                    move |_: &MouseMoveEvent, phase, window, cx| {
                        let over = hitbox.is_hovered(window);
                        if phase == DispatchPhase::Capture && over != state.read(cx).hovered {
                            state.update(cx, |state, _| {
                                state.hovered = over;
                                state.moved = Some(Instant::now());
                            });
                            window.refresh();
                        }
                    }
                });
                window.on_mouse_event({
                    let state = state.clone();
                    move |_: &MouseExitEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && state.read(cx).hovered {
                            state.update(cx, |state, _| {
                                state.hovered = false;
                                state.moved = Some(Instant::now());
                            });
                            window.refresh();
                        }
                    }
                });
                window.on_mouse_event({
                    let (state, scroll) = (state.clone(), scroll.clone());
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
                        state.update(cx, |state, _| state.grabbed = Some(grabbed));
                        scroll(event.position.along(axis), grabbed, window, cx);
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event({
                    let state = state.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture
                            && let Some(grabbed) = state.read(cx).grabbed
                        {
                            scroll(event.position.along(axis), grabbed, window, cx);
                            cx.stop_propagation();
                        }
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && state.read(cx).grabbed.is_some() {
                        state.update(cx, |state, _| state.grabbed = None);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scrollbar_shows_only_around_a_scroll() {
        let start = Instant::now();
        let mut state = State::default();

        state.notice(0., start);
        assert_eq!(state.strength(start), 0.);

        state.notice(24., start);
        assert_eq!(state.strength(start), 1.);
        assert_eq!(state.resting(start), Some(LINGER));

        state.notice(24., start + LINGER / 2);
        assert_eq!(state.strength(start + LINGER), 1.);
        assert!(state.strength(start + LINGER + FADE / 2) < 1.);
        assert_eq!(state.strength(start + LINGER + FADE), 0.);
    }

    #[test]
    fn a_scrollbar_stays_while_the_pointer_is_on_it() {
        let start = Instant::now();
        let mut state = State {
            hovered: true,
            ..State::default()
        };

        state.notice(0., start);

        assert_eq!(state.strength(start), 1.);
        assert_eq!(state.resting(start), None);
    }
}
