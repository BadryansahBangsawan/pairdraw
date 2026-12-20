//! Placing a browser screenshot on the canvas (`src/app/browser/shot.ts`).

/// One image file handed to the editor's image paste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserImageFile {
    pub name: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

/// The editor operations the browser logic calls. The native editor implements this trait; the
/// parity harness records the calls.
pub trait BrowserCanvas {
    /// `editor.placeImageFiles([file], 0, 0)`.
    fn place_image_files(
        &mut self,
        files: &[BrowserImageFile],
        x: f64,
        y: f64,
    ) -> Result<(), String>;
    /// `pasteWebClipboardHTML(editor, html)`.
    fn paste_web_clipboard_html(&mut self, html: &str) -> Result<bool, String>;
}

/// Puts a browser screenshot on the canvas. The bytes are a PNG the window captured; placing them
/// is the image paste the editor already uses.
pub fn place_browser_screenshot(
    canvas: &mut dyn BrowserCanvas,
    png: &[u8],
    name: &str,
) -> Result<(), String> {
    if png.len() < 8 {
        return Err("The page returned no picture".to_owned());
    }
    let file = BrowserImageFile {
        name: format!("{name}.png"),
        mime_type: "image/png".to_owned(),
        bytes: png.to_vec(),
    };
    canvas.place_image_files(&[file], 0.0, 0.0)
}
