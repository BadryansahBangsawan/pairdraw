//! Hovering a chat chip outlines that element in the browser window (`src/app/browser/mark.ts`).
//!
//! The page address must be the one the chip stored, compared as the whole string. A different
//! page, a closed window, or a missing chip does not ask the page to draw. A selector that
//! matches nothing is the page's own answer. The box is a temporary change on the page, the same
//! kind the element pick makes, and it is the user's pointer, not an agent action.

use crate::state::BrowserSessionState;
use crate::webview::Webview;
use crate::window::mark_browser_element;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementMark {
    pub url: String,
    pub selector: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkPage {
    pub open: bool,
    pub url: Option<String>,
}

pub trait ElementMarkActions {
    fn show(&mut self, selector: &str) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
}

/// Points a chip at the live element, or does nothing when the open page is a different one.
pub fn apply_element_mark_hover(
    mark: Option<&ElementMark>,
    on: bool,
    page: &MarkPage,
    actions: &mut dyn ElementMarkActions,
) -> Result<(), String> {
    let Some(mark) = mark else {
        return Ok(());
    };
    if !page.open || page.url.as_deref() != Some(mark.url.as_str()) {
        return Ok(());
    }
    if on {
        actions.show(&mark.selector)
    } else {
        actions.clear()
    }
}

fn ask_page(webview: &dyn Webview, desktop: bool, selector: &str) -> Result<(), String> {
    if !desktop {
        return Ok(());
    }
    match mark_browser_element(webview, selector) {
        Ok(()) => Ok(()),
        Err(message) => {
            if message.starts_with("The browser window is not open") {
                return Ok(());
            }
            // TS logs `console.warn(message)` and keeps going.
            let _ = message;
            Ok(())
        }
    }
}

struct PageMarkActions<'a> {
    webview: &'a dyn Webview,
    desktop: bool,
}

impl ElementMarkActions for PageMarkActions<'_> {
    fn show(&mut self, selector: &str) -> Result<(), String> {
        ask_page(self.webview, self.desktop, selector)
    }
    fn clear(&mut self) -> Result<(), String> {
        ask_page(self.webview, self.desktop, "")
    }
}

/// The chip's pointer. A browser build and a closed window do nothing.
pub fn hover_element_mark(
    state: &BrowserSessionState,
    webview: &dyn Webview,
    desktop: bool,
    mark: Option<&ElementMark>,
    on: bool,
) {
    let page = MarkPage {
        open: state.open,
        url: state.url.clone(),
    };
    let mut actions = PageMarkActions { webview, desktop };
    let _ = apply_element_mark_hover(mark, on, &page, &mut actions);
}
