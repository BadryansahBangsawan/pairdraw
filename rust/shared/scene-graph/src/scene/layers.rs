//! The layers of a graph by id, in map order. A copy of the table shares its layers with the graph
//! it was taken from; the first write to a layer after that gives the writer one of its own.

use std::hash::Hash;
use std::sync::Arc;

use indexmap::{Equivalent, IndexMap};

use crate::types::{JsString, SceneNode};

/// A layer has more than a hundred fields, so the table holds where each stands: growing it moves
/// none, and its spare room is small.
#[derive(Clone, Default)]
pub struct Layers(IndexMap<JsString, Arc<SceneNode>>);

impl Layers {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains_key<Q: ?Sized + Hash + Equivalent<JsString>>(&self, id: &Q) -> bool {
        self.0.contains_key(id)
    }

    pub fn get<Q: ?Sized + Hash + Equivalent<JsString>>(&self, id: &Q) -> Option<&SceneNode> {
        self.0.get(id).map(|layer| &**layer)
    }

    pub(super) fn get_mut<Q: ?Sized + Hash + Equivalent<JsString>>(
        &mut self,
        id: &Q,
    ) -> Option<&mut SceneNode> {
        self.0.get_mut(id).map(Arc::make_mut)
    }

    /// Where the layer stands, to share it.
    pub(super) fn shared(&self, id: &JsString) -> Option<&Arc<SceneNode>> {
        self.0.get(id)
    }

    /// A replaced id keeps its place.
    pub(super) fn insert(&mut self, id: JsString, layer: impl Into<Arc<SceneNode>>) {
        self.0.insert(id, layer.into());
    }

    pub(super) fn shift_remove(&mut self, id: &JsString) {
        self.0.shift_remove(id);
    }

    pub(super) fn retain(&mut self, mut keep: impl FnMut(&JsString) -> bool) {
        self.0.retain(|id, _| keep(id));
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = &JsString> {
        self.0.keys()
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = &SceneNode> {
        self.0.values().map(|layer| &**layer)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&JsString, &SceneNode)> {
        self.0.iter().map(|(id, layer)| (id, &**layer))
    }

    /// The layers from place `from` on, shared.
    pub(super) fn shared_from(
        &self,
        from: usize,
    ) -> impl Iterator<Item = (&JsString, &Arc<SceneNode>)> {
        self.0.iter().skip(from)
    }
}

impl From<IndexMap<JsString, SceneNode>> for Layers {
    fn from(layers: IndexMap<JsString, SceneNode>) -> Self {
        layers
            .into_iter()
            .map(|(id, layer)| (id, Arc::new(layer)))
            .collect()
    }
}

impl FromIterator<(JsString, Arc<SceneNode>)> for Layers {
    fn from_iter<I: IntoIterator<Item = (JsString, Arc<SceneNode>)>>(layers: I) -> Self {
        Layers(layers.into_iter().collect())
    }
}
