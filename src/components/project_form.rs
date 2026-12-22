use gpui::{
    App, Context, Entity, EventEmitter, KeyBinding, SharedString, Subscription, Window, actions,
    div, prelude::*, px,
};

use super::{Button, ButtonSize, Field, TextInput, TextInputEvent, column, row};
use crate::{ActiveTheme, check_project_name};

actions!(pulse_project, [CancelForm]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CancelForm, Some("PulseProject"))]);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectFormEvent {
    Submitted(SharedString),
    Cancelled,
}

pub struct ProjectForm {
    input: Entity<TextInput>,
    others: Vec<SharedString>,
    error: Option<SharedString>,
    _input: Subscription,
}

impl EventEmitter<ProjectFormEvent> for ProjectForm {}

impl ProjectForm {
    pub fn new(others: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("Project name", window, cx));
        window.focus(&gpui::Focusable::focus_handle(&input, cx), cx);
        let subscription = cx.subscribe(&input, |this, _, event, cx| match event {
            TextInputEvent::Changed => {
                this.error = None;
                cx.notify();
            }
            TextInputEvent::Submitted => this.submit(cx),
            TextInputEvent::Blurred => {}
        });
        Self {
            input,
            others,
            error: None,
            _input: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let others = self.others.iter().map(|name| name.as_ref());
        match check_project_name(self.input.read(cx).text(), others) {
            Ok(name) => cx.emit(ProjectFormEvent::Submitted(name.into())),
            Err(error) => {
                self.error = Some(error.into());
                cx.notify();
            }
        }
    }
}

impl Render for ProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let submit = cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.submit(cx));
        let cancel =
            cx.listener(|_, _: &gpui::ClickEvent, _, cx| cx.emit(ProjectFormEvent::Cancelled));
        let frame = column()
            .key_context("PulseProject")
            .on_action(cx.listener(|_, _: &CancelForm, _, cx| cx.emit(ProjectFormEvent::Cancelled)))
            .w_full();
        let (hint, color) = match &self.error {
            Some(error) => (error.clone(), t.error),
            None => (
                "Formats and levels are set for each project.".into(),
                t.muted,
            ),
        };
        frame
            .gap(px(10.))
            .px(px(20.))
            .py(px(16.))
            .bg(t.band)
            .rounded(px(8.))
            .child(
                row()
                    .items_end()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_shrink_1()
                            .min_w(px(160.))
                            .w(px(320.))
                            .child(Field::new("Project name", self.input.clone())),
                    )
                    .child(
                        Button::new("create", "Create project")
                            .primary()
                            .size(ButtonSize::Medium)
                            .on_click(submit),
                    )
                    .child(
                        Button::new("cancel", "Cancel")
                            .cancel()
                            .size(ButtonSize::Medium)
                            .on_click(cancel),
                    ),
            )
            .child(div().text_size(px(13.)).text_color(color).child(hint))
    }
}
