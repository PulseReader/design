use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, Role, SharedString,
    Window, canvas, div, fill, point, prelude::*, px, relative, size,
};

use super::{
    Button, Check, Checkbox, Chip, Handler, Icon, IconButton, IconName, KeyboardFocus, column,
    fold_chevron, note, row,
};
use crate::{ActiveTheme, Theme, count};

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
    trouble: Option<SharedString>,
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
            trouble: None,
            open: true,
            settings: true,
            can_open: false,
            on_event: None,
        }
    }

    pub fn trouble(mut self, trouble: Option<SharedString>) -> Self {
        self.trouble = trouble;
        self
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
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(send(ProjectEvent::Fold { open: !open }))
                    .child(fold_chevron(open, px(14.)))
                    .child(div().truncate().child(name.clone())),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(14.))
                    .text_size(px(13.))
                    .child(note(self.status, cx).truncate())
                    .children(self.trouble.map(|text| {
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.warn)
                            .child(text)
                    })),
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkState {
    Connected,
    #[default]
    Waiting,
    Disconnected,
}

impl LinkState {
    pub fn is_down(self) -> bool {
        self == Self::Disconnected
    }

    fn color(self, t: &Theme) -> Hsla {
        match self {
            Self::Connected => t.accent,
            Self::Waiting => t.muted,
            Self::Disconnected => t.warn,
        }
    }

    fn text_color(self, t: &Theme) -> Hsla {
        if self.is_down() { t.warn } else { t.muted }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceEvent {
    Fold { open: bool },
    Select(bool),
    Connect(bool),
    Remove,
}

#[derive(IntoElement)]
pub struct SourceHeading {
    id: SharedString,
    name: SharedString,
    status: SharedString,
    link: LinkState,
    open: bool,
    logs: usize,
    remote: bool,
    cloud: bool,
    held: bool,
    selected: Check,
    on_event: Option<Handler<SourceEvent>>,
}

impl SourceHeading {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        status: impl Into<SharedString>,
        link: LinkState,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status: status.into(),
            link,
            open: true,
            logs: 0,
            remote: false,
            cloud: false,
            held: false,
            selected: Check::Off,
            on_event: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn logs(mut self, logs: usize) -> Self {
        self.logs = logs;
        self
    }

    pub fn remote(mut self, remote: bool) -> Self {
        self.remote = remote;
        self
    }

    pub fn cloud(mut self, cloud: bool) -> Self {
        self.cloud = cloud;
        self
    }

    pub fn selected(mut self, selected: Check) -> Self {
        self.selected = selected;
        self
    }

    pub fn held(mut self, held: bool) -> Self {
        self.held = held;
        self
    }

    pub fn on_event(mut self, f: impl Fn(&SourceEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }
}

const EDGE: Pixels = px(12.);
const CHEVRON: Pixels = px(24.);
const GLYPH: Pixels = px(20.);
const GAP: Pixels = px(14.);
const TICK: Pixels = px(16.);
const DASH: Pixels = px(5.);

impl RenderOnce for SourceHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = |part: usize| ElementId::from((self.id.clone(), part));
        let send = |event: SourceEvent| {
            let on_event = self.on_event.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                if let Some(f) = &on_event {
                    f(&event, window, cx)
                }
            }
        };
        let open = self.open;
        let fold = SourceEvent::Fold { open: !open };
        let up = self.link == LinkState::Connected;
        let action = if up { "Disconnect" } else { "Connect" };
        let on_select = self.on_event.clone();
        row()
            .id(id(3))
            .w_full()
            .min_h(px(46.))
            .gap(GAP)
            .px(EDGE)
            .py(px(7.))
            .bg(t.band)
            .rounded(px(6.))
            .cursor_pointer()
            .on_click(send(fold))
            .child(
                row()
                    .flex_none()
                    .w(CHEVRON + GLYPH)
                    .child(
                        div()
                            .id(id(4))
                            .role(Role::Button)
                            .aria_label(self.name.clone())
                            .aria_expanded(open)
                            .keyboard_focus(&t)
                            .flex_none()
                            .w(px(14.))
                            .mr(CHEVRON - px(14.))
                            .rounded(px(3.))
                            .on_click(send(fold))
                            .child(fold_chevron(open, px(14.))),
                    )
                    .child(
                        Icon::new(if self.cloud {
                            IconName::Cloud
                        } else if self.remote {
                            IconName::Server
                        } else {
                            IconName::Computer
                        })
                        .size(GLYPH)
                        .color(self.link.color(&t)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(TICK)
                    .when(!self.link.is_down(), |this| {
                        this.child(
                            Checkbox::new(id(0), self.selected)
                                .aria_label(format!("Select every log on {}", self.name))
                                .when_some(on_select, |this, f| {
                                    this.on_change(move |on, window, cx| {
                                        f(&SourceEvent::Select(*on), window, cx)
                                    })
                                }),
                        )
                    }),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(12.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.name.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(self.link.text_color(&t))
                            .child(self.status.clone()),
                    )
                    .when(!open, |this| {
                        this.child(note(count(self.logs, "log"), cx).flex_none())
                    }),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .when(self.remote, |this| {
                        this.child(
                            Button::new(id(1), action)
                                .disabled(self.held)
                                .aria_label(format!("{action} {}", self.name))
                                .on_click(send(SourceEvent::Connect(!up))),
                        )
                    })
                    .child(
                        IconButton::new(
                            id(2),
                            IconName::Trash,
                            format!("Remove {} and its logs", self.name),
                        )
                        .header()
                        .red()
                        .on_click(send(SourceEvent::Remove)),
                    ),
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogEvent {
    Select(bool),
    Open,
    Move,
    MoveTo(usize),
    Remove,
}

#[derive(IntoElement)]
pub struct LogEntry {
    id: SharedString,
    name: SharedString,
    note: SharedString,
    place: SharedString,
    status: SharedString,
    link: LinkState,
    trouble: bool,
    last: bool,
    selected: bool,
    can_move: bool,
    targets: Option<Vec<SharedString>>,
    filters: Vec<SharedString>,
    on_event: Option<Handler<LogEvent>>,
}

impl LogEntry {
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
            link: LinkState::default(),
            trouble: false,
            last: false,
            selected: false,
            can_move: false,
            targets: None,
            filters: Vec::new(),
            on_event: None,
        }
    }

    pub fn source(mut self, name: impl Into<SharedString>, link: LinkState) -> Self {
        self.place = name.into();
        self.link = link;
        self
    }

    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = status.into();
        self
    }

    pub fn trouble(mut self, trouble: bool) -> Self {
        self.trouble = trouble;
        self
    }

    pub fn last(mut self, last: bool) -> Self {
        self.last = last;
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

    pub fn on_event(mut self, f: impl Fn(&LogEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }
}

fn share(share: f32) -> gpui::Div {
    div().flex_grow(share).flex_basis(px(0.)).min_w_0()
}

fn wire(link: LinkState, t: &Theme) -> gpui::Canvas<()> {
    let color = link.color(t);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if link == LinkState::Connected {
                return window.paint_quad(fill(bounds, color));
            }
            let down = bounds.size.height > bounds.size.width;
            let length = if down {
                bounds.size.height
            } else {
                bounds.size.width
            };
            let mut at = px(0.);
            while at < length {
                let dash = DASH.min(length - at);
                let (from, size) = if down {
                    (point(px(0.), at), size(bounds.size.width, dash))
                } else {
                    (point(at, px(0.)), size(dash, bounds.size.height))
                };
                window.paint_quad(fill(Bounds::new(bounds.origin + from, size), color));
                at += DASH + px(4.);
            }
        },
    )
    .absolute()
}

impl RenderOnce for LogEntry {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = |part: usize| ElementId::from((self.id.clone(), part));
        let send = |event: LogEvent| {
            let on_event = self.on_event.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_event {
                    f(&event, window, cx)
                }
            }
        };
        let link = self.link;
        let can_open = !link.is_down();
        let warns = link.is_down() || self.trouble;
        let full = format!("{} on {}", self.name, self.place);
        let on_select = self.on_event.clone();
        let from = EDGE + CHEVRON + px(9.);
        let reach = if link.is_down() { px(15.) } else { px(26.) };

        column()
            .relative()
            .w_full()
            .when(!self.last, |this| {
                this.child(wire(link, &t).left(from).top_0().bottom_0().w(px(2.)))
            })
            .child(
                row()
                    .relative()
                    .w_full()
                    .gap(GAP)
                    .px(EDGE)
                    .py(px(8.))
                    .when(self.last, |this| {
                        this.child(
                            wire(link, &t)
                                .left(from)
                                .top_0()
                                .bottom(relative(0.5))
                                .w(px(2.)),
                        )
                    })
                    .child(
                        wire(link, &t)
                            .left(from)
                            .top(relative(0.5))
                            .mt(px(-1.))
                            .w(reach)
                            .h(px(2.)),
                    )
                    .child(div().flex_none().w(CHEVRON + GLYPH))
                    .child(div().flex_none().w(TICK).when(can_open, |this| {
                        this.child(
                            Checkbox::new(id(0), self.selected)
                                .aria_label(format!("Select {full}"))
                                .when_some(on_select, |this, f| {
                                    this.on_change(move |on, window, cx| {
                                        f(&LogEvent::Select(*on), window, cx)
                                    })
                                }),
                        )
                    }))
                    .child(
                        share(1.4)
                            .min_w(px(150.))
                            .child(row().font_weight(FontWeight::MEDIUM).map(|this| {
                                if can_open {
                                    this.child(
                                        div().min_w_0().ml(px(-5.)).my(px(-3.)).child(
                                            Button::new(id(1), self.name.clone())
                                                .link()
                                                .underlined()
                                                .wraps()
                                                .aria_label(format!("Open only {full}"))
                                                .on_click(send(LogEvent::Open)),
                                        ),
                                    )
                                } else {
                                    this.child(div().min_w_0().child(self.name.clone()))
                                }
                            }))
                            .child(note(self.note, cx).truncate().text_size(px(13.))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(130.))
                            .text_size(px(13.))
                            .text_color(if warns { t.warn } else { t.muted })
                            .when(warns, |this| this.font_weight(FontWeight::MEDIUM))
                            .child(self.status),
                    )
                    .child(
                        share(1.6)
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
                            .when(can_open, |this| {
                                this.child(
                                    Button::new(id(3), "Open")
                                        .faint()
                                        .aria_label(format!("Open only {full}"))
                                        .on_click(send(LogEvent::Open)),
                                )
                            })
                            .when(self.can_move, |this| {
                                this.child(
                                    Button::new(id(4), "Move")
                                        .link()
                                        .muted()
                                        .icon(IconName::Move)
                                        .aria_label(format!("Move {full} to another project"))
                                        .on_click(send(LogEvent::Move)),
                                )
                            })
                            .child(
                                IconButton::new(id(5), IconName::Trash, format!("Remove {full}"))
                                    .header()
                                    .red()
                                    .on_click(send(LogEvent::Remove)),
                            ),
                    ),
            )
            .when_some(self.targets, |this, targets| {
                this.child(
                    row()
                        .flex_wrap()
                        .gap(px(8.))
                        .mt(px(2.))
                        .mb(px(10.))
                        .ml(EDGE + CHEVRON + GLYPH + GAP + TICK + GAP)
                        .mr(EDGE)
                        .px(px(12.))
                        .py(px(10.))
                        .bg(t.chrome)
                        .rounded(px(6.))
                        .child(div().mr(px(4.)).child(format!("Move {} to", self.name)))
                        .children(targets.into_iter().enumerate().map(|(ix, target)| {
                            Button::new(id(10 + ix), target).on_click(send(LogEvent::MoveTo(ix)))
                        })),
                )
            })
    }
}
