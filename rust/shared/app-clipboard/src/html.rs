//! Clipboard HTML markers (`src/app/editor/clipboard/html.ts`).

const PAIRDRAW_START: &str = "<!--(pairdraw)";
const PAIRDRAW_END: &str = "(/pairdraw)-->";
const FIGMA_START: &str = "<!--(figma)";
const FIGMA_END: &str = "(/figma)-->";
const ESCAPED_FIGMA_START: &str = "&lt;!--(figma)";
const ESCAPED_FIGMA_END: &str = "(/figma)--&gt;";

/// `packages/web-capture/src/clipboard.ts:14-15`.
const WEB_CAPTURE_START: &str = "<!--(pairdraw-web-capture)";
const WEB_CAPTURE_END: &str = "(/pairdraw-web-capture)-->";

fn has_complete_marker(html: &str, start: &str, end: &str) -> bool {
    let Some(start_index) = html.find(start) else {
        return false;
    };
    html[start_index + start.len()..].contains(end)
}

/// Whether clipboard HTML holds Pairdraw or Figma layers (`isLayerClipboardHTML`).
#[must_use]
pub fn is_layer_clipboard_html(html: &str) -> bool {
    has_complete_marker(html, PAIRDRAW_START, PAIRDRAW_END)
        || has_complete_marker(html, FIGMA_START, FIGMA_END)
        || has_complete_marker(html, ESCAPED_FIGMA_START, ESCAPED_FIGMA_END)
}

fn marked_web_capture_payload(html: &str) -> Option<&str> {
    let start = html.find(WEB_CAPTURE_START)?;
    let from = start + WEB_CAPTURE_START.len();
    let end = html[from..].find(WEB_CAPTURE_END)? + from;
    Some(&html[from..end])
}

/// `hasWebCaptureClipboardMarker` (`packages/web-capture/src/clipboard.ts:46`): whether clipboard
/// HTML holds a complete capture marker.
#[must_use]
pub fn has_web_capture_clipboard_marker(html: &str) -> bool {
    marked_web_capture_payload(html).is_some()
}

/// Whether clipboard HTML holds a design that pastes ahead of the clipboard's text: layers, or a
/// web capture from the Pairdraw extension or a capturer SDK (`isDesignClipboardHTML`).
#[must_use]
pub fn is_design_clipboard_html(html: &str) -> bool {
    is_layer_clipboard_html(html) || has_web_capture_clipboard_marker(html)
}

fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `/open(.*?)close/` (`dot_all` adds the `s` flag): the first capture, as `string`.
///
/// Mirrors `fig-clipboard-import-rs/src/port.rs`'s `capture`, which ports
/// `packages/fig/src/clipboard/import.ts:34`'s `figmaClipboardPayload`.
fn capture(text: &str, open: &str, close: &str, dot_all: bool) -> Option<String> {
    let mut search = 0;
    while let Some(offset) = text[search..].find(open) {
        let at = search + offset;
        let body = at + open.len();
        let end = text[body..].find(close)? + body;
        let inner = &text[body..end];
        if dot_all || !inner.chars().any(is_line_terminator) {
            return Some(inner.to_owned());
        }
        search = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// `figmaClipboardPayload(html)`: the Base64 metadata and buffer of a Figma clipboard copy, or
/// `None` when either is missing or empty.
#[must_use]
pub fn figma_clipboard_payload(html: &str) -> Option<(String, String)> {
    let meta = capture(html, "(figmeta)", "(/figmeta)", false)?;
    let buffer = capture(html, "(figma)", "(/figma)", true)?;
    if meta.is_empty() || buffer.is_empty() {
        return None;
    }
    Some((meta, buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_layer_markers() {
        assert!(is_layer_clipboard_html("<!--(pairdraw)x(/pairdraw)-->"));
        assert!(is_layer_clipboard_html("<!--(figma)x(/figma)-->"));
        assert!(is_layer_clipboard_html("&lt;!--(figma)x(/figma)--&gt;"));
        assert!(!is_layer_clipboard_html("<!--(pairdraw)x"));
        assert!(!is_layer_clipboard_html("<!--(figma)x"));
    }

    #[test]
    fn finds_web_capture_markers() {
        let html =
            "<meta charset=\"utf-8\"><!--(pairdraw-web-capture)AAAA(/pairdraw-web-capture)-->";
        assert!(has_web_capture_clipboard_marker(html));
        assert!(is_design_clipboard_html(html));
        assert!(!has_web_capture_clipboard_marker(
            "<!--(pairdraw-web-capture)AAAA"
        ));
    }

    #[test]
    fn reads_the_figma_payload() {
        assert_eq!(
            figma_clipboard_payload("<!--(figmeta)M(/figmeta)--><!--(figma)B(/figma)-->"),
            Some(("M".into(), "B".into()))
        );
        assert_eq!(
            figma_clipboard_payload("<!--(figmeta)\nM(/figmeta)--><!--(figma)B(/figma)-->"),
            None
        );
        assert_eq!(figma_clipboard_payload("<!--(figmeta)M(/figmeta)-->"), None);
    }
}
