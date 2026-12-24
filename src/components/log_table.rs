use std::{ops::Range, rc::Rc};

use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, HighlightStyle, KeyBinding,
    ListHorizontalSizingBehavior, Pixels, Role, ScrollEvent, ScrollStrategy, SharedString,
    StyledText, UniformListScrollHandle, Window, actions, div, point, prelude::*, px, uniform_list,
};

use super::{ColumnEdge, Icon, IconName, LevelBadge, Scrollbar, column, measure_width, row};
use crate::{ActiveTheme, Clock, LevelSet, MINUTE, Millis, Severity, Theme};

actions!(
    pulse_log,
    [
        SelectNext,
        SelectPrevious,
        PageDown,
        PageUp,
        SelectFirst,
        SelectLast,
        Deselect
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("PulseLog");
    cx.bind_keys([
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
        KeyBinding::new("escape", Deselect, context),
    ]);
}

const ROW: Pixels = px(24.);

pub(super) fn element_key(id: u128) -> u64 {
    id as u64 ^ (id >> 64) as u64
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub id: u128,
    pub at: Millis,
    pub severity: Option<Severity>,
    pub source: SharedString,
    pub file: SharedString,
    pub message: SharedString,
    pub fields: Vec<(SharedString, SharedString)>,
    pub raw: SharedString,
}

impl LogLine {
    pub fn fields_text(&self) -> String {
        self.fields
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LogRow {
    Line(Rc<LogLine>),
    Marker(SharedString),
}

impl From<LogLine> for LogRow {
    fn from(line: LogLine) -> Self {
        Self::Line(Rc::new(line))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTableEvent {
    Selected(u128),
    Deselected,
    ColumnsResized,
    FollowStopped,
    ReachedTop,
    NearTop,
    NearBottom,
}

type Highlighter = Rc<dyn Fn(&str) -> Vec<Range<usize>>>;

pub struct LogTable {
    rows: Vec<LogRow>,
    bands: Vec<bool>,
    minute: Option<Millis>,
    selected: Option<u128>,
    held: Option<Rc<LogLine>>,
    last: Option<u128>,
    near: (bool, bool),
    columns: Option<LogColumns>,
    width: Pixels,
    full_width: Pixels,
    small_window: bool,
    following: bool,
    clock: Clock,
    highlighter: Option<Highlighter>,
    scroll: UniformListScrollHandle,
    focus_handle: FocusHandle,
}

impl EventEmitter<LogTableEvent> for LogTable {}

impl LogTable {
    pub fn new(clock: Clock, cx: &mut Context<Self>) -> Self {
        Self {
            rows: Vec::new(),
            bands: Vec::new(),
            minute: None,
            selected: None,
            held: None,
            last: None,
            near: (false, false),
            columns: None,
            width: px(0.),
            full_width: px(0.),
            small_window: false,
            following: false,
            clock,
            highlighter: None,
            scroll: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle().tab_index(0).tab_stop(true),
        }
    }

    pub fn set_clock(&mut self, clock: Clock, cx: &mut Context<Self>) {
        self.clock = clock;
        cx.notify();
    }

    pub fn set_rows(&mut self, rows: Vec<LogRow>, cx: &mut Context<Self>) {
        let anchor = self.anchor();
        self.rows.clear();
        self.bands.clear();
        self.minute = None;
        self.push(rows);
        match anchor {
            Some((id, height)) => self.place(id, height),
            None => {
                if let Some(ix) = self.selected.and_then(|id| self.position(id)) {
                    self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
                }
            }
        }
        self.settle(cx);
    }

    fn anchor(&self) -> Option<(u128, Pixels)> {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let top = -handle.offset().y;
        let height = handle.bounds().size.height;
        let first = (top / self.row_height()).max(0.) as usize;
        let count = (height / self.row_height()).ceil() as usize + 1;
        let on_screen = || {
            self.rows
                .iter()
                .enumerate()
                .skip(first)
                .take(count)
                .filter_map(|(ix, row)| match row {
                    LogRow::Line(line) => Some((line.id, self.row_height() * ix as f32 - top)),
                    LogRow::Marker(_) => None,
                })
        };
        on_screen()
            .find(|(id, _)| self.selected == Some(*id))
            .or_else(|| on_screen().next())
    }

    fn place(&self, id: u128, height: Pixels) {
        let ix = self
            .rows
            .iter()
            .position(|row| matches!(row, LogRow::Line(line) if line.id >= id))
            .unwrap_or(self.rows.len().saturating_sub(1));
        let handle = self.scroll.0.borrow().base_handle.clone();
        let room = self.row_height() * self.rows.len() as f32 - handle.bounds().size.height;
        let top = (self.row_height() * ix as f32 - height)
            .min(room)
            .max(px(0.));
        handle.set_offset(point(handle.offset().x, -top));
    }

    pub fn append(&mut self, rows: Vec<LogRow>, cx: &mut Context<Self>) {
        self.push(rows);
        self.settle(cx);
    }

    pub fn drop_first(&mut self, count: usize, cx: &mut Context<Self>) {
        let count = count.min(self.rows.len());
        if count == 0 {
            return;
        }
        self.rows.drain(..count);
        self.bands.drain(..count);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        let y = (offset.y + self.row_height() * count as f32).min(px(0.));
        handle.set_offset(point(offset.x, y));
        self.settle(cx);
    }

    pub fn drop_last(&mut self, count: usize, cx: &mut Context<Self>) {
        let keep = self.rows.len().saturating_sub(count);
        if keep == self.rows.len() {
            return;
        }
        self.rows.truncate(keep);
        self.bands.truncate(keep);
        self.minute = self.rows.iter().rev().find_map(|row| match row {
            LogRow::Line(line) => Some(line.at.div_euclid(MINUTE)),
            LogRow::Marker(_) => None,
        });
        self.near = (false, false);
        self.settle(cx);
    }

    pub fn prepend(&mut self, mut rows: Vec<LogRow>, cx: &mut Context<Self>) {
        let added = rows.len();
        rows.append(&mut self.rows);
        self.bands.clear();
        self.minute = None;
        self.push(rows);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        handle.set_offset(point(offset.x, offset.y - self.row_height() * added as f32));
        self.settle(cx);
    }

    fn push(&mut self, rows: Vec<LogRow>) {
        for row in &rows {
            let mut band = self.bands.last().copied().unwrap_or(false);
            if let LogRow::Line(line) = row {
                let minute = line.at.div_euclid(MINUTE);
                if self.minute.is_some_and(|last| last != minute) {
                    band = !band;
                }
                self.minute = Some(minute);
            }
            self.bands.push(band);
        }
        self.rows.extend(rows);
        self.near = (false, false);
    }

    fn watch_edges(&mut self, cx: &mut Context<Self>) {
        let state = self.scroll.0.borrow();
        if state.deferred_scroll_to_item.is_some() {
            return;
        }
        let handle = state.base_handle.clone();
        drop(state);
        let height = handle.bounds().size.height;
        if self.following || self.rows.is_empty() || height <= px(0.) {
            return;
        }
        let top = -handle.offset().y;
        let reach = self.row_height() * NEAR as f32;
        let below = self.row_height() * self.rows.len() as f32 - top - height;
        let near = (top < reach, below < reach);
        if near.0 && !self.near.0 {
            cx.emit(LogTableEvent::NearTop);
        }
        if near.1 && !self.near.1 {
            cx.emit(LogTableEvent::NearBottom);
        }
        self.near = near;
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        if self.following {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    pub fn rows(&self) -> &[LogRow] {
        &self.rows
    }

    pub fn set_highlighter(&mut self, f: Option<Highlighter>, cx: &mut Context<Self>) {
        self.highlighter = f;
        cx.notify();
    }

    pub fn is_following(&self) -> bool {
        self.following
    }

    pub fn set_following(&mut self, following: bool, cx: &mut Context<Self>) {
        self.following = following;
        self.settle(cx);
    }

    fn stop_following(&mut self, cx: &mut Context<Self>) {
        if self.following {
            self.following = false;
            cx.emit(LogTableEvent::FollowStopped);
        }
    }

    pub fn selected(&self) -> Option<&Rc<LogLine>> {
        let id = self.selected?;
        self.lines()
            .find(|line| line.id == id)
            .or(self.held.as_ref().filter(|line| line.id == id))
    }

    fn lines(&self) -> impl Iterator<Item = &Rc<LogLine>> {
        self.rows.iter().filter_map(|row| match row {
            LogRow::Line(line) => Some(line),
            LogRow::Marker(_) => None,
        })
    }

    fn position(&self, id: u128) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| matches!(row, LogRow::Line(line) if line.id == id))
    }

    pub fn reveal(&mut self, id: u128, cx: &mut Context<Self>) {
        if let Some(ix) = self.position(id) {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
            self.select(id, cx);
        }
    }

    fn select(&mut self, id: u128, cx: &mut Context<Self>) {
        self.stop_following(cx);
        if self.selected != Some(id) {
            let held = self.lines().find(|line| line.id == id).cloned();
            self.held = held;
            self.selected = Some(id);
            self.last = Some(id);
            cx.emit(LogTableEvent::Selected(id));
        }
        cx.notify();
    }

    pub fn deselect(&mut self, cx: &mut Context<Self>) {
        if self.selected.take().is_some() {
            cx.emit(LogTableEvent::Deselected);
            cx.notify();
        }
    }

    pub fn last_selected(&self) -> Option<u128> {
        self.selected.or(self.last)
    }

    pub fn columns(&self) -> Option<LogColumns> {
        self.columns
    }

    pub fn set_columns(&mut self, columns: Option<LogColumns>, cx: &mut Context<Self>) {
        self.columns = columns.map(|c| {
            c.with(0, c.time)
                .with(1, c.level)
                .with(2, c.source)
                .with(3, c.message)
        });
        cx.notify();
    }

    fn resize_column(
        &mut self,
        column: usize,
        width: Pixels,
        now: LogColumns,
        cx: &mut Context<Self>,
    ) {
        let start = self
            .columns
            .unwrap_or_else(|| now.with(3, now.message.min(px(240.))));
        let new = start.with(column, width);
        if self.columns == Some(new) {
            return;
        }
        self.columns = Some(new);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let over = self.content_width(new) - self.width;
        let x = if column == 3 && new.message > start.message {
            -over
        } else {
            handle.offset().x.max(-over)
        };
        handle.set_offset(point(x, handle.offset().y));
        cx.emit(LogTableEvent::ColumnsResized);
        cx.notify();
    }

    fn reset_columns(&mut self, cx: &mut Context<Self>) {
        self.columns = None;
        let handle = self.scroll.0.borrow().base_handle.clone();
        handle.set_offset(point(px(0.), handle.offset().y));
        cx.emit(LogTableEvent::ColumnsResized);
        cx.notify();
    }

    fn is_narrow(&self) -> bool {
        self.small_window && self.width > px(0.) && self.width <= NARROW
    }

    fn row_height(&self) -> Pixels {
        if self.is_narrow() { ROW * 2. } else { ROW }
    }

    pub fn set_full_width(&mut self, width: Pixels) {
        self.full_width = width;
    }

    fn content_width(&self, columns: LogColumns) -> Pixels {
        let least = if self.small_window {
            LEAST_SMALL
        } else {
            LEAST.max(self.full_width)
        };
        columns.total().max(least).max(self.width)
    }

    fn set_width(&mut self, width: Pixels, small_window: bool, cx: &mut Context<Self>) {
        let anchor = self.anchor();
        let before = self.row_height();
        self.width = width;
        self.small_window = small_window;
        if self.row_height() != before {
            if let Some((id, height)) = anchor {
                self.place(id, height);
            }
            if self.following {
                self.scroll.scroll_to_bottom();
            }
        }
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len() as isize - 1;
        let start = match self.selected.and_then(|id| self.position(id)) {
            Some(ix) => (ix as isize).saturating_add(by),
            None => match self.last.and_then(|id| self.position(id)) {
                Some(ix) => (ix as isize).saturating_add(by),
                None => {
                    (-self.scroll.0.borrow().base_handle.offset().y / self.row_height()) as isize
                }
            },
        };
        let mut ix = start.clamp(0, last.max(0));
        let direction = if by < 0 { -1 } else { 1 };
        while let Some(row) = usize::try_from(ix).ok().and_then(|ix| self.rows.get(ix)) {
            if let LogRow::Line(line) = row {
                let id = line.id;
                self.scroll
                    .scroll_to_item(ix as usize, ScrollStrategy::Nearest);
                return self.select(id, cx);
            }
            ix += direction;
        }
    }

    fn page(&self) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        ((height / self.row_height()) as isize - 1).max(1)
    }

    fn scrolled(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height()).y;
        let handle = self.scroll.0.borrow().base_handle.clone();
        let ended = -handle.offset().y >= handle.max_offset().y - px(1.);
        if delta >= px(0.) || !ended {
            cx.stop_propagation();
        }
        if delta > px(0.) {
            self.stop_following(cx);
            if self.scroll.0.borrow().base_handle.offset().y >= px(0.) {
                cx.emit(LogTableEvent::ReachedTop);
            }
            cx.notify();
        }
    }

    fn dragged(&mut self, part: f32, cx: &mut Context<Self>) {
        if part < 1. {
            self.stop_following(cx);
        }
        if part <= 0. {
            cx.emit(LogTableEvent::ReachedTop);
        }
        cx.notify();
    }

    fn render_row(
        &self,
        ix: usize,
        dated: bool,
        columns: LogColumns,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let line = match &self.rows[ix] {
            LogRow::Marker(text) => {
                return row()
                    .h(self.row_height())
                    .child(Marker::new(text.clone()))
                    .into_any_element();
            }
            LogRow::Line(line) => line.clone(),
        };
        let id = line.id;
        let selected = self.selected == Some(id);
        let (fill, hover) = if selected {
            (t.tint, t.tint)
        } else if self.bands[ix] {
            (t.band, t.tint.opacity(0.5))
        } else {
            (t.ground, t.tint.opacity(0.35))
        };
        let badge = match &line.severity {
            None => LevelBadge::unknown("Plain"),
            Some(severity) => match (cx.global::<LevelSet>().resolve(severity), severity) {
                (Some(level), _) => LevelBadge::new(level, t),
                (None, Severity::Name(name)) => LevelBadge::unknown(name.clone()),
                (None, Severity::Number(n)) => LevelBadge::unknown(n.to_string()),
            },
        };
        let time = if dated {
            self.clock.date_time(line.at)
        } else {
            self.clock.time(line.at)
        };
        let narrow = self.is_narrow();
        let message = div()
            .min_w_0()
            .truncate()
            .when(line.severity.is_none(), |this| this.pl(px(18.)))
            .child(self.styled(&line, t));
        let start = row()
            .flex_none()
            .child(
                cell(columns.time)
                    .truncate()
                    .when(line.severity.is_none(), |this| this.text_color(t.muted))
                    .child(time.clone()),
            )
            .child(
                cell(columns.level)
                    .overflow_hidden()
                    .pl(px(5.))
                    .child(row().child(badge)),
            )
            .child(
                cell(columns.source)
                    .text_color(t.muted)
                    .truncate()
                    .child(line.source.clone()),
            );
        div()
            .id(("line", element_key(id)))
            .role(Role::ListBoxOption)
            .aria_selected(selected)
            .aria_label(format!("{time} {}", line.message))
            .group("line")
            .w_full()
            .h(self.row_height())
            .pl(EDGE)
            .pr(Scrollbar::WIDTH)
            .flex()
            .bg(fill)
            .hover(move |style| style.bg(hover))
            .map(|this| {
                if narrow {
                    this.flex_col().child(start).child(message.w_full())
                } else {
                    this.items_center()
                        .min_w(columns.total())
                        .child(start)
                        .child(message.flex_1())
                }
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.select(id, cx);
            }))
            .into_any_element()
    }

    fn styled(&self, line: &LogLine, t: &Theme) -> StyledText {
        let fields = line.fields_text();
        let message = clip(&line.message, 2_000).trim_start();
        let start = message.len() + 2;
        let text = if fields.is_empty() {
            message.to_string()
        } else {
            format!("{message}  {}", clip(&fields, 1_000))
        };
        let text = text.replace(['\n', '\r', '\t'], " ");
        let quiet = HighlightStyle {
            color: Some(t.muted),
            ..Default::default()
        };
        let hit = HighlightStyle {
            color: Some(t.hit_ink),
            background_color: Some(t.hit),
            ..Default::default()
        };
        let mut spans = Vec::new();
        let mut add = |range: Range<usize>, base: Option<HighlightStyle>| {
            let mut at = range.start;
            let hits = self
                .highlighter
                .as_ref()
                .map(|f| f(&text[range.clone()]))
                .unwrap_or_default();
            for found in hits.into_iter().filter(|found| !found.is_empty()) {
                let found = range.start + found.start..range.start + found.end;
                if let Some(base) = base.filter(|_| found.start > at) {
                    spans.push((at..found.start, base));
                }
                at = found.end;
                spans.push((found, hit));
            }
            if let Some(base) = base.filter(|_| range.end > at) {
                spans.push((at..range.end, base));
            }
        };
        add(0..message.len(), None);
        if text.len() > start {
            add(start..text.len(), Some(quiet));
        }
        StyledText::new(text).with_highlights(spans)
    }
}

pub(super) fn clip(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

const LEVEL: Pixels = px(78.);
const SOURCE: Pixels = px(136.);
const EDGE: Pixels = px(14.);
const NEAR: usize = 1_000;
const NARROW: Pixels = px(760.);
const SMALL_WINDOW: Pixels = px(1000.);
const LEAST: Pixels = px(1060.);
const LEAST_SMALL: Pixels = px(620.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogColumns {
    pub time: Pixels,
    pub level: Pixels,
    pub source: Pixels,
    pub message: Pixels,
}

impl LogColumns {
    fn initial(dated: bool) -> Self {
        Self {
            time: time_width(dated),
            level: LEVEL,
            source: SOURCE,
            message: px(0.),
        }
    }

    fn total(&self) -> Pixels {
        EDGE + self.time + self.level + self.source + self.message + Scrollbar::WIDTH
    }

    fn with(mut self, column: usize, width: Pixels) -> Self {
        let (slot, least, most) = match column {
            0 => (&mut self.time, 60., 400.),
            1 => (&mut self.level, 50., 300.),
            2 => (&mut self.source, 60., 600.),
            _ => (&mut self.message, 160., 3000.),
        };
        *slot = width.max(px(least)).min(px(most)).round();
        self
    }
}

fn time_width(dated: bool) -> Pixels {
    if dated { px(172.) } else { px(92.) }
}

fn cell(width: Pixels) -> gpui::Div {
    div().flex_none().w(width).pr(px(10.)).whitespace_nowrap()
}

impl Focusable for LogTable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for LogTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_edges(cx);
        let t = cx.theme().clone();
        let dated = match (
            self.lines().next(),
            self.rows.iter().rev().find_map(|row| match row {
                LogRow::Line(line) => Some(line),
                LogRow::Marker(_) => None,
            }),
        ) {
            (Some(first), Some(last)) => {
                self.clock.day_number(first.at) != self.clock.day_number(last.at)
            }
            _ => false,
        };
        let handle = self.scroll.0.borrow().base_handle.clone();
        let narrow = self.is_narrow();
        let columns = match self.columns {
            Some(columns) if !narrow => columns,
            _ => LogColumns::initial(dated),
        };
        let drawn = LogColumns {
            message: columns.message + self.content_width(columns) - columns.total(),
            ..columns
        };
        let scrolls = !narrow && drawn.total() > self.width && self.width > px(0.);
        let this = cx.entity();
        let heading = |ix: usize, name: &'static str, width: Pixels| {
            let (resize, reset) = (this.clone(), this.clone());
            div()
                .relative()
                .flex_none()
                .h_full()
                .w(width)
                .pr(px(12.))
                .flex()
                .items_center()
                .child(div().truncate().child(name))
                .child(ColumnEdge::new(
                    ("column", ix),
                    format!("Resize {name} column"),
                    width,
                    move |width, _, cx| {
                        resize.update(cx, |this, cx| this.resize_column(ix, *width, drawn, cx))
                    },
                    move |_, cx| reset.update(cx, |this, cx| this.reset_columns(cx)),
                ))
        };
        column()
            .id("log")
            .role(Role::ListBox)
            .aria_label("Log lines")
            .key_context("PulseLog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.step(this.page(), cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.step(-this.page(), cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| {
                this.step(-(this.rows.len() as isize), cx)
            }))
            .on_action(
                cx.listener(|this, _: &SelectLast, _, cx| this.step(this.rows.len() as isize, cx)),
            )
            .on_action(cx.listener(|this, _: &Deselect, _, cx| {
                if this.selected.is_some() {
                    this.deselect(cx);
                } else {
                    cx.propagate();
                }
            }))
            .relative()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(t.ground)
            .child({
                let this = cx.entity();
                measure_width(self.width, move |width, window, cx| {
                    let small = window.viewport_size().width <= SMALL_WINDOW;
                    this.update(cx, |this, cx| this.set_width(width, small, cx))
                })
            })
            .when(!narrow, |view| {
                view.child(
                    div()
                        .flex_none()
                        .h(px(28.))
                        .w_full()
                        .overflow_hidden()
                        .bg(t.chrome)
                        .border_b_1()
                        .border_color(t.line)
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            row()
                                .h_full()
                                .ml(if scrolls { handle.offset().x } else { px(0.) })
                                .pl(EDGE)
                                .child(heading(0, "Time", drawn.time))
                                .child(heading(1, "Level", drawn.level))
                                .child(heading(2, "Source", drawn.source))
                                .child(heading(3, "Message", drawn.message)),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .font_family(t.mono_font.clone())
                    .text_size(px(12.5))
                    .line_height(ROW)
                    .on_scroll(cx.listener(Self::scrolled))
                    .child(
                        uniform_list(
                            "rows",
                            self.rows.len(),
                            cx.processor(move |this, range: Range<usize>, _, cx| {
                                let t = cx.theme().clone();
                                range
                                    .map(|ix| this.render_row(ix, dated, drawn, &t, cx))
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .with_horizontal_sizing_behavior(if scrolls {
                            ListHorizontalSizingBehavior::Unconstrained
                        } else {
                            ListHorizontalSizingBehavior::FitList
                        })
                        .track_scroll(&self.scroll)
                        .size_full(),
                    )
                    .child(Scrollbar::new("scrollbar", handle.clone()).on_drag({
                        let this = cx.entity();
                        move |part, _, cx| this.update(cx, |this, cx| this.dragged(part, cx))
                    })),
            )
            .when(scrolls, |view| {
                view.child(
                    div()
                        .relative()
                        .flex_none()
                        .h(Scrollbar::WIDTH)
                        .child(Scrollbar::new("scrollbar-x", handle).horizontal()),
                )
            })
    }
}

#[derive(IntoElement)]
pub struct Marker {
    text: SharedString,
}

impl Marker {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl gpui::RenderOnce for Marker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .w_full()
            .h(ROW)
            .px(px(14.))
            .gap(px(12.))
            .font_family(t.ui_font.clone())
            .text_size(px(13.))
            .child(div().flex_none().w(px(24.)).h(px(1.)).bg(t.muted))
            .child(
                div()
                    .flex_none()
                    .max_w(relative_most())
                    .truncate()
                    .child(self.text),
            )
            .child(div().flex_1().h(px(1.)).bg(t.muted))
    }
}

fn relative_most() -> gpui::DefiniteLength {
    gpui::relative(0.8)
}

#[derive(IntoElement)]
pub struct NoMatches {
    on_clear: super::Handler<()>,
}

impl NoMatches {
    pub fn new(on_clear: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_clear: Rc::new(on_clear),
        }
    }
}

impl gpui::RenderOnce for NoMatches {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        column()
            .size_full()
            .items_start()
            .gap(px(10.))
            .px(px(14.))
            .py(px(48.))
            .bg(t.ground)
            .child(
                row()
                    .gap(px(9.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(IconName::Search).size(px(16.)))
                    .child("No lines match these filters"),
            )
            .child(div().max_w(px(420.)).text_color(t.muted).child(
                "Widen the time range, turn a level back on, or clear everything and start again.",
            ))
            .child(
                super::Button::new("clear", "Clear filters")
                    .primary()
                    .on_click(move |_, window, cx| (self.on_clear)(&(), window, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_stay_within_their_limits() {
        let start = LogColumns::initial(false);
        assert_eq!(start.with(0, px(10.)).time, px(60.));
        assert_eq!(start.with(1, px(9_000.)).level, px(300.));
        assert_eq!(start.with(3, px(500.4)).message, px(500.));
        assert_eq!(start.with(0, px(200.)).source, start.source);
    }
}
