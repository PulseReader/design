use gpui::{
    AnimationExt, Context, EventEmitter, FontWeight, Role, SharedString, Window, div, prelude::*,
    px,
};

use super::{KeyboardFocus, Tip, ease, row};
use crate::{ActiveTheme, Clock, Millis};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneSwitchEvent {
    Changed(Clock),
}

pub struct ZoneSwitch {
    clock: Clock,
    now: Millis,
}

impl EventEmitter<ZoneSwitchEvent> for ZoneSwitch {}

impl ZoneSwitch {
    pub fn new(clock: Clock, now: Millis) -> Self {
        Self { clock, now }
    }

    pub fn clock(&self) -> Clock {
        self.clock
    }

    pub fn set_now(&mut self, now: Millis, cx: &mut Context<Self>) {
        if Clock::LOCAL.offset_at(self.now) != Clock::LOCAL.offset_at(now) {
            cx.notify();
        }
        self.now = now;
    }

    fn pick(&mut self, clock: Clock, cx: &mut Context<Self>) {
        if self.clock != clock {
            self.clock = clock;
            cx.emit(ZoneSwitchEvent::Changed(clock));
            cx.notify();
        }
    }
}

impl Render for ZoneSwitch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let local = format!("Local ({})", Clock::LOCAL.zone_name(self.now));
        let choices: [(Clock, SharedString, &str); 2] = [
            (Clock::UTC, "UTC".into(), "Show times in UTC"),
            (
                Clock::LOCAL,
                local.into(),
                "Show times in this computer’s time zone",
            ),
        ];
        row()
            .id("zones")
            .role(Role::Group)
            .aria_label("Time zone")
            .flex_none()
            .gap(px(2.))
            .h(px(30.))
            .p(px(2.))
            .border_1()
            .border_color(t.line)
            .rounded(px(5.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (clock, name, about))| {
                        let on = self.clock == clock;
                        let tint = t.tint;
                        let hover = if on { t.tint } else { t.tint.opacity(0.6) };
                        div()
                            .id(ix)
                            .role(Role::Button)
                            .aria_label(name.clone())
                            .aria_selected(on)
                            .tooltip(move |_, cx| Tip::view(about, cx))
                            .keyboard_focus(&t)
                            .flex()
                            .items_center()
                            .h_full()
                            .px(px(9.))
                            .rounded(px(3.))
                            .cursor_pointer()
                            .hover(move |style| style.bg(hover))
                            .child(name)
                            .on_click(cx.listener(move |this, _, _, cx| this.pick(clock, cx)))
                            .with_spring(("zone", ix), ease(on), move |this, at| {
                                this.bg(tint.opacity(at.0.clamp(0., 1.)))
                            })
                    }),
            )
    }
}
