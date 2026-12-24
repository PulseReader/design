use gpui::{
    App, Context, EventEmitter, FocusHandle, FontWeight, Global, KeyBinding, MouseButton, Role,
    SharedString, Window, actions, deferred, div, prelude::*, px,
};

use super::{Button, ButtonSize, column, enter, note, row};
use crate::ActiveTheme;

actions!(pulse_dialog, [Dismiss, OtherButton]);

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("PulseDialog");
    cx.bind_keys([
        KeyBinding::new("escape", Dismiss, context),
        KeyBinding::new("tab", OtherButton, context),
        KeyBinding::new("shift-tab", OtherButton, context),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmDialogEvent {
    Confirmed,
    Cancelled,
}

#[derive(Default)]
pub(super) struct DialogOpen(pub(super) bool);

impl Global for DialogOpen {}

pub struct ConfirmDialog {
    title: SharedString,
    note: SharedString,
    action: SharedString,
    cancel: FocusHandle,
    confirm: FocusHandle,
    opener: Option<FocusHandle>,
}

impl EventEmitter<ConfirmDialogEvent> for ConfirmDialog {}

impl ConfirmDialog {
    pub fn new(
        title: impl Into<SharedString>,
        note: impl Into<SharedString>,
        action: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let opener = window.focused(cx);
        cx.set_global(DialogOpen(true));
        cx.on_release(|_, cx| cx.set_global(DialogOpen(false)))
            .detach();
        let cancel = cx.focus_handle().tab_index(0).tab_stop(true);
        window.focus(&cancel, cx);
        Self {
            title: title.into(),
            note: note.into(),
            action: action.into(),
            cancel,
            confirm: cx.focus_handle().tab_index(0).tab_stop(true),
            opener,
        }
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(opener) = &self.opener {
            window.focus(opener, cx);
        }
        cx.emit(ConfirmDialogEvent::Cancelled);
    }
}

impl Render for ConfirmDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let card = column()
            .id("dialog")
            .role(Role::AlertDialog)
            .aria_label(self.title.clone())
            .occlude()
            .w_full()
            .max_w(px(440.))
            .gap(px(10.))
            .px(px(24.))
            .py(px(22.))
            .bg(t.ground)
            .border_1()
            .border_color(t.line)
            .rounded(px(8.))
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .child(note(self.note.clone(), cx))
            .child(
                row()
                    .justify_end()
                    .gap(px(10.))
                    .mt(px(10.))
                    .child(
                        Button::new("cancel", "Cancel")
                            .cancel()
                            .size(ButtonSize::Medium)
                            .focus_handle(&self.cancel)
                            .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))),
                    )
                    .child(
                        Button::new("confirm", self.action.clone())
                            .danger()
                            .solid()
                            .size(ButtonSize::Medium)
                            .focus_handle(&self.confirm)
                            .on_click(
                                cx.listener(|_, _, _, cx| cx.emit(ConfirmDialogEvent::Confirmed)),
                            ),
                    ),
            );
        deferred(
            div()
                .id("scrim")
                .key_context("PulseDialog")
                .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
                .on_action(cx.listener(|this, _: &OtherButton, window, cx| {
                    let next = if this.cancel.is_focused(window) {
                        &this.confirm
                    } else {
                        &this.cancel
                    };
                    window.focus(next, cx);
                }))
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .bg(t.scrim)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.dismiss(window, cx)),
                )
                .child(enter(
                    card.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                    "dialog-enter",
                    px(14.),
                    px(0.),
                )),
        )
        .with_priority(2)
    }
}
