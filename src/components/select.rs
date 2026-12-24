use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, KeyBinding, Pixels, RenderOnce, Role, SharedString,
    Window, actions, anchored, deferred, div, prelude::*, px, relative,
};

use super::{Handler, Icon, IconName, KeyboardFocus, column, enter, menu_chevron, row};
use crate::ActiveTheme;

actions!(pulse_select, [ChooseNext, ChoosePrevious, CloseMenu]);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", ChooseNext, Some("PulseSelect")),
        KeyBinding::new("up", ChoosePrevious, Some("PulseSelect")),
        KeyBinding::new("escape", CloseMenu, Some("PulseSelect")),
    ]);
}

#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    width: Option<Pixels>,
    extra: Option<(SharedString, Handler<()>)>,
    on_change: Option<Handler<usize>>,
}

impl Select {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            width: None,
            extra: None,
            on_change: None,
        }
    }

    pub fn field(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn command(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&(), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.extra = Some((label.into(), Rc::new(f)));
        self
    }

    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let is_open = *open.read(cx);
        let t = cx.theme().clone();
        let (hover, press) = (t.tint.opacity(0.6), t.tint);
        let selected = self.selected;
        let last = self.options.len().saturating_sub(1);
        let current = self.options.get(selected).cloned().unwrap_or_default();
        let pick = {
            let on_change = self.on_change.clone();
            Rc::new(move |ix: usize, window: &mut Window, cx: &mut App| {
                if ix != selected
                    && let Some(on_change) = &on_change
                {
                    on_change(&ix, window, cx);
                }
            })
        };
        let (next, previous) = (pick.clone(), pick.clone());
        let (toggle, close, close_outside) = (open.clone(), open.clone(), open.clone());

        let command = self.extra.map(|(label, f)| {
            let (open, hover) = (open.clone(), t.band);
            column()
                .mt(px(4.))
                .pt(px(4.))
                .border_t_1()
                .border_color(t.line)
                .child(
                    row()
                        .id("command")
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(4.))
                        .cursor_pointer()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.accent)
                        .hover(move |style| style.bg(hover))
                        .child(Icon::new(IconName::Plus).size(px(12.)))
                        .child(label)
                        .on_click(move |_, window, cx| {
                            open.update(cx, |open, cx| {
                                *open = false;
                                cx.notify();
                            });
                            f(&(), window, cx);
                        }),
                )
        });
        let menu =
            is_open.then(|| {
                deferred(
                    anchored().snap_to_window_with_margin(px(8.)).child(enter(
                        column()
                            .id("menu")
                            .role(Role::ListBox)
                            .occlude()
                            .py(px(4.))
                            .min_w(self.width.unwrap_or(px(150.)))
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .bg(t.ground)
                            .border_1()
                            .border_color(t.muted)
                            .rounded(px(6.))
                            .on_mouse_down_out(move |_, _, cx| {
                                close_outside.update(cx, |open, cx| {
                                    *open = false;
                                    cx.notify();
                                });
                            })
                            .children(self.options.iter().cloned().enumerate().map(
                                |(ix, option)| {
                                    let (pick, open, hover) = (pick.clone(), open.clone(), t.band);
                                    row()
                                        .id(ix)
                                        .role(Role::ListBoxOption)
                                        .aria_label(option.clone())
                                        .aria_selected(ix == selected)
                                        .gap(px(8.))
                                        .px(px(10.))
                                        .py(px(4.))
                                        .cursor_pointer()
                                        .whitespace_nowrap()
                                        .hover(move |style| style.bg(hover))
                                        .child(div().size(px(12.)).flex_none().when(
                                            ix == selected,
                                            |this| {
                                                this.child(Icon::new(IconName::Check).size(px(12.)))
                                            },
                                        ))
                                        .child(option)
                                        .on_click(move |_, window, cx| {
                                            open.update(cx, |open, cx| {
                                                *open = false;
                                                cx.notify();
                                            });
                                            pick(ix, window, cx);
                                        })
                                },
                            ))
                            .children(command),
                        "menu-enter",
                        px(-1.),
                        px(4.),
                    )),
                )
                .with_priority(1)
            });

        column()
            .relative()
            .flex_none()
            .child(
                row()
                    .id(self.id)
                    .when_some(self.width, |this, width| this.w(width))
                    .key_context("PulseSelect")
                    .role(Role::ComboBox)
                    .aria_label(self.label)
                    .aria_value(current.clone())
                    .aria_expanded(is_open)
                    .keyboard_focus(&t)
                    .cursor_pointer()
                    .gap(px(8.))
                    .pl(px(9.))
                    .pr(px(7.))
                    .py(if self.width.is_some() { px(8.) } else { px(4.) })
                    .border_1()
                    .border_color(if self.width.is_some() {
                        t.muted
                    } else {
                        t.line
                    })
                    .rounded(px(5.))
                    .bg(t.ground)
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(press))
                    .whitespace_nowrap()
                    .on_action(move |_: &ChooseNext, window, cx| {
                        next((selected + 1).min(last), window, cx)
                    })
                    .on_action(move |_: &ChoosePrevious, window, cx| {
                        previous(selected.saturating_sub(1), window, cx)
                    })
                    .on_action(move |_: &CloseMenu, _, cx| {
                        close.update(cx, |open, cx| {
                            *open = false;
                            cx.notify();
                        })
                    })
                    .when(!is_open, |this| {
                        this.on_click(move |_, _, cx| {
                            toggle.update(cx, |open, cx| {
                                *open = true;
                                cx.notify();
                            })
                        })
                    })
                    .child(div().flex_1().min_w_0().truncate().child(current))
                    .child(menu_chevron(is_open)),
            )
            .children(menu.map(|menu| div().absolute().top(relative(1.)).left_0().child(menu)))
    }
}
