//! `src/app/libraries/catalog/active-storage.ts`: the storage catalog seam (the app supplies the
//! configured provider's object store) and restoring the stored catalog choice.

use crate::catalog::LibraryCatalog;
use crate::catalog_storage::{LibraryObjectStore, StorageLibraryCatalog};
use crate::preferences::CatalogSource;
use crate::service::LibraryService;
use crate::store::Clock;
use crate::{LibraryError, Result};

/// `activeStorageLibraryCatalog()`: the storage catalog for the provider's library objects.
/// `configured` is whether the active storage preferences are complete; `objects` is the
/// adapter's `libraryObjects`.
pub fn active_storage_library_catalog(
    configured: bool,
    objects: Option<Box<dyn LibraryObjectStore>>,
    clock: Clock,
) -> Result<StorageLibraryCatalog> {
    if !configured {
        return Err(LibraryError::plain("Storage is not configured"));
    }
    let Some(objects) = objects else {
        return Err(LibraryError::plain("Storage libraries are unavailable"));
    };
    Ok(StorageLibraryCatalog::new(objects, clock))
}

/// `restoreLibraryCatalogSource(service, source, storageCatalog)`: reads from storage again when
/// that is the catalog last chosen; a failure keeps the local catalog.
pub fn restore_library_catalog_source(
    service: &mut LibraryService,
    source: CatalogSource,
    storage_catalog: impl FnOnce() -> Result<Box<dyn LibraryCatalog>>,
) {
    if source != CatalogSource::Storage || service.catalog_source() == CatalogSource::Storage {
        return;
    }
    if let Ok(catalog) = storage_catalog() {
        service.use_storage_catalog(catalog);
    }
}
