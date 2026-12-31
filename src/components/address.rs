use gpui::{
    App, CursorStyle, Entity, Focusable as _, IntoElement, MouseButton, RenderOnce, SharedString,
    Window, div, prelude::*, px,
};

use super::{TextInput, focus_ring, row};
use crate::ActiveTheme;

#[derive(IntoElement)]
pub struct AddressBar {
    prefix: SharedString,
    input: Entity<TextInput>,
}

impl AddressBar {
    pub fn new(prefix: impl Into<SharedString>, input: Entity<TextInput>) -> Self {
        Self {
            prefix: prefix.into(),
            input,
        }
    }
}

impl RenderOnce for AddressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let focused = self.input.read(cx).is_focused(window);
        let input = self.input.clone();
        div()
            .flex()
            .w_full()
            .h(px(48.))
            .border_1()
            .border_color(if focused { t.accent } else { t.muted })
            .rounded(px(7.))
            .bg(t.ground)
            .font_family(t.mono_font.clone())
            .text_size(px(16.))
            .cursor(CursorStyle::IBeam)
            .when(focused, |this| {
                this.shadow(focus_ring(t.accent.opacity(0.35)))
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&input.focus_handle(cx), cx)
            })
            .child(
                row()
                    .flex_none()
                    .h_full()
                    .px(px(14.))
                    .border_r_1()
                    .border_color(t.line)
                    .rounded_l(px(6.))
                    .bg(t.band)
                    .text_color(t.muted)
                    .child(self.prefix),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(px(12.))
                    .child(self.input),
            )
    }
}
