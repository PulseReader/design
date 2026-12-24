use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use super::{
    Button, Checkbox, Chip, Handler, Icon, IconButton, IconName, KeyboardFocus, column, note, row,
};
use crate::ActiveTheme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectEvent {
    Fold { open: bool },
    Settings,
    Open,
}

#[derive(IntoElement)]
pub struct ProjectHeading {
    id: SharedString,
    name: SharedString,
    status: SharedString,
    open: bool,
    settings: bool,
    can_open: bool,
    on_event: Option<Handler<ProjectEvent>>,
}

impl ProjectHeading {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        status: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status: status.into(),
            open: true,
            settings: true,
            can_open: false,
            on_event: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn settings(mut self, settings: bool) -> Self {
        self.settings = settings;
        self
    }

    pub fn can_open(mut self, can_open: bool) -> Self {
        self.can_open = can_open;
        self
    }

    pub fn on_event(mut self, f: impl Fn(&ProjectEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ProjectHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = |part: usize| ElementId::from((self.id.clone(), part));
        let send = |event: ProjectEvent| {
            let on_event = self.on_event.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_event {
                    f(&event, window, cx)
                }
            }
        };
        let open = self.open;
        let name = &self.name;
        row()
            .w_full()
            .min_h(px(40.))
            .pb(px(6.))
            .gap(px(12.))
            .border_b_1()
            .border_color(t.muted)
            .child(
                row()
                    .id(id(0))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .aria_expanded(open)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .min_w_0()
                    .gap(px(10.))
                    .py(px(4.))
                    .rounded(px(3.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(send(ProjectEvent::Fold { open: !open }))
                    .child(Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    }))
                    .child(div().truncate().child(name.clone())),
            )
            .child(
                note(self.status, cx)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.)),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(2.))
                    .text_size(px(13.))
                    .when(self.settings, |this| {
                        this.child(
                            IconButton::new(
                                id(1),
                                IconName::Settings,
                                format!("Project settings for {name}"),
                            )
                            .header()
                            .on_click(send(ProjectEvent::Settings)),
                        )
                    })
                    .when(self.can_open, |this| {
                        this.child(
                            div().ml(px(6.)).child(
                                Button::new(id(4), "Open project")
                                    .aria_label(format!("Open project {name}"))
                                    .on_click(send(ProjectEvent::Open)),
                            ),
                        )
                    }),
            )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourceEvent {
    Select(bool),
    Open,
    Connect(bool),
    Move,
    MoveTo(usize),
    Remove,
}

#[derive(IntoElement)]
pub struct SourceRow {
    id: SharedString,
    name: SharedString,
    note: SharedString,
    place: SharedString,
    status: SharedString,
    connected: bool,
    remote: bool,
    idle: bool,
    selected: bool,
    can_move: bool,
    targets: Option<Vec<SharedString>>,
    filters: Vec<SharedString>,
    on_event: Option<Handler<SourceEvent>>,
}

impl SourceRow {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        note: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            note: note.into(),
            place: SharedString::default(),
            status: SharedString::default(),
            connected: false,
            remote: false,
            idle: false,
            selected: false,
            can_move: false,
            targets: None,
            filters: Vec::new(),
            on_event: None,
        }
    }

    pub fn place(
        mut self,
        place: impl Into<SharedString>,
        status: impl Into<SharedString>,
        connected: bool,
    ) -> Self {
        self.place = place.into();
        self.status = status.into();
        self.connected = connected;
        self
    }

    pub fn remote(mut self, remote: bool) -> Self {
        self.remote = remote;
        self
    }

    pub fn idle(mut self, idle: bool) -> Self {
        self.idle = idle;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn can_move(mut self, can_move: bool) -> Self {
        self.can_move = can_move;
        self
    }

    pub fn moving(mut self, targets: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.targets = Some(targets.into_iter().map(Into::into).collect());
        self
    }

    pub fn filters(mut self, filters: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.filters = filters.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_event(mut self, f: impl Fn(&SourceEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }
}

fn share(share: f32) -> gpui::Div {
    div().flex_grow(share).flex_basis(px(0.)).min_w_0()
}

impl RenderOnce for SourceRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = |part: usize| ElementId::from((self.id.clone(), part));
        let send = |event: SourceEvent| {
            let on_event = self.on_event.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_event {
                    f(&event, window, cx)
                }
            }
        };
        let live = self.connected;
        let full = format!("{} on {}", self.name, self.place);
        let on_select = self.on_event.clone();
        let up = live && !self.idle;
        let link = if up { "Disconnect" } else { "Connect" };

        column()
            .w_full()
            .py(px(8.))
            .border_b_1()
            .border_color(t.line)
            .child(
                row()
                    .w_full()
                    .gap(px(18.))
                    .child(div().flex_none().w(px(16.)).when(live, |this| {
                        this.child(
                            Checkbox::new(id(0), self.selected)
                                .aria_label(format!("Select {full}"))
                                .when_some(on_select, |this, f| {
                                    this.on_change(move |on, window, cx| {
                                        f(&SourceEvent::Select(*on), window, cx)
                                    })
                                }),
                        )
                    }))
                    .child(
                        share(2.2)
                            .min_w(px(160.))
                            .child(row().font_weight(FontWeight::SEMIBOLD).map(|this| {
                                if live {
                                    this.child(
                                        div().min_w_0().ml(px(-5.)).my(px(-3.)).child(
                                            Button::new(id(1), self.name.clone())
                                                .link()
                                                .underlined()
                                                .wraps()
                                                .aria_label(format!("Open only {full}"))
                                                .on_click(send(SourceEvent::Open)),
                                        ),
                                    )
                                } else {
                                    this.child(div().min_w_0().child(self.name.clone()))
                                }
                            }))
                            .child(note(self.note, cx).truncate().text_size(px(13.))),
                    )
                    .child(
                        share(1.7)
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                column()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .child(self.place),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(if live { t.muted } else { t.warn })
                                            .truncate()
                                            .child(self.status),
                                    ),
                            )
                            .when(self.remote, |this| {
                                this.child(
                                    div().flex_none().text_size(px(13.)).child(
                                        Button::new(id(2), link)
                                            .faint()
                                            .aria_label(format!("{link} {full}"))
                                            .on_click(send(SourceEvent::Connect(!up))),
                                    ),
                                )
                            }),
                    )
                    .child(
                        share(1.2)
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .when(self.filters.is_empty(), |this| {
                                this.child(note("No filters", cx).text_size(px(13.)))
                            })
                            .children(self.filters.into_iter().map(Chip::new)),
                    )
                    .child(
                        row()
                            .flex_none()
                            .min_w(px(180.))
                            .justify_end()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .when(live, |this| {
                                this.child(
                                    Button::new(id(3), "Open")
                                        .faint()
                                        .aria_label(format!("Open only {full}"))
                                        .on_click(send(SourceEvent::Open)),
                                )
                            })
                            .when(self.can_move, |this| {
                                this.child(
                                    Button::new(id(4), "Move")
                                        .link()
                                        .muted()
                                        .icon(IconName::Move)
                                        .aria_label(format!("Move {full} to another project"))
                                        .on_click(send(SourceEvent::Move)),
                                )
                            })
                            .child(
                                IconButton::new(id(5), IconName::Trash, format!("Remove {full}"))
                                    .header()
                                    .red()
                                    .on_click(send(SourceEvent::Remove)),
                            ),
                    ),
            )
            .when_some(self.targets, |this, targets| {
                this.child(
                    row()
                        .flex_wrap()
                        .gap(px(8.))
                        .mt(px(8.))
                        .px(px(12.))
                        .py(px(10.))
                        .bg(t.chrome)
                        .rounded(px(6.))
                        .child(div().mr(px(4.)).child(format!("Move {} to", self.name)))
                        .children(targets.into_iter().enumerate().map(|(ix, target)| {
                            Button::new(id(10 + ix), target).on_click(send(SourceEvent::MoveTo(ix)))
                        })),
                )
            })
    }
}
