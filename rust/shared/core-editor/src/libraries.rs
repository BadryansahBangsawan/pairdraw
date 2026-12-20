//! Typed `enabledLibraries` bindings (`EnabledLibraryBinding` of `@pairdraw/scene-graph`) and
//! the `Editor` entry points the libraries service of slice U9 calls (lane U9L2): public
//! `reapplyInstanceComponentProperties`, `findVariantByValues`, `pushUndoEntry` (a step made of
//! arbitrary editor commands) and the typed `enabledLibraries` read/write helpers.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::Editor;

/// `EnabledLibraryBinding`: `{libraryId, revisionId, enabled}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnabledLibraryBinding {
    pub library_id: JsString,
    pub revision_id: JsString,
    pub enabled: bool,
}

fn string_field(object: &JsObject, key: &str) -> JsString {
    match object.get(key) {
        Some(JsValue::String(units)) => JsString(units.clone()),
        _ => JsString::default(),
    }
}

impl EnabledLibraryBinding {
    /// The binding an `enabledLibraries` value holds; a missing member is empty or disabled.
    pub fn from_value(value: &JsValue) -> Self {
        let JsValue::Object(object) = value else {
            return Self::default();
        };
        Self {
            library_id: string_field(object, "libraryId"),
            revision_id: string_field(object, "revisionId"),
            enabled: matches!(object.get("enabled"), Some(JsValue::Bool(true))),
        }
    }

    /// `{libraryId, revisionId, enabled}`, in that key order.
    pub fn to_value(&self) -> JsValue {
        let mut object = JsObject::new();
        object.insert("libraryId", JsValue::String(self.library_id.0.clone()));
        object.insert("revisionId", JsValue::String(self.revision_id.0.clone()));
        object.insert("enabled", JsValue::Bool(self.enabled));
        JsValue::Object(object)
    }
}

/// `[...graph.enabledLibraries.values()]` as typed bindings, in insertion order.
pub fn enabled_library_bindings(g: &Graph) -> Vec<EnabledLibraryBinding> {
    g.enabled_libraries
        .values()
        .map(EnabledLibraryBinding::from_value)
        .collect()
}

/// `graph.enabledLibraries.get(libraryId)` as a typed binding.
pub fn enabled_library_binding(g: &Graph, library_id: &JsString) -> Option<EnabledLibraryBinding> {
    g.enabled_libraries
        .get(library_id)
        .map(EnabledLibraryBinding::from_value)
}

/// The typed bindings as a `JsValue` array.
pub fn bindings_value(bindings: &[EnabledLibraryBinding]) -> JsValue {
    JsValue::Array(
        bindings
            .iter()
            .map(EnabledLibraryBinding::to_value)
            .collect(),
    )
}

impl Editor {
    /// `graph.enabledLibraries.values()` as typed bindings.
    pub fn enabled_libraries(&self, g: &Graph) -> Vec<EnabledLibraryBinding> {
        enabled_library_bindings(g)
    }

    /// `graph.enabledLibraries.get(libraryId)` as a typed binding.
    pub fn enabled_library(
        &self,
        g: &Graph,
        library_id: &JsString,
    ) -> Option<EnabledLibraryBinding> {
        enabled_library_binding(g, library_id)
    }

    /// Writes one binding through `updateEnabledLibraries`, which announces the change.
    pub fn set_enabled_library(&mut self, g: &mut Graph, binding: &EnabledLibraryBinding) {
        self.update_enabled_libraries(
            g,
            &[],
            &[(
                binding.library_id.clone(),
                binding.revision_id.clone(),
                binding.enabled,
            )],
        );
    }

    /// Removes one binding through `updateEnabledLibraries`, which announces the change.
    pub fn delete_enabled_library(&mut self, g: &mut Graph, library_id: &JsString) {
        self.update_enabled_libraries(g, std::slice::from_ref(library_id), &[]);
    }
}
