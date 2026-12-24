use gpui::{
    App, Bounds, Context, CursorStyle, DispatchPhase, EventEmitter, FontWeight, HitboxBehavior,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role, SharedString, Window,
    canvas, div, fill, point, prelude::*, px, relative, size,
};

use super::{Icon, IconName, KeyboardFocus, column, level_color, measure_width, row};
use crate::{ActiveTheme, Bin, Clock, ERROR_SEVERITY, LevelSet, Millis, Selection, ticks};

const LANE: Pixels = px(40.);
const BARS: Pixels = px(24.);
const GAP: Pixels = px(4.);
const NAMES: Pixels = px(118.);
const NAMES_NARROW: Pixels = px(92.);
const NARROW: Pixels = px(560.);

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineFile {
    pub label: SharedString,
    pub start: Millis,
    pub end: Millis,
    pub bins: Vec<Bin>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineLane {
    pub name: SharedString,
    pub files: Vec<TimelineFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineEvent {
    Changed(Selection),
    Folded(bool),
}

pub struct Timeline {
    lanes: Vec<TimelineLane>,
    start: Millis,
    end: Millis,
    selection: Selection,
    clock: Clock,
    drag: Option<Millis>,
    width: Pixels,
    open: bool,
}

impl EventEmitter<TimelineEvent> for Timeline {}

impl Timeline {
    pub fn new(clock: Clock) -> Self {
        Self {
            lanes: Vec::new(),
            start: 0,
            end: 1,
            selection: Selection::everything(0),
            clock,
            drag: None,
            width: px(0.),
            open: true,
        }
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        cx.notify();
    }

    pub fn set_lanes(&mut self, lanes: Vec<TimelineLane>, cx: &mut Context<Self>) {
        let files = || lanes.iter().flat_map(|lane| &lane.files);
        self.start = files().map(|f| f.start).min().unwrap_or(0);
        self.end = files()
            .map(|f| f.end)
            .max()
            .unwrap_or(0)
            .max(self.start + 1);
        self.lanes = lanes;
        cx.notify();
    }

    pub fn set_clock(&mut self, clock: Clock, cx: &mut Context<Self>) {
        self.clock = clock;
        cx.notify();
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.selection = selection;
        cx.notify();
    }

    fn part(&self, at: Millis) -> f32 {
        (((at - self.start) as f64) / ((self.end - self.start) as f64)).clamp(0., 1.) as f32
    }

    fn time_at(&self, x: Pixels, bounds: Bounds<Pixels>) -> Millis {
        let part = f64::from(((x - bounds.left()) / bounds.size.width).clamp(0., 1.));
        self.start + ((self.end - self.start) as f64 * part) as Millis
    }

    fn drag_to(&mut self, x: Pixels, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some(from) = self.drag else { return };
        let to = self.time_at(x, bounds);
        if (to - from).abs() < (self.end - self.start) / 250 {
            return;
        }
        let selection = Selection::from_drag(from, to, self.start, self.end);
        if selection != self.selection {
            self.selection = selection;
            cx.emit(TimelineEvent::Changed(selection));
            cx.notify();
        }
    }
}

impl Render for Timeline {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let error = cx
            .global::<LevelSet>()
            .iter()
            .find(|level| level.severity >= ERROR_SEVERITY)
            .map_or(t.error, |level| level_color(level, &t));
        let tallest = self
            .lanes
            .iter()
            .flat_map(|lane| &lane.files)
            .flat_map(|file| &file.bins)
            .map(|bin| bin.total)
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        let count = self.lanes.len() as f32;
        let height = LANE * count + GAP * (count - 1.).max(0.);
        let left = self.part(self.selection.from);
        let right = 1. - self.selection.to.map_or(1., |to| self.part(to));
        let most = ((f32::from(self.width) - 348.) / 110.).clamp(3., 9.) as usize;
        let this = cx.entity();

        let lanes = self.lanes.iter().map(|lane| {
            div()
                .relative()
                .w_full()
                .h(LANE)
                .children(lane.files.iter().map(|file| {
                    let (from, to) = (self.part(file.start), self.part(file.end));
                    let bins = file.bins.clone();
                    let muted = t.muted;
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(relative(from))
                        .w(relative(to - from))
                        .pr(px(4.))
                        .when(!file.enabled, |this| this.opacity(0.3))
                        .child(
                            column()
                                .size_full()
                                .overflow_hidden()
                                .border_l_2()
                                .border_color(t.muted)
                                .bg(t.ground)
                                .child(
                                    canvas(
                                        |_, _, _| (),
                                        move |bounds, _, window, _| {
                                            let step = bounds.size.width / bins.len().max(1) as f32;
                                            let mut bar = |ix: usize, n: u32, color| {
                                                if n == 0 {
                                                    return;
                                                }
                                                let tall = (bounds.size.height
                                                    * (n as f32 / tallest))
                                                    .max(px(1.5));
                                                window.paint_quad(fill(
                                                    Bounds::new(
                                                        point(
                                                            bounds.left() + step * ix as f32,
                                                            bounds.bottom() - tall,
                                                        ),
                                                        size((step * 0.76).max(px(1.)), tall),
                                                    ),
                                                    color,
                                                ));
                                            };
                                            for (ix, bin) in bins.iter().enumerate() {
                                                bar(ix, bin.total, muted);
                                                bar(ix, bin.errors, error);
                                            }
                                        },
                                    )
                                    .flex_none()
                                    .w_full()
                                    .h(BARS),
                                )
                                .child(
                                    div()
                                        .pl(px(4.))
                                        .font_family(t.mono_font.clone())
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .whitespace_nowrap()
                                        .child(file.label.clone()),
                                ),
                        )
                }))
        });

        let drag = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                let on = this.read(cx).drag.is_some();
                let start = this.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        start.update(cx, |this, cx| {
                            this.drag = Some(this.time_at(event.position.x, bounds));
                            cx.notify();
                        });
                    }
                });
                if on {
                    let (moved, done) = (this.clone(), this.clone());
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            moved.update(cx, |this, cx| this.drag_to(event.position.x, bounds, cx));
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            done.update(cx, |this, cx| {
                                this.drag_to(event.position.x, bounds, cx);
                                this.drag = None;
                                cx.notify();
                            });
                        }
                    });
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let open = self.open;
        let fold = row()
            .id("timeline-fold")
            .role(Role::Button)
            .aria_label("Timeline")
            .aria_expanded(open)
            .keyboard_focus(&t)
            .cursor_pointer()
            .w_full()
            .gap(px(8.))
            .px(px(14.))
            .py(px(5.))
            .text_size(px(13.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                this.drag = None;
                cx.emit(TimelineEvent::Folded(this.open));
                cx.notify();
            }))
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(12.)),
            )
            .child(div().font_weight(FontWeight::MEDIUM).child("Timeline"));
        let body = div()
            .flex()
            .flex_none()
            .w_full()
            .px(px(14.))
            .pt(px(4.))
            .pb(px(6.))
            .relative()
            .child({
                let this = cx.entity();
                measure_width(self.width, move |width, _, cx| {
                    this.update(cx, |this, cx| {
                        this.width = width;
                        cx.notify();
                    })
                })
            })
            .child(
                column()
                    .flex_none()
                    .w(if self.width > px(0.) && self.width <= NARROW {
                        NAMES_NARROW
                    } else {
                        NAMES
                    })
                    .gap(GAP)
                    .children(self.lanes.iter().map(|lane| {
                        row()
                            .h(LANE)
                            .pr(px(10.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(div().truncate().child(lane.name.clone()))
                    })),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("lanes")
                            .relative()
                            .w_full()
                            .h(height)
                            .cursor(CursorStyle::Crosshair)
                            .child(column().size_full().gap(GAP).children(lanes))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(relative(left))
                                    .bg(t.veil),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right_0()
                                    .w(relative(right))
                                    .bg(t.veil),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-4.))
                                    .bottom(px(-4.))
                                    .left(relative(left))
                                    .right(relative(right))
                                    .border_2()
                                    .border_color(t.accent)
                                    .rounded(px(3.)),
                            )
                            .child(drag),
                    )
                    .child(self.axis(most, cx)),
            );
        column()
            .flex_none()
            .w_full()
            .bg(t.chrome)
            .border_t_1()
            .border_b_1()
            .border_color(t.line)
            .child(fold)
            .when(open, |this| this.child(body))
    }
}

impl Timeline {
    fn axis(&self, most: usize, cx: &App) -> gpui::Div {
        let t = cx.theme();
        div()
            .relative()
            .h(px(18.))
            .mt(px(6.))
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(t.muted)
            .children(
                ticks(self.start, self.end, most, self.clock)
                    .into_iter()
                    .filter_map(|(at, text)| {
                        let part = self.part(at);
                        (part < 0.96).then(|| {
                            div()
                                .absolute()
                                .left(relative(part))
                                .whitespace_nowrap()
                                .child(text)
                        })
                    }),
            )
    }
}
