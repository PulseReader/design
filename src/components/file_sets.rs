use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use super::{Check, Checkbox, Handler, Icon, IconName, KeyboardFocus, column, note, row};
use crate::ActiveTheme;

#[derive(Clone, Debug, PartialEq)]
pub struct FileSet {
    pub name: SharedString,
    pub covers: SharedString,
    pub size: SharedString,
    pub format: SharedString,
    pub open: bool,
    pub files: Vec<RemoteFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteFile {
    pub name: SharedString,
    pub covers: SharedString,
    pub size: SharedString,
    pub note: SharedString,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSetEvent {
    Expand { set: usize, open: bool },
    ToggleSet { set: usize, on: bool },
    ToggleFile { set: usize, file: usize, on: bool },
    ToggleAll { on: bool },
}

#[derive(IntoElement)]
pub struct FileSetTable {
    sets: Vec<FileSet>,
    all: Check,
    on_event: Option<Handler<FileSetEvent>>,
}

impl FileSetTable {
    pub fn new(sets: Vec<FileSet>) -> Self {
        let files = || sets.iter().flat_map(|set| &set.files);
        let all = Check::of(files().filter(|file| file.on).count(), files().count());
        Self {
            sets,
            all,
            on_event: None,
        }
    }

    pub fn all(mut self, all: Check) -> Self {
        self.all = all;
        self
    }

    pub fn on_event(mut self, f: impl Fn(&FileSetEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }
}

fn columns(
    name: impl IntoElement,
    covers: impl IntoElement,
    size: impl IntoElement,
    format: impl IntoElement,
) -> gpui::Div {
    row()
        .w_full()
        .gap(px(16.))
        .px(px(10.))
        .child(div().flex_1().min_w_0().child(name))
        .child(div().flex_none().w(px(210.)).child(covers))
        .child(div().flex_none().w(px(72.)).text_right().child(size))
        .child(div().flex_none().w(px(120.)).child(format))
}

impl RenderOnce for FileSetTable {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let send = {
            let on_event = self.on_event.clone();
            move |event: FileSetEvent, window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_event {
                    f(&event, window, cx);
                }
            }
        };
        let every = send.clone();
        let heading = Checkbox::new("every-file", self.all)
            .label("Select all")
            .on_change(move |on, window, cx| {
                every(FileSetEvent::ToggleAll { on: *on }, window, cx)
            });
        column()
            .w_full()
            .child(
                columns(heading, "Covers", "Size", "Format")
                    .py(px(6.))
                    .text_size(px(13.))
                    .text_color(t.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .border_b_1()
                    .border_color(t.muted),
            )
            .children(self.sets.into_iter().enumerate().map(|(set, item)| {
                let on = item.files.iter().filter(|file| file.on).count();
                let total = item.files.len();
                let open = item.open;
                let count = match (on, total) {
                    (_, 1) => "1 file".to_string(),
                    (on, total) if on > 0 && on < total => format!("{on} of {total} files"),
                    (_, total) => format!("{total} files"),
                };
                let (tick, expand, tick_file) = (send.clone(), send.clone(), send.clone());
                let id = |part: usize| ElementId::from((item.name.clone(), part));
                let name = row()
                    .gap(px(9.))
                    .child(
                        Checkbox::new(id(0), Check::of(on, total))
                            .aria_label(format!("Select all of {}", item.name))
                            .on_change(move |on, window, cx| {
                                tick(FileSetEvent::ToggleSet { set, on: *on }, window, cx)
                            }),
                    )
                    .child(
                        row()
                            .id(id(1))
                            .role(Role::Button)
                            .aria_label(item.name.clone())
                            .aria_expanded(open)
                            .keyboard_focus(&t)
                            .cursor_pointer()
                            .rounded(px(3.))
                            .min_w_0()
                            .gap(px(8.))
                            .on_click(move |_, window, cx| {
                                expand(FileSetEvent::Expand { set, open: !open }, window, cx)
                            })
                            .child(
                                Icon::new(if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size(px(12.)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(item.name.clone()),
                            )
                            .child(note(count, cx).flex_none()),
                    );
                column()
                    .w_full()
                    .child(
                        columns(name, item.covers, item.size, item.format)
                            .py(px(11.))
                            .border_b_1()
                            .border_color(t.line),
                    )
                    .when(open, |this| {
                        this.children(item.files.into_iter().enumerate().map(|(file, entry)| {
                            let tick = tick_file.clone();
                            columns(
                                div()
                                    .pl(px(24.))
                                    .font_family(t.mono_font.clone())
                                    .text_size(px(13.))
                                    .child(
                                        Checkbox::new(
                                            ElementId::from((entry.name.clone(), set)),
                                            entry.on,
                                        )
                                        .label(entry.name)
                                        .on_change(
                                            move |on, window, cx| {
                                                tick(
                                                    FileSetEvent::ToggleFile { set, file, on: *on },
                                                    window,
                                                    cx,
                                                )
                                            },
                                        ),
                                    ),
                                entry.covers,
                                entry.size,
                                entry.note,
                            )
                            .py(px(6.))
                            .bg(t.band)
                        }))
                    })
            }))
    }
}
