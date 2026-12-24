use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, FontWeight, KeyBinding, MouseDownEvent, Role,
    SharedString, Subscription, Window, actions, deferred, div, prelude::*, px, relative,
    transparent_black,
};

use super::{
    Button, ButtonSize, Checkbox, ClosedBy, Icon, IconButton, IconName, KeyboardFocus, TextInput,
    TextInputEvent, column, enter, focus_ring, menu_chevron, row,
};
use crate::{
    ActiveTheme, Clock, DAY, Day, HOUR, MINUTE, Millis, Month, RangeDraft, Selection, day_of_month,
    long_date,
};

actions!(
    pulse_range,
    [
        ClosePicker,
        NextDay,
        PreviousDay,
        NextWeek,
        PreviousWeek,
        PickDay
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    let days = Some("PulseCalendar");
    cx.bind_keys([
        KeyBinding::new("escape", ClosePicker, Some("PulseRange")),
        KeyBinding::new("right", NextDay, days),
        KeyBinding::new("left", PreviousDay, days),
        KeyBinding::new("down", NextWeek, days),
        KeyBinding::new("up", PreviousWeek, days),
        KeyBinding::new("enter", PickDay, days),
        KeyBinding::new("space", PickDay, days),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeRangeEvent {
    Changed(Selection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quick {
    Minutes15,
    Hour,
    Hours3,
    Hours6,
    Hours12,
    Day,
    Days3,
    Everything,
}

impl Quick {
    const ALL: [(Self, &str); 8] = [
        (Self::Minutes15, "Last 15 minutes"),
        (Self::Hour, "Last hour"),
        (Self::Hours3, "Last 3 hours"),
        (Self::Hours6, "Last 6 hours"),
        (Self::Hours12, "Last 12 hours"),
        (Self::Day, "Last 24 hours"),
        (Self::Days3, "Last 3 days"),
        (Self::Everything, "Everything loaded"),
    ];
}

struct Picker {
    draft: RangeDraft,
    month: Month,
    cursor: Day,
    bad_time: bool,
}

pub struct TimeRange {
    selection: Selection,
    start: Millis,
    now: Millis,
    clock: Clock,
    quick: Option<Quick>,
    picker: Option<Picker>,
    from_time: Entity<TextInput>,
    to_time: Entity<TextInput>,
    button: FocusHandle,
    calendar: FocusHandle,
    closed_by: ClosedBy,
    _inputs: [Subscription; 2],
}

impl EventEmitter<TimeRangeEvent> for TimeRange {}

impl TimeRange {
    pub fn new(
        start: Millis,
        now: Millis,
        clock: Clock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let from_time = cx.new(|cx| TextInput::new("Start time", window, cx).mono().compact());
        let to_time = cx.new(|cx| TextInput::new("End time", window, cx).mono().compact());
        let inputs = [&from_time, &to_time].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                TextInputEvent::Changed => this.read_times(cx),
                TextInputEvent::Submitted => this.apply(window, cx),
                TextInputEvent::Blurred => {}
            })
        });
        Self {
            selection: Selection::everything(start),
            start,
            now,
            clock,
            quick: Some(Quick::Everything),
            picker: None,
            from_time,
            to_time,
            button: cx.focus_handle().tab_index(0).tab_stop(true),
            calendar: cx.focus_handle().tab_index(0).tab_stop(true),
            closed_by: ClosedBy::default(),
            _inputs: inputs,
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn set_selection(&mut self, mut selection: Selection, cx: &mut Context<Self>) {
        if selection.from <= 0 {
            selection.from = self.start;
        }
        if self.selection != selection {
            self.selection = selection;
            self.quick = None;
            cx.notify();
        }
    }

    pub fn set_clock(&mut self, clock: Clock, cx: &mut Context<Self>) {
        self.clock = clock;
        if let Some(picker) = &mut self.picker {
            let (_, last) = picker.draft.days(self.now, clock);
            picker.month = Month::of(last);
            picker.cursor = last;
        }
        self.show_times(cx);
        cx.notify();
    }

    pub fn set_span(&mut self, start: Millis, now: Millis) {
        let whole = self.selection.from <= 0 || self.selection.from == self.start;
        if whole || self.quick == Some(Quick::Everything) {
            self.selection.from = start;
        }
        self.start = start;
        self.now = now;
    }

    fn summary(&self) -> String {
        let clock = self.clock;
        let Selection { from, to } = self.selection;
        let start = format!("{}, {}", clock.day(from), clock.time(from));
        match to {
            None => format!("{start} to now"),
            Some(to) if clock.day_number(to) == clock.day_number(from) => {
                format!("{start} to {}", clock.time(to))
            }
            Some(to) => format!("{start} to {}, {}", clock.day(to), clock.time(to)),
        }
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = RangeDraft::new(self.selection);
        let (_, last) = draft.days(self.now, self.clock);
        self.picker = Some(Picker {
            draft,
            month: Month::of(last),
            cursor: last,
            bad_time: false,
        });
        self.show_times(cx);
        window.focus(&self.calendar, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.take().is_some() {
            window.focus(&self.button, cx);
            cx.notify();
        }
    }

    fn change(&mut self, selection: Selection, quick: Option<Quick>, cx: &mut Context<Self>) {
        self.quick = quick;
        if self.selection != selection {
            self.selection = selection;
            cx.emit(TimeRangeEvent::Changed(selection));
        }
        cx.notify();
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.as_ref().filter(|picker| !picker.bad_time) else {
            return;
        };
        if let Some(selection) = picker.draft.selection(self.now) {
            self.close(window, cx);
            let quick = self.quick.filter(|_| selection == self.selection);
            self.change(selection, quick, cx);
        }
    }

    fn pick_quick(&mut self, quick: Quick, window: &mut Window, cx: &mut Context<Self>) {
        let selection = match quick {
            Quick::Minutes15 => Selection::last(15 * MINUTE, self.now),
            Quick::Hour => Selection::last(HOUR, self.now),
            Quick::Hours3 => Selection::last(3 * HOUR, self.now),
            Quick::Hours6 => Selection::last(6 * HOUR, self.now),
            Quick::Hours12 => Selection::last(12 * HOUR, self.now),
            Quick::Day => Selection::last(DAY, self.now),
            Quick::Days3 => Selection::last(3 * DAY, self.now),
            Quick::Everything => Selection::everything(self.start),
        };
        self.close(window, cx);
        self.change(selection, Some(quick), cx);
    }

    fn pick_day(&mut self, day: Day, cx: &mut Context<Self>) {
        let (now, clock) = (self.now, self.clock);
        if let Some(picker) = &mut self.picker
            && day <= clock.day_number(now)
        {
            picker.draft.pick(day, now, clock);
            picker.cursor = day;
            self.show_times(cx);
            cx.notify();
        }
    }

    fn move_cursor(&mut self, by: i64, cx: &mut Context<Self>) {
        let today = self.clock.day_number(self.now);
        if let Some(picker) = &mut self.picker {
            picker.cursor = (picker.cursor + by).min(today);
            picker.month = Month::of(picker.cursor);
            cx.notify();
        }
    }

    fn turn(&mut self, month: Month, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.picker {
            picker.month = month;
            if !month.contains(picker.cursor) {
                let first = month.grid().find(|day| month.contains(*day));
                picker.cursor = first.unwrap_or(picker.cursor);
            }
            cx.notify();
        }
    }

    fn set_live(&mut self, live: bool, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.picker {
            picker.draft.to = (!live).then_some(self.now);
            picker.draft.picking = false;
            self.show_times(cx);
            cx.notify();
        }
    }

    fn show_times(&mut self, cx: &mut Context<Self>) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        picker.bad_time = false;
        let from = self.clock.time(picker.draft.from);
        let to = self.clock.time(picker.draft.to.unwrap_or(self.now));
        self.from_time
            .update(cx, |input, cx| input.set_text(from, cx));
        self.to_time.update(cx, |input, cx| input.set_text(to, cx));
    }

    fn read_times(&mut self, cx: &mut Context<Self>) {
        let clock = self.clock;
        let read = |input: &Entity<TextInput>, near: Millis| {
            let text = input.read(cx).text();
            (!text.contains('-')).then(|| clock.parse(text, near))?
        };
        let Some(picker) = &mut self.picker else {
            return;
        };
        let from = read(&self.from_time, picker.draft.from);
        let to = picker.draft.to.map(|to| read(&self.to_time, to));
        picker.bad_time = from.is_none() || to == Some(None);
        let settle = |old: Millis, new: Millis| {
            if clock.time(old) == clock.time(new) {
                old
            } else {
                new
            }
        };
        if let Some(from) = from {
            picker.draft.from = settle(picker.draft.from, from);
        }
        if let (Some(old), Some(Some(to))) = (picker.draft.to, to) {
            picker.draft.to = Some(settle(old, to));
        }
        cx.notify();
    }

    fn render_calendar(
        &self,
        picker: &Picker,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let t = cx.theme().clone();
        let today = self.clock.day_number(self.now);
        let (first, last) = picker.draft.days(self.now, self.clock);
        let month = picker.month;
        let focused = self.calendar.is_focused(window) && window.last_input_was_keyboard();
        let days: Vec<Day> = month.grid().collect();
        let weeks: Vec<_> = days
            .chunks(7)
            .map(|week| {
                row().children(week.iter().map(|&day| {
                    let end = day == first || day == last;
                    let on = (first..=last).contains(&day);
                    let (fill, text) = if end {
                        (t.accent, t.on_accent)
                    } else if on {
                        (t.tint, t.ink)
                    } else if month.contains(day) {
                        (transparent_black(), t.ink)
                    } else {
                        (transparent_black(), t.muted)
                    };
                    let hover = if end {
                        t.accent.opacity(0.88)
                    } else {
                        t.tint.opacity(0.6)
                    };
                    div()
                        .id(("day", day as u64))
                        .role(Role::Button)
                        .aria_label(long_date(day))
                        .aria_selected(on)
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .h(px(30.))
                        .when(end || !on, |this| this.rounded(px(5.)))
                        .bg(fill)
                        .text_color(text)
                        .when(end || day == today, |this| {
                            this.font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(focused && day == picker.cursor, |this| {
                            this.rounded(px(5.)).shadow(focus_ring(if end {
                                t.ink
                            } else {
                                t.accent
                            }))
                        })
                        .child(day_of_month(day).to_string())
                        .map(|this| {
                            if day > today {
                                return this.opacity(0.45);
                            }
                            this.cursor_pointer()
                                .hover(move |style| style.bg(hover))
                                .on_click(cx.listener(move |this, _, _, cx| this.pick_day(day, cx)))
                        })
                }))
            })
            .collect();
        let at_end = month.contains(today);
        column()
            .child(
                row()
                    .mb(px(6.))
                    .child(
                        IconButton::new("previous-month", IconName::ChevronLeft, "Previous month")
                            .plain()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.turn(month.previous(), cx)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(month.name()),
                    )
                    .child(
                        div().when(at_end, |this| this.opacity(0.45)).child(
                            IconButton::new("next-month", IconName::ChevronRight, "Next month")
                                .plain()
                                .when(!at_end, |this| {
                                    this.on_click(cx.listener(move |this, _, _, cx| {
                                        this.turn(month.next(), cx)
                                    }))
                                }),
                        ),
                    ),
            )
            .child(
                row()
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(t.muted)
                    .children(
                        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                            .map(|day| div().flex_1().text_center().child(day)),
                    ),
            )
            .child(
                column()
                    .id("days")
                    .role(Role::Group)
                    .aria_label(format!("Days, on {}", long_date(picker.cursor)))
                    .key_context("PulseCalendar")
                    .track_focus(&self.calendar)
                    .on_action(cx.listener(|this, _: &NextDay, _, cx| this.move_cursor(1, cx)))
                    .on_action(cx.listener(|this, _: &PreviousDay, _, cx| this.move_cursor(-1, cx)))
                    .on_action(cx.listener(|this, _: &NextWeek, _, cx| this.move_cursor(7, cx)))
                    .on_action(
                        cx.listener(|this, _: &PreviousWeek, _, cx| this.move_cursor(-7, cx)),
                    )
                    .on_action(cx.listener(|this, _: &PickDay, _, cx| {
                        if let Some(day) = this.picker.as_ref().map(|picker| picker.cursor) {
                            this.pick_day(day, cx);
                        }
                    }))
                    .gap(px(2.))
                    .children(weeks),
            )
    }

    fn render_times(&self, picker: &Picker, cx: &mut Context<Self>) -> gpui::Div {
        let t = cx.theme().clone();
        let draft = picker.draft;
        let live = draft.to.is_none();
        let day = |at: Millis| self.clock.day(at);
        let line = |label: &'static str, day: String| {
            row()
                .gap(px(10.))
                .min_h(px(30.))
                .child(
                    div()
                        .flex_none()
                        .w(px(36.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .child(div().flex_none().w(px(56.)).child(day))
        };
        let time = |input: &Entity<TextInput>| {
            div()
                .flex_none()
                .w(px(86.))
                .text_size(px(12.))
                .child(input.clone())
        };
        let ends_early = draft.selection(self.now).is_none();
        let (hint, color): (SharedString, _) = if picker.bad_time {
            ("Use a time such as 14:05:00.".into(), t.error)
        } else if ends_early {
            ("The end must be after the start.".into(), t.error)
        } else if draft.picking {
            ("Choose the last day, or apply this one.".into(), t.muted)
        } else {
            let start = self.start;
            let text = format!(
                "Logs are loaded from {}, {}.",
                day(start),
                self.clock.time(start)
            );
            (text.into(), t.muted)
        };
        column()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(t.line)
            .child(line("From", day(draft.from)).child(time(&self.from_time)))
            .child(
                line("To", day(draft.to.unwrap_or(self.now)))
                    .when(!live, |this| this.child(time(&self.to_time)))
                    .child(
                        Checkbox::new("live", live).label("Up to now").on_change(
                            cx.listener(|this, on: &bool, _, cx| this.set_live(*on, cx)),
                        ),
                    ),
            )
            .child(div().text_size(px(12.)).text_color(color).child(hint))
    }

    fn render_panel(
        &self,
        picker: &Picker,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = cx.theme().clone();
        let cant_apply = picker.bad_time || picker.draft.selection(self.now).is_none();
        let quick: Vec<_> = Quick::ALL
            .into_iter()
            .enumerate()
            .map(|(ix, (quick, name))| {
                let on = self.quick == Some(quick);
                let hover = if on { t.tint } else { t.band };
                div()
                    .id(("quick", ix))
                    .role(Role::Button)
                    .aria_label(name)
                    .aria_selected(on)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(4.))
                    .whitespace_nowrap()
                    .when(on, |this| this.bg(t.tint))
                    .hover(move |style| style.bg(hover))
                    .child(name)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.pick_quick(quick, window, cx)),
                    )
            })
            .collect();
        let most = (window.viewport_size().height - px(170.)).max(px(320.));
        let panel = div()
            .id("range-panel")
            .occlude()
            .absolute()
            .top(relative(1.))
            .left_0()
            .w(px(500.))
            .max_h(most)
            .overflow_y_scroll()
            .flex()
            .items_start()
            .gap(px(18.))
            .p(px(14.))
            .bg(t.ground)
            .border_1()
            .border_color(t.muted)
            .rounded(px(6.))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.closed_by.press(event);
                this.picker = None;
                cx.notify();
            }))
            .child(column().flex_none().w(px(150.)).gap(px(2.)).children(quick))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(12.))
                    .child(self.render_calendar(picker, window, cx))
                    .child(self.render_times(picker, cx))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                Button::new("apply", "Apply range")
                                    .primary()
                                    .size(ButtonSize::Medium)
                                    .disabled(cant_apply)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.apply(window, cx)),
                                    ),
                            )
                            .child(
                                Button::new("cancel", "Cancel")
                                    .cancel()
                                    .size(ButtonSize::Medium)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.close(window, cx)),
                                    ),
                            ),
                    ),
            );
        enter(panel, "range-enter", px(1.), px(6.))
    }
}

impl Render for TimeRange {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let summary = self.summary();
        let (hover, press) = (t.tint.opacity(0.6), t.tint);
        let panel = self
            .picker
            .as_ref()
            .map(|picker| self.render_panel(picker, window, cx).into_any_element());
        div()
            .key_context("PulseRange")
            .on_action(cx.listener(|this, _: &ClosePicker, window, cx| {
                if this.picker.is_some() {
                    this.close(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .relative()
            .flex_none()
            .text_size(px(13.))
            .child(
                row()
                    .id("range")
                    .role(Role::Button)
                    .aria_label(format!("Time range: {summary}"))
                    .aria_expanded(self.picker.is_some())
                    .track_focus(&self.button)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .gap(px(8.))
                    .h(px(30.))
                    .px(px(10.))
                    .border_1()
                    .border_color(t.line)
                    .rounded(px(5.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(press))
                    .child(Icon::new(IconName::Calendar))
                    .child(summary)
                    .child(menu_chevron(self.picker.is_some()))
                    .on_click(cx.listener(|this, event, window, cx| {
                        if this.closed_by.just_closed(event) {
                            return;
                        }
                        if this.picker.is_some() {
                            this.close(window, cx);
                        } else {
                            this.open(window, cx);
                        }
                    })),
            )
            .children(panel.map(|panel| deferred(panel).with_priority(1)))
    }
}
