use gpui::{
    Bounds, Context, CursorStyle, DispatchPhase, Entity, EventEmitter, FocusHandle, FontWeight,
    HitboxBehavior, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Role, SharedString, Subscription, Window, actions, anchored, canvas, deferred, div,
    hsla, linear_color_stop, linear_gradient, prelude::*, px, relative, rgb,
};

use super::{
    Button, ClosedBy, KeyboardFocus, TextInput, TextInputEvent, column, focus_ring, note, row,
};
use crate::{ActiveTheme, Hsv, parse_hex};

actions!(
    pulse_color,
    [ColorLeft, ColorRight, ColorUp, ColorDown, CloseColors]
);

pub(super) fn bind_keys(cx: &mut gpui::App) {
    let slider = Some("PulseColorSlider");
    cx.bind_keys([
        KeyBinding::new("left", ColorLeft, slider),
        KeyBinding::new("right", ColorRight, slider),
        KeyBinding::new("up", ColorUp, slider),
        KeyBinding::new("down", ColorDown, slider),
        KeyBinding::new("escape", CloseColors, Some("PulseColor")),
    ]);
}

const WIDTH: Pixels = px(240.);
const SHADES: Pixels = px(140.);
const HUES: Pixels = px(16.);
const THUMB: Pixels = px(16.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPickerEvent {
    Changed(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slider {
    Shade,
    Hue,
}

pub struct ColorPicker {
    label: SharedString,
    color: u32,
    hint: Option<SharedString>,
    hsv: Hsv,
    open: bool,
    drag: Option<Slider>,
    hex: Entity<TextInput>,
    button: FocusHandle,
    shade: FocusHandle,
    hue: FocusHandle,
    closed_by: ClosedBy,
    _hex: Subscription,
}

impl EventEmitter<ColorPickerEvent> for ColorPicker {}

impl ColorPicker {
    pub fn new(
        label: impl Into<SharedString>,
        color: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hex = cx.new(|cx| {
            TextInput::new("Color code", window, cx)
                .mono()
                .compact()
                .with_text(code(color))
        });
        let subscription =
            cx.subscribe_in(&hex, window, |this, _, event, window, cx| match event {
                TextInputEvent::Changed => {
                    if let Some(color) = parse_hex(this.hex.read(cx).text()) {
                        this.hsv = this.hsv.with(color);
                        this.change(color, cx);
                    }
                }
                TextInputEvent::Submitted => this.close(window, cx),
                TextInputEvent::Blurred => this.show_code(cx),
            });
        let stop = || cx.focus_handle().tab_index(0).tab_stop(true);
        Self {
            label: label.into(),
            color,
            hint: None,
            hsv: Hsv::from_hex(color),
            open: false,
            drag: None,
            hex,
            button: stop(),
            shade: stop(),
            hue: stop(),
            closed_by: ClosedBy::default(),
            _hex: subscription,
        }
    }

    pub fn color(&self) -> u32 {
        self.color
    }

    pub fn set_color(&mut self, color: u32, cx: &mut Context<Self>) {
        if color != self.color {
            self.color = color;
            self.hsv = self.hsv.with(color);
            self.show_code(cx);
            cx.notify();
        }
    }

    pub fn set_hint(&mut self, hint: Option<SharedString>) {
        self.hint = hint;
    }

    fn show_code(&mut self, cx: &mut Context<Self>) {
        let text = code(self.color);
        self.hex.update(cx, |hex, cx| hex.set_text(text, cx));
    }

    fn change(&mut self, color: u32, cx: &mut Context<Self>) {
        cx.notify();
        if color != self.color {
            self.color = color;
            cx.emit(ColorPickerEvent::Changed(color));
        }
    }

    fn adjust(&mut self, hsv: Hsv, cx: &mut Context<Self>) {
        self.hsv = Hsv {
            hue: hsv.hue.clamp(0., 1.),
            saturation: hsv.saturation.clamp(0., 1.),
            value: hsv.value.clamp(0., 1.),
        };
        self.change(self.hsv.hex(), cx);
        self.show_code(cx);
    }

    fn drag_to(
        &mut self,
        slider: Slider,
        at: Point<Pixels>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let x = (at.x - bounds.left()) / bounds.size.width;
        let y = (at.y - bounds.top()) / bounds.size.height;
        let hsv = match slider {
            Slider::Hue => Hsv { hue: x, ..self.hsv },
            Slider::Shade => Hsv {
                saturation: x,
                value: 1. - y,
                ..self.hsv
            },
        };
        self.adjust(hsv, cx);
    }

    fn step(&mut self, slider: Slider, x: f32, y: f32, cx: &mut Context<Self>) {
        let mut hsv = self.hsv;
        match slider {
            Slider::Hue => hsv.hue += (x + y) / 72.,
            Slider::Shade => {
                hsv.saturation += x * 0.02;
                hsv.value += y * 0.02;
            }
        }
        self.adjust(hsv, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.drag = None;
        window.focus(&self.button, cx);
        cx.notify();
    }

    fn slider(
        &self,
        slider: Slider,
        name: &'static str,
        track: gpui::Div,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.theme().clone();
        let (handle, x, y) = match slider {
            Slider::Shade => (&self.shade, self.hsv.saturation, 1. - self.hsv.value),
            Slider::Hue => (&self.hue, self.hsv.hue, 0.5),
        };
        let shown = match slider {
            Slider::Shade => rgb(self.color),
            Slider::Hue => rgb(pure(self.hsv.hue)),
        };
        let this = cx.entity();
        let focus = handle.clone();
        let input = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                window.set_cursor_style(CursorStyle::Crosshair, &hitbox);
                let press = this.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        window.focus(&focus, cx);
                        press.update(cx, |this, cx| {
                            this.drag = Some(slider);
                            this.drag_to(slider, event.position, bounds, cx);
                        });
                    }
                });
                if this.read(cx).drag != Some(slider) {
                    return;
                }
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        moved.update(cx, |this, cx| {
                            this.drag_to(slider, event.position, bounds, cx)
                        });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        this.update(cx, |this, cx| {
                            this.drag = None;
                            cx.notify();
                        });
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let ring = focus_ring(t.accent);
        div()
            .id(name)
            .role(Role::Slider)
            .aria_label(name)
            .aria_value(code(self.color))
            .key_context("PulseColorSlider")
            .track_focus(handle)
            .on_action(
                cx.listener(move |this, _: &ColorLeft, _, cx| this.step(slider, -1., 0., cx)),
            )
            .on_action(
                cx.listener(move |this, _: &ColorRight, _, cx| this.step(slider, 1., 0., cx)),
            )
            .on_action(cx.listener(move |this, _: &ColorUp, _, cx| this.step(slider, 0., 1., cx)))
            .on_action(
                cx.listener(move |this, _: &ColorDown, _, cx| this.step(slider, 0., -1., cx)),
            )
            .relative()
            .w_full()
            .h(if slider == Slider::Hue { HUES } else { SHADES })
            .rounded(px(5.))
            .focus_visible(move |style| style.shadow(ring))
            .child(track)
            .child(
                div()
                    .absolute()
                    .left(relative(x))
                    .top(relative(y))
                    .size(THUMB)
                    .ml(-THUMB / 2.)
                    .mt(-THUMB / 2.)
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(0x000000))
                    .child(
                        div()
                            .size_full()
                            .rounded_full()
                            .border_2()
                            .border_color(rgb(0xFFFFFF))
                            .bg(shown),
                    ),
            )
            .child(input)
    }

    fn render_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.theme().clone();
        let clear = |lightness| hsla(0., 0., lightness, 0.);
        let solid = |lightness| hsla(0., 0., lightness, 1.);
        let shades = div()
            .relative()
            .size_full()
            .rounded(px(5.))
            .overflow_hidden()
            .bg(rgb(pure(self.hsv.hue)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(5.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(solid(1.), 0.),
                        linear_color_stop(clear(1.), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(5.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(clear(0.), 0.),
                        linear_color_stop(solid(0.), 1.),
                    )),
            );
        let hues = row()
            .size_full()
            .rounded(px(5.))
            .overflow_hidden()
            .children((0..6).map(|ix| {
                let edge = |ix: i32| rgb(pure(ix as f32 / 6.));
                div()
                    .flex_1()
                    .h_full()
                    .when(ix == 0, |this| this.rounded_l(px(5.)))
                    .when(ix == 5, |this| this.rounded_r(px(5.)))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(edge(ix), 0.),
                        linear_color_stop(edge(ix + 1), 1.),
                    ))
            }));
        let bad =
            self.hex.read(cx).is_focused(window) && parse_hex(self.hex.read(cx).text()).is_none();

        column()
            .id("color-panel")
            .role(Role::Dialog)
            .aria_label(self.label.clone())
            .occlude()
            .mt(px(6.))
            .w(WIDTH + px(26.))
            .p(px(12.))
            .gap(px(12.))
            .bg(t.ground)
            .border_1()
            .border_color(t.muted)
            .rounded(px(8.))
            .text_size(px(13.))
            .line_height(px(18.))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.closed_by.press(event);
                this.open = false;
                this.drag = None;
                this.show_code(cx);
                cx.notify();
            }))
            .child(self.slider(Slider::Shade, "Shade", shades, cx))
            .child(self.slider(Slider::Hue, "Hue", hues, cx))
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(28.))
                            .rounded(px(5.))
                            .bg(rgb(self.color)),
                    )
                    .child(div().w(px(104.)).child(self.hex.clone()))
                    .child(div().flex_1())
                    .child(
                        Button::new("done", "Done")
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    ),
            )
            .when(bad, |this| {
                this.child(
                    div()
                        .text_color(t.error)
                        .child("Use a code such as #1D4DB8."),
                )
            })
            .children(
                self.hint
                    .clone()
                    .filter(|_| !bad)
                    .map(|text| note(text, cx)),
            )
    }
}

fn code(color: u32) -> String {
    format!("#{color:06X}")
}

fn pure(hue: f32) -> u32 {
    Hsv {
        hue,
        saturation: 1.,
        value: 1.,
    }
    .hex()
}

impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let hover = t.tint.opacity(0.6);
        let panel = self
            .open
            .then(|| self.render_panel(window, cx).into_any_element());
        div()
            .key_context("PulseColor")
            .on_action(cx.listener(|this, _: &CloseColors, window, cx| {
                if this.open {
                    this.close(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .relative()
            .flex_none()
            .child(
                row()
                    .id("other-color")
                    .role(Role::Button)
                    .aria_label(self.label.clone())
                    .aria_expanded(self.open)
                    .track_focus(&self.button)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .gap(px(8.))
                    .pl(px(3.))
                    .pr(px(10.))
                    .py(px(3.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(t.muted)
                    .bg(t.ground)
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .w(px(32.))
                            .h(px(24.))
                            .rounded(px(3.))
                            .bg(rgb(self.color)),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::NORMAL)
                            .child("Any other color"),
                    )
                    .on_click(cx.listener(|this, event, window, cx| {
                        if this.closed_by.just_closed(event) {
                            return;
                        }
                        if this.open {
                            this.close(window, cx);
                        } else {
                            this.open = true;
                            window.focus(&this.shade, cx);
                            cx.notify();
                        }
                    })),
            )
            .children(panel.map(|panel| {
                div().absolute().top(relative(1.)).left_0().child(
                    deferred(anchored().snap_to_window_with_margin(px(8.)).child(panel))
                        .with_priority(1),
                )
            }))
    }
}
