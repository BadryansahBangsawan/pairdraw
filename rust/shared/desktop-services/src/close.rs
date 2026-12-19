//! Quit and close decision logic, ported from `src/app/document/close/` and
//! `desktop/src/system/quit.rs` (persistence.md R28-R30).
//!
//! Pure functions and small state machines the UI calls: no dialogs, no file I/O.

use std::collections::BTreeSet;

use crate::autosave::CLOSE_FLUSH_TIMEOUT_MS;

/// The answer to a close prompt (`CloseChoice`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseChoice {
    Save,
    Discard,
    Cancel,
}

/// The result of asking one document (`CloseResult`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseResult {
    Saved,
    Discard,
    Cancel,
}

/// `confirmDocumentClose`: a clean document closes without a prompt; Save saves and only closes
/// when the save succeeds and the document is no longer dirty.
pub fn confirm_document_close(
    mut has_unsaved_changes: impl FnMut() -> bool,
    choose: impl FnOnce() -> CloseChoice,
    save: impl FnOnce() -> bool,
) -> CloseResult {
    if !has_unsaved_changes() {
        return CloseResult::Saved;
    }
    let choice = choose();
    if choice != CloseChoice::Save {
        return match choice {
            CloseChoice::Discard => CloseResult::Discard,
            _ => CloseResult::Cancel,
        };
    }
    let saved = save();
    if saved && !has_unsaved_changes() {
        CloseResult::Saved
    } else {
        CloseResult::Cancel
    }
}

/// The answer to the review prompt shown when 2+ documents have unsaved changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewUnsavedChoice {
    Review,
    Discard,
    Cancel,
}

/// One open document as the quit confirmation sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentState {
    pub id: i64,
    pub document_name: String,
    pub has_unsaved_changes: bool,
}

/// What the app must do for a document once the quit is agreed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuitAction {
    /// Drop the document's recovery copy (a discarded document loses it).
    DiscardRecovery(i64),
    /// Persist the document's recovery now (everything else keeps one).
    PersistRecoveryNow(i64),
}

/// The outcome of `confirmAllDocuments`: whether the quit may proceed, and the recovery actions that
/// ran (TS runs them before its final document-set check, so they are reported even when refused).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitDecision {
    pub agreed: bool,
    pub actions: Vec<QuitAction>,
}

/// `confirmAllDocuments` (close/all.ts): 0 dirty documents close with no prompt; 1 gets the single
/// Save / Don't Save / Cancel prompt; 2+ get the review prompt first (cancel, discard all, or
/// review each). Discarded documents lose their recovery copy, the others persist one now. If the
/// document set changed while the prompts were open, the quit is refused.
///
/// `get_documents` is read again at each check: the app returns the live document set.
/// `apply_action` runs each recovery action in document order (TS awaits them); the document set
/// is checked once more after they ran, so a change while persisting can still cancel the quit.
pub fn confirm_all_documents(
    get_documents: &mut dyn FnMut() -> Vec<DocumentState>,
    confirm: &mut dyn FnMut(&DocumentState) -> CloseResult,
    review_multiple: &mut dyn FnMut(usize) -> ReviewUnsavedChoice,
    apply_action: &mut dyn FnMut(&QuitAction),
) -> QuitDecision {
    let documents = get_documents();
    let mut discarded: BTreeSet<i64> = BTreeSet::new();

    let can_close = |get_documents: &mut dyn FnMut() -> Vec<DocumentState>,
                     discarded: &BTreeSet<i64>| {
        let current = get_documents();
        current.len() == documents.len()
            && current.iter().all(|document| {
                documents.iter().any(|initial| initial.id == document.id)
                    && (discarded.contains(&document.id) || !document.has_unsaved_changes)
            })
    };

    let dirty: Vec<DocumentState> = documents
        .iter()
        .filter(|document| document.has_unsaved_changes)
        .cloned()
        .collect();
    if dirty.len() >= 2 {
        match review_multiple(dirty.len()) {
            ReviewUnsavedChoice::Cancel => {
                return QuitDecision {
                    agreed: false,
                    actions: Vec::new(),
                };
            }
            ReviewUnsavedChoice::Discard => {
                for document in &dirty {
                    discarded.insert(document.id);
                }
            }
            ReviewUnsavedChoice::Review => {
                for document in &dirty {
                    match confirm(document) {
                        CloseResult::Cancel => {
                            return QuitDecision {
                                agreed: false,
                                actions: Vec::new(),
                            };
                        }
                        CloseResult::Discard => {
                            discarded.insert(document.id);
                        }
                        CloseResult::Saved => {}
                    }
                }
            }
        }
    } else if let Some(only) = dirty.first() {
        match confirm(only) {
            CloseResult::Cancel => {
                return QuitDecision {
                    agreed: false,
                    actions: Vec::new(),
                };
            }
            CloseResult::Discard => {
                discarded.insert(only.id);
            }
            CloseResult::Saved => {}
        }
    }

    if !can_close(get_documents, &discarded) {
        return QuitDecision {
            agreed: false,
            actions: Vec::new(),
        };
    }
    let actions: Vec<QuitAction> = documents
        .iter()
        .map(|document| {
            if discarded.contains(&document.id) {
                QuitAction::DiscardRecovery(document.id)
            } else {
                QuitAction::PersistRecoveryNow(document.id)
            }
        })
        .collect();
    for action in &actions {
        apply_action(action);
    }
    let agreed = can_close(get_documents, &discarded);
    QuitDecision { agreed, actions }
}

/// R29: the per-document autosave flush budget before a close or quit prompt still runs; a
/// timeout shows a toast and the prompt runs anyway.
pub fn flush_timed_out(started_ms: i64, now_ms: i64) -> bool {
    now_ms.saturating_sub(started_ms) >= CLOSE_FLUSH_TIMEOUT_MS as i64
}

/// R28: whether an exit request keeps the app running after its last window closed. macOS
/// document apps stay open with no windows; an explicit quit carries an exit code and is never
/// kept.
pub fn keeps_running_after_last_window(macos: bool, code: Option<i32>) -> bool {
    macos && code.is_none()
}

/// What a window's answer to a pending quit means for the whole app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitVote {
    /// Quit is still waiting for other windows (or was not pending).
    Waiting,
    /// A window declined: the quit is cancelled for every window.
    Cancelled,
    /// Every window agreed, or the last one asked closed: the app exits.
    Exit,
}

/// The windows that have not answered the current quit, while one is pending (`PendingQuit`).
#[derive(Clone, Debug, Default)]
pub struct PendingQuit {
    waiting: Option<BTreeSet<String>>,
}

impl PendingQuit {
    /// Starts a quit over the editor windows. Returns `false` when there is no window to ask, so
    /// the app exits at once.
    pub fn start(&mut self, windows: impl IntoIterator<Item = String>) -> bool {
        let labels: BTreeSet<String> = windows.into_iter().collect();
        if labels.is_empty() {
            self.waiting = None;
            return false;
        }
        self.waiting = Some(labels);
        true
    }

    /// Records a window's answer. A refusal cancels for all and ignores later answers.
    pub fn answer(&mut self, window: &str, approved: bool) -> QuitVote {
        let Some(labels) = self.waiting.as_mut() else {
            return QuitVote::Waiting;
        };
        if !approved {
            self.waiting = None;
            return QuitVote::Cancelled;
        }
        labels.remove(window);
        if labels.is_empty() {
            self.waiting = None;
            QuitVote::Exit
        } else {
            QuitVote::Waiting
        }
    }

    /// A window closed before it answered: if it was the last one still asked, the app exits;
    /// closing a window while nothing is pending does not.
    pub fn window_destroyed(&mut self, window: &str) -> QuitVote {
        let Some(labels) = self.waiting.as_mut() else {
            return QuitVote::Waiting;
        };
        if !labels.remove(window) {
            return QuitVote::Waiting;
        }
        if labels.is_empty() {
            self.waiting = None;
            QuitVote::Exit
        } else {
            QuitVote::Waiting
        }
    }

    pub fn is_pending(&self) -> bool {
        self.waiting.is_some()
    }
}

/// The shared approval so the window close handler and the Quit item cannot prompt twice
/// (`createExitApproval`).
#[derive(Clone, Debug, Default)]
pub struct ExitApproval {
    approved: bool,
    confirming: bool,
}

impl ExitApproval {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_approved(&self) -> bool {
        self.approved
    }

    /// Whether a confirmation must be started now; returns `false` when already approved or a
    /// confirmation is in flight (its result will apply to every waiter).
    pub fn begin_confirm(&mut self) -> bool {
        if self.approved || self.confirming {
            return false;
        }
        self.confirming = true;
        true
    }

    pub fn finish_confirm(&mut self, agreed: bool) {
        self.confirming = false;
        if agreed {
            self.approved = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: i64, dirty: bool) -> DocumentState {
        DocumentState {
            id,
            document_name: format!("Doc {id}"),
            has_unsaved_changes: dirty,
        }
    }

    #[test]
    fn a_clean_document_closes_without_a_prompt() {
        let mut asked = false;
        let result = confirm_document_close(
            || false,
            || {
                asked = true;
                CloseChoice::Cancel
            },
            || false,
        );
        assert_eq!(result, CloseResult::Saved);
        assert!(!asked);
    }

    #[test]
    fn single_document_answers_follow_the_prompt_and_the_save() {
        let dirty = std::cell::Cell::new(true);
        let result =
            confirm_document_close(|| dirty.get(), || CloseChoice::Discard, unreachable_save);
        assert_eq!(result, CloseResult::Discard);

        assert_eq!(
            confirm_document_close(|| true, || CloseChoice::Cancel, unreachable_save),
            CloseResult::Cancel
        );

        // A save that fails leaves the document open.
        assert_eq!(
            confirm_document_close(|| true, || CloseChoice::Save, || false),
            CloseResult::Cancel
        );
        // A save that succeeds but leaves the document dirty is still a cancel.
        assert_eq!(
            confirm_document_close(|| true, || CloseChoice::Save, || true),
            CloseResult::Cancel
        );
        // A save that succeeds and clears the dirty state closes.
        assert_eq!(
            confirm_document_close(
                || dirty.get(),
                || CloseChoice::Save,
                || {
                    dirty.set(false);
                    true
                }
            ),
            CloseResult::Saved
        );
    }

    fn unreachable_save() -> bool {
        false
    }

    #[test]
    fn no_dirty_documents_close_with_persist_actions() {
        let docs = vec![doc(1, false), doc(2, false)];
        let mut get = || docs.clone();
        let mut confirm = |_: &DocumentState| CloseResult::Cancel;
        let mut review = |_: usize| ReviewUnsavedChoice::Cancel;
        let outcome = confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {});
        assert_eq!(
            outcome,
            QuitDecision {
                agreed: true,
                actions: vec![
                    QuitAction::PersistRecoveryNow(1),
                    QuitAction::PersistRecoveryNow(2),
                ],
            },
        );
    }

    #[test]
    fn one_dirty_document_gets_the_single_prompt_and_discard_drops_its_recovery() {
        let docs = vec![doc(1, false), doc(2, true)];
        let mut get = || docs.clone();
        let mut confirm = |document: &DocumentState| {
            assert_eq!(document.id, 2);
            CloseResult::Discard
        };
        let mut review = |_: usize| ReviewUnsavedChoice::Cancel;
        let outcome = confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {});
        assert_eq!(
            outcome,
            QuitDecision {
                agreed: true,
                actions: vec![
                    QuitAction::PersistRecoveryNow(1),
                    QuitAction::DiscardRecovery(2),
                ],
            },
        );

        let mut confirm = |_: &DocumentState| CloseResult::Cancel;
        let outcome = confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {});
        assert_eq!(
            outcome,
            QuitDecision {
                agreed: false,
                actions: Vec::new()
            }
        );
    }

    #[test]
    fn two_dirty_documents_get_the_review_prompt() {
        let docs = vec![doc(1, true), doc(2, true), doc(3, false)];
        let current = std::cell::RefCell::new(docs.clone());
        let mut get = || current.borrow().clone();
        let mut confirm = |_: &DocumentState| unreachable_save_result();
        // Discard all: the review prompt alone settles it.
        let mut review = |count: usize| {
            assert_eq!(count, 2);
            ReviewUnsavedChoice::Discard
        };
        assert_eq!(
            confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {}),
            QuitDecision {
                agreed: true,
                actions: vec![
                    QuitAction::DiscardRecovery(1),
                    QuitAction::DiscardRecovery(2),
                    QuitAction::PersistRecoveryNow(3),
                ],
            },
        );

        // Review each: first saves (which clears its dirty state), second discards.
        let mut answers = [CloseResult::Saved, CloseResult::Discard].into_iter();
        let mut confirm = |document: &DocumentState| {
            let answer = answers.next().unwrap_or(CloseResult::Cancel);
            if answer == CloseResult::Saved {
                for entry in current.borrow_mut().iter_mut() {
                    if entry.id == document.id {
                        entry.has_unsaved_changes = false;
                    }
                }
            }
            answer
        };
        let mut review = |_: usize| ReviewUnsavedChoice::Review;
        assert_eq!(
            confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {}),
            QuitDecision {
                agreed: true,
                actions: vec![
                    QuitAction::PersistRecoveryNow(1),
                    QuitAction::DiscardRecovery(2),
                    QuitAction::PersistRecoveryNow(3),
                ],
            },
        );

        // Cancel on the second document cancels the quit.
        let mut answers = [CloseResult::Saved, CloseResult::Cancel].into_iter();
        let mut confirm = |_: &DocumentState| answers.next().unwrap_or(CloseResult::Cancel);
        assert_eq!(
            confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {}),
            QuitDecision {
                agreed: false,
                actions: Vec::new()
            }
        );

        // Review prompt cancel.
        let mut review = |_: usize| ReviewUnsavedChoice::Cancel;
        assert_eq!(
            confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {}),
            QuitDecision {
                agreed: false,
                actions: Vec::new()
            }
        );
    }

    fn unreachable_save_result() -> CloseResult {
        CloseResult::Cancel
    }

    #[test]
    fn a_changed_document_set_refuses_the_quit() {
        let docs = vec![doc(1, true)];
        let current = std::cell::RefCell::new(docs.clone());
        let mut get = || current.borrow().clone();
        let mut review = |_: usize| ReviewUnsavedChoice::Cancel;
        // A document closes while the prompt is open.
        let mut saved_once = false;
        let mut confirm = |_: &DocumentState| {
            if !saved_once {
                saved_once = true;
                *current.borrow_mut() = vec![];
            }
            CloseResult::Saved
        };
        let outcome = confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {});
        assert_eq!(
            outcome,
            QuitDecision {
                agreed: false,
                actions: Vec::new()
            }
        );
    }

    #[test]
    fn a_document_changing_while_recovery_persists_cancels_the_quit() {
        let current = std::cell::RefCell::new(vec![doc(1, true)]);
        let mut get = || current.borrow().clone();
        let mut confirm = |document: &DocumentState| {
            for entry in current.borrow_mut().iter_mut() {
                if entry.id == document.id {
                    entry.has_unsaved_changes = false;
                }
            }
            CloseResult::Saved
        };
        let mut review = |_: usize| ReviewUnsavedChoice::Cancel;
        let mut applied = 0;
        let decision = confirm_all_documents(&mut get, &mut confirm, &mut review, &mut |_| {
            applied += 1;
            current.borrow_mut().push(doc(2, true));
        });
        assert!(!decision.agreed);
        assert_eq!(applied, 1);
        assert_eq!(decision.actions, vec![QuitAction::PersistRecoveryNow(1)]);
    }

    #[test]
    fn flush_timeout_and_last_window_rules() {
        assert!(!flush_timed_out(1000, 5999));
        assert!(flush_timed_out(1000, 6000));
        assert!(keeps_running_after_last_window(true, None));
        assert!(!keeps_running_after_last_window(false, None));
        assert!(!keeps_running_after_last_window(true, Some(0)));
        assert!(!keeps_running_after_last_window(false, Some(0)));
    }

    #[test]
    fn quit_pends_until_every_window_agrees_and_one_refusal_cancels_all() {
        let mut pending = PendingQuit::default();
        assert!(!pending.start(Vec::<String>::new()));
        assert!(pending.start(["main".to_owned(), "editor-2".to_owned()]));
        assert_eq!(pending.answer("main", true), QuitVote::Waiting);
        assert_eq!(pending.answer("editor-2", true), QuitVote::Exit);
        assert!(!pending.is_pending());
        // A late approval cannot quit now.
        assert_eq!(pending.answer("main", true), QuitVote::Waiting);

        assert!(pending.start(["main".to_owned(), "editor-2".to_owned()]));
        assert_eq!(pending.answer("main", true), QuitVote::Waiting);
        assert_eq!(pending.answer("editor-2", false), QuitVote::Cancelled);
        assert!(!pending.is_pending());
        assert_eq!(pending.answer("main", true), QuitVote::Waiting);
    }

    #[test]
    fn a_window_closing_before_answering_counts_as_the_last_answer() {
        let mut pending = PendingQuit::default();
        assert_eq!(pending.window_destroyed("main"), QuitVote::Waiting);
        assert!(pending.start(["main".to_owned(), "editor-2".to_owned()]));
        assert_eq!(pending.window_destroyed("other"), QuitVote::Waiting);
        assert_eq!(pending.window_destroyed("main"), QuitVote::Waiting);
        assert_eq!(pending.window_destroyed("editor-2"), QuitVote::Exit);
    }

    #[test]
    fn exit_approval_is_shared_and_resettable() {
        let mut approval = ExitApproval::new();
        assert!(!approval.is_approved());
        assert!(approval.begin_confirm());
        assert!(
            !approval.begin_confirm(),
            "a second caller waits on the same one"
        );
        approval.finish_confirm(false);
        assert!(!approval.is_approved());
        assert!(approval.begin_confirm());
        approval.finish_confirm(true);
        assert!(approval.is_approved());
        assert!(!approval.begin_confirm());
    }
}
