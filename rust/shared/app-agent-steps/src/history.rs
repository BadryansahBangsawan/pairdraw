//! Undo and redo of one session.
//!
//! The history of a document is shared by the person and every session. A session steps only through its own changes:
//! what others with a session did in between stays, and where the person's change is newer it is refused, because the
//! person's work comes after what an agent takes back.

use std::collections::HashMap;

use core_editor::Editor;
use scene_graph::scene::Graph;

use crate::log::StepLog;
use crate::undo::{By, Kept, redo_step, undo_steps};

/// Whose an entry of the undo history is. One without an owner is the person's.
struct Owner {
    session: String,
    /// It takes back a change in the middle of the history: undoing goes past it.
    takes_back: bool,
}

/// A change its session undid.
struct Undid {
    entry: u64,
    label: String,
    step: Option<u64>,
    /// The newest entry there was then.
    at: u64,
}

/// What a session's undo or redo did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stepped {
    /// The change that was undone or done again; `None` when the session has none.
    pub label: Option<String>,
    /// What stayed as others changed it.
    pub kept: Vec<Kept>,
}

/// Which changes are whose, in one document.
#[derive(Default)]
pub struct History {
    owners: HashMap<u64, Owner>,
    undid: HashMap<String, Vec<Undid>>,
}

impl History {
    /// A call of `session` ended: the entries after `since` ([`last_id`]) are its own.
    ///
    /// [`last_id`]: scene_graph::scene::undo::UndoManager::last_id
    pub fn made(&mut self, session: &str, editor: &Editor, since: u64) {
        let new: Vec<u64> = entries(editor)
            .map(|(id, _)| id)
            .take_while(|id| *id > since)
            .collect();
        if !new.is_empty() {
            // As in every history: after something new there is nothing to do again.
            self.undid.remove(session);
        }
        for id in new {
            self.own(session, id, false);
        }
    }

    fn own(&mut self, session: &str, entry: u64, takes_back: bool) {
        let session = session.to_owned();
        self.owners.insert(
            entry,
            Owner {
                session,
                takes_back,
            },
        );
    }

    /// Undoes the newest change of `session`.
    pub fn undo(
        &mut self,
        log: &mut StepLog,
        editor: &mut Editor,
        g: &mut Graph,
        session: &str,
    ) -> Result<Stepped, String> {
        let all: Vec<(u64, String)> = entries(editor).collect();
        for (depth, (entry, label)) in all.into_iter().enumerate() {
            let Some(owner) = self.owners.get(&entry) else {
                return Err(persons("last change", &label, "undo"));
            };
            if owner.session != session || owner.takes_back {
                continue;
            }
            let step = log.steps().rfind(|step| step.entry == Some(entry));
            if step.is_some_and(|step| step.is_undone(editor)) {
                continue;
            }
            let step = step.map(|step| step.id);
            let mut kept = Vec::new();
            if depth == 0 {
                editor.undo_or_redo(g, false)?;
            } else {
                let Some(step) = step else {
                    return Err(format!(
                        "Another agent changed the document after your last change (\"{label}\"), so it can only be undone in the editor"
                    ));
                };
                let undone = undo_steps(log, editor, g, &[step], &format!("{label} (undo)"))?;
                if !undone.changed {
                    if undone.kept.is_empty() {
                        // Nothing of it is left, so the one before it is next.
                        continue;
                    }
                    return Err(changed_since(&label, "undone", &undone.kept));
                }
                if let Some(new) = editor.undo.peek_undo(0.0).map(|entry| entry.id) {
                    self.own(session, new, true);
                }
                kept = undone.kept;
            }
            let at = editor.undo.last_id();
            let undid = self.undid.entry(session.to_owned()).or_default();
            undid.push(Undid {
                entry,
                label: label.clone(),
                step,
                at,
            });
            return Ok(Stepped {
                label: Some(label),
                kept,
            });
        }
        Ok(Stepped::default())
    }

    /// Does the change `session` undid last again, or the one of its own that the person just undid.
    pub fn redo(
        &mut self,
        log: &mut StepLog,
        editor: &mut Editor,
        g: &mut Graph,
        session: &str,
    ) -> Result<Stepped, String> {
        let next = editor.undo.peek_redo(0.0);
        if let Some((entry, label)) = next.map(|entry| (entry.id, entry.label.spelled())) {
            let Some(owner) = self.owners.get(&entry) else {
                return Err(persons("last undone change", &label, "redo"));
            };
            if owner.session == session && !owner.takes_back {
                editor.undo_or_redo(g, true)?;
                if let Some(undid) = self.undid.get_mut(session) {
                    undid.retain(|one| one.entry != entry);
                }
                return Ok(Stepped {
                    label: Some(label),
                    kept: Vec::new(),
                });
            }
        }
        while let Some(last) = self.undid.get_mut(session).and_then(Vec::pop) {
            let newest_of_person = entries(editor).find(|(id, _)| !self.owners.contains_key(id));
            if newest_of_person.is_some_and(|(id, _)| id > last.at) {
                self.undid.remove(session);
                break;
            }
            let Some(step) = last.step.and_then(|id| log.step(id)) else {
                continue;
            };
            // The person did it again meanwhile, or dropped it for good.
            if !step.is_undone(editor) {
                continue;
            }
            let (id, label) = (step.id, last.label.clone());
            let done = redo_step(log, editor, g, id, &label)?;
            if !done.changed {
                if done.kept.is_empty() {
                    continue;
                }
                let undid = self.undid.entry(session.to_owned()).or_default();
                undid.push(last);
                return Err(changed_since(&label, "done again", &done.kept));
            }
            if let Some(new) = editor.undo.peek_undo(0.0).map(|entry| entry.id) {
                self.own(session, new, false);
            }
            return Ok(Stepped {
                label: Some(label),
                kept: done.kept,
            });
        }
        Ok(Stepped::default())
    }
}

/// The undo history, newest first.
fn entries(editor: &Editor) -> impl Iterator<Item = (u64, String)> {
    (0_u32..).map_while(|depth| {
        let entry = editor.undo.peek_undo(f64::from(depth))?;
        Some((entry.id, entry.label.spelled()))
    })
}

fn persons(change: &str, label: &str, direction: &str) -> String {
    let named = if label.is_empty() {
        String::new()
    } else {
        format!(" (\"{label}\")")
    };
    format!(
        "The {change}{named} was made in the editor, not through automation; {direction} it there"
    )
}

fn changed_since(label: &str, done: &str, kept: &[Kept]) -> String {
    let by = if kept.iter().any(|one| one.by == By::Person) {
        "in the editor"
    } else {
        "by another agent"
    };
    format!(
        "What your last change (\"{label}\") touched was changed {by} since, so nothing was {done}"
    )
}
