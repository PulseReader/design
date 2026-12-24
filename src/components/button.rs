use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, FontWeight, IntoElement, RenderOnce, Role,
    SharedString, Toggled, Window, div, prelude::*, px, transparent_black,
};

use super::{Handler, Icon, IconName, KeyboardFocus, Tip, menu_chevron};
use crate::ActiveTheme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    #[default]
    Outlined,
    Quiet,
    Link,
    Danger,
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    #[default]
    Small,
    Medium,
    Large,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    aria_label: Option<SharedString>,
    kind: ButtonKind,
    size: ButtonSize,
    disabled: bool,
    muted: bool,
    current: bool,
    faint: bool,
    underlined: bool,
    wraps: bool,
    menu: Option<bool>,
    icon: Option<IconName>,
    red: bool,
    solid: bool,
    focus: Option<FocusHandle>,
    on_click: Option<Handler<ClickEvent>>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            aria_label: None,
            kind: ButtonKind::default(),
            size: ButtonSize::default(),
            disabled: false,
            muted: false,
            current: false,
            faint: false,
            underlined: false,
            wraps: false,
            menu: None,
            icon: None,
            red: false,
            solid: false,
            focus: None,
            on_click: None,
        }
    }

    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn primary(self) -> Self {
        self.kind(ButtonKind::Primary)
    }

    pub fn quiet(self) -> Self {
        self.kind(ButtonKind::Quiet)
    }

    pub fn link(self) -> Self {
        self.kind(ButtonKind::Link)
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    pub fn red(mut self) -> Self {
        self.red = true;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn faint(mut self) -> Self {
        self.faint = true;
        self
    }

    pub fn underlined(mut self) -> Self {
        self.underlined = true;
        self
    }

    pub fn wraps(mut self) -> Self {
        self.wraps = true;
        self
    }

    pub fn menu(mut self, open: bool) -> Self {
        self.menu = Some(open);
        self
    }

    pub fn solid(mut self) -> Self {
        self.solid = true;
        self
    }

    pub fn focus_handle(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    pub fn danger(self) -> Self {
        self.kind(ButtonKind::Danger)
    }

    pub fn cancel(self) -> Self {
        self.kind(ButtonKind::Cancel)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (x, y) = match (self.kind, self.size) {
            (ButtonKind::Link, _) => (px(4.), px(2.)),
            (_, ButtonSize::Small) => (px(11.), px(4.)),
            (_, ButtonSize::Medium) => (px(17.), px(8.)),
            (_, ButtonSize::Large) => (px(21.), px(9.)),
        };
        let (fill, border, text) = match self.kind {
            ButtonKind::Primary => (t.accent, t.accent, t.on_accent),
            ButtonKind::Outlined => (t.ground, t.muted, t.ink),
            ButtonKind::Quiet => (transparent_black(), transparent_black(), t.ink),
            ButtonKind::Link => (transparent_black(), transparent_black(), t.accent),
            ButtonKind::Danger if self.solid => (t.error, t.error, t.ground),
            ButtonKind::Danger => (transparent_black(), t.error, t.error),
            ButtonKind::Cancel => (transparent_black(), t.error, t.error),
        };
        let text = match (self.red, self.muted) {
            (true, _) => t.error,
            (false, true) => t.muted,
            (false, false) => text,
        };
        let fill = if self.current { t.tint } else { fill };
        let border = if self.faint { t.line } else { border };
        let hover = match self.kind {
            ButtonKind::Primary => t.accent.opacity(0.88),
            ButtonKind::Danger if self.solid => t.error.opacity(0.88),
            _ => t.tint.opacity(0.6),
        };
        let press = match self.kind {
            ButtonKind::Primary => t.accent.opacity(0.72),
            ButtonKind::Danger if self.solid => t.error.opacity(0.72),
            _ => t.tint,
        };
        div()
            .id(self.id)
            .role(if self.kind == ButtonKind::Link {
                Role::Link
            } else {
                Role::Button
            })
            .aria_label(self.aria_label.unwrap_or_else(|| self.label.clone()))
            .map(|this| {
                if self.wraps {
                    this.min_w_0()
                } else {
                    this.flex_none().whitespace_nowrap()
                }
            })
            .px(x)
            .py(y)
            .rounded(px(5.))
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_color(text)
            .when(
                self.current || (self.kind != ButtonKind::Quiet && self.kind != ButtonKind::Link),
                |this| this.font_weight(FontWeight::MEDIUM),
            )
            .when(self.menu.is_some() || self.icon.is_some(), |this| {
                this.flex().items_center().gap(px(6.))
            })
            .when(self.underlined, |this| this.underline())
            .children(self.icon.map(|name| {
                Icon::new(name).size(if name == IconName::Plus {
                    px(12.)
                } else {
                    px(13.)
                })
            }))
            .child(self.label)
            .when_some(self.menu, |this, open| {
                this.aria_expanded(open).child(menu_chevron(open))
            })
            .map(|this| match self.on_click {
                _ if self.disabled => this
                    .opacity(0.45)
                    .on_click(|_, _, cx| cx.stop_propagation()),
                Some(on_click) => this
                    .when_some(self.focus, |this, focus| this.track_focus(&focus))
                    .keyboard_focus(t)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(press))
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        on_click(event, window, cx)
                    }),
                None => this,
            })
    }
}

enum Face {
    Icon(IconName),
    Text(SharedString),
}

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    face: Face,
    label: SharedString,
    outlined: bool,
    large: bool,
    red: bool,
    toggled: Option<bool>,
    on_click: Option<Handler<ClickEvent>>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            face: Face::Icon(icon),
            label: label.into(),
            outlined: true,
            large: false,
            red: false,
            toggled: None,
            on_click: None,
        }
    }

    pub fn text(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            face: Face::Text(text.into()),
            label: label.into(),
            outlined: false,
            large: false,
            red: false,
            toggled: None,
            on_click: None,
        }
    }

    pub fn plain(mut self) -> Self {
        self.outlined = false;
        self
    }

    pub fn red(mut self) -> Self {
        self.red = true;
        self
    }

    pub fn header(mut self) -> Self {
        self.outlined = false;
        self.large = true;
        self
    }

    pub fn toggled(mut self, on: bool) -> Self {
        self.toggled = Some(on);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (hover, press) = (t.tint.opacity(0.6), t.tint);
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .tooltip(move |_, cx| Tip::view(self.label.clone(), cx))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .map(|this| {
                if self.large {
                    this.size(px(30.))
                } else if self.outlined {
                    this.size(px(30.)).border_1().border_color(t.line)
                } else {
                    this.h(px(28.)).min_w(px(28.)).px(px(5.))
                }
            })
            .rounded(px(5.))
            .text_color(if self.red { t.error } else { t.ink })
            .when_some(self.toggled, |this, on| {
                this.aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .when(on, |this| this.bg(t.tint))
            })
            .child(match self.face {
                Face::Icon(name) => Icon::new(name)
                    .size(if self.large { px(17.) } else { px(14.) })
                    .into_any_element(),
                Face::Text(text) => div().child(text).into_any_element(),
            })
            .when_some(self.on_click, |this, on_click| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(press))
                    .on_click(move |event, window, cx| on_click(event, window, cx))
            })
    }
}
