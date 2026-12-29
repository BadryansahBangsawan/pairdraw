//! The app's settings: one JSON object in a file. The file is a person's only copy of their settings
//! and libraries, so what could not be read is never written over.

use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::atomic_write::replace_own;

pub type Values = Map<String, Value>;

/// The file, and whether what is in it is known.
#[derive(Debug)]
pub struct SettingsFile {
    path: PathBuf,
    found: Found,
}

#[derive(Debug)]
enum Found {
    /// Its values were given to the caller, or it holds none.
    Known,
    /// It could not be read. Its values may still be whole.
    Unread(io::Error),
    /// It is no JSON object.
    Damaged,
}

impl SettingsFile {
    /// The file at `path` and its values: none when it is missing, could not be read or is damaged.
    pub fn open(path: PathBuf) -> (Self, Values) {
        let (found, values) = read(&path);
        (Self { path, found }, values)
    }

    /// Why the values are not known, though they may be whole.
    pub fn unread(&self) -> Option<&io::Error> {
        match &self.found {
            Found::Unread(error) => Some(error),
            Found::Known | Found::Damaged => None,
        }
    }

    /// Puts `values` in place of what the file holds. A file that could not be read is read first and
    /// what `values` lacks is taken from it; while that does not work nothing is written. A damaged
    /// file is kept beside the new one.
    pub fn store(&mut self, values: &mut Values) -> io::Result<()> {
        if self.unread().is_none() {
            return self.write(values);
        }
        let (found, before) = read(&self.path);
        let written = match found {
            Found::Unread(error) => Err(error),
            found => {
                for (key, value) in before {
                    values.entry(key).or_insert(value);
                }
                self.found = found;
                self.write(values)
            }
        };
        written.map_err(|error| {
            // The caller may take `values` back, so the next attempt reads the file again.
            let again = io::Error::new(error.kind(), error.to_string());
            self.found = Found::Unread(error);
            again
        })
    }

    fn write(&mut self, values: &Values) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_vec_pretty(values)?;
        if let Found::Damaged = self.found {
            set_aside(&self.path)?;
            self.found = Found::Known;
        }
        replace_own(&self.path, |file| file.write_all(&text))
    }
}

fn read(path: &Path) -> (Found, Values) {
    match fs::read(path) {
        // Nothing is lost with a file that a power cut left empty.
        Ok(bytes) if bytes.is_empty() => (Found::Known, Values::new()),
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(values) => (Found::Known, values),
            Err(_) => (Found::Damaged, Values::new()),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => (Found::Known, Values::new()),
        Err(error) => (Found::Unread(error), Values::new()),
    }
}

/// Renames a file to `<name>.damaged`, or the first such name with a number that is free.
fn set_aside(path: &Path) -> io::Result<()> {
    let named = |ending: &str| {
        let mut name = OsString::from(path);
        name.push(ending);
        PathBuf::from(name)
    };
    let mut place = named(".damaged");
    let mut count = 2;
    while fs::symlink_metadata(&place).is_ok() {
        place = named(&format!(".damaged-{count}"));
        count += 1;
    }
    fs::rename(path, place)
}
