use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyBinding,
    MouseButton, Role, SharedString, Subscription, Window, actions, deferred, div, prelude::*, px,
};

use super::{
    Button, ButtonSize, Checkbox, Field, Radio, TextInput, TextInputEvent, column,
    dialog::DialogOpen, enter, row,
};
use crate::ActiveTheme;

actions!(
    pulse_feedback,
    [CloseFeedback, NextControl, PreviousControl]
);

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("PulseFeedback");
    cx.bind_keys([
        KeyBinding::new("escape", CloseFeedback, context),
        KeyBinding::new("tab", NextControl, context),
        KeyBinding::new("shift-tab", PreviousControl, context),
    ]);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedbackKind {
    #[default]
    Bug,
    Support,
}

impl FeedbackKind {
    pub const ALL: [Self; 2] = [Self::Bug, Self::Support];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Support => "support",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Bug => "Bug report",
            Self::Support => "Support request",
        }
    }

    fn choice(self) -> (&'static str, &'static str) {
        match self {
            Self::Bug => ("Report a bug", "Something doesn’t work as it should"),
            Self::Support => (
                "Ask for help",
                "A question about setup or how to do something",
            ),
        }
    }

    fn title_hint(self) -> &'static str {
        match self {
            Self::Bug => "Timeline jumps after the log rotates",
            Self::Support => "How do I follow logs behind a jump host?",
        }
    }

    fn question(self) -> &'static str {
        match self {
            Self::Bug => "What happened, and what did you expect?",
            Self::Support => "What are you trying to do?",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feedback {
    pub kind: FeedbackKind,
    pub title: SharedString,
    pub body: SharedString,
    pub include_details: bool,
}

impl Default for Feedback {
    fn default() -> Self {
        Self {
            kind: FeedbackKind::default(),
            title: SharedString::default(),
            body: SharedString::default(),
            include_details: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedbackDialogEvent {
    Submitted(Feedback),
    Cancelled(Feedback),
}

pub struct FeedbackDialog {
    repository: SharedString,
    kind: FeedbackKind,
    title: Entity<TextInput>,
    body: Entity<TextInput>,
    include_details: bool,
    error: Option<SharedString>,
    focus: FocusHandle,
    opener: Option<FocusHandle>,
    _title: Subscription,
}

impl EventEmitter<FeedbackDialogEvent> for FeedbackDialog {}

impl FeedbackDialog {
    pub fn new(
        repository: impl Into<SharedString>,
        draft: Feedback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let opener = window.focused(cx);
        cx.set_global(DialogOpen(true));
        cx.on_release(|_, cx| cx.set_global(DialogOpen(false)))
            .detach();
        let title = cx.new(|cx| {
            TextInput::new("Title", window, cx)
                .placeholder(draft.kind.title_hint())
                .with_text(draft.title)
        });
        let body = cx.new(|cx| {
            TextInput::new(draft.kind.question(), window, cx)
                .rows(5)
                .with_text(draft.body)
        });
        window.focus(&title.focus_handle(cx), cx);
        let subscription =
            cx.subscribe_in(&title, window, |this, _, event, window, cx| match event {
                TextInputEvent::Changed => {
                    this.error = None;
                    cx.notify();
                }
                TextInputEvent::Submitted => this.submit(window, cx),
                TextInputEvent::Blurred => {}
            });
        Self {
            repository: repository.into(),
            kind: draft.kind,
            title,
            body,
            include_details: draft.include_details,
            error: None,
            focus: cx.focus_handle(),
            opener,
            _title: subscription,
        }
    }

    fn feedback(&self, cx: &App) -> Feedback {
        Feedback {
            kind: self.kind,
            title: self.title.read(cx).text().clone(),
            body: self.body.read(cx).text().clone(),
            include_details: self.include_details,
        }
    }

    fn pick(&mut self, kind: FeedbackKind, cx: &mut Context<Self>) {
        self.kind = kind;
        self.title
            .update(cx, |input, cx| input.set_placeholder(kind.title_hint(), cx));
        self.body
            .update(cx, |input, cx| input.set_label(kind.question(), cx));
        cx.notify();
    }

    fn return_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.opener {
            Some(opener) => window.focus(opener, cx),
            None => window.blur(cx),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut feedback = self.feedback(cx);
        feedback.title = feedback.title.trim().to_string().into();
        if feedback.title.is_empty() {
            self.error = Some("Enter a title for the issue.".into());
            return cx.notify();
        }
        self.return_focus(window, cx);
        cx.emit(FeedbackDialogEvent::Submitted(feedback));
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.return_focus(window, cx);
        cx.emit(FeedbackDialogEvent::Cancelled(self.feedback(cx)));
    }

    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let start = window.focused(cx);
        loop {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
            let now = window.focused(cx);
            if now == start || self.focus.contains_focused(window, cx) {
                return;
            }
        }
    }
}

impl Render for FeedbackDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let kind = self.kind;
        let (hint, color) = match &self.error {
            Some(error) => (error.clone(), t.error),
            None => (
                format!(
                    "Creates a GitHub issue labelled {} in {}. Anyone who can see the repository can read it.",
                    kind.label(),
                    self.repository
                )
                .into(),
                t.muted,
            ),
        };
        let choices = FeedbackKind::ALL
            .into_iter()
            .enumerate()
            .map(|(ix, choice)| {
                let (name, about) = choice.choice();
                Radio::new(("kind", ix), name, kind == choice)
                    .note(about)
                    .strong()
                    .boxed()
                    .on_select(cx.listener(move |this, _: &(), _, cx| this.pick(choice, cx)))
            });
        let card = column()
            .id("feedback")
            .role(Role::Dialog)
            .aria_label("Help and feedback")
            .occlude()
            .w_full()
            .max_w(px(540.))
            .max_h_full()
            .overflow_y_scroll()
            .gap(px(16.))
            .px(px(24.))
            .py(px(22.))
            .bg(t.ground)
            .border_1()
            .border_color(t.line)
            .rounded(px(8.))
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Help and feedback"),
            )
            .child(
                column()
                    .gap(px(6.))
                    .child(
                        div()
                            .mb(px(2.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("What do you need?"),
                    )
                    .children(choices),
            )
            .child(Field::new("Title", self.title.clone()))
            .child(Field::new(kind.question(), self.body.clone()))
            .child(
                Checkbox::new("details", self.include_details)
                    .label("Include app version and system details")
                    .note("No log lines, hosts or file paths are sent.")
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.include_details = *on;
                        cx.notify();
                    })),
            )
            .child(div().text_size(px(13.)).text_color(color).child(hint))
            .child(
                row()
                    .flex_none()
                    .justify_end()
                    .gap(px(10.))
                    .child(
                        Button::new("cancel", "Cancel")
                            .cancel()
                            .size(ButtonSize::Medium)
                            .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))),
                    )
                    .child(
                        Button::new("send", "Create GitHub issue")
                            .primary()
                            .size(ButtonSize::Medium)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    ),
            );
        deferred(
            div()
                .id("feedback-scrim")
                .key_context("PulseFeedback")
                .track_focus(&self.focus)
                .on_action(
                    cx.listener(|this, _: &CloseFeedback, window, cx| this.dismiss(window, cx)),
                )
                .on_action(
                    cx.listener(|this, _: &NextControl, window, cx| this.step(true, window, cx)),
                )
                .on_action(
                    cx.listener(|this, _: &PreviousControl, window, cx| {
                        this.step(false, window, cx)
                    }),
                )
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .bg(t.scrim)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.dismiss(window, cx)),
                )
                .child(enter(
                    card.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                    "feedback-enter",
                    px(14.),
                    px(0.),
                )),
        )
        .with_priority(2)
    }
}
