//! The Vue UI's design tokens and UI string catalog, ported from `src/theme/**`, `src/app.css`,
//! `src/app/shell/theme.ts`, `src/app/shell/accent`, `src/app/shell/root-font-size.ts`, the
//! motion modules, the i18n message catalog (`packages/vue/src/i18n`) and the app's
//! notifications (`src/app/i18n/notifications`), for the native Slint app (ADR-060).
//!
//! - [`accent`]: `src/app/shell/accent/palette.ts`, proven by the `ui-theme-rs` driver.
//! - [`theme`]: `src/app/settings/theme.ts`, `resolveAppTheme`, `remToPx`.
//! - [`locale`]: `packages/vue/src/i18n/locale.ts`, available locales and browser matching.
//! - [`tokens`]: the resolved dark and light token maps and the motion, easing and z-order
//!   tokens; [`tokens_data`] holds the generated tables.
//! - [`messages`]: the UI string catalog; [`strings_data`] and [`locales_data`] hold the
//!   generated tables, [`native_messages`] the texts only the native app has.
//! - [`slint_gen`]: writes `ui/theme.slint`, the Slint globals `rust/desktop` imports.

#![forbid(unsafe_code)]

pub mod accent;
pub mod locale;
pub mod locales_data;
pub mod messages;
pub mod native_messages;
pub mod slint_gen;
pub mod strings_data;
pub mod theme;
pub mod tokens;
pub mod tokens_data;
