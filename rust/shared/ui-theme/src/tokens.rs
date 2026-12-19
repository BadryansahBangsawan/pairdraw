//! The design tokens of the Vue UI: the resolved Tailwind v4 theme for the dark and light
//! themes (`src/theme/tokens.css` over the Tailwind build), the body typography and UI font face
//! (`src/app.css`), the markdown token aliases, the motion constants (`src/theme/motion`), the
//! easing curves and the z-order ladder.

use emit::js;
use serde_json::{Map, Value, json};

use crate::theme::ResolvedTheme;

pub mod motion {
    /// `motionTransitions.immediate.duration` (seconds).
    pub const IMMEDIATE_SECONDS: f64 = 0.0;
    /// `motionTransitions.quick.duration` (seconds).
    pub const QUICK_SECONDS: f64 = 0.15;
    /// `motionTransitions.layout` spring.
    pub const LAYOUT_SPRING_DAMPING: f64 = 30.0;
    pub const LAYOUT_SPRING_STIFFNESS: f64 = 500.0;

    /// `motionStyles.overlay`: open and close durations and eases.
    pub const OVERLAY_OPEN_MS: u32 = 180;
    pub const OVERLAY_CLOSE_MS: u32 = 120;
    pub const OVERLAY_OPEN_EASE: &str = "ease-out";
    pub const OVERLAY_CLOSE_EASE: &str = "ease-in";
    /// `motionStyles.floating`.
    pub const FLOATING_MS: u32 = 150;
    pub const FLOATING_EASE: &str = "ease-out";
    /// `motionStyles.popup` (Tailwind's default transition duration).
    pub const POPUP_MS: u32 = 150;
    /// `drillInTransition.duration`.
    pub const DRILL_IN_ENTER_MS: u32 = 150;
    pub const DRILL_IN_LEAVE_MS: u32 = 100;
    /// `swapTransition`.
    pub const SWAP_ENTER_MS: u32 = 150;
    pub const SWAP_LEAVE_MS: u32 = 75;
    /// `feedbackTransition`.
    pub const FEEDBACK_MS: u32 = 150;
}

/// The z-order ladder used by the Vue theme and shell (Tailwind `z-*` classes).
pub const Z_ORDER: &[(&str, i64)] = &[
    ("base", 0),
    ("overlay", 10),
    ("panelOverlay", 20),
    ("floating", 30),
    ("dialogOverlay", 40),
    ("dialog", 50),
    ("popover", 100),
    ("select", 110),
    ("toast", 9999),
];

/// The easing curves behind Tailwind's `ease-*` classes.
pub const EASINGS: &[(&str, &str)] = &[
    ("ease-in", "cubic-bezier(0.4, 0, 1, 1)"),
    ("ease-out", "cubic-bezier(0, 0, 0.2, 1)"),
    ("ease-in-out", "cubic-bezier(0.4, 0, 0.2, 1)"),
];

/// The resolved token map of a theme (dark or light).
pub fn resolved_tokens(theme: ResolvedTheme) -> &'static [(&'static str, &'static str)] {
    match theme {
        ResolvedTheme::Dark => crate::tokens_data::DARK_TOKENS,
        ResolvedTheme::Light => crate::tokens_data::LIGHT_TOKENS,
    }
}

/// One token's resolved value in a theme.
pub fn token(theme: ResolvedTheme, name: &str) -> Option<&'static str> {
    resolved_tokens(theme)
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| *value)
}

fn map_of(entries: &[(&str, &str)]) -> Value {
    let mut object = Map::new();
    for (key, value) in entries {
        object.insert((*key).to_string(), Value::String((*value).to_string()));
    }
    Value::Object(object)
}

/// The whole token document as the canonical JSON the parity script compares with the TS
/// sources: `dark`, `light`, `base`, `fontFace`, `markdown`, `motion`, `zOrder` and `easings`.
pub fn tokens_document() -> Value {
    let mut z_order = Map::new();
    for (name, value) in Z_ORDER {
        z_order.insert((*name).to_string(), json!(value));
    }
    json!({
        "dark": map_of(crate::tokens_data::DARK_TOKENS),
        "light": map_of(crate::tokens_data::LIGHT_TOKENS),
        "base": map_of(crate::tokens_data::BASE_TOKENS),
        "fontFace": map_of(crate::tokens_data::FONT_FACE),
        "markdown": map_of(crate::tokens_data::MARKDOWN_TOKENS),
        "motion": {
            "transitions": {
                "immediate": { "duration": js::number(motion::IMMEDIATE_SECONDS) },
                "quick": { "duration": js::number(motion::QUICK_SECONDS) },
                "layout": {
                    "type": "spring",
                    "damping": js::number(motion::LAYOUT_SPRING_DAMPING),
                    "stiffness": js::number(motion::LAYOUT_SPRING_STIFFNESS),
                },
            },
            "durations": {
                "overlayOpenMs": motion::OVERLAY_OPEN_MS,
                "overlayCloseMs": motion::OVERLAY_CLOSE_MS,
                "overlayOpenEase": motion::OVERLAY_OPEN_EASE,
                "overlayCloseEase": motion::OVERLAY_CLOSE_EASE,
                "floatingMs": motion::FLOATING_MS,
                "floatingEase": motion::FLOATING_EASE,
                "popupMs": motion::POPUP_MS,
                "drillInEnterMs": motion::DRILL_IN_ENTER_MS,
                "drillInLeaveMs": motion::DRILL_IN_LEAVE_MS,
                "swapEnterMs": motion::SWAP_ENTER_MS,
                "swapLeaveMs": motion::SWAP_LEAVE_MS,
                "feedbackMs": motion::FEEDBACK_MS,
            },
        },
        "zOrder": Value::Object(z_order),
        "easings": map_of(EASINGS),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_tokens_resolve_in_both_themes() {
        assert_eq!(
            token(ResolvedTheme::Dark, "--color-canvas"),
            Some("#0e0e10")
        );
        assert_eq!(
            token(ResolvedTheme::Light, "--color-canvas"),
            Some("#ebebe8")
        );
        assert_eq!(token(ResolvedTheme::Dark, "--radius-card"), Some("14px"));
        assert_eq!(token(ResolvedTheme::Dark, "--spacing"), Some("0.25rem"));
        assert_eq!(token(ResolvedTheme::Dark, "--color-red-500"), None);
        assert_eq!(
            token(ResolvedTheme::Dark, "--elevation-card"),
            Some(
                "inset 0 1px 0 rgb(255 255 255 / 0.045), 0 1px 2px rgb(0 0 0 / 0.4), 0 14px 32px rgb(0 0 0 / 0.28)"
            )
        );
    }
}
