//! `src/app/libraries/catalog/builtin.ts` (the `IncludingBuiltinCatalog` wrapper and
//! `cacheUntilRejection`) and `catalog/routed.ts` (`RoutedLibraryCatalog`).

use std::cell::RefCell;
use std::rc::Rc;

use core_library::builtin::{
    BUILTIN_LIBRARY_ID, BUILTIN_LIBRARY_PUBLISHED_AT, publish_basics_library,
};
use core_library::registry::MemoryLibraryCatalog;

use crate::catalog::{LibraryCatalog, PublishInput};
use crate::catalog_local::LocalLibraryCatalog;
use crate::preferences::CatalogSource;
use crate::revision::{Revision, Summary, revision_from_value, revision_value};
use crate::{LibraryError, Result};
use js_value::JsValue;

/// `cacheUntilRejection(slot, load)`: the current value, or one load whose rejection is dropped
/// so the next call retries.
pub fn cache_until_rejection<T: Clone>(
    slot: &mut Option<T>,
    load: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if let Some(current) = slot.as_ref() {
        return Ok(current.clone());
    }
    match load() {
        Ok(value) => {
            *slot = Some(value.clone());
            Ok(value)
        }
        Err(error) => {
            *slot = None;
            Err(error)
        }
    }
}

/// The catalog behind `IncludingBuiltinCatalog`: a provided catalog or the routed handle the
/// service can switch between local and storage.
pub enum CatalogHandle {
    Boxed(Box<dyn LibraryCatalog>),
    Routed(Rc<RefCell<RoutedLibraryCatalog>>),
}

impl LibraryCatalog for CatalogHandle {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        match self {
            Self::Boxed(catalog) => catalog.list_libraries(),
            Self::Routed(routed) => routed.borrow_mut().list_libraries(),
        }
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        match self {
            Self::Boxed(catalog) => catalog.get_revision(library_id, revision_id),
            Self::Routed(routed) => routed.borrow_mut().get_revision(library_id, revision_id),
        }
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        match self {
            Self::Boxed(catalog) => catalog.publish_revision(input),
            Self::Routed(routed) => routed.borrow_mut().publish_revision(input),
        }
    }
}

/// A shared catalog handle behind `IncludingBuiltinCatalog` and the service's routed handle.
pub type SharedCatalog = Rc<RefCell<CatalogHandle>>;

/// `IncludingBuiltinCatalog` (`builtin.ts:46`).
pub struct IncludingBuiltinCatalog {
    inner: SharedCatalog,
    builtin: Option<JsValue>,
}

impl IncludingBuiltinCatalog {
    pub fn new(inner: SharedCatalog) -> Self {
        Self {
            inner,
            builtin: None,
        }
    }

    fn builtin_revision(&mut self) -> Result<Revision> {
        let value = cache_until_rejection(&mut self.builtin, || {
            let mut catalog = MemoryLibraryCatalog::new();
            let (manifest, graph) =
                publish_basics_library(&mut catalog, Some(BUILTIN_LIBRARY_PUBLISHED_AT))
                    .map_err(LibraryError::from_js_error)?;
            let revision = Revision { manifest, graph };
            revision_value(&revision)
        })?;
        revision_from_value(&value)
    }
}

impl LibraryCatalog for IncludingBuiltinCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let libraries = self.inner.borrow_mut().list_libraries()?;
        if libraries
            .iter()
            .any(|library| library.library_id == BUILTIN_LIBRARY_ID)
        {
            return Ok(libraries);
        }
        let revision = self.builtin_revision()?;
        let summary = revision.summary();
        let mut out = Vec::with_capacity(libraries.len() + 1);
        out.push(summary);
        out.extend(libraries);
        Ok(out)
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        let inner_result = self
            .inner
            .borrow_mut()
            .get_revision(library_id, revision_id);
        match inner_result {
            Ok(revision) => Ok(revision),
            Err(error) => {
                if library_id != BUILTIN_LIBRARY_ID || !error.is_not_found() {
                    return Err(error);
                }
                let revision = self.builtin_revision()?;
                if let Some(requested) = revision_id
                    && requested != revision.revision_id()
                {
                    return Err(error);
                }
                Ok(revision)
            }
        }
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        self.inner.borrow_mut().publish_revision(input)
    }
}

/// `RoutedLibraryCatalog` (`routed.ts:14`).
pub struct RoutedLibraryCatalog {
    local: LocalLibraryCatalog,
    remote: Option<Box<dyn LibraryCatalog>>,
    source: CatalogSource,
}

impl RoutedLibraryCatalog {
    pub fn new(local: LocalLibraryCatalog) -> Self {
        Self {
            local,
            remote: None,
            source: CatalogSource::Local,
        }
    }

    pub fn source(&self) -> CatalogSource {
        self.source
    }

    pub fn use_local(&mut self) {
        self.source = CatalogSource::Local;
    }

    pub fn use_storage(&mut self, remote: Box<dyn LibraryCatalog>) {
        self.remote = Some(remote);
        self.source = CatalogSource::Storage;
    }

    pub fn local(&self) -> &LocalLibraryCatalog {
        &self.local
    }

    pub fn local_mut(&mut self) -> &mut LocalLibraryCatalog {
        &mut self.local
    }
}

impl LibraryCatalog for RoutedLibraryCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let Some(remote) = self.remote.as_mut() else {
            return self.local.list_libraries();
        };
        if self.source == CatalogSource::Local {
            return self.local.list_libraries();
        }
        match remote.list_libraries() {
            Ok(libraries) => Ok(libraries),
            Err(_) => self.local.list_libraries(),
        }
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        let Some(remote) = self.remote.as_mut() else {
            return self.local.get_revision(library_id, revision_id);
        };
        if self.source == CatalogSource::Local {
            return self.local.get_revision(library_id, revision_id);
        }
        match remote.get_revision(library_id, revision_id) {
            Ok(revision) => {
                self.local
                    .cache_revision(&revision, revision_id.is_none())?;
                Ok(revision)
            }
            Err(error) => {
                if error.is_integrity() {
                    return Err(error);
                }
                match self.local.get_revision(library_id, revision_id) {
                    Ok(local) => Ok(local),
                    Err(local_error) => {
                        if local_error.is_not_found() && !error.is_not_found() {
                            Err(error)
                        } else {
                            Err(local_error)
                        }
                    }
                }
            }
        }
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        let Some(remote) = self.remote.as_mut() else {
            return self.local.publish_revision(input);
        };
        if self.source == CatalogSource::Local {
            return self.local.publish_revision(input);
        }
        let revision = remote.publish_revision(input)?;
        self.local.cache_revision(&revision, true)?;
        Ok(revision)
    }
}
