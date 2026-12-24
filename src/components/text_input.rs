use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId,
    InspectorElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintQuad, Pixels, Point, Role, ScrollEvent, SharedString, Style, Subscription,
    TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine, actions, div, fill,
    point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use super::{Icon, IconName};
use crate::ActiveTheme;

actions!(
    pulse_input,
    [
        Backspace,
        Delete,
        DeleteWord,
        DeleteToStart,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        Home,
        End,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        SelectAll,
        Paste,
        Cut,
        Copy,
        Submit,
    ]
);

#[cfg(target_os = "macos")]
macro_rules! word {
    ($before:literal, $after:literal) => {
        concat!($before, "alt", $after)
    };
}
#[cfg(target_os = "macos")]
macro_rules! command {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! command {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! word {
    ($before:literal, $after:literal) => {
        concat!($before, "ctrl", $after)
    };
}

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("PulseInput");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new(word!("", "-backspace"), DeleteWord, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new(word!("", "-left"), WordLeft, context),
        KeyBinding::new(word!("", "-right"), WordRight, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new(word!("shift-", "-left"), SelectWordLeft, context),
        KeyBinding::new(word!("shift-", "-right"), SelectWordRight, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new(command!("a"), SelectAll, context),
        KeyBinding::new(command!("v"), Paste, context),
        KeyBinding::new(command!("c"), Copy, context),
        KeyBinding::new(command!("x"), Cut, context),
        KeyBinding::new("enter", Submit, context),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-left", Home, context),
        KeyBinding::new("cmd-right", End, context),
        KeyBinding::new("ctrl-a", Home, context),
        KeyBinding::new("ctrl-e", End, context),
        KeyBinding::new("cmd-shift-left", SelectHome, context),
        KeyBinding::new("cmd-shift-right", SelectEnd, context),
        KeyBinding::new("cmd-backspace", DeleteToStart, context),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed,
    Submitted,
    Blurred,
}

pub struct TextInput {
    focus_handle: FocusHandle,
    text: SharedString,
    placeholder: SharedString,
    label: SharedString,
    mono: bool,
    bare: bool,
    compact: bool,
    secret: bool,
    icon: Option<IconName>,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    selecting: bool,
    rows: Option<usize>,
    scroll: Point<Pixels>,
    reveal: bool,
    goal: Option<Pixels>,
    last_text: Option<TextRows>,
    last_bounds: Option<Bounds<Pixels>>,
    _blur: Subscription,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl TextInput {
    pub fn new(
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle().tab_index(0).tab_stop(true);
        let blur = cx.on_blur(&focus_handle, window, |this, _, cx| {
            this.selecting = false;
            cx.emit(TextInputEvent::Blurred);
            cx.notify();
        });
        Self {
            focus_handle,
            text: SharedString::default(),
            placeholder: SharedString::default(),
            label: label.into(),
            mono: false,
            bare: false,
            compact: false,
            secret: false,
            icon: None,
            selected: 0..0,
            reversed: false,
            marked: None,
            selecting: false,
            rows: None,
            scroll: Point::default(),
            reveal: true,
            goal: None,
            last_text: None,
            last_bounds: None,
            _blur: blur,
        }
    }

    pub fn with_text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = self.clean(&text.into());
        self.selected = self.text.len()..self.text.len();
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn text(&self) -> &SharedString {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = self.clean(&text.into());
        if text == self.text {
            return;
        }
        self.text = text;
        self.selected = self.text.len()..self.text.len();
        self.reversed = false;
        self.marked = None;
        self.moved();
        cx.notify();
    }

    fn clean(&self, text: &str) -> SharedString {
        if self.rows.is_some() {
            text.replace("\r\n", "\n").replace('\r', "\n").into()
        } else {
            one_line(text)
        }
    }

    fn moved(&mut self) {
        self.reveal = true;
        self.goal = None;
    }

    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        cx.notify();
    }

    pub fn set_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.label = label.into();
        cx.notify();
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        self.moved();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset;
        } else {
            self.selected.end = offset;
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        self.moved();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn before(&self, offset: usize) -> usize {
        self.text
            .grapheme_indices(true)
            .rev()
            .find_map(|(ix, _)| (ix < offset).then_some(ix))
            .unwrap_or(0)
    }

    fn after(&self, offset: usize) -> usize {
        self.text
            .grapheme_indices(true)
            .find_map(|(ix, _)| (ix > offset).then_some(ix))
            .unwrap_or(self.text.len())
    }

    fn word_before(&self, offset: usize) -> usize {
        self.text
            .unicode_word_indices()
            .rev()
            .find_map(|(ix, _)| (ix < offset).then_some(ix))
            .unwrap_or(0)
    }

    fn word_after(&self, offset: usize) -> usize {
        self.text
            .unicode_word_indices()
            .map(|(ix, word)| ix + word.len())
            .find(|end| *end > offset)
            .unwrap_or(self.text.len())
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() {
            self.before(self.cursor())
        } else {
            self.selected.start
        };
        self.move_to(to, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() {
            self.after(self.cursor())
        } else {
            self.selected.end
        };
        self.move_to(to, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_before(self.cursor()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_after(self.cursor()), window, cx);
    }

    fn row_ends(&self) -> (usize, usize) {
        match self.shown_rows().filter(|_| self.rows.is_some()) {
            Some(rows) => {
                let row = rows.row_of(self.cursor());
                (rows.rows[row].range.start, rows.last_in(row))
            }
            None => (0, self.text.len()),
        }
    }

    fn row_away(&self, by: isize) -> (usize, Option<Pixels>) {
        let edge = if by < 0 { 0 } else { self.text.len() };
        let Some(rows) = self.shown_rows().filter(|_| self.rows.is_some()) else {
            return (edge, None);
        };
        let row = rows.row_of(self.cursor());
        let x = self.goal.unwrap_or_else(|| rows.x_of(row, self.cursor()));
        match row.checked_add_signed(by) {
            Some(next) if next < rows.rows.len() => (rows.index_in(next, x), Some(x)),
            _ => (edge, None),
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        let (to, goal) = self.row_away(-1);
        self.move_to(to, window, cx);
        self.goal = goal;
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        let (to, goal) = self.row_away(1);
        self.move_to(to, window, cx);
        self.goal = goal;
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        let (to, goal) = self.row_away(-1);
        self.select_to(to, window, cx);
        self.goal = goal;
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        let (to, goal) = self.row_away(1);
        self.select_to(to, window, cx);
        self.goal = goal;
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row_ends().0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row_ends().1, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.before(self.cursor()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.after(self.cursor()), window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.word_before(self.cursor()), window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.word_after(self.cursor()), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.row_ends().0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.row_ends().1, window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select_everything(window, cx);
    }

    pub(crate) fn select_everything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.text.len(), window, cx);
    }

    fn delete_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            if offset == self.cursor() {
                return;
            }
            self.select_to(offset, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.before(self.cursor()), window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.after(self.cursor()), window, cx);
    }

    fn delete_word(&mut self, _: &DeleteWord, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.word_before(self.cursor()), window, cx);
    }

    fn delete_to_start(&mut self, _: &DeleteToStart, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.row_ends().0, window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = self.clean(&text);
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() && !self.secret {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.text[self.selected.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() && !self.secret {
            self.copy(&Copy, window, cx);
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_some() {
            self.replace_text_in_range(None, "\n", window, cx);
        } else {
            cx.emit(TextInputEvent::Submitted);
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(rows), Some(bounds)) = (&self.last_text, &self.last_bounds) else {
            return;
        };
        let most = (rows.height() - bounds.size.height).max(px(0.));
        let by = event.delta.pixel_delta(window.line_height()).y;
        let to = (self.scroll.y - by).max(px(0.)).min(most);
        if to != self.scroll.y {
            self.scroll.y = to;
            self.reveal = false;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.selecting = true;
        let at = self.index_at(event.position);
        match event.click_count {
            2 => {
                let word = self
                    .text
                    .unicode_word_indices()
                    .map(|(ix, word)| ix..ix + word.len())
                    .find(|word| word.contains(&at) || word.end == at)
                    .unwrap_or(at..at);
                self.move_to(word.start, window, cx);
                self.select_to(word.end, window, cx);
            }
            n if n > 2 => self.select_all(&SelectAll, window, cx),
            _ if event.modifiers.shift => self.select_to(at, window, cx),
            _ => self.move_to(at, window, cx),
        }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && event.dragging() {
            self.select_to(self.index_at(event.position), window, cx);
        }
    }

    fn shown_rows(&self) -> Option<&TextRows> {
        self.last_text
            .as_ref()
            .filter(|rows| rows.text == self.text)
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        match (&self.last_bounds, self.shown_rows()) {
            (Some(bounds), Some(rows)) => rows.index_at(position - bounds.origin + self.scroll),
            _ => 0,
        }
    }

    fn bytes_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let find = |target: usize| {
            let mut count = 0;
            for (ix, c) in self.text.char_indices() {
                if count >= target {
                    return ix;
                }
                count += c.len_utf16();
            }
            self.text.len()
        };
        find(range.start)..find(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let count = |to: usize| self.text[..to].encode_utf16().count();
        count(range.start)..count(range.end)
    }

    fn replace(&mut self, range: Range<usize>, new: &str) {
        self.text = format!(
            "{}{new}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        )
        .into();
        self.selected = range.start + new.len()..range.start + new.len();
        self.reversed = false;
        self.moved();
    }

    fn target(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| self.bytes_from_utf16(&range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selected.clone())
    }
}

fn one_line(text: &str) -> SharedString {
    text.trim_end_matches(['\r', '\n'])
        .replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .into()
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes_from_utf16(&range);
        actual.replace(self.range_to_utf16(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = self.bytes_from_utf16(&range);
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.target(range);
        self.replace(range, new);
        self.marked = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.target(range);
        let start = range.start;
        self.replace(range, new);
        self.marked = (!new.is_empty()).then(|| start..start + new.len());
        if let Some(selected) = selected {
            let base = self.text[..start].encode_utf16().count();
            let length = new.encode_utf16().count();
            self.selected = self.bytes_from_utf16(
                &(base + selected.start.min(length)..base + selected.end.min(length)),
            );
        }
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.bytes_from_utf16(&range);
        let rows = self.shown_rows()?;
        let row = rows.row_of(range.start);
        let origin = bounds.origin - self.scroll;
        let end = range.end.min(rows.rows[row].range.end);
        Some(Bounds::from_corners(
            origin + point(rows.x_of(row, range.start), rows.line_height * row as f32),
            origin + point(rows.x_of(row, end), rows.line_height * (row + 1) as f32),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.shown_rows()?;
        let ix = self.index_at(at);
        Some(self.text[..ix].encode_utf16().count())
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let focused = self.focus_handle.is_focused(window);
        div()
            .id("input")
            .role(if self.rows.is_some() {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .aria_label(self.label.clone())
            .when(!self.secret, |this| this.aria_value(self.text.clone()))
            .aria_placeholder(self.placeholder.clone())
            .key_context("PulseInput")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word))
            .on_action(cx.listener(Self::delete_to_start))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .when(self.rows.is_some(), |this| {
                this.on_scroll(cx.listener(Self::wheel))
            })
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .text_color(t.ink)
            .when(self.mono, |this| this.font_family(t.mono_font.clone()))
            .when(!self.bare, |this| {
                this.px(px(10.))
                    .py(if self.compact { px(4.) } else { px(7.) })
                    .border_1()
                    .border_color(match (focused, self.compact) {
                        (true, _) => t.accent,
                        (false, true) => t.line,
                        (false, false) => t.muted,
                    })
                    .rounded(px(5.))
                    .bg(t.ground)
                    .when(focused, |this| {
                        this.shadow(super::focus_ring(t.accent.opacity(0.35)))
                    })
            })
            .flex()
            .items_center()
            .gap(px(9.))
            .children(self.icon.map(|name| Icon::new(name).color(t.muted)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(TextLine { input: cx.entity() }),
            )
    }
}

struct TextLine {
    input: Entity<TextInput>,
}

struct TextRow {
    range: Range<usize>,
    line: usize,
    x: Pixels,
}

#[derive(Default)]
struct TextRows {
    text: SharedString,
    lines: Vec<(usize, WrappedLine)>,
    rows: Vec<TextRow>,
    line_height: Pixels,
    masked: bool,
}

const MASK: char = '\u{2022}';

fn masked_index(text: &str, offset: usize) -> usize {
    text[..offset].chars().count() * MASK.len_utf8()
}

fn unmasked_index(text: &str, offset: usize) -> usize {
    text.char_indices()
        .nth(offset / MASK.len_utf8())
        .map_or(text.len(), |(ix, _)| ix)
}

impl TextRows {
    fn new(text: SharedString, shaped: Vec<WrappedLine>, line_height: Pixels) -> Self {
        let mut lines = Vec::new();
        let mut rows = Vec::new();
        let mut start = 0;
        for (ix, line) in shaped.into_iter().enumerate() {
            let (mut from, mut x) = (0, px(0.));
            for wrap in line.wrap_boundaries() {
                let glyph = &line.runs()[wrap.run_ix].glyphs[wrap.glyph_ix];
                rows.push(TextRow {
                    range: start + from..start + glyph.index,
                    line: ix,
                    x,
                });
                (from, x) = (glyph.index, glyph.position.x);
            }
            let length = line.len();
            rows.push(TextRow {
                range: start + from..start + length,
                line: ix,
                x,
            });
            lines.push((start, line));
            start += length + 1;
        }
        Self {
            text,
            lines,
            rows,
            line_height,
            masked: false,
        }
    }

    fn mask(mut self, text: SharedString) -> Self {
        if let Some(row) = self.rows.first_mut() {
            row.range = 0..text.len();
        }
        self.text = text;
        self.masked = true;
        self
    }

    fn height(&self) -> Pixels {
        self.line_height * self.rows.len() as f32
    }

    fn width(&self) -> Pixels {
        self.lines
            .iter()
            .map(|(_, line)| line.width())
            .fold(px(0.), Pixels::max)
    }

    fn row_of(&self, offset: usize) -> usize {
        self.rows
            .partition_point(|row| row.range.start <= offset)
            .saturating_sub(1)
    }

    fn x_of(&self, row: usize, offset: usize) -> Pixels {
        let row = &self.rows[row];
        let (start, line) = &self.lines[row.line];
        let offset = if self.masked {
            masked_index(&self.text, offset)
        } else {
            offset
        };
        line.unwrapped_layout.x_for_index(offset - start) - row.x
    }

    fn last_in(&self, row: usize) -> usize {
        let range = &self.rows[row].range;
        let wraps = self
            .rows
            .get(row + 1)
            .is_some_and(|next| next.range.start == range.end);
        if !wraps {
            return range.end;
        }
        self.text[range.clone()]
            .grapheme_indices(true)
            .next_back()
            .map_or(range.end, |(ix, _)| range.start + ix)
    }

    fn index_in(&self, row: usize, x: Pixels) -> usize {
        let last = self.last_in(row);
        let row = &self.rows[row];
        let (start, line) = &self.lines[row.line];
        let found = start + line.unwrapped_layout.closest_index_for_x(x + row.x);
        let found = if self.masked {
            unmasked_index(&self.text, found)
        } else {
            found
        };
        found.max(row.range.start).min(last)
    }

    fn index_at(&self, at: Point<Pixels>) -> usize {
        let row = (at.y / self.line_height).max(0.) as usize;
        self.index_in(row.min(self.rows.len() - 1), at.x)
    }
}

struct TextLinePaint {
    rows: TextRows,
    scroll: Point<Pixels>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl Element for TextLine {
    type RequestLayoutState = ();
    type PrepaintState = TextLinePaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let rows = self.input.read(cx).rows.unwrap_or(1);
        style.size.height = (window.line_height() * rows as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> TextLinePaint {
        let t = cx.theme().clone();
        let input = self.input.read(cx);
        let style = window.text_style();
        let empty = input.text.is_empty();
        let masked = input.secret && !empty;
        let text: SharedString = if empty {
            input.placeholder.clone()
        } else if masked {
            std::iter::repeat_n(MASK, input.text.chars().count())
                .collect::<String>()
                .into()
        } else {
            input.text.clone()
        };
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color: if empty { t.muted } else { style.color },
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs: Vec<TextRun> = match input.marked.as_ref().filter(|_| !empty && !masked) {
            Some(marked) => [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            None => vec![run],
        };
        let caret = px(2.);
        let line_height = window.line_height();
        let wraps = input.rows.is_some();
        let shaped = window
            .text_system()
            .shape_text(
                text.clone(),
                style.font_size.to_pixels(window.rem_size()),
                &runs,
                wraps.then(|| bounds.size.width - caret),
                None,
            )
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        let shaped = if shaped.is_empty() {
            vec![WrappedLine::default()]
        } else {
            shaped
        };
        let rows = TextRows::new(text, shaped, line_height);
        let rows = if masked {
            rows.mask(input.text.clone())
        } else {
            rows
        };

        let at = if empty { 0 } else { input.cursor() };
        let row = rows.row_of(at);
        let caret_at = point(rows.x_of(row, at), line_height * row as f32);
        let width = if empty || wraps {
            px(0.)
        } else {
            rows.width() + caret
        };
        let mut scroll = point(
            input.scroll.x.min(width - bounds.size.width).max(px(0.)),
            input
                .scroll
                .y
                .min(rows.height() - bounds.size.height)
                .max(px(0.)),
        );
        if input.is_focused(window) && (input.reveal || !wraps) {
            if !wraps {
                scroll.x = scroll
                    .x
                    .min(caret_at.x)
                    .max(caret_at.x + caret - bounds.size.width);
            }
            scroll.y = scroll
                .y
                .min(caret_at.y)
                .max(caret_at.y + line_height - bounds.size.height);
        }
        let origin = bounds.origin - scroll;
        let selection: Vec<_> = if empty || input.selected.is_empty() {
            Vec::new()
        } else {
            let picked = &input.selected;
            (rows.row_of(picked.start)..=rows.row_of(picked.end))
                .map(|ix| {
                    let range = &rows.rows[ix].range;
                    let from = rows.x_of(ix, picked.start.max(range.start));
                    let to = rows.x_of(ix, picked.end.min(range.end));
                    let past_end = picked.end > range.end && to == from;
                    let to = if past_end { to + px(5.) } else { to };
                    fill(
                        Bounds::from_corners(
                            origin + point(from, line_height * ix as f32),
                            origin + point(to, line_height * (ix + 1) as f32),
                        ),
                        t.accent.opacity(0.28),
                    )
                })
                .collect()
        };
        let cursor = selection.is_empty().then(|| {
            fill(
                Bounds::new(
                    origin + caret_at + point(px(0.), px(1.)),
                    size(caret, line_height - px(2.)),
                ),
                t.accent,
            )
        });
        TextLinePaint {
            rows,
            scroll,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut TextLinePaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let focused = focus.is_focused(window);
        let mask = ContentMask { bounds };
        window.with_content_mask(Some(mask), |window| {
            if focused {
                for selection in state.selection.drain(..) {
                    window.paint_quad(selection);
                }
            }
            let line_height = state.rows.line_height;
            let mut origin = bounds.origin - state.scroll;
            for (_, line) in &state.rows.lines {
                let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
                origin.y += line.size(line_height).height;
            }
            if let Some(cursor) = state.cursor.take().filter(|_| focused) {
                window.paint_quad(cursor);
            }
        });
        let (rows, scroll) = (std::mem::take(&mut state.rows), state.scroll);
        self.input.update(cx, |input, _| {
            input.last_text = Some(rows);
            input.last_bounds = Some(bounds);
            input.scroll = scroll;
        });
    }
}
