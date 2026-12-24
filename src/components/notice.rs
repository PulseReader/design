use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    Window, div, prelude::*, px,
};

use super::{column, enter, row};
use crate::ActiveTheme;

#[derive(IntoElement)]
pub struct Banner {
    title: SharedString,
    detail: Option<SharedString>,
    actions: Vec<AnyElement>,
}

impl Banner {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            actions: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl ParentElement for Banner {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements)
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .flex_none()
            .flex_wrap()
            .w_full()
            .gap_x(px(14.))
            .gap_y(px(8.))
            .px(px(12.))
            .py(px(9.))
            .bg(t.notice)
            .child(
                row()
                    .flex_1()
                    .min_w(px(260.))
                    .flex_wrap()
                    .gap_x(px(5.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
                    .children(self.detail),
            )
            .children(self.actions)
    }
}

#[derive(IntoElement)]
pub struct Toast {
    title: SharedString,
    detail: SharedString,
    actions: Vec<AnyElement>,
}

impl Toast {
    pub fn new(title: impl Into<SharedString>, detail: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            actions: Vec::new(),
        }
    }
}

impl ParentElement for Toast {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements)
    }
}

impl RenderOnce for Toast {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(24.))
            .flex()
            .justify_center()
            .px(px(24.))
            .child(enter(
                row()
                    .id("toast")
                    .occlude()
                    .role(Role::Alert)
                    .aria_label(format!("{} {}", self.title, self.detail))
                    .max_w(px(620.))
                    .gap(px(18.))
                    .px(px(16.))
                    .py(px(11.))
                    .bg(t.ground)
                    .border_1()
                    .border_color(t.error)
                    .rounded(px(8.))
                    .shadow_lg()
                    .child(
                        column()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
                            .child(div().text_color(t.muted).child(self.detail)),
                    )
                    .children(self.actions),
                "toast-enter",
                px(10.),
                px(0.),
            ))
    }
}

#[derive(IntoElement)]
pub struct Footnote {
    text: SharedString,
    actions: Vec<AnyElement>,
}

impl Footnote {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            actions: Vec::new(),
        }
    }
}

impl ParentElement for Footnote {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements)
    }
}

impl RenderOnce for Footnote {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .flex_none()
            .w_full()
            .gap(px(14.))
            .px(px(12.))
            .py(px(8.))
            .bg(t.chrome)
            .border_t_1()
            .border_color(t.line)
            .child(div().flex_1().min_w_0().child(self.text))
            .children(self.actions)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Callout,
    Danger,
}

#[derive(IntoElement)]
pub struct Message {
    title: SharedString,
    body: SharedString,
    tone: Tone,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
}

impl Message {
    pub fn new(title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            tone: Tone::default(),
            children: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl ParentElement for Message {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Message {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        column()
            .w_full()
            .gap(px(11.))
            .px(px(20.))
            .py(px(18.))
            .map(|this| match self.tone {
                Tone::Plain => this.bg(t.ground).border_1().border_color(t.line),
                Tone::Callout => this.bg(t.band).rounded(px(8.)),
                Tone::Danger => this.bg(t.ground).border_1().border_color(t.error),
            })
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(23.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(self.tone == Tone::Danger, |this| this.text_color(t.error))
                    .child(self.title),
            )
            .child(div().max_w(px(540.)).child(self.body))
            .children(self.children)
            .when(!self.actions.is_empty(), |this| {
                this.child(row().flex_wrap().gap(px(10.)).children(self.actions))
            })
    }
}

#[derive(IntoElement)]
pub struct CodeBox {
    label: Option<SharedString>,
    text: SharedString,
}

impl CodeBox {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            label: None,
            text: text.into(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for CodeBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        row()
            .w_full()
            .flex_wrap()
            .gap_x(px(9.))
            .px(px(12.))
            .py(px(9.))
            .bg(t.ground)
            .font_family(t.mono_font.clone())
            .children(
                self.label
                    .map(|label| div().text_color(t.muted).child(label)),
            )
            .child(div().min_w_0().child(self.text))
    }
}
