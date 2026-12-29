//! `takeover.json`: what was brought already.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use desktop_services::WriteRoots;
use desktop_services::atomic_write::commit;
use serde::{Deserialize, Serialize};

use crate::From;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    /// Nothing is left to do at a start.
    pub finished: bool,
    pub settings: bool,
    pub documents: BTreeSet<String>,
    pub attempts: u32,
    /// The problems the person was told last.
    pub problems: Vec<String>,
    /// The person was asked whether they want it.
    pub offered: bool,
    /// They do.
    pub wanted: bool,
}

impl Progress {
    /// Whether something was not brought, also when the starts no longer try by themselves.
    pub fn left(&self) -> bool {
        !self.finished || !self.problems.is_empty()
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    web: Progress,
    beta: Progress,
}

impl Known {
    fn of(&mut self, from: From) -> &mut Progress {
        match from {
            From::Web => &mut self.web,
            From::Beta => &mut self.beta,
        }
    }
}

/// A file that is missing or damaged says that nothing is done: what is here already stays anyway.
fn known(path: &Path) -> Known {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn read(path: &Path, from: From) -> Progress {
    std::mem::take(known(path).of(from))
}

pub fn change(
    path: &Path,
    roots: &WriteRoots,
    from: From,
    change: impl FnOnce(&mut Progress),
) -> io::Result<()> {
    let mut known = known(path);
    change(known.of(from));
    let text = serde_json::to_vec_pretty(&known)?;
    commit(path, roots, |file| file.write_all(&text))
}
