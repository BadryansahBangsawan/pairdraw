//! Web-font loading as `packages/core/src/text/web-font` does it (ADR-043): the five providers
//! behind the four provider settings, their metadata and stylesheet requests, the `@font-face`
//! parsing, WOFF2 decompression, and the resolver's caches.
//!
//! Nothing here touches the network by itself: every request goes through [`WebFontFetch`], so a
//! recording can replay the same bodies a provider served without one (TS `setWebFontFetch`).

#![forbid(unsafe_code)]

pub mod css;
mod fetch;
pub mod later;
mod picture;
mod provider;
mod providers;
mod resolver;
mod subsets;
#[cfg(test)]
mod tests;
mod woff2;

pub use fetch::{
    FetchError, FetchInit, FetchResponse, RecordedFontFetch, UreqFetch, WebFontFetch,
    configure_process_fetch_live, configure_process_fetch_live_if_offline,
    configure_process_fetch_made, configure_process_fetch_offline,
    configure_process_fetch_recorded, process_fetch_reaches_out, process_web_font_fetch,
    process_web_fonts_online,
};
pub use picture::fetch_picture;
pub use provider::{
    Axis, AxisValue, DEFAULT_PROVIDER_SETTINGS, FaceMeta, FaceWeight, FontFace, FontProperties,
    FontSource, ProviderId, ProviderSet, RemoteSource, ResolveOptions, ResolveResult,
    WebFontProvider,
};
pub use providers::create_provider;
pub use resolver::{
    FamilyFace, ResolvedWebFont, WebFontResolver, faces_for_characters, normalized_coverage_text,
    preferred_remote_source, resolved_remote_faces, web_font_subsets_for_text,
};
pub use subsets::script_subsets;
pub use woff2::{is_woff2, sfnt_font};

/// A number as JavaScript writes it (`String(value)`: no `.0` on a whole number).
pub fn js_number(value: f64) -> String {
    if value.fract() == 0.0 && value.is_finite() && value.abs() < 1e21 {
        return format!("{value:.0}");
    }
    format!("{value}")
}

/// `encodeURIComponent`: every UTF-8 byte outside the unreserved set as `%XX`.
pub fn encode_uri_component(value: &str) -> String {
    const UNRESERVED: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.!~*'()";
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if UNRESERVED.contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
