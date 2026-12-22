use std::{ops::Range, rc::Rc};

use gpui::{
    App, FontWeight, HighlightStyle, Hsla, IntoElement, RenderOnce, SharedString, StyledText,
    Window, div, prelude::*, px,
};

use super::{Select, column, row};
use crate::{ActiveTheme, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldRole {
    Time,
    Level,
    Message,
    #[default]
    Extra,
}

impl FieldRole {
    pub const ALL: [Self; 4] = [Self::Time, Self::Level, Self::Message, Self::Extra];

    pub fn name(self) -> &'static str {
        match self {
            Self::Time => "Time",
            Self::Level => "Level",
            Self::Message => "Message",
            Self::Extra => "Extra field",
        }
    }

    pub fn guess(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "ts" | "time" | "timestamp" | "@timestamp" | "date" => Self::Time,
            "level" | "lvl" | "severity" | "status" | "priority" => Self::Level,
            "msg" | "message" | "request" => Self::Message,
            _ => Self::Extra,
        }
    }

    fn color(self, t: &Theme) -> Hsla {
        match self {
            Self::Time => t.field_time,
            Self::Level => t.field_level,
            Self::Message => t.field_message,
            Self::Extra => t.field_other,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedField {
    pub name: SharedString,
    pub value: SharedString,
    pub range: Range<usize>,
    pub role: FieldRole,
}

#[derive(IntoElement)]
pub struct FormatSample {
    line: SharedString,
    fields: Vec<ParsedField>,
}

impl FormatSample {
    pub fn new(line: impl Into<SharedString>, fields: Vec<ParsedField>) -> Self {
        Self {
            line: line.into(),
            fields,
        }
    }
}

impl RenderOnce for FormatSample {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let mut fields = self.fields;
        fields.sort_by_key(|field| field.range.start);
        let mut at = 0;
        let mut spans = Vec::new();
        for field in fields {
            let range = field.range;
            if range.is_empty() || range.start < at || self.line.get(range.clone()).is_none() {
                continue;
            }
            at = range.end;
            spans.push((
                range,
                HighlightStyle {
                    background_color: Some(field.role.color(t)),
                    ..Default::default()
                },
            ));
        }
        div()
            .w_full()
            .px(px(20.))
            .py(px(18.))
            .bg(t.band)
            .font_family(t.mono_font.clone())
            .text_size(px(15.))
            .line_height(px(30.))
            .child(StyledText::new(self.line).with_highlights(spans))
    }
}

type RoleHandler = Rc<dyn Fn(usize, FieldRole, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct FieldTable {
    fields: Vec<ParsedField>,
    on_change: Option<RoleHandler>,
}

impl FieldTable {
    pub fn new(fields: Vec<ParsedField>) -> Self {
        Self {
            fields,
            on_change: None,
        }
    }

    pub fn on_change(
        mut self,
        f: impl Fn(usize, FieldRole, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

fn columns(name: impl IntoElement, value: impl IntoElement, role: impl IntoElement) -> gpui::Div {
    row()
        .w_full()
        .gap(px(16.))
        .py(px(6.))
        .child(div().flex_none().w(px(190.)).child(name))
        .child(div().flex_1().min_w_0().child(value))
        .child(div().flex_none().w(px(150.)).child(role))
}

impl RenderOnce for FieldTable {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        column()
            .w_full()
            .child(
                columns("Field", "Value", "Show as")
                    .text_size(px(13.))
                    .text_color(t.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .border_b_1()
                    .border_color(t.muted),
            )
            .children(self.fields.into_iter().enumerate().map(|(ix, field)| {
                let on_change = self.on_change.clone();
                let selected = FieldRole::ALL
                    .iter()
                    .position(|role| *role == field.role)
                    .unwrap_or(3);
                columns(
                    row().child(
                        div()
                            .max_w_full()
                            .truncate()
                            .px(px(6.))
                            .py(px(1.))
                            .bg(field.role.color(&t))
                            .font_family(t.mono_font.clone())
                            .text_size(px(13.))
                            .child(field.name.clone()),
                    ),
                    div()
                        .font_family(t.mono_font.clone())
                        .text_size(px(13.))
                        .child(field.value),
                    row().child(
                        div().w(px(130.)).child(
                            Select::new(
                                ("role", ix),
                                format!("Show {} as", field.name),
                                FieldRole::ALL.map(FieldRole::name),
                                selected,
                            )
                            .when_some(on_change, |this, on_change| {
                                this.on_change(move |to, window, cx| {
                                    on_change(ix, FieldRole::ALL[*to], window, cx)
                                })
                            }),
                        ),
                    ),
                )
                .border_b_1()
                .border_color(t.line)
            }))
    }
}
