//! Text measurement as the app does it (`packages/cli/src/headless.ts` `measureDocumentText`):
//! the font host installed on the session thread, from the read on, so the tool paths lay edited
//! text out in the bundled faces rather than the estimate.

use core_font_host::FontHost;
use core_text::measure::{self, Installed};
use scene_graph::scene::Graph;

/// What the measurement changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// No text changed size.
    Settled,
}

/// The font host installed for the session: the faces stay registered while the guard lives.
pub struct Measurer {
    guard: Option<Installed>,
}

impl Measurer {
    /// `measureTextHeadlessly`: the host reads the bundled faces, the guard installs it.
    pub fn new() -> Result<Self, String> {
        let host = std::rc::Rc::new(FontHost::new()?);
        let guard = host.install();
        drop(host);
        Ok(Measurer { guard: Some(guard) })
    }

    /// `measureDocumentText`: installs the measurer and resolves the document's fonts. The TS
    /// call does not lay the document out again: the layout a read left in the graph is the
    /// estimate's, and the tool paths' own pending-edit flush measures what they touched.
    pub fn measure_document_text(
        &self,
        _g: &mut Graph,
        _layout: &mut core_editor::layout::State,
    ) -> Result<Progress, String> {
        if measure::current().is_none() {
            return Err("The font host is not installed".to_owned());
        }
        Ok(Progress::Settled)
    }
}

impl Drop for Measurer {
    fn drop(&mut self) {
        drop(self.guard.take());
    }
}
