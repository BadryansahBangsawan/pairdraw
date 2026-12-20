//! `urls.ts`: the addresses a layer may keep as a link or an image source.

use std::sync::LazyLock;

use regex::Regex;
use url::Url;

/// JS `url.protocol`, which ends with `:` (`url::Url::scheme` does not).
fn protocol(url: &Url) -> String {
    format!("{}:", url.scheme())
}

fn link_protocols(protocol: &str) -> bool {
    matches!(protocol, "http:" | "https:" | "mailto:")
}

fn image_protocols(protocol: &str) -> bool {
    matches!(protocol, "http:" | "https:")
}

/// Raster images the canvas decodes; SVG is rasterized by the capturer instead.
static DATA_IMAGE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^data:image/(?:png|jpeg|gif|webp|avif|bmp|x-icon|vnd\.microsoft\.icon);base64,",
    )
    .ok()
});

/// JS `String.prototype.trim`: WhiteSpace and LineTerminator.
pub fn js_trim(value: &str) -> &str {
    value.trim_matches(is_js_space)
}

/// JS whitespace as the ECMAScript spec lists it.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn resolve(value: &str, base: Option<&str>) -> Option<Url> {
    let trimmed = js_trim(value);
    match base {
        Some(base) => Url::parse(base)
            .ok()
            .and_then(|base| base.join(trimmed).ok()),
        None => Url::parse(trimmed).ok(),
    }
}

/// A link a layer may keep: http, https, or mailto, resolved against the page; never script.
pub fn safe_link_url(value: &str, base: Option<&str>) -> Option<String> {
    let url = resolve(value, base)?;
    link_protocols(&protocol(&url)).then(|| url.as_str().to_owned())
}

/// An image source a layer may keep: an inlined raster image, or an http(s) address.
pub fn safe_image_source(value: &str, base: Option<&str>) -> Option<String> {
    let trimmed = js_trim(value);
    if DATA_IMAGE
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(trimmed))
    {
        return Some(trimmed.to_owned());
    }
    let url = resolve(trimmed, base)?;
    image_protocols(&protocol(&url)).then(|| url.as_str().to_owned())
}

/// JS `String.prototype.trimStart`.
pub fn js_trim_start(value: &str) -> &str {
    value.trim_start_matches(is_js_space)
}

/// JS `String.prototype.trimEnd`.
pub fn js_trim_end(value: &str) -> &str {
    value.trim_end_matches(is_js_space)
}
