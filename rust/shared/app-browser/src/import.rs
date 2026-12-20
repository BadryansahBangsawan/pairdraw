//! Importing a page or element the browser window captured (`src/app/browser/import.ts`).
//!
//! Only the capture envelope is accepted: other HTML is not styled into a second importer. A
//! real capture is the web paste the clipboard already uses.

use crate::shot::BrowserCanvas;

/// Clipboard HTML carries a capture between these markers, as Base64 of the DEFLATE-compressed
/// JSON, the way Figma and Pairdraw carry their layers in an HTML comment.
pub const WEB_CAPTURE_CLIPBOARD_START: &str = "<!--(pairdraw-web-capture)";
pub const WEB_CAPTURE_CLIPBOARD_END: &str = "(/pairdraw-web-capture)-->";

/// Whether clipboard HTML holds a complete capture marker (`readWebCaptureClipboard(html)` is
/// not null).
pub fn has_web_capture_marker(html: &str) -> bool {
    let Some(start) = html.find(WEB_CAPTURE_CLIPBOARD_START) else {
        return false;
    };
    let from = start + WEB_CAPTURE_CLIPBOARD_START.len();
    html[from..].contains(WEB_CAPTURE_CLIPBOARD_END)
}

/// Imports a page or element the browser window captured. Only the capture envelope is accepted:
/// other HTML is not styled into a second importer. A real capture is the web paste the clipboard
/// already uses.
pub fn import_browser_capture(canvas: &mut dyn BrowserCanvas, html: &str) -> Result<bool, String> {
    if !has_web_capture_marker(html) {
        return Ok(false);
    }
    canvas.paste_web_clipboard_html(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_capture_marker_passes() {
        assert!(has_web_capture_marker(
            "<!--(pairdraw-web-capture)abc(/pairdraw-web-capture)-->"
        ));
        assert!(!has_web_capture_marker("<p>Hello</p>"));
        assert!(!has_web_capture_marker("<!--(pairdraw-web-capture)abc"));
        assert!(!has_web_capture_marker(
            "(/pairdraw-web-capture)--> <!--(pairdraw-web-capture)"
        ));
    }
}
