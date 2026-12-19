//! `src/app/settings/theme.ts` and `src/app/shell/root-font-size.ts`: the stored theme setting
//! and the rem-to-pixel base.

use serde_json::Value;

/// The stored theme setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppTheme {
    Dark,
    Light,
    Auto,
}

/// `APP_THEMES`.
pub const APP_THEMES: [AppTheme; 3] = [AppTheme::Dark, AppTheme::Light, AppTheme::Auto];

/// `THEME_STORAGE_KEY`.
pub const THEME_STORAGE_KEY: &str = "pairdraw:theme";

/// `DEFAULT_THEME`: Pairdraw starts dark.
pub const DEFAULT_THEME: AppTheme = AppTheme::Dark;

/// The theme in effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedTheme {
    Dark,
    Light,
}

impl AppTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            AppTheme::Dark => "dark",
            AppTheme::Light => "light",
            AppTheme::Auto => "auto",
        }
    }

    pub fn from_name(name: &str) -> Option<AppTheme> {
        APP_THEMES.into_iter().find(|theme| theme.as_str() == name)
    }
}

impl ResolvedTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            ResolvedTheme::Dark => "dark",
            ResolvedTheme::Light => "light",
        }
    }

    pub fn from_name(name: &str) -> Option<ResolvedTheme> {
        match name {
            "dark" => Some(ResolvedTheme::Dark),
            "light" => Some(ResolvedTheme::Light),
            _ => None,
        }
    }
}

/// The theme in effect for a stored setting, from any JSON value: a stored value that is not a
/// theme reads as the default (`resolveAppTheme(setting: unknown, prefersDark)`).
pub fn resolve_app_theme(setting: &Value, prefers_dark: bool) -> ResolvedTheme {
    let parsed = setting
        .as_str()
        .and_then(AppTheme::from_name)
        .unwrap_or(DEFAULT_THEME);
    match parsed {
        AppTheme::Auto => {
            if prefers_dark {
                ResolvedTheme::Dark
            } else {
                ResolvedTheme::Light
            }
        }
        AppTheme::Dark => ResolvedTheme::Dark,
        AppTheme::Light => ResolvedTheme::Light,
    }
}

/// The stored setting as a string, or the default when it is not one (`parseStoredTheme`).
pub fn parse_stored_theme(value: &str) -> AppTheme {
    AppTheme::from_name(value).unwrap_or(DEFAULT_THEME)
}

/// `DEFAULT_ROOT_FONT_SIZE`: what 1rem is, in CSS pixels, before the page's root font size is
/// read.
pub const DEFAULT_ROOT_FONT_SIZE: f64 = 16.0;

/// `remToPx(rem)`: the browser reads the root font size from the computed style; without a DOM
/// (and when the read size is not a positive number) it is `DEFAULT_ROOT_FONT_SIZE`.
pub fn rem_to_px(rem: f64, root_font_size_px: Option<f64>) -> f64 {
    let size = match root_font_size_px {
        Some(size) if size.is_finite() && size > 0.0 => size,
        _ => DEFAULT_ROOT_FONT_SIZE,
    };
    rem * size
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_setting_resolves() {
        assert_eq!(
            resolve_app_theme(&json!("dark"), false),
            ResolvedTheme::Dark
        );
        assert_eq!(
            resolve_app_theme(&json!("light"), true),
            ResolvedTheme::Light
        );
        assert_eq!(resolve_app_theme(&json!("auto"), true), ResolvedTheme::Dark);
        assert_eq!(
            resolve_app_theme(&json!("auto"), false),
            ResolvedTheme::Light
        );
        assert_eq!(resolve_app_theme(&json!("DARK"), true), ResolvedTheme::Dark);
        assert_eq!(resolve_app_theme(&json!(null), true), ResolvedTheme::Dark);
        assert_eq!(resolve_app_theme(&json!(1), false), ResolvedTheme::Dark);
        assert_eq!(parse_stored_theme("light"), AppTheme::Light);
        assert_eq!(parse_stored_theme("sepia"), AppTheme::Dark);
    }

    #[test]
    fn rem_uses_the_default_without_a_root_size() {
        assert_eq!(rem_to_px(1.0, None), 16.0);
        assert_eq!(rem_to_px(0.75, None), 12.0);
        assert_eq!(rem_to_px(1.0, Some(20.0)), 20.0);
        assert_eq!(rem_to_px(1.0, Some(f64::NAN)), 16.0);
        assert_eq!(rem_to_px(1.0, Some(0.0)), 16.0);
    }
}
