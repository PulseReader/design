pub mod app;
pub mod components;
pub mod model;
pub mod theme;

pub use components::*;
pub use model::*;
pub use theme::{ActiveTheme, Theme};

use gpui::App;

pub fn init(dark: bool, cx: &mut App) {
    theme::init(dark, cx);
    components::bind_keys(cx);
    components::follow_system(cx);
    cx.set_global(LevelSet::default());
}

impl gpui::Global for LevelSet {}
