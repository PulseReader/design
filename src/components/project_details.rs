use gpui::{
    Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};

use super::{
    Button, ButtonSize, Field, IconName, PageTitle, TextInput, TextInputEvent, column, note, row,
};
use crate::{ActiveTheme, check_project_name, count};

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectInfo {
    pub name: SharedString,
    pub others: Vec<SharedString>,
    pub sources: usize,
    pub home: Option<SharedString>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectDetailsEvent {
    Renamed(SharedString),
    Duplicate,
    Delete,
}

pub struct ProjectDetails {
    info: ProjectInfo,
    input: Entity<TextInput>,
    status: SharedString,
    failed: bool,
    _input: Subscription,
}

impl EventEmitter<ProjectDetailsEvent> for ProjectDetails {}

impl ProjectDetails {
    pub fn new(info: ProjectInfo, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| TextInput::new("Project name", window, cx).with_text(info.name.clone()));
        let subscription = cx.subscribe(&input, |this, _, event, cx| match event {
            TextInputEvent::Changed => this.say("", cx),
            TextInputEvent::Submitted => this.rename(cx),
            TextInputEvent::Blurred => {}
        });
        Self {
            info,
            input,
            status: SharedString::default(),
            failed: false,
            _input: subscription,
        }
    }

    pub fn set_info(&mut self, info: ProjectInfo, cx: &mut Context<Self>) {
        if info == self.info {
            return;
        }
        if info.name != self.info.name {
            self.reset_name(info.name.clone(), cx);
        }
        self.info = info;
        cx.notify();
    }

    pub fn set_project(&mut self, info: ProjectInfo, cx: &mut Context<Self>) {
        self.reset_name(info.name.clone(), cx);
        self.info = info;
        self.say("", cx);
    }

    fn reset_name(&mut self, name: SharedString, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_text(name, cx));
    }

    pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = text.into();
        self.failed = false;
        cx.notify();
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let others = self.info.others.iter().map(|name| name.as_ref());
        match check_project_name(self.input.read(cx).text(), others) {
            Ok(name) => {
                let name = SharedString::from(name);
                self.reset_name(name.clone(), cx);
                self.info.name = name.clone();
                self.say("Name saved.", cx);
                cx.emit(ProjectDetailsEvent::Renamed(name));
            }
            Err(error) => {
                self.status = error.into();
                self.failed = true;
                cx.notify();
            }
        }
    }
}

impl Render for ProjectDetails {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let action = |title: &'static str, about: String, button: Option<Button>| {
            row()
                .flex_wrap()
                .gap_x(px(24.))
                .gap_y(px(10.))
                .py(px(18.))
                .border_b_1()
                .border_color(t.line)
                .child(
                    column()
                        .flex_1()
                        .min_w(px(280.))
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(note(about, cx)),
                )
                .children(button.map(|button| button.size(ButtonSize::Medium)))
        };
        let about = match self.info.sources {
            0 => "This project has no sources yet.".to_string(),
            n => format!("This project has {}.", count(n, "source")),
        };
        let delete_about = match &self.info.home {
            Some(home) => format!(
                "Moves its sources to {home}, where they use that project’s formats and levels. The log files are untouched."
            ),
            None => format!(
                "{} is the default project, so it can’t be deleted. Sources from deleted projects move here.",
                self.info.name
            ),
        };
        let duplicate = Button::new("duplicate", "Duplicate project")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ProjectDetailsEvent::Duplicate)));
        let delete = self.info.home.is_some().then(|| {
            Button::new("delete", "Delete project")
                .danger()
                .icon(IconName::Trash)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ProjectDetailsEvent::Delete)))
        });

        column()
            .w_full()
            .gap(px(24.))
            .child(PageTitle::new("Project details").about(about))
            .child(
                column()
                    .gap(px(8.))
                    .child(
                        row()
                            .items_end()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_shrink_1()
                                    .min_w(px(160.))
                                    .w(px(360.))
                                    .child(Field::new("Project name", self.input.clone())),
                            )
                            .child(
                                Button::new("rename", "Save name")
                                    .primary()
                                    .size(ButtonSize::Medium)
                                    .on_click(cx.listener(|this, _, _, cx| this.rename(cx))),
                            ),
                    )
                    .child(
                        div()
                            .min_h(px(19.))
                            .text_size(px(13.))
                            .text_color(if self.failed { t.error } else { t.muted })
                            .child(self.status.clone()),
                    ),
            )
            .child(
                column()
                    .border_t_1()
                    .border_color(t.line)
                    .child(action(
                        "Duplicate project",
                        "Makes a copy with the same sources, formats and saved levels.".into(),
                        Some(duplicate),
                    ))
                    .child(action("Delete project", delete_about, delete)),
            )
    }
}
