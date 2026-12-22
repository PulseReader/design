use gpui::{
    AnyElement, App, FontWeight, IntoElement, KeyBinding, ParentElement, RenderOnce, SharedString,
    Window, actions, div, prelude::*, px,
};

use super::{column, note, row};
use crate::ActiveTheme;

actions!(pulse, [FocusNext, FocusPrevious]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some("PulseFrame")),
        KeyBinding::new("shift-tab", FocusPrevious, Some("PulseFrame")),
    ]);
}

#[derive(IntoElement, Default)]
pub struct AppFrame {
    children: Vec<AnyElement>,
}

impl AppFrame {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for AppFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for AppFrame {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        column()
            .key_context("PulseFrame")
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .size_full()
            .overflow_hidden()
            .bg(t.ground)
            .text_color(t.ink)
            .font_family(t.ui_font.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .children(self.children)
    }
}

#[derive(IntoElement)]
pub struct Header {
    title: SharedString,
    subtitle: Option<SharedString>,
    leading: Option<AnyElement>,
    tabs: Vec<AnyElement>,
    actions: Vec<AnyElement>,
}

impl Header {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            leading: None,
            tabs: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn tab(mut self, tab: impl IntoElement) -> Self {
        self.tabs.push(tab.into_any_element());
        self
    }

    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }
}

impl ParentElement for Header {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements)
    }
}

impl RenderOnce for Header {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .flex_none()
            .min_h(px(44.))
            .px(px(14.))
            .gap(px(12.))
            .bg(t.brand)
            .border_b_1()
            .border_color(t.line)
            .text_size(px(13.))
            .children(self.leading)
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .child(self.title),
            )
            .children(
                self.subtitle
                    .map(|text| note(text, cx).min_w_0().truncate()),
            )
            .when(!self.tabs.is_empty(), |this| {
                this.child(row().flex_none().gap(px(4.)).children(self.tabs))
            })
            .child(div().flex_1())
            .child(row().flex_none().gap(px(4.)).children(self.actions))
    }
}

#[derive(IntoElement, Default)]
pub struct StatusBar {
    children: Vec<AnyElement>,
    trailing: Option<SharedString>,
}

impl StatusBar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trailing(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing = Some(text.into());
        self
    }
}

impl ParentElement for StatusBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .flex_none()
            .min_h(px(38.))
            .px(px(14.))
            .gap(px(14.))
            .bg(t.chrome)
            .border_t_1()
            .border_color(t.line)
            .text_size(px(13.))
            .children(self.children)
            .child(div().flex_1())
            .children(self.trailing)
    }
}

#[derive(IntoElement)]
pub struct PageTitle {
    title: SharedString,
    about: Option<SharedString>,
}

impl PageTitle {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            about: None,
        }
    }

    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }
}

impl RenderOnce for PageTitle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        column()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(26.))
                    .line_height(px(31.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .children(self.about.map(|text| note(text, cx).max_w(px(560.))))
    }
}

#[derive(IntoElement)]
pub struct Field {
    label: SharedString,
    control: AnyElement,
    note: Option<SharedString>,
}

impl Field {
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            control: control.into_any_element(),
            note: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        column()
            .w_full()
            .gap(px(5.))
            .child(div().font_weight(FontWeight::MEDIUM).child(self.label))
            .child(self.control)
            .children(self.note.map(|text| note(text, cx).text_size(px(13.))))
    }
}
