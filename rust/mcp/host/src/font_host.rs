//! Text measurement as the app does it (`packages/cli/src/headless.ts` `measureDocumentText`):
//! the process font host installed on the session thread, from the read on, so the tool paths lay
//! edited text out with Skia's paragraphs in the document's faces.

use std::cell::RefCell;
use std::rc::Rc;

use core_text::measure::{Installed, TextMeasurer, TextSize};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

/// What the measurement changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// No text changed size.
    Settled,
}

/// Measures with the session's process font host, as CanvasKit's renderer measures text.
struct HostMeasurer(Rc<RefCell<core_font_host::FontHost>>);

impl TextMeasurer for HostMeasurer {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        self.0.borrow_mut().measure_text_for_layout(node, max_width)
    }

    fn list_families(&self) -> Option<Vec<String>> {
        Some(self.0.borrow().list_families())
    }
}

/// The font host installed for the session: the measurer stays installed while the guard lives.
pub struct Measurer {
    guard: Option<Installed>,
}

impl Measurer {
    /// `measureTextHeadlessly`: installs the session's Skia measurer (`installTextMeasurer`) for
    /// this thread, with the process host. The guard uninstalls it when the session ends.
    pub fn new() -> Result<Self, String> {
        let host = core_font_host::process_host()?;
        if !host
            .borrow()
            .is_style_loaded(core_font_host::DEFAULT_FONT_FAMILY, "Regular")
        {
            host.borrow_mut().load_fonts()?;
        }
        let measurer: Rc<dyn TextMeasurer> = Rc::new(HostMeasurer(host));
        Ok(Measurer {
            guard: Some(core_text::measure::install(measurer)),
        })
    }

    /// `measureDocumentText`: installs the measurer and resolves the document's fonts (providers
    /// on, as TS headless does). The document keeps the layout its read gave it; the tool paths'
    /// own pending-edit flush measures what they touch.
    pub fn measure_document_text(
        &self,
        g: &mut Graph,
        _layout: &mut core_editor::layout::State,
    ) -> Result<Progress, String> {
        let host = core_font_host::process_host()?;
        let page_ids: Vec<JsString> = g.get_pages(true);
        host.borrow_mut()
            .resolve_graph_fonts(g, &page_ids, "", false)?;
        Ok(Progress::Settled)
    }
}

impl Drop for Measurer {
    fn drop(&mut self) {
        drop(self.guard.take());
    }
}
