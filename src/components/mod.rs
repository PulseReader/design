mod address;
mod button;
mod choice;
mod color_picker;
mod detail_panel;
mod dialog;
mod feedback;
mod file_sets;
mod folders;
mod format;
mod frame;
mod icon;
mod level;
mod level_editor;
mod level_filter;
mod log_table;
mod logo;
mod motion;
mod nav;
mod notice;
mod project_details;
mod project_form;
mod projects;
mod resize;
mod scrollbar;
mod search_bar;
mod select;
mod sources;
mod surroundings_bar;
mod text_input;
mod time_range;
mod timeline;
mod zone_switch;

pub use address::*;
pub use button::*;
pub use choice::*;
pub use color_picker::*;
pub use detail_panel::*;
pub use dialog::*;
pub use feedback::*;
pub use file_sets::*;
pub use folders::*;
pub use format::*;
pub use frame::*;
pub use icon::*;
pub use level::*;
pub use level_editor::*;
pub use level_filter::*;
pub use log_table::*;
pub use logo::*;
pub use nav::*;
pub use notice::*;
pub use project_details::*;
pub use project_form::*;
pub use projects::*;
pub use resize::*;
pub use scrollbar::*;
pub use search_bar::*;
pub use select::*;
pub use sources::*;
pub use surroundings_bar::*;
pub use text_input::*;
pub use time_range::*;
pub use timeline::*;
pub use zone_switch::*;

use std::rc::Rc;

use gpui::{
    AnyView, App, BoxShadow, ClickEvent, Div, Hsla, MouseDownEvent, Pixels, Point, SharedString,
    Stateful, Window, div, point, prelude::*, px,
};

use crate::{ActiveTheme, Theme};

pub(crate) use motion::{ease, enter, fold_chevron, follow_system, menu_chevron};

pub(crate) type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

pub(crate) fn bind_keys(cx: &mut App) {
    frame::bind_keys(cx);
    text_input::bind_keys(cx);
    log_table::bind_keys(cx);
    select::bind_keys(cx);
    search_bar::bind_keys(cx);
    project_form::bind_keys(cx);
    time_range::bind_keys(cx);
    resize::bind_keys(cx);
    detail_panel::bind_keys(cx);
    dialog::bind_keys(cx);
    color_picker::bind_keys(cx);
    feedback::bind_keys(cx);
}

pub(crate) fn focus_ring(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: false,
    }]
}

fn spaced_ring(theme: &Theme) -> Vec<BoxShadow> {
    let mut outer = focus_ring(theme.accent);
    outer[0].spread_radius = px(4.);
    outer.extend(focus_ring(theme.ground));
    outer
}

pub(crate) trait KeyboardFocus: StatefulInteractiveElement + Styled {
    fn keyboard_focus(self, theme: &Theme) -> Self {
        let ring = spaced_ring(theme);
        self.tab_index(0)
            .focus_visible(move |style| style.shadow(ring))
    }
}

impl KeyboardFocus for Stateful<Div> {}

#[derive(Default)]
pub(crate) struct ClosedBy(Option<Point<Pixels>>);

impl ClosedBy {
    pub(crate) fn press(&mut self, event: &MouseDownEvent) {
        self.0 = Some(event.position);
    }

    pub(crate) fn just_closed(&mut self, click: &ClickEvent) -> bool {
        let closed = self.0.take();
        matches!(click, ClickEvent::Mouse(click) if closed == Some(click.down.position))
    }
}

pub(crate) struct Tip(SharedString);

impl Tip {
    pub(crate) fn view(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
        let text = text.into();
        cx.new(|_| Self(text)).into()
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        if cx.default_global::<dialog::DialogOpen>().0 {
            return div();
        }
        let t = cx.theme();
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .bg(t.ink)
            .text_color(t.ground)
            .font_family(t.ui_font.clone())
            .text_size(px(12.))
            .line_height(px(17.))
            .child(self.0.clone())
    }
}

pub(crate) fn row() -> Div {
    div().flex().flex_row().items_center()
}

pub(crate) fn column() -> Div {
    div().flex().flex_col()
}

pub(crate) fn note(text: impl Into<gpui::SharedString>, cx: &App) -> Div {
    div().text_color(cx.theme().muted).child(text.into())
}
