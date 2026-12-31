use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px, transparent_black,
};

use super::{Handler, Icon, IconButton, IconName, KeyboardFocus, Splitter, column, note, row};
use crate::ActiveTheme;

#[derive(IntoElement)]
pub struct NavItem {
    id: ElementId,
    name: SharedString,
    note: Option<SharedString>,
    selected: bool,
    accent: bool,
    on_select: Option<Handler<()>>,
}

impl NavItem {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            note: None,
            selected,
            accent: false,
            on_select: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn accent(mut self) -> Self {
        self.accent = true;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for NavItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let hover = if self.selected { t.tint } else { t.band };
        column()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.name.clone())
            .aria_selected(self.selected)
            .w_full()
            .px(px(12.))
            .py(px(8.))
            .rounded(px(6.))
            .bg(if self.selected {
                t.tint
            } else {
                transparent_black()
            })
            .child(
                row()
                    .gap(px(6.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(self.accent, |this| {
                        this.text_color(t.accent)
                            .child(Icon::new(IconName::Plus).size(px(12.)))
                    })
                    .child(div().flex_1().min_w_0().child(self.name)),
            )
            .children(self.note.map(|text| note(text, cx).text_size(px(13.))))
            .when_some(self.on_select, |this, on_select| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, window, cx| on_select(&(), window, cx))
            })
    }
}

pub fn side_panel(cx: &App) -> gpui::Div {
    let t = cx.theme();
    column()
        .flex_none()
        .h_full()
        .min_h_0()
        .bg(t.chrome)
        .border_r_1()
        .border_color(t.line)
}

#[derive(IntoElement)]
pub struct Sidebar {
    title: SharedString,
    width: Pixels,
    most: Pixels,
    open: bool,
    children: Vec<AnyElement>,
    on_open: Option<Handler<bool>>,
    on_resize: Option<Handler<Pixels>>,
}

impl Sidebar {
    pub const LEAST: Pixels = px(180.);
    pub const MOST: Pixels = px(400.);

    pub fn new(title: impl Into<SharedString>, width: Pixels, open: bool) -> Self {
        Self {
            title: title.into(),
            width,
            most: Self::MOST,
            open,
            children: Vec::new(),
            on_open: None,
            on_resize: None,
        }
    }

    pub fn most(mut self, most: Pixels) -> Self {
        self.most = most.min(Self::MOST).max(Self::LEAST);
        self
    }

    pub fn on_open(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    pub fn on_resize(mut self, f: impl Fn(&Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }
}

impl ParentElement for Sidebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Sidebar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open;
        let name = self.title.to_lowercase();
        let (icon, label) = if open {
            (IconName::ChevronLeft, format!("Hide {name}"))
        } else {
            (IconName::ChevronRight, format!("Show {name}"))
        };
        let toggle = IconButton::new("sidebar-toggle", icon, label)
            .plain()
            .when_some(self.on_open, |this, f| {
                this.on_click(move |_, window, cx| f(&!open, window, cx))
            });
        if !open {
            return side_panel(cx)
                .w(px(45.))
                .items_center()
                .py(px(10.))
                .child(toggle)
                .into_any_element();
        }
        let width = self.width.max(Self::LEAST).min(self.most);
        let panel = side_panel(cx)
            .w(width)
            .when(self.on_resize.is_some(), |this| this.border_r_0())
            .child(
                row()
                    .flex_none()
                    .justify_between()
                    .gap(px(8.))
                    .px(px(12.))
                    .pt(px(10.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))
                    .child(toggle),
            )
            .child(column().flex_1().min_h_0().children(self.children));
        div()
            .flex()
            .flex_none()
            .h_full()
            .child(panel)
            .when_some(self.on_resize, |this, f| {
                this.child(Splitter::new(
                    "sidebar-edge",
                    format!("Resize {name}"),
                    width,
                    Self::LEAST,
                    self.most,
                    move |width, window, cx| f(width, window, cx),
                ))
            })
            .into_any_element()
    }
}
