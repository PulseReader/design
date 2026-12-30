use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyBinding,
    MouseDownEvent, SharedString, Subscription, Window, actions, deferred, div, prelude::*, px,
    relative,
};

use super::{
    Button, Checkbox, ClosedBy, Icon, IconButton, IconName, TextInput, TextInputEvent, column,
    enter, note, row,
};
use crate::{ActiveTheme, QueryHistory, SavedQuery, toggle_term};

actions!(pulse_search, [CloseQueries]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseQueries, Some("PulseSearch"))]);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub text: SharedString,
    pub match_case: bool,
    pub regex: bool,
    pub only_matches: bool,
}

impl SearchOptions {
    pub fn query(&self) -> SavedQuery {
        SavedQuery {
            text: self.text.trim().to_string(),
            match_case: self.match_case,
            regex: self.regex,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchCount {
    #[default]
    None,
    Found(usize),
    InvalidPattern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchBarEvent {
    Changed,
    Next,
    Previous,
    HistoryChanged,
}

pub struct SearchBar {
    input: Entity<TextInput>,
    options: SearchOptions,
    matches: MatchCount,
    filters_only: bool,
    history: QueryHistory,
    menu_open: bool,
    closed_by: ClosedBy,
    leading: Vec<AnyView>,
    _input: Subscription,
}

impl EventEmitter<SearchBarEvent> for SearchBar {}

impl SearchBar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = "Search text, or filter with field=value or ms>500";
        let input = cx.new(|cx| {
            TextInput::new(hint, window, cx)
                .placeholder(hint)
                .mono()
                .bare()
        });
        let subscription = cx.subscribe(&input, |this, input, event, cx| match event {
            TextInputEvent::Changed => {
                this.options.text = input.read(cx).text().clone();
                this.menu_open = false;
                this.changed(cx);
            }
            TextInputEvent::Submitted => {
                this.remember(cx);
                cx.emit(SearchBarEvent::Next);
            }
            TextInputEvent::Blurred => this.remember(cx),
        });
        Self {
            input,
            options: SearchOptions::default(),
            matches: MatchCount::None,
            filters_only: false,
            history: QueryHistory::default(),
            menu_open: false,
            closed_by: ClosedBy::default(),
            leading: Vec::new(),
            _input: subscription,
        }
    }

    pub fn leading(mut self, view: impl Into<AnyView>) -> Self {
        self.leading.push(view.into());
        self
    }

    pub fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.input.focus_handle(cx), cx);
        self.input
            .update(cx, |input, cx| input.select_everything(window, cx));
    }

    pub fn options(&self) -> &SearchOptions {
        &self.options
    }

    pub fn history(&self) -> &QueryHistory {
        &self.history
    }

    pub fn set_history(&mut self, history: QueryHistory, cx: &mut Context<Self>) {
        self.history = history;
        cx.notify();
    }

    pub fn set_matches(&mut self, matches: MatchCount, cx: &mut Context<Self>) {
        if self.matches != matches {
            self.matches = matches;
            cx.notify();
        }
    }

    pub fn set_filters_only(&mut self, filters_only: bool, cx: &mut Context<Self>) {
        if self.filters_only != filters_only {
            self.filters_only = filters_only;
            cx.notify();
        }
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.input
            .update(cx, |input, cx| input.set_text(text.clone(), cx));
        self.options.text = text;
        self.changed(cx);
    }

    pub fn toggle_term(&mut self, field: &str, value: &str, cx: &mut Context<Self>) {
        self.set_text(toggle_term(&self.options.text, field, value), cx);
        self.remember(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(SearchBarEvent::Changed);
        cx.notify();
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        if self.matches != MatchCount::InvalidPattern {
            let query = self.options.query();
            self.edit_history(cx, |history| history.remember(query));
        }
    }

    fn edit_history(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut QueryHistory)) {
        let before = self.history.clone();
        edit(&mut self.history);
        if self.history != before {
            cx.emit(SearchBarEvent::HistoryChanged);
            cx.notify();
        }
    }

    fn run(&mut self, query: SavedQuery, cx: &mut Context<Self>) {
        self.options.match_case = query.match_case;
        self.options.regex = query.regex;
        self.menu_open = false;
        self.edit_history(cx, |history| history.remember(query.clone()));
        self.set_text(query.text, cx);
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_open {
            self.menu_open = false;
            cx.notify();
        }
    }

    fn render_box(&self, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let t = cx.theme().clone();
        let focused = self.input.read(cx).is_focused(window);
        let (summary, color) = match self.matches {
            MatchCount::None => (SharedString::default(), t.ink),
            MatchCount::Found(1) => ("1 match".into(), t.ink),
            MatchCount::Found(n) => (format!("{n} matches").into(), t.ink),
            MatchCount::InvalidPattern => ("Invalid pattern".into(), t.error),
        };
        row()
            .w_full()
            .gap(px(2.))
            .h(px(38.))
            .pl(px(12.))
            .pr(px(5.))
            .border_1()
            .border_color(if focused { t.accent } else { t.muted })
            .rounded(px(6.))
            .bg(t.ground)
            .when(focused, |this| {
                this.shadow(super::focus_ring(t.accent.opacity(0.35)))
            })
            .child(Icon::new(IconName::Search).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(8.))
                    .text_size(px(14.))
                    .child(self.input.clone()),
            )
            .child(
                IconButton::text("case", "Aa", "Match case")
                    .toggled(self.options.match_case)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.options.match_case ^= true;
                        this.changed(cx);
                    })),
            )
            .child(
                IconButton::text("regex", ".*", "Use regular expression")
                    .toggled(self.options.regex)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.options.regex ^= true;
                        this.changed(cx);
                    })),
            )
            .child(div().flex_none().w(px(1.)).h(px(18.)).mx(px(8.)).bg(t.line))
            .child(
                div()
                    .flex_none()
                    .mr(px(6.))
                    .whitespace_nowrap()
                    .text_color(color)
                    .child(summary),
            )
            .child(
                IconButton::new("previous", IconName::ChevronUp, "Previous match")
                    .plain()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SearchBarEvent::Previous))),
            )
            .child(
                IconButton::new("next", IconName::ChevronDown, "Next match")
                    .plain()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SearchBarEvent::Next))),
            )
    }

    fn render_group(&self, saved: bool, cx: &mut Context<Self>) -> gpui::Div {
        let t = cx.theme().clone();
        let items: Vec<SavedQuery> = if saved {
            self.history.saved.clone()
        } else {
            self.history.unsaved_recent().cloned().collect()
        };
        let (title, empty, key) = if saved {
            ("Saved", "Save a query to keep it here.", "saved")
        } else {
            ("Recent", "Queries you run appear here.", "recent")
        };
        let none = items.is_empty();
        column()
            .child(
                row()
                    .min_h(px(26.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(!saved && !none, |this| {
                        this.child(Button::new("clear-recent", "Clear recent").link().on_click(
                            cx.listener(|this, _, _, cx| {
                                this.edit_history(cx, QueryHistory::clear_recent)
                            }),
                        ))
                    }),
            )
            .when(none, |this| this.child(note(empty, cx).mt(px(7.))))
            .children(items.into_iter().enumerate().map(|(ix, query)| {
                let about = query.note();
                let (run, change) = (query.clone(), query.clone());
                let action = if saved { "Remove" } else { "Save" };
                row()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(
                        column()
                            .id((key, ix))
                            .role(gpui::Role::Button)
                            .aria_label(format!("Search for {}", query.text))
                            .map(|this| super::KeyboardFocus::keyboard_focus(this, &t))
                            .flex_1()
                            .min_w_0()
                            .py(px(6.))
                            .cursor_pointer()
                            .hover({
                                let band = t.band;
                                move |style| style.bg(band)
                            })
                            .child(
                                div()
                                    .font_family(t.mono_font.clone())
                                    .text_size(px(12.))
                                    .child(query.text.clone()),
                            )
                            .when(!about.is_empty(), |this| {
                                this.child(note(about, cx).text_size(px(12.)))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.run(run.clone(), cx))),
                    )
                    .child(
                        Button::new((action, ix), action)
                            .link()
                            .aria_label(format!("{action} query {}", query.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let query = change.clone();
                                this.edit_history(cx, |history| {
                                    if saved {
                                        history.unsave(&query)
                                    } else {
                                        history.save(query)
                                    }
                                })
                            })),
                    )
            }))
    }
}

impl Focusable for SearchBar {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for SearchBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let query = self.options.query();
        let saved = self.history.is_saved(&query);
        let open = self.menu_open;
        let cant_save = query.text.is_empty() || self.matches == MatchCount::InvalidPattern;
        let menu = open.then(|| {
            let groups = [self.render_group(true, cx), self.render_group(false, cx)];
            let menu = column()
                .id("queries")
                .occlude()
                .absolute()
                .top(relative(1.))
                .right_0()
                .w(px(440.))
                .max_w_full()
                .max_h(px(380.))
                .overflow_y_scroll()
                .gap(px(14.))
                .px(px(14.))
                .py(px(12.))
                .bg(t.ground)
                .border_1()
                .border_color(t.muted)
                .rounded(px(6.))
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.closed_by.press(event);
                    this.close_menu(cx);
                }))
                .children(groups);
            deferred(enter(menu, "queries-enter", px(1.), px(6.))).with_priority(1)
        });

        column()
            .key_context("PulseSearch")
            .on_action(cx.listener(|this, _: &CloseQueries, _, cx| this.close_menu(cx)))
            .relative()
            .w_full()
            .gap(px(10.))
            .text_size(px(13.))
            .child(self.render_box(window, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap_x(px(18.))
                    .gap_y(px(8.))
                    .children(self.leading.clone())
                    .child(
                        Checkbox::new("only", self.options.only_matches)
                            .label("Only matches")
                            .disabled(self.filters_only || self.options.text.trim().is_empty())
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.options.only_matches = *on;
                                this.changed(cx);
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                Button::new("save", if saved { "Saved" } else { "Save query" })
                                    .faint()
                                    .current(saved)
                                    .disabled(cant_save)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let query = this.options.query();
                                        this.edit_history(cx, |history| {
                                            if saved {
                                                history.unsave(&query)
                                            } else {
                                                history.save(query)
                                            }
                                        })
                                    })),
                            )
                            .child(
                                Button::new("recent", "Recent queries")
                                    .faint()
                                    .menu(open)
                                    .on_click(cx.listener(|this, event, _, cx| {
                                        if !this.closed_by.just_closed(event) {
                                            this.menu_open = !this.menu_open;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(menu)
    }
}
