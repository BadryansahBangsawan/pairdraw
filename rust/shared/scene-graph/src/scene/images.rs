//! `graph.images` (`Map<string, Uint8Array>`): encoded image bytes by the hash fills name them
//! with. A copy of the map shares its buffers, as `new Map(graph.images)` does, so a checkpoint
//! or another graph holds no second copy of a bitmap.

use std::sync::Arc;

use indexmap::IndexMap;

use crate::types::JsString;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Images(IndexMap<JsString, Arc<Vec<u8>>>);

impl Images {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, hash: &JsString) -> Option<&Vec<u8>> {
        self.0.get(hash).map(Arc::as_ref)
    }

    /// The bytes as the documents that hold them share them: the same `Arc` is the same image.
    pub fn shared(&self, hash: &JsString) -> Option<&Arc<Vec<u8>>> {
        self.0.get(hash)
    }

    pub fn contains_key(&self, hash: &JsString) -> bool {
        self.0.contains_key(hash)
    }

    /// `images.set(hash, bytes)`: in place when the hash is there, last otherwise.
    pub fn insert(&mut self, hash: JsString, bytes: Vec<u8>) {
        self.0.insert(hash, Arc::new(bytes));
    }

    /// `images.delete(hash)`: the bytes it held.
    pub fn shift_remove(&mut self, hash: &JsString) -> Option<Arc<Vec<u8>>> {
        self.0.shift_remove(hash)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &JsString> {
        self.0.keys()
    }

    pub fn values(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.0.values().map(Arc::as_ref)
    }

    pub fn iter(&self) -> Iter<'_> {
        self.0
            .iter()
            .map(entry as fn(Entry<'_>) -> (&JsString, &Vec<u8>))
    }
}

type Entry<'a> = (&'a JsString, &'a Arc<Vec<u8>>);

fn entry<'a>((hash, bytes): Entry<'a>) -> (&'a JsString, &'a Vec<u8>) {
    (hash, bytes.as_ref())
}

/// The images in the order they were added.
pub type Iter<'a> = std::iter::Map<
    indexmap::map::Iter<'a, JsString, Arc<Vec<u8>>>,
    fn(Entry<'a>) -> (&'a JsString, &'a Vec<u8>),
>;

impl<'a> IntoIterator for &'a Images {
    type Item = (&'a JsString, &'a Vec<u8>);
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl Extend<(JsString, Vec<u8>)> for Images {
    fn extend<I: IntoIterator<Item = (JsString, Vec<u8>)>>(&mut self, images: I) {
        for (hash, bytes) in images {
            self.insert(hash, bytes);
        }
    }
}

impl FromIterator<(JsString, Vec<u8>)> for Images {
    fn from_iter<I: IntoIterator<Item = (JsString, Vec<u8>)>>(images: I) -> Self {
        let mut out = Self::new();
        out.extend(images);
        out
    }
}
