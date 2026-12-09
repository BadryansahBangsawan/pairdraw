//! The Rust port of `packages/fig/src/clipboard/import.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::json;

use crate::js;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn find(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// JS line terminators, which `.` does not match without the `s` flag.
fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

/// `/open(.*?)close/` (`dot_all` adds the `s` flag): the first capture, as UTF-16 code units.
fn capture(text: &[u16], open: &str, close: &str, dot_all: bool) -> Option<Vec<u16>> {
    let (open, close) = (units(open), units(close));
    let mut start = 0;
    while let Some(at) = find(text, &open, start) {
        let body = at + open.len();
        let end = find(text, &close, body)?;
        let inner = &text[body..end];
        if dot_all || !inner.iter().copied().any(is_line_terminator) {
            return Some(inner.to_vec());
        }
        start = at + 1;
    }
    None
}

/// Port of `figmaClipboardPayload` (`packages/fig/src/clipboard/import.ts:34`).
pub fn figma_clipboard_payload(
    html: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let text = match jsv::defined(&html) {
        Some(v) => js::string_units(v).unwrap_or_else(|| units(&jsv::to_js_string(Some(v)))),
        None => units("undefined"),
    };
    let meta = capture(&text, "(figmeta)", "(/figmeta)", false);
    let buffer = capture(&text, "(figma)", "(/figma)", true);
    Ok(match (meta, buffer) {
        (Some(meta), Some(buffer)) if !meta.is_empty() && !buffer.is_empty() => Some(json!({
            "meta": js::utf16_string(&meta),
            "buffer": js::utf16_string(&buffer)
        })),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_markers() {
        let html = json!("<span>(figmeta)abc(/figmeta)</span><span>(figma)de\nf(/figma)</span>");
        let out = figma_clipboard_payload(html);
        assert_eq!(out, Ok(Some(json!({ "meta": "abc", "buffer": "de\nf" }))));
        assert_eq!(
            figma_clipboard_payload(json!("(figmeta)a\nb(/figmeta)(figma)x(/figma)")),
            Ok(None)
        );
        assert_eq!(
            figma_clipboard_payload(json!("(figmeta)(/figmeta)(figma)x(/figma)")),
            Ok(None)
        );
    }
}
