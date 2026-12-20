//! `src/app/editor/variations/selection.ts`: the variation set the selected layer belongs to,
//! and what the Variations section does with it (`useSelectedVariationSet` without Vue).

use core_editor::Editor;
use scene_graph::scene::variations::VariationSetView;
use scene_graph::types::JsString;

/// What the section shows for the selection: the set, the version holding the selection, why it
/// cannot replace the original, and whether the original changed. `None` outside every set.
#[derive(Clone, Debug)]
pub struct SelectedVariationSet {
    pub set: VariationSetView,
    pub version: Option<JsString>,
    pub pick_problem: Option<String>,
}

/// The store methods the section reads (`getVariationSet`, `isVariationOriginalChanged`,
/// `select`, `zoomToSelection`, `pickVariation`, `discardVariations`).
pub trait VariationStore {
    fn selected_ids(&self) -> Vec<JsString>;
    fn get_variation_set(&self, id: &JsString) -> Result<Option<SelectedVariationSet>, String>;
    fn is_variation_original_changed(&self, section_id: &JsString) -> Result<bool, String>;
    fn select(&mut self, ids: &[JsString]);
    fn zoom_to_selection(&mut self);
    fn pick_variation(&mut self, version_id: &JsString) -> Result<(), String>;
    fn discard_variations(&mut self, section_id: &JsString) -> Result<(), String>;
    /// `animateViewport(store, () => store.zoomToSelection())`: the UI animates; this is the call.
    fn animate_viewport(&mut self, step: &mut dyn FnMut(&mut dyn VariationStore));
}

/// `useSelectedVariationSet()` as plain state over a store.
pub struct SelectedVariationSetActions<'a> {
    store: &'a mut dyn VariationStore,
}

impl<'a> SelectedVariationSetActions<'a> {
    pub fn new(store: &'a mut dyn VariationStore) -> Self {
        Self { store }
    }

    /// The set of the one selected layer, or `None` for no or several selections.
    pub fn set(&self) -> Result<Option<SelectedVariationSet>, String> {
        let selected = self.store.selected_ids();
        if selected.len() != 1 {
            return Ok(None);
        }
        match selected.first() {
            Some(id) => self.store.get_variation_set(id),
            None => Ok(None),
        }
    }

    /// The selected version's place in its set, from 0, or -1 while the section itself is
    /// selected.
    pub fn version_index(&self, set: Option<&SelectedVariationSet>) -> f64 {
        let Some(current) = set else {
            return -1.0;
        };
        let Some(version) = &current.version else {
            return -1.0;
        };
        current
            .set
            .versions
            .iter()
            .position(|candidate| candidate == version)
            .map_or(-1.0, |index| index as f64)
    }

    /// Whether the original changed since the newest versions were made; read when another set
    /// is selected, not on every edit.
    pub fn original_changed(&self, set: Option<&SelectedVariationSet>) -> Result<bool, String> {
        match set {
            Some(current) => self
                .store
                .is_variation_original_changed(&current.set.section),
            None => Ok(false),
        }
    }

    /// Selects a layer and brings it into view.
    pub fn show(&mut self, id: &JsString) {
        self.store.select(std::slice::from_ref(id));
        let store = &mut *self.store;
        store.animate_viewport(&mut |s| s.zoom_to_selection());
    }

    /// Shows the version `step` places after the selected one, wrapping around the set.
    pub fn flip(&mut self, set: Option<&SelectedVariationSet>, step: f64) -> Result<(), String> {
        let Some(current) = set else {
            return Ok(());
        };
        if current.set.versions.is_empty() {
            return Ok(());
        }
        let index = self.version_index(Some(current));
        let from = if index == -1.0 {
            if step > 0.0 { -1.0 } else { 0.0 }
        } else {
            index
        };
        let count = current.set.versions.len() as f64;
        let next = (from + step + count) % count;
        if let Some(id) = current.set.versions.get(next as usize) {
            self.show(id);
        }
        Ok(())
    }

    pub fn previous(&mut self, set: Option<&SelectedVariationSet>) -> Result<(), String> {
        self.flip(set, -1.0)
    }

    pub fn next(&mut self, set: Option<&SelectedVariationSet>) -> Result<(), String> {
        self.flip(set, 1.0)
    }

    pub fn go_to_original(&mut self, set: Option<&SelectedVariationSet>) {
        if let Some(original) = set.and_then(|s| s.set.original.clone()) {
            self.show(&original);
        }
    }

    pub fn pick_selected_version(
        &mut self,
        set: Option<&SelectedVariationSet>,
    ) -> Result<(), String> {
        let Some(current) = set else {
            return Ok(());
        };
        if let Some(version) = &current.version
            && current.pick_problem.is_none()
        {
            self.store.pick_variation(version)?;
        }
        Ok(())
    }

    pub fn discard_all(&mut self, set: Option<&SelectedVariationSet>) -> Result<(), String> {
        match set {
            Some(current) => self.store.discard_variations(&current.set.section),
            None => Ok(()),
        }
    }
}

/// Reads the section's state in one go, as the Vue composable's computed values do.
pub fn selected_variation_set(
    editor: &Editor,
    graph: &scene_graph::scene::Graph,
) -> Result<Option<SelectedVariationSet>, String> {
    let ids = editor.state.selected_ids.clone();
    if ids.len() != 1 {
        return Ok(None);
    }
    let Some(id) = ids.first() else {
        return Ok(None);
    };
    let Some(view) = graph.variation_set_of(id)? else {
        return Ok(None);
    };
    let version = graph.version_of(&view, id)?;
    let pick_problem = match &version {
        Some(version) => graph
            .variation_pick_problem(&view, version)
            .map(|problem| problem.as_str().to_owned()),
        None => Some("not-a-version".to_owned()),
    };
    Ok(Some(SelectedVariationSet {
        set: view,
        version,
        pick_problem,
    }))
}
