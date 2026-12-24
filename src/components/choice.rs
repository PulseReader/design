use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div,
    prelude::*, px, transparent_black,
};

use super::{Handler, Icon, IconName, KeyboardFocus, column, note, row};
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
                    .border_color(if filled { t.accent } else { t.muted })
                    .bg(if filled { t.accent } else { t.ground })
                    .when(filled, |this| {
                        let icon = if self.check == Check::On {
                            IconName::Check
                        } else {
                            IconName::Dash
                        };
                        this.child(Icon::new(icon).size(px(11.)).color(t.on_accent))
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
            .when_some(self.on_change, |this, on_change| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_change(&next, window, cx)
                    })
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

    pub fn on_select(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Radio {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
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
                    .border_color(if self.on { t.accent } else { t.muted })
                    .bg(t.ground)
                    .when(self.on, |this| {
                        this.child(div().size(px(9.)).rounded_full().bg(t.accent))
                    }),
            )
            .child(
                column()
                    .min_w_0()
                    .child(
                        div()
                            .when(self.strong, |this| this.font_weight(FontWeight::MEDIUM))
                            .child(self.label),
                    )
                    .children(self.note.map(|text| note(text, cx).text_size(px(13.)))),
            )
            .when_some(self.on_select, |this, on_select| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| on_select(&(), window, cx))
            })
    }
}
