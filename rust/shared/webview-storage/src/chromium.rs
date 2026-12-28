use std::path::Path;

use crate::{ReadError, Record};

pub fn local_storage(_root: &Path, _origin: &str) -> Result<Vec<(String, String)>, ReadError> {
    Err(ReadError("this format cannot be read yet".to_owned()))
}

pub fn records(
    _root: &Path,
    _origin: &str,
    _database: &str,
    _store: &str,
) -> Result<Option<Vec<Record>>, ReadError> {
    Err(ReadError("this format cannot be read yet".to_owned()))
}
