//! Window themes, palette tokens and runtime font-family resolution.

use gpui::{Hsla, SharedString, WindowAppearance, rgb};

/// Candidate UI font families in priority order.
const UI_FONT_CANDIDATES: &[&str] = &[
    "Inter",
    "Segoe UI",
    "Helvetica Neue",
    "SF Pro Text",
    "Noto Sans",
    "Liberation Sans",
    "DejaVu Sans",
    "IBM Plex Sans",
];

/// Candidate display and draft serif families in priority order.
const SERIF_FONT_CANDIDATES: &[&str] = &[
    "Iowan Old Style",
    "Palatino Linotype",
    "Palatino",
    "Georgia",
    "Noto Serif",
    "PT Serif",
    "Liberation Serif",
    "DejaVu Serif",
];

/// Candidate monospace families in priority order.
const MONO_FONT_CANDIDATES: &[&str] = &[
    "SF Mono",
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
];

/// Fallback family understood by GPUI on every platform.
const SYSTEM_UI_FONT: &str = ".SystemUIFont";

/// Resolved font families for the UI, serif display/draft and monospace roles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    /// Body and control text.
    pub ui: SharedString,
    /// Headings, placeholders and the live draft.
    pub serif: SharedString,
    /// Timer, key caps and small meta text.
    pub mono: SharedString,
}

impl Fonts {
    /// Picks the first installed family from each candidate list.
    #[must_use]
    pub fn resolve(available: &[String]) -> Self {
        Self {
            ui: pick_family(available, UI_FONT_CANDIDATES),
            serif: pick_family(available, SERIF_FONT_CANDIDATES),
            mono: pick_family(available, MONO_FONT_CANDIDATES),
        }
    }
}

fn pick_family(available: &[String], candidates: &[&str]) -> SharedString {
    let found = candidates.iter().find(|candidate| {
        available
            .iter()
            .any(|name| name.eq_ignore_ascii_case(candidate))
    });
    match found {
        Some(candidate) => SharedString::from(*candidate),
        None => SharedString::from(SYSTEM_UI_FONT),
    }
}

/// Colour tokens and artwork colours of one window theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Main window surface.
    pub surface: Hsla,
    /// Secondary surface token.
    pub surface_2: Hsla,
    /// Microphone popover surface.
    pub popover: Hsla,
    /// Primary text.
    pub text: Hsla,
    /// Secondary text.
    pub text_soft: Hsla,
    /// Muted text.
    pub muted: Hsla,
    /// Faintest text and placeholders.
    pub muted_2: Hsla,
    /// Window and control borders.
    pub border: Hsla,
    /// Soft borders and separators.
    pub border_soft: Hsla,
    /// Accent colour.
    pub accent: Hsla,
    /// Strong accent for primary buttons and active markers.
    pub accent_strong: Hsla,
    /// Text on the strong accent.
    pub on_accent: Hsla,
    /// Recording and error accent.
    pub rec: Hsla,
    /// Loading accent.
    pub warm: Hsla,
    /// Status chip and icon badge background.
    pub chip: Hsla,
    /// Progress track.
    pub track: Hsla,
    /// Hover and selected row background.
    pub hover: Hsla,
    /// Key cap background.
    pub key_bg: Hsla,
    /// Sleeping cat body.
    pub cat_fill: Hsla,
    /// Sleeping cat outline and face.
    pub cat_line: Hsla,
    /// Sleeping cat inner ears.
    pub cat_ear: Hsla,
    /// Sleeping cat ground shadow.
    pub cat_shadow: Hsla,
}

impl Theme {
    /// Light «Тихий сад» palette.
    #[must_use]
    pub fn quiet_garden() -> Self {
        Self {
            surface: color(0xfffaf0),
            surface_2: color(0xf6efe1),
            popover: color(0xfffdf7),
            text: color(0x2c3527),
            text_soft: color(0x46513f),
            muted: color(0x7d8874),
            muted_2: color(0x9aa38f),
            border: color(0xd9d3c1),
            border_soft: color(0xe8e1d1),
            accent: color(0x6e8f5c),
            accent_strong: color(0x567549),
            on_accent: color(0xfffaf0),
            rec: color(0xd27b54),
            warm: color(0xc98a3e),
            chip: color(0xf3eee0),
            track: color(0xe6dfce),
            hover: alpha(0x6e8f5c, 0.09),
            key_bg: color(0xf5f0e3),
            cat_fill: color(0xf3ead6),
            cat_line: color(0x68795e),
            cat_ear: color(0xe7c6b2),
            cat_shadow: alpha(0x3c462d, 0.12),
        }
    }

    /// Dark «Тёплый вечер» palette.
    #[must_use]
    pub fn warm_evening() -> Self {
        Self {
            surface: color(0x1e2822),
            surface_2: color(0x26322a),
            popover: color(0x243029),
            text: color(0xf2ebda),
            text_soft: color(0xd5d1c2),
            muted: color(0x9aa596),
            muted_2: color(0x7c877d),
            border: color(0x39473c),
            border_soft: color(0x2f3b33),
            accent: color(0xe2b66a),
            accent_strong: color(0xe2b66a),
            on_accent: color(0x1a231d),
            rec: color(0xe07a5f),
            warm: color(0xe2b66a),
            chip: color(0x263229),
            track: color(0x2f3e34),
            hover: alpha(0xe2b66a, 0.09),
            key_bg: color(0x2a372e),
            cat_fill: color(0x2a372e),
            cat_line: color(0xd9c79e),
            cat_ear: color(0x6d523f),
            cat_shadow: alpha(0x000000, 0.25),
        }
    }

    /// Chooses the dark palette for a dark system appearance, light otherwise.
    #[must_use]
    pub fn for_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::warm_evening(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::quiet_garden(),
        }
    }
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn alpha(hex: u32, factor: f32) -> Hsla {
    color(hex).opacity(factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_selects_matching_palette() {
        let light = Theme::for_appearance(WindowAppearance::Light);
        assert_eq!(light, Theme::quiet_garden());
        assert_eq!(
            Theme::for_appearance(WindowAppearance::VibrantLight),
            Theme::quiet_garden()
        );

        let dark = Theme::for_appearance(WindowAppearance::Dark);
        assert_eq!(dark, Theme::warm_evening());
        assert_eq!(
            Theme::for_appearance(WindowAppearance::VibrantDark),
            Theme::warm_evening()
        );
    }

    #[test]
    fn palettes_match_the_design_tokens() {
        let light = Theme::quiet_garden();
        assert_eq!(light.surface, color(0xfffaf0));
        assert_eq!(light.accent, color(0x6e8f5c));
        assert_eq!(light.rec, color(0xd27b54));
        let dark = Theme::warm_evening();
        assert_eq!(dark.surface, color(0x1e2822));
        assert_eq!(dark.accent, color(0xe2b66a));
        assert_eq!(dark.on_accent, color(0x1a231d));
    }

    #[test]
    fn fonts_pick_first_available_candidate() {
        let available = vec![
            "DejaVu Sans".to_owned(),
            "Noto Sans".to_owned(),
            "Liberation Serif".to_owned(),
            "DejaVu Sans Mono".to_owned(),
        ];
        let fonts = Fonts::resolve(&available);
        assert_eq!(fonts.ui, SharedString::from("Noto Sans"));
        assert_eq!(fonts.serif, SharedString::from("Liberation Serif"));
        assert_eq!(fonts.mono, SharedString::from("DejaVu Sans Mono"));
    }

    #[test]
    fn fonts_fall_back_to_system_ui_font() {
        let fonts = Fonts::resolve(&["Unknown Family".to_owned()]);
        assert_eq!(fonts.ui, SharedString::from(".SystemUIFont"));
        assert_eq!(fonts.serif, SharedString::from(".SystemUIFont"));
        assert_eq!(fonts.mono, SharedString::from(".SystemUIFont"));
    }

    #[test]
    fn font_matching_ignores_case() {
        let available = vec!["ibm plex sans".to_owned()];
        let fonts = Fonts::resolve(&available);
        assert_eq!(fonts.ui, SharedString::from("IBM Plex Sans"));
    }
}
