//! The bundled font files the Rust app embeds (`packages/core/assets` in the TS app): byte-identical
//! copies under `assets/`, so the Rust tree stands alone after lift.
//! `rust/tools/check-shared.sh` fails if a copy differs from its `packages/core/assets` original.

#![forbid(unsafe_code)]

/// `InterVariable.ttf`, the Inter variable face.
pub static INTER_VARIABLE: &[u8] = include_bytes!("../assets/InterVariable.ttf");

/// `InterVariable-Italic.ttf`, the Inter variable italic face.
pub static INTER_VARIABLE_ITALIC: &[u8] = include_bytes!("../assets/InterVariable-Italic.ttf");

/// `Inter-SemiBold.ttf`, the section title face.
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/Inter-SemiBold.ttf");

/// `NotoNaskhArabic-Regular.ttf`, the Arabic script fallback.
pub static NOTO_NASKH_ARABIC: &[u8] = include_bytes!("../assets/NotoNaskhArabic-Regular.ttf");

/// `PairdrawEmojiMetrics-Regular.ttf`, the emoji metrics face.
pub static EMOJI_METRICS: &[u8] = include_bytes!("../assets/PairdrawEmojiMetrics-Regular.ttf");
