use gpui::{App, Global, Hsla, SharedString, rgb, rgba};

pub const UI_FONT: &str = "Spline Sans";
pub const MONO_FONT: &str = "Spline Sans Mono";

#[derive(Clone, Debug)]
pub struct Theme {
    pub dark: bool,
    pub ground: Hsla,
    pub band: Hsla,
    pub chrome: Hsla,
    pub brand: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub accent: Hsla,
    pub tint: Hsla,
    pub on_accent: Hsla,
    pub error: Hsla,
    pub warn: Hsla,
    pub hit: Hsla,
    pub hit_ink: Hsla,
    pub veil: Hsla,
    pub scrim: Hsla,
    pub notice: Hsla,
    pub field_time: Hsla,
    pub field_level: Hsla,
    pub field_message: Hsla,
    pub field_other: Hsla,
    pub ui_font: SharedString,
    pub mono_font: SharedString,
}

impl Global for Theme {}

impl Theme {
    pub fn light() -> Self {
        Self {
            dark: false,
            ground: rgb(0xFFFFFF).into(),
            band: rgb(0xEAF5EC).into(),
            chrome: rgb(0xDCEDE0).into(),
            brand: rgb(0xC6E2CC).into(),
            ink: rgb(0x12241B).into(),
            muted: rgb(0x4A5F54).into(),
            line: rgb(0xA9CBB2).into(),
            accent: rgb(0x1D4DB8).into(),
            tint: rgb(0xD5E0FA).into(),
            on_accent: rgb(0xFFFFFF).into(),
            error: rgb(0xA8201A).into(),
            warn: rgb(0x7A4F00).into(),
            hit: rgb(0xFFE07A).into(),
            hit_ink: rgb(0x12241B).into(),
            veil: rgba(0xDCEDE080).into(),
            scrim: rgba(0x12241B73).into(),
            notice: rgb(0xFFEBC9).into(),
            field_time: rgb(0xBFE3C6).into(),
            field_level: rgb(0xFFD9A8).into(),
            field_message: rgb(0xC9D8FB).into(),
            field_other: rgb(0xE6EBE8).into(),
            ui_font: UI_FONT.into(),
            mono_font: MONO_FONT.into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            ground: rgb(0x101D16).into(),
            band: rgb(0x182B20).into(),
            chrome: rgb(0x1A3024).into(),
            brand: rgb(0x24483A).into(),
            ink: rgb(0xE4EFE8).into(),
            muted: rgb(0xA3B8AB).into(),
            line: rgb(0x35584A).into(),
            accent: rgb(0xA3BCFF).into(),
            tint: rgb(0x2A3C66).into(),
            on_accent: rgb(0x101D16).into(),
            error: rgb(0xFF9E91).into(),
            warn: rgb(0xF0C46C).into(),
            hit: rgb(0xF0C46C).into(),
            hit_ink: rgb(0x101D16).into(),
            veil: rgba(0x1A302480).into(),
            scrim: rgba(0x00000099).into(),
            notice: rgb(0x4A3712).into(),
            field_time: rgb(0x2C5A3A).into(),
            field_level: rgb(0x6B4716).into(),
            field_message: rgb(0x2F4682).into(),
            field_other: rgb(0x2A3A32).into(),
            ui_font: UI_FONT.into(),
            mono_font: MONO_FONT.into(),
        }
    }

    pub fn set_dark(dark: bool, cx: &mut App) {
        init(dark, cx);
        cx.refresh_windows();
    }
}

pub(crate) fn init(dark: bool, cx: &mut App) {
    let mut theme = if dark { Theme::dark() } else { Theme::light() };
    let installed = cx.text_system().all_font_names();
    let pick = |wanted: &str, fallbacks: &[&str]| -> SharedString {
        std::iter::once(&wanted)
            .chain(fallbacks)
            .find(|name| installed.iter().any(|font| font == *name))
            .map_or_else(|| wanted.to_string().into(), |name| name.to_string().into())
    };
    theme.ui_font = pick(
        UI_FONT,
        &[
            "Helvetica Neue",
            "Segoe UI",
            "Inter",
            "Noto Sans",
            "DejaVu Sans",
        ],
    );
    theme.mono_font = pick(
        MONO_FONT,
        &["Menlo", "Consolas", "Noto Sans Mono", "DejaVu Sans Mono"],
    );
    cx.set_global(theme);
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast;
    use gpui::Rgba;

    fn hex(color: Hsla) -> u32 {
        let c = Rgba::from(color);
        [c.r, c.g, c.b]
            .into_iter()
            .fold(0, |hex, c| (hex << 8) | (c * 255.).round() as u32)
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for t in [Theme::light(), Theme::dark()] {
            for (on, surface) in [
                ("ground", t.ground),
                ("band", t.band),
                ("chrome", t.chrome),
                ("brand", t.brand),
                ("tint", t.tint),
            ] {
                for (name, color) in [
                    ("ink", t.ink),
                    ("muted", t.muted),
                    ("accent", t.accent),
                    ("error", t.error),
                    ("warn", t.warn),
                ] {
                    assert!(
                        contrast(hex(color), hex(surface)) >= 4.5,
                        "{name} on {on}, dark: {}",
                        t.dark
                    );
                }
            }
            assert!(contrast(hex(t.on_accent), hex(t.accent)) >= 4.5);
            assert!(contrast(hex(t.ground), hex(t.error)) >= 4.5);
        }
    }
}
