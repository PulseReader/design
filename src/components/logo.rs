use gpui::{App, IntoElement, Pixels, RenderOnce, Window, div, prelude::*, px, svg};

use crate::ActiveTheme;

#[derive(IntoElement)]
pub struct Logo {
    size: Pixels,
}

macro_rules! layer {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

const QUIET: &[u8] = layer!(
    r#"<rect y="14" width="3" height="6" rx=".8"/><rect x="21" y="16" width="3" height="4" rx=".8"/>"#
);
const SPIKE: &[u8] = layer!(
    r#"<rect x="8" y="10" width="3" height="10" rx=".8"/><rect x="13" y="5" width="3" height="15" rx=".8"/>"#
);
const SELECTION: &[u8] = layer!(
    r#"<rect x="6" y="2" width="12" height="20" rx="2" fill="none" stroke="black" stroke-width="2"/>"#
);

impl Logo {
    pub fn new() -> Self {
        Self { size: px(24.) }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl Default for Logo {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Logo {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let layer = |data, color| {
            svg()
                .data(data)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .text_color(color)
        };
        div()
            .relative()
            .flex_none()
            .size(self.size)
            .child(layer(QUIET, t.muted))
            .child(layer(SPIKE, t.error))
            .child(layer(SELECTION, t.accent))
    }
}
