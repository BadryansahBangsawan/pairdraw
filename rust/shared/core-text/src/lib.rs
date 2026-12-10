//! Plain text helpers of `packages/core/src/text/` that more than one port needs (ADR-026): the
//! link address rules of `text/hyperlink.ts`, and the list numbers of scene-graph `text/lists.ts`
//! ([`lists`]). Strings are JavaScript strings, UTF-16 code units with lone surrogates kept, so a
//! link is kept exactly as it was typed.

#![forbid(unsafe_code)]

pub mod lists;

use js_value::ops::is_js_space;

/// `/\s/` on one UTF-16 code unit: JavaScript white space and line terminators. A surrogate is
/// none.
fn is_space_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_js_space)
}

/// `String.prototype.trim`.
fn trim(units: &[u16]) -> &[u16] {
    let start = units
        .iter()
        .position(|u| !is_space_unit(*u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|u| !is_space_unit(*u))
        .map_or(start, |e| e + 1);
    &units[start..end]
}

fn ascii(unit: u16) -> Option<u8> {
    u8::try_from(unit).ok().filter(u8::is_ascii)
}

/// `/^([a-z][a-z\d+.-]*):(?!\d)/i` (hyperlink.ts:16).
fn has_scheme_prefix(units: &[u16]) -> bool {
    if !units
        .first()
        .and_then(|u| ascii(*u))
        .is_some_and(|b| b.is_ascii_alphabetic())
    {
        return false;
    }
    let end = units
        .iter()
        .position(|u| {
            !ascii(*u).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
        })
        .unwrap_or(units.len());
    // The run is greedy, and backing off only ends it at a scheme character, never a colon.
    units.get(end) == Some(&u16::from(b':'))
        && !units
            .get(end + 1)
            .and_then(|u| ascii(*u))
            .is_some_and(|b| b.is_ascii_digit())
}

/// `/^[^\s@/:]+@[^\s@/:]+\.[^\s@/:]+$/` (hyperlink.ts:19).
fn is_bare_email(units: &[u16]) -> bool {
    let plain = |part: &[u16]| {
        !part
            .iter()
            .any(|u| is_space_unit(*u) || matches!(ascii(*u), Some(b'@' | b'/' | b':')))
    };
    let Some(at) = units.iter().position(|u| *u == u16::from(b'@')) else {
        return false;
    };
    let (local, domain) = (&units[..at], &units[at + 1..]);
    !local.is_empty()
        && plain(local)
        && plain(domain)
        && domain
            .iter()
            .enumerate()
            .any(|(i, u)| *u == u16::from(b'.') && i > 0 && i + 1 < domain.len())
}

fn units_of(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `normalizeLinkURL(input)` (hyperlink.ts:26): the address to link to, as typed apart from a
/// scheme added in front, or `None` when the editor does not link to it.
pub fn normalize_link_url(input: &[u16]) -> Option<Vec<u16>> {
    let typed = trim(input);
    if typed.is_empty() || typed.iter().any(|u| is_space_unit(*u)) {
        return None;
    }
    let slash = u16::from(b'/');
    let candidate = if typed.starts_with(&[slash, slash]) {
        [units_of("https:").as_slice(), typed].concat()
    } else if !has_scheme_prefix(typed) {
        let scheme = if is_bare_email(typed) {
            "mailto:"
        } else {
            "https://"
        };
        [units_of(scheme).as_slice(), typed].concat()
    } else {
        typed.to_vec()
    };
    is_openable_link_url(&candidate).then_some(candidate)
}

/// `isOpenableLinkURL(url)` (hyperlink.ts:38): an `http:` or `https:` URL with a host, or a
/// `mailto:` URL with a path. `new URL` reads the string as a USVString, a lone surrogate as
/// U+FFFD.
pub fn is_openable_link_url(url: &[u16]) -> bool {
    let Ok(parsed) = url::Url::parse(&String::from_utf16_lossy(url)) else {
        return false;
    };
    match parsed.scheme() {
        "mailto" => !parsed.path().is_empty(),
        "http" | "https" => parsed.host_str().is_some_and(|host| !host.is_empty()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(text: &str) -> Option<String> {
        normalize_link_url(&units_of(text)).map(|u| String::from_utf16_lossy(&u))
    }

    #[test]
    fn adds_schemes() {
        assert_eq!(
            norm(" example.com "),
            Some("https://example.com".to_owned())
        );
        assert_eq!(norm("//cdn.x"), Some("https://cdn.x".to_owned()));
        assert_eq!(norm("a@b.co"), Some("mailto:a@b.co".to_owned()));
        assert_eq!(
            norm("localhost:3000"),
            Some("https://localhost:3000".to_owned())
        );
        assert_eq!(norm("mailto:"), None);
        assert_eq!(norm("javascript:x"), None);
        assert_eq!(norm("a b"), None);
        assert_eq!(norm(""), None);
    }

    #[test]
    fn keeps_lone_surrogates() {
        let typed = [
            u16::from(b'a'),
            u16::from(b'.'),
            u16::from(b'c'),
            u16::from(b'/'),
            0xd800,
        ];
        let out = normalize_link_url(&typed);
        assert_eq!(out.map(|u| u[8..].to_vec()), Some(typed.to_vec()));
    }
}
