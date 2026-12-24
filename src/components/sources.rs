use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::{Button, Checkbox, Handler, column, note, row};
use crate::ActiveTheme;

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: SharedString,
    pub status: SharedString,
    pub down: bool,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub id: SharedString,
    pub name: SharedString,
    pub format: SharedString,
    pub files: Vec<SourceFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceFile {
    pub id: SharedString,
    pub name: SharedString,
    pub lines: usize,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileToggled {
    pub file: SharedString,
    pub on: bool,
}

#[derive(IntoElement)]
pub struct SourceTree {
    places: Vec<Place>,
    on_toggle: Option<Handler<FileToggled>>,
    on_format: Option<Handler<SharedString>>,
}

impl SourceTree {
    pub fn new(places: Vec<Place>) -> Self {
        Self {
            places,
            on_toggle: None,
            on_format: None,
        }
    }

    pub fn on_toggle(mut self, f: impl Fn(&FileToggled, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn on_format(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_format = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SourceTree {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mono = cx.theme().mono_font.clone();
        let (muted, warn) = (cx.theme().muted, cx.theme().warn);
        column()
            .id("source-tree")
            .size_full()
            .overflow_y_scroll()
            .px(px(12.))
            .py(px(14.))
            .gap(px(20.))
            .text_size(px(13.))
            .line_height(px(18.))
            .children(self.places.into_iter().map(|place| {
                column()
                    .flex_none()
                    .gap(px(10.))
                    .child(
                        column()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(place.name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(if place.down { warn } else { muted })
                                    .truncate()
                                    .child(place.status),
                            ),
                    )
                    .child(div().flex().flex_col().gap(px(10.)).children(
                        place.sources.into_iter().map(|source| {
                            let on_format = self.on_format.clone();
                            let id = source.id.clone();
                            column()
                                .min_w_0()
                                .gap(px(1.))
                                .child(
                                    row()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(source.name.clone()),
                                        )
                                        .child(div().text_size(px(12.)).map(|this| {
                                            match on_format {
                                                None => this
                                                    .text_color(muted)
                                                    .child(source.format.clone()),
                                                Some(on_format) => this.child(
                                                    Button::new(
                                                        ElementId::from((source.id, 0)),
                                                        source.format.clone(),
                                                    )
                                                    .link()
                                                    .underlined()
                                                    .aria_label(format!(
                                                        "Format of {}: {}",
                                                        source.name, source.format
                                                    ))
                                                    .on_click(move |_, window, cx| {
                                                        on_format(&id, window, cx)
                                                    }),
                                                ),
                                            }
                                        })),
                                )
                                .children(source.files.into_iter().map(|file| {
                                    let on_toggle = self.on_toggle.clone();
                                    let id = file.id.clone();
                                    row()
                                        .gap(px(8.))
                                        .py(px(4.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_family(mono.clone())
                                                .text_size(px(12.))
                                                .child(
                                                    Checkbox::new(file.id, file.on)
                                                        .label(file.name)
                                                        .when_some(on_toggle, |this, on_toggle| {
                                                            this.on_change(move |on, window, cx| {
                                                                on_toggle(
                                                                    &FileToggled {
                                                                        file: id.clone(),
                                                                        on: *on,
                                                                    },
                                                                    window,
                                                                    cx,
                                                                )
                                                            })
                                                        }),
                                                ),
                                        )
                                        .child(
                                            note(file.lines.to_string(), cx)
                                                .flex_none()
                                                .text_size(px(12.)),
                                        )
                                }))
                        }),
                    ))
            }))
    }
}

#[derive(IntoElement)]
pub struct Chip {
    text: SharedString,
}

impl Chip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        div()
            .flex_none()
            .max_w_full()
            .truncate()
            .px(px(9.))
            .py(px(3.))
            .rounded(px(5.))
            .bg(t.tint)
            .font_family(t.mono_font.clone())
            .text_size(px(12.))
            .child(self.text)
    }
}
