use gpui::{App, ElementId, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use super::{Handler, Icon, IconName, KeyboardFocus, row};
use crate::ActiveTheme;

pub struct Folder {
    pub name: SharedString,
    pub note: SharedString,
}

#[derive(IntoElement)]
pub struct FolderTiles {
    id: ElementId,
    folders: Vec<Folder>,
    on_open: Option<Handler<usize>>,
}

impl FolderTiles {
    pub fn new(id: impl Into<ElementId>, folders: Vec<Folder>) -> Self {
        Self {
            id: id.into(),
            folders,
            on_open: None,
        }
    }

    pub fn on_open(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for FolderTiles {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let on_open = self.on_open;
        let tiles = self.folders.into_iter().enumerate().map(|(ix, folder)| {
            let hover = t.tint.opacity(0.6);
            let label = if folder.note.is_empty() {
                format!("Open folder {}", folder.name)
            } else {
                format!("Open folder {}, {}", folder.name, folder.note)
            };
            row()
                .id(ix)
                .role(Role::Button)
                .aria_label(label)
                .keyboard_focus(&t)
                .cursor_pointer()
                .gap(px(8.))
                .min_w(px(150.))
                .max_w(px(320.))
                .px(px(12.))
                .py(px(9.))
                .border_1()
                .border_color(t.line)
                .rounded(px(5.))
                .hover(move |style| style.bg(hover))
                .child(Icon::new(IconName::Folder).color(t.muted))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(folder.name),
                )
                .when(!folder.note.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .pl(px(6.))
                            .text_size(px(13.))
                            .text_color(t.accent)
                            .child(folder.note),
                    )
                })
                .when_some(on_open.clone(), |this, on_open| {
                    this.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_open(&ix, window, cx)
                    })
                })
        });
        row()
            .id(self.id)
            .role(Role::Group)
            .aria_label("Folders")
            .flex_wrap()
            .gap(px(8.))
            .children(tiles)
    }
}
