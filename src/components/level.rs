use std::rc::Rc;

use gpui::{
    App, FontWeight, Hsla, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div,
    prelude::*, px, rgb,
};

use super::{Handler, KeyboardFocus};
use crate::{ActiveTheme, Level, Theme, fill, paint};

pub fn level_color(level: &Level, theme: &Theme) -> Hsla {
    rgb(paint(level.color, theme.dark)).into()
}

pub fn level_swatch(level: &Level, theme: &Theme) -> Hsla {
    rgb(fill(level.color, theme.dark).0).into()
}

#[derive(IntoElement)]
pub struct LevelBadge {
    name: SharedString,
    color: Option<Hsla>,
    back: Option<Hsla>,
    strong: bool,
}

impl LevelBadge {
    pub fn new(level: &Level, theme: &Theme) -> Self {
        Self {
            name: level.name.clone().into(),
            color: Some(if level.filled {
                rgb(fill(level.color, theme.dark).1).into()
            } else {
                level_color(level, theme)
            }),
            back: level.filled.then(|| level_swatch(level, theme)),
            strong: level.filled || level.severity >= 30,
        }
    }

    pub fn unknown(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            color: None,
            back: None,
            strong: false,
        }
    }
}

impl RenderOnce for LevelBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let color = self.color.unwrap_or(t.muted);
        div()
            .flex_none()
            .max_w_full()
            .px(px(5.))
            .ml(px(-5.))
            .rounded(px(3.))
            .line_height(px(18.))
            .font_family(t.mono_font.clone())
            .truncate()
            .text_color(color)
            .when_some(self.back, |this, back| this.bg(back))
            .when(self.strong, |this| this.font_weight(FontWeight::SEMIBOLD))
            .child(self.name)
    }
}

#[derive(IntoElement)]
pub struct LevelToggle {
    level: Level,
    count: usize,
    on: bool,
    on_change: Option<Handler<bool>>,
}

impl LevelToggle {
    pub fn new(level: Level, count: usize, on: bool) -> Self {
        Self {
            level,
            count,
            on,
            on_change: None,
        }
    }

    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for LevelToggle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let on = self.on;
        div()
            .id(("level", usize::from(self.level.severity)))
            .role(Role::Button)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .aria_label(format!("{}, {} lines", self.level.name, self.count))
            .flex_none()
            .px(px(9.))
            .py(px(3.))
            .border_1()
            .rounded(px(5.))
            .whitespace_nowrap()
            .map(|this| {
                if on {
                    this.border_color(t.muted)
                        .bg(t.ground)
                        .text_color(level_color(&self.level, t))
                } else {
                    this.border_color(t.line)
                        .bg(t.chrome)
                        .text_color(t.muted)
                        .line_through()
                }
            })
            .child(format!("{} {}", self.level.name, self.count))
            .when_some(self.on_change, |this, on_change| {
                this.keyboard_focus(t)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| on_change(&!on, window, cx))
            })
    }
}

pub fn level_name(line: &super::LogLine, cx: &App) -> Option<SharedString> {
    let severity = line.severity.as_ref()?;
    Some(
        match (cx.global::<crate::LevelSet>().resolve(severity), severity) {
            (Some(level), _) => level.name.clone().into(),
            (None, crate::Severity::Name(name)) => name.clone().into(),
            (None, crate::Severity::Number(n)) => n.to_string().into(),
        },
    )
}
