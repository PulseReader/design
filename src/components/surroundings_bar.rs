use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, Role, Window, div, prelude::*, px};

use super::{Button, Handler, enter, row};
use crate::{ActiveTheme, Clock, Millis, Surroundings};

#[derive(IntoElement)]
pub struct SurroundingsBar {
    around: Surroundings,
    clock: Clock,
    span: Option<(Millis, Millis)>,
    on_change: Option<Handler<Surroundings>>,
    on_back: Option<Handler<()>>,
}

impl SurroundingsBar {
    pub fn new(around: Surroundings, clock: Clock) -> Self {
        Self {
            around,
            clock,
            span: None,
            on_change: None,
            on_back: None,
        }
    }

    /// The first and last loaded times. "More" turns off once both are shown.
    pub fn span(mut self, span: Option<(Millis, Millis)>) -> Self {
        self.span = span;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Surroundings, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_back(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_back = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SurroundingsBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let around = self.around;
        let all = self
            .span
            .is_some_and(|(start, end)| around.selection().covers(start, end));
        let step = |id: &'static str, label: &'static str, to: Option<Surroundings>| {
            let on_change = self.on_change.clone();
            Button::new(id, label)
                .disabled(to.is_none())
                .when_some(to, |this, to| {
                    this.aria_label(format!("{label}: {} before and after", to.margin()))
                        .when_some(on_change, |this, f| {
                            this.on_click(move |_, window, cx| f(&to, window, cx))
                        })
                })
        };
        let bar = row()
            .id("surroundings")
            .role(Role::Group)
            .aria_label("Surrounding lines")
            .flex_none()
            .flex_wrap()
            .w_full()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .px(px(14.))
            .py(px(6.))
            .bg(t.chrome)
            .border_b_1()
            .border_color(t.line)
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .text_color(t.accent)
                    .child(format!(
                        "Surrounding lines: {} before and after {}, {}, filters ignored",
                        around.margin(),
                        self.clock.day(around.at),
                        self.clock.time(around.at)
                    )),
            )
            .child(step("less", "Less", around.narrower()))
            .child(step("more", "More", around.wider().filter(|_| !all)))
            .child(
                Button::new("back-to-results", "Back to results")
                    .primary()
                    .when_some(self.on_back, |this, f| {
                        this.on_click(move |_, window, cx| f(&(), window, cx))
                    }),
            );
        enter(bar, "surroundings-enter", px(0.), px(0.))
    }
}
