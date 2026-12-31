use std::rc::Rc;

use gpui::{
    AnimationExt, App, ElementId, FontWeight, IntoElement, Pixels, RenderOnce, Role, SharedString,
    Toggled, Window, div, prelude::*, px, transparent_black,
};

use super::{Handler, Icon, IconName, KeyboardFocus, column, ease, note, row};
use crate::ActiveTheme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Check {
    #[default]
    Off,
    On,
    Partial,
}

impl From<bool> for Check {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

impl Check {
    pub fn of(on: usize, total: usize) -> Self {
        match on {
            0 => Self::Off,
            n if n == total => Self::On,
            _ => Self::Partial,
        }
    }
}

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    check: Check,
    label: Option<SharedString>,
    note: Option<SharedString>,
    aria_label: Option<SharedString>,
    disabled: bool,
    on_change: Option<Handler<bool>>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, check: impl Into<Check>) -> Self {
        Self {
            id: id.into(),
            check: check.into(),
            label: None,
            note: None,
            aria_label: None,
            disabled: false,
            on_change: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let next = self.check != Check::On;
        let filled = self.check != Check::Off;
        let (muted, ground, accent, on_accent) = (t.muted, t.ground, t.accent, t.on_accent);
        let icon = if self.check == Check::Partial {
            IconName::Dash
        } else {
            IconName::Check
        };
        row()
            .id(self.id)
            .role(Role::CheckBox)
            .aria_toggled(match self.check {
                Check::Off => Toggled::False,
                Check::On => Toggled::True,
                Check::Partial => Toggled::Mixed,
            })
            .when_some(
                self.aria_label.or_else(|| self.label.clone()),
                |this, label| this.aria_label(label),
            )
            .gap(px(8.))
            .rounded(px(3.))
            .when(self.note.is_some(), |this| this.items_start())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(15.))
                    .when(self.note.is_some(), |this| this.mt(px(3.)))
                    .rounded(px(3.))
                    .border_1()
                    .with_spring("tick", ease(filled), move |this, at| {
                        this.border_color(at.interpolate_clamped(muted, accent))
                            .bg(at.interpolate_clamped(ground, accent))
                            .when(filled, |this| {
                                let size = at.interpolate_clamped(px(5.), px(11.));
                                this.child(Icon::new(icon).size(size).color(on_accent))
                            })
                    }),
            )
            .when(self.label.is_some() || self.note.is_some(), |this| {
                this.child(
                    column()
                        .min_w_0()
                        .children(self.label)
                        .children(self.note.map(|text| note(text, cx).text_size(px(13.)))),
                )
            })
            .map(|this| match self.on_change {
                _ if self.disabled => this
                    .opacity(0.45)
                    .on_click(|_, _, cx| cx.stop_propagation()),
                Some(on_change) => {
                    this.keyboard_focus(t)
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            on_change(&next, window, cx)
                        })
                }
                None => this,
            })
    }
}

#[derive(IntoElement)]
pub struct Radio {
    id: ElementId,
    on: bool,
    label: SharedString,
    note: Option<SharedString>,
    boxed: bool,
    strong: bool,
    aside: Option<Pixels>,
    on_select: Option<Handler<()>>,
}

impl Radio {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: label.into(),
            note: None,
            boxed: false,
            strong: false,
            aside: None,
            on_select: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn boxed(mut self) -> Self {
        self.boxed = true;
        self
    }

    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    pub fn aside(mut self, label_width: Pixels) -> Self {
        self.aside = Some(label_width);
        self
    }

    pub fn on_select(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Radio {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (muted, accent) = (t.muted, t.accent);
        row()
            .id(self.id)
            .role(Role::RadioButton)
            .aria_toggled(if self.on {
                Toggled::True
            } else {
                Toggled::False
            })
            .aria_label(self.label.clone())
            .gap(px(9.))
            .rounded(px(5.))
            .when(self.note.is_some(), |this| this.items_start())
            .when(self.boxed, |this| {
                this.px(px(12.))
                    .py(px(8.))
                    .border_1()
                    .border_color(if self.on { t.accent } else { t.line })
                    .bg(if self.on { t.tint } else { transparent_black() })
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(15.))
                    .when(self.note.is_some(), |this| this.mt(px(3.)))
                    .rounded_full()
                    .border_1()
                    .bg(t.ground)
                    .with_spring("dot", ease(self.on), move |this, at| {
                        let size = at.interpolate_clamped(px(0.), px(9.));
                        this.border_color(at.interpolate_clamped(muted, accent))
                            .child(div().size(size).rounded_full().bg(accent))
                    }),
            )
            .child({
                let label = div()
                    .when(self.strong, |this| this.font_weight(FontWeight::MEDIUM))
                    .child(self.label);
                let explained = self.note.map(|text| note(text, cx).text_size(px(13.)));
                match self.aside {
                    Some(width) => div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .child(label.flex_none().w(width))
                        .children(explained.map(|this| this.flex_1().min_w_0().mt(px(1.)))),
                    None => column().min_w_0().child(label).children(explained),
                }
            })
            .when_some(self.on_select, |this, on_select| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| on_select(&(), window, cx))
            })
    }
}

#[derive(IntoElement)]
pub struct Segments {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    on_select: Option<Handler<usize>>,
}

impl Segments {
    pub fn new<T: Into<SharedString>>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = T>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            on_select: None,
        }
    }

    pub fn on_select(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Segments {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (selected, on_select) = (self.selected, self.on_select);
        let choices = self.options.into_iter().enumerate().map(|(ix, name)| {
            let on = ix == selected;
            let tint = t.tint;
            let hover = if on { t.tint } else { t.tint.opacity(0.5) };
            div()
                .id(ix)
                .role(Role::RadioButton)
                .aria_label(name.clone())
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .keyboard_focus(&t)
                .px(px(12.))
                .py(px(5.))
                .rounded(px(4.))
                .whitespace_nowrap()
                .cursor_pointer()
                .when(on, |this| this.bg(tint))
                .hover(move |style| style.bg(hover))
                .child(name)
                .when_some(on_select.clone(), |this, on_select| {
                    this.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_select(&ix, window, cx)
                    })
                })
        });
        div().flex().child(
            row()
                .id(self.id)
                .role(Role::RadioGroup)
                .aria_label(self.label)
                .gap(px(2.))
                .p(px(2.))
                .border_1()
                .border_color(t.line)
                .rounded(px(6.))
                .font_weight(FontWeight::MEDIUM)
                .children(choices),
        )
    }
}
