use gpui::{
    App, Hsla, IntoElement, Pixels, RenderOnce, Transformation, Window, percentage, prelude::*, px,
    svg,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconName {
    Search,
    ChevronUp,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Calendar,
    Check,
    Dash,
    Close,
    Plus,
    Sun,
    Moon,
    Settings,
    Move,
    Trash,
    Copy,
    Help,
    Computer,
    Server,
    Cloud,
    Folder,
}

impl IconName {
    fn data(self) -> &'static [u8] {
        macro_rules! icon {
            ($body:literal) => {
                concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.8">"#,
                    $body,
                    "</svg>"
                )
                .as_bytes()
            };
        }
        match self {
            Self::Search => icon!(r#"<circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14 14"/>"#),
            Self::ChevronUp => icon!(r#"<path d="M3 10.5 8 5.5l5 5"/>"#),
            Self::ChevronDown => icon!(r#"<path d="M3 5.5l5 5 5-5"/>"#),
            Self::ChevronLeft => icon!(r#"<path d="M10.5 3l-5 5 5 5"/>"#),
            Self::Calendar => icon!(
                r#"<path stroke-width="1.6" d="M2 3.5h12v10.5H2zM2 7h12M5 1.5v3.5M11 1.5v3.5"/>"#
            ),
            Self::ChevronRight => icon!(r#"<path d="M5.5 3l5 5-5 5"/>"#),
            Self::Check => icon!(r#"<path stroke-width="2.4" d="M3 8.5l3.4 3.4L13 4.8"/>"#),
            Self::Dash => icon!(r#"<path stroke-width="2.4" d="M3.5 8h9"/>"#),
            Self::Close => icon!(r#"<path d="M4 4l8 8M12 4l-8 8"/>"#),
            Self::Plus => icon!(r#"<path stroke-width="2" d="M8 2.5v11M2.5 8h11"/>"#),
            Self::Sun => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M8 5.1a2.9 2.9 0 0 1 0 5.8 2.9 2.9 0 0 1 0-5.8zM8 1v1.6M8 13.4V15M1 8h1.6M13.4 8H15M3.05 3.05l1.13 1.13M11.82 11.82l1.13 1.13M3.05 12.95l1.13-1.13M11.82 4.18l1.13-1.13"/></g>"#
            ),
            Self::Moon => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 9.6A5.8 5.8 0 1 1 6.4 2.5a5.4 5.4 0 0 0 7.1 7.1z"/></g>"#
            ),
            Self::Settings => icon!(
                r#"<g transform="scale(.66667)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></g>"#
            ),
            Self::Move => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M1.5 12.5v-9h4.3l1.6 2h7.1v7.5h-13zM5 9.2h5.5M8.6 7.3l1.9 1.9-1.9 1.9"/></g>"#
            ),
            Self::Copy => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3"/></g>"#
            ),
            Self::Help => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="6.5"/><path d="M6.2 6.2a1.9 1.9 0 0 1 3.6.8c0 1.3-1.8 1.6-1.8 2.8M8 11.6v.1"/></g>"#
            ),
            Self::Computer => icon!(
                r#"<g transform="scale(.8)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 4h13v9h-13zM1.5 16h17"/></g>"#
            ),
            Self::Server => icon!(
                r#"<g transform="scale(.8)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3.5h14v5.5H3zM3 11h14v5.5H3zM6 6.25h.01M6 13.75h.01M10 6.25h4M10 13.75h4"/></g>"#
            ),
            Self::Cloud => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M4.6 12.5h6.9a3 3 0 0 0 .5-5.96A4 4 0 0 0 4.3 6.4a3.1 3.1 0 0 0 .3 6.1z"/></g>"#
            ),
            Self::Folder => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M1.5 12.5v-9h4.3l1.6 2h7.1v7z"/></g>"#
            ),
            Self::Trash => icon!(
                r#"<g stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2 4h12M6 4V2h4v2M3.5 4l.7 10h7.6l.7-10M6.6 7v4.2M9.4 7v4.2"/></g>"#
            ),
        }
    }
}

#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
    turn: f32,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: px(14.),
            color: None,
            turn: 0.,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Turns the icon clockwise. 1 is all the way round.
    pub fn turn(mut self, turn: f32) -> Self {
        self.turn = turn;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        svg()
            .data(self.name.data())
            .size(self.size)
            .flex_none()
            .text_color(color)
            .when(self.turn != 0., |this| {
                this.with_transformation(Transformation::rotate(percentage(self.turn)))
            })
    }
}
