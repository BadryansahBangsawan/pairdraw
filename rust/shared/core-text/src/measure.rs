//! The layout text measurer a host installs (`layout/text-measurement.ts`): `globalTextMeasurer`,
//! `installTextMeasurer` and `withTextMeasurer`. A headless engine has none installed and lays text
//! out on the estimate; the font host installs one that measures with Skia's paragraphs.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::types::SceneNode;

/// A measured text size, already rounded as `measureTextNode` rounds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    pub width: f64,
    pub height: f64,
}

/// `(node, maxWidth) => { width, height } | null`: `None` while the text's fonts are not prepared.
pub trait TextMeasurer {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize>;

    /// `fontManager.listFamilies()`: font families this host can render, sorted as `localeCompare`.
    /// `None` when the installed measurer does not own a font catalog (e.g., an estimate closure).
    fn list_families(&self) -> Option<Vec<String>> {
        None
    }
}

impl<F> TextMeasurer for F
where
    F: Fn(&SceneNode, Option<f64>) -> Option<TextSize>,
{
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        self(node, max_width)
    }
}

thread_local! {
    /// `installedMeasurers`, the last one installed taking over.
    static INSTALLED: RefCell<Vec<Rc<dyn TextMeasurer>>> = const { RefCell::new(Vec::new()) };
}

/// The measurer installed now, as `getTextMeasurer` gives it.
pub fn current() -> Option<Rc<dyn TextMeasurer>> {
    INSTALLED.with(|list| list.borrow().last().cloned())
}

/// `installTextMeasurer`: `measurer` measures layout until the returned guard is dropped.
pub fn install(measurer: Rc<dyn TextMeasurer>) -> Installed {
    INSTALLED.with(|list| list.borrow_mut().push(measurer.clone()));
    Installed { measurer }
}

/// `withTextMeasurer`: `f` runs with `measurer` installed, the previous one back afterwards.
pub fn with<T>(measurer: Rc<dyn TextMeasurer>, f: impl FnOnce() -> T) -> T {
    INSTALLED.with(|list| list.borrow_mut().push(measurer));
    let out = f();
    INSTALLED.with(|list| {
        list.borrow_mut().pop();
    });
    out
}

/// The guard `install` returns.
pub struct Installed {
    measurer: Rc<dyn TextMeasurer>,
}

impl Drop for Installed {
    fn drop(&mut self) {
        // At the end of a thread the list may be gone, and its share of the measurer with it. The
        // guard's own share still goes: a guard that is forgotten keeps a whole font host.
        let _ = INSTALLED.try_with(|list| {
            let mut list = list.borrow_mut();
            if let Some(index) = list.iter().rposition(|m| Rc::ptr_eq(m, &self.measurer)) {
                list.remove(index);
            }
        });
    }
}
