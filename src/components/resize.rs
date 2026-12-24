use std::rc::Rc;

use gpui::{
    App, CursorStyle, DispatchPhase, ElementId, HitboxBehavior, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, Role,
    SharedString, Window, actions, canvas, div, fill, prelude::*, px,
};

use super::{Handler, Tip, row};
use crate::ActiveTheme;

actions!(
    pulse_resize,
    [MoveLeft, MoveRight, MoveFirst, MoveLast, Reset]
);

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("PulseResize");
    cx.bind_keys([
        KeyBinding::new("left", MoveLeft, context),
        KeyBinding::new("right", MoveRight, context),
        KeyBinding::new("home", MoveFirst, context),
        KeyBinding::new("end", MoveLast, context),
        KeyBinding::new("enter", Reset, context),
    ]);
}

const STEP: Pixels = px(20.);

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy)]
struct Pull {
    from: Pixels,
    value: Pixels,
    moved: bool,
}

fn drag_area(
    id: ElementId,
    value: Pixels,
    on_move: Handler<Pixels>,
    on_double: Option<Act>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let pull = window.use_keyed_state(id, cx, |_, _| None::<Pull>);
    let held = cx.theme().accent.opacity(0.3);
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            if pull.read(cx).is_some() {
                window.paint_quad(fill(bounds, held));
                window.set_window_cursor_style(CursorStyle::ResizeColumn);
            } else {
                window.set_cursor_style(CursorStyle::ResizeColumn, &hitbox);
            }
            window.on_mouse_event({
                let pull = pull.clone();
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    cx.stop_propagation();
                    if event.click_count == 2
                        && let Some(on_double) = &on_double
                    {
                        return on_double(window, cx);
                    }
                    pull.update(cx, |pull, _| {
                        *pull = Some(Pull {
                            from: event.position.x,
                            value,
                            moved: false,
                        })
                    });
                    window.refresh();
                }
            });
            window.on_mouse_event({
                let pull = pull.clone();
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let Some(now) = *pull.read(cx) else { return };
                    let by = event.position.x - now.from;
                    if !now.moved && by.abs() < px(3.) {
                        return;
                    }
                    pull.update(cx, |pull, _| *pull = Some(Pull { moved: true, ..now }));
                    on_move(&(now.value + by), window, cx);
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && pull.read(cx).is_some() {
                    pull.update(cx, |pull, _| *pull = None);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[derive(IntoElement)]
pub struct Splitter {
    id: ElementId,
    label: SharedString,
    width: Pixels,
    least: Pixels,
    most: Pixels,
    on_right: bool,
    on_resize: Handler<Pixels>,
}

impl Splitter {
    pub const WIDTH: Pixels = px(9.);

    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        width: Pixels,
        least: Pixels,
        most: Pixels,
        on_resize: impl Fn(&Pixels, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            width,
            least,
            most: most.max(least),
            on_right: false,
            on_resize: Rc::new(on_resize),
        }
    }

    pub fn panel_on_right(mut self) -> Self {
        self.on_right = true;
        self
    }
}

impl RenderOnce for Splitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (least, most, width) = (self.least, self.most, self.width);
        let sign = if self.on_right { -1. } else { 1. };
        let resize = self.on_resize;
        let to = move |new: Pixels| {
            let resize = resize.clone();
            move |window: &mut Window, cx: &mut App| {
                resize(&new.max(least).min(most).round(), window, cx)
            }
        };
        let drag = drag_area(
            ElementId::from((self.id.clone(), "drag")),
            width * sign,
            {
                let to = to.clone();
                Rc::new(move |value: &Pixels, window, cx| to(*value * sign)(window, cx))
            },
            None,
            window,
            cx,
        );
        let (left, right) = (to(width - STEP * sign), to(width + STEP * sign));
        let (first, last) = (to(least), to(most));
        let t = cx.theme();
        let (tint, accent) = (t.tint, t.accent);
        row()
            .id(self.id)
            .role(Role::Splitter)
            .aria_label(self.label)
            .key_context("PulseResize")
            .on_action(move |_: &MoveLeft, window, cx| left(window, cx))
            .on_action(move |_: &MoveRight, window, cx| right(window, cx))
            .on_action(move |_: &MoveFirst, window, cx| first(window, cx))
            .on_action(move |_: &MoveLast, window, cx| last(window, cx))
            .tab_index(0)
            .relative()
            .flex_none()
            .justify_center()
            .w(Self::WIDTH)
            .h_full()
            .bg(t.chrome)
            .border_x_1()
            .border_color(t.line)
            .hover(move |style| style.bg(tint))
            .focus_visible(move |style| style.bg(tint).border_color(accent))
            .child(div().w(px(3.)).h(px(32.)).rounded(px(2.)).bg(t.muted))
            .child(drag)
    }
}

#[derive(IntoElement)]
pub(crate) struct ColumnEdge {
    id: ElementId,
    label: SharedString,
    width: Pixels,
    on_resize: Handler<Pixels>,
    on_reset: Act,
}

impl ColumnEdge {
    pub(crate) fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        width: Pixels,
        on_resize: impl Fn(&Pixels, &mut Window, &mut App) + 'static,
        on_reset: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            width,
            on_resize: Rc::new(on_resize),
            on_reset: Rc::new(on_reset),
        }
    }
}

impl RenderOnce for ColumnEdge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = self.width;
        let drag = drag_area(
            ElementId::from((self.id.clone(), "drag")),
            width,
            self.on_resize.clone(),
            Some(self.on_reset.clone()),
            window,
            cx,
        );
        let (narrower, wider, reset) = (self.on_resize.clone(), self.on_resize, self.on_reset);
        let t = cx.theme();
        let (tint, accent) = (t.tint, t.accent);
        div()
            .id(self.id)
            .role(Role::Splitter)
            .aria_label(self.label)
            .key_context("PulseResize")
            .on_action(move |_: &MoveLeft, window, cx| narrower(&(width - STEP), window, cx))
            .on_action(move |_: &MoveRight, window, cx| wider(&(width + STEP), window, cx))
            .on_action(move |_: &Reset, window, cx| reset(window, cx))
            .tab_index(0)
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(8.))
            .w(px(10.))
            .border_r_1()
            .border_color(t.muted)
            .hover(move |style| style.bg(tint).border_color(accent))
            .focus_visible(move |style| style.bg(tint).border_color(accent))
            .tooltip(|_, cx| Tip::view("Drag to resize, double-click to reset all columns", cx))
            .child(drag)
    }
}

pub(crate) fn measure_height(
    known: Pixels,
    f: impl FnOnce(Pixels, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let height = bounds.size.height;
            if height != known {
                window.defer(cx, move |window, cx| f(height, window, cx));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub(crate) fn measure_width(
    known: Pixels,
    f: impl FnOnce(Pixels, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let width = bounds.size.width;
            if width != known {
                window.defer(cx, move |window, cx| f(width, window, cx));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
