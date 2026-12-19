//! Autosave policy as a pure state machine with an injectable clock, ported from
//! `src/app/document/autosave/create.ts` (persistence.md R10-R16, T8, T10).
//!
//! The machine never performs I/O. The app feeds it the content revision and the clock, calls
//! [`AutosaveMachine::tick`] or [`AutosaveMachine::flush`] to get a [`SaveRequest`], runs the save
//! and reports the outcome with [`AutosaveMachine::save_finished`].

use crate::save::SaveFailure;

/// R10: the trailing debounce after the last content revision; no max wait (T8).
pub const AUTOSAVE_DEBOUNCE_MS: u64 = 3000;
/// R29: the budget each document's autosave flush gets before a close or quit prompt still runs.
pub const CLOSE_FLUSH_TIMEOUT_MS: u64 = 5000;

/// The save the machine asks the app to run, for `version`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaveRequest {
    pub version: f64,
}

/// What the save the machine asked for did.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveOutcome {
    /// `writeFile` succeeded and `latestVersion` was recorded as saved (the write clears a
    /// previous save failure).
    Saved { latest_version: f64 },
    /// The save failed quietly: `saveFailure` blocks autosave until a later save clears it (R15,
    /// T10).
    Failed(SaveFailure),
    /// The write was skipped without an error, such as a failed stat or a disk fingerprint
    /// mismatch (R14): the document stays dirty and nothing is recorded.
    Skipped,
}

/// The autosave state of one document.
#[derive(Clone, Debug, PartialEq)]
pub struct AutosaveMachine {
    enabled: bool,
    save_failure: Option<SaveFailure>,
    has_writable_source: bool,
    current_version: f64,
    saved_version: f64,
    requested_version: Option<f64>,
    in_flight: Option<f64>,
    disposed: bool,
    debounce_deadline: Option<u64>,
}

impl AutosaveMachine {
    /// A fresh machine: `autosaveEnabled` starts from the preference (default `true`), the saved
    /// version is the document's starting revision.
    pub fn new(saved_version: f64) -> Self {
        Self {
            enabled: true,
            save_failure: None,
            has_writable_source: false,
            current_version: saved_version,
            saved_version,
            requested_version: None,
            in_flight: None,
            disposed: false,
            debounce_deadline: None,
        }
    }

    /// Starts at a document revision without scheduling the debounce, as `createAutosave` does for
    /// a document opened at `version`.
    pub fn begin_at(&mut self, version: f64) {
        self.current_version = version;
    }

    pub fn set_autosave_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn autosave_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_save_failure(&mut self, failure: Option<SaveFailure>) {
        self.save_failure = failure;
    }

    pub fn save_failure(&self) -> Option<&SaveFailure> {
        self.save_failure.as_ref()
    }

    pub fn clear_save_failure(&mut self) {
        self.save_failure = None;
    }

    pub fn set_has_writable_source(&mut self, has_writable_source: bool) {
        self.has_writable_source = has_writable_source;
    }

    pub fn has_writable_source(&self) -> bool {
        self.has_writable_source
    }

    /// Records the saved revision after a manual save or an open.
    pub fn set_saved_version(&mut self, version: f64) {
        self.saved_version = version;
    }

    pub fn current_version(&self) -> f64 {
        self.current_version
    }

    pub fn saved_version(&self) -> f64 {
        self.saved_version
    }

    pub fn requested_version(&self) -> Option<f64> {
        self.requested_version
    }

    pub fn in_flight(&self) -> Option<f64> {
        self.in_flight
    }

    pub fn is_saving(&self) -> bool {
        self.in_flight.is_some()
    }

    pub fn is_disposed(&self) -> bool {
        self.disposed
    }

    pub fn debounce_deadline(&self) -> Option<u64> {
        self.debounce_deadline
    }

    /// R11: the revision is newer than the saved one, autosave is on, no save failure is stored,
    /// and the document has a writable source (desktop: a file path).
    pub fn can_save(&self, version: f64) -> bool {
        version > self.saved_version
            && self.enabled
            && self.save_failure.is_none()
            && self.has_writable_source
    }

    /// A content revision: rendering and layout do not advance the revision. The trailing
    /// debounce restarts at `now_ms + 3000`, with no max wait.
    pub fn content_changed(&mut self, version: f64, now_ms: u64) {
        self.current_version = version;
        self.debounce_deadline = Some(now_ms.saturating_add(AUTOSAVE_DEBOUNCE_MS));
    }

    /// Advances the injectable clock and returns the save the debounce owes, if it is due.
    pub fn tick(&mut self, now_ms: u64) -> Option<SaveRequest> {
        let deadline = self.debounce_deadline?;
        if now_ms < deadline {
            return None;
        }
        self.debounce_deadline = None;
        self.request_save(self.current_version)
    }

    /// R13: requests a save for `version`. Requests coalesce: one save runs at a time and the
    /// newest requested revision wins. Returns the save to start now, or `None` when the request
    /// was refused or queued behind the save in flight.
    pub fn request_save(&mut self, version: f64) -> Option<SaveRequest> {
        if self.disposed || !self.can_save(version) {
            return None;
        }
        let requested = match self.requested_version {
            Some(queued) => {
                if version > queued {
                    version
                } else {
                    queued
                }
            }
            None => version,
        };
        self.requested_version = Some(requested);
        if self.in_flight.is_some() {
            return None;
        }
        self.start_next()
    }

    /// R16: writes the latest edit now, as a close or a quit must before it lets the tab go.
    pub fn flush(&mut self) -> Option<SaveRequest> {
        let version = self.current_version;
        self.request_save(version)
    }

    fn start_next(&mut self) -> Option<SaveRequest> {
        loop {
            if self.disposed {
                return None;
            }
            let version = self.requested_version.take()?;
            if !self.can_save(version) {
                continue;
            }
            self.in_flight = Some(version);
            return Some(SaveRequest { version });
        }
    }

    /// Reports how the save started by [`Self::request_save`] ended. On success the saved
    /// version advances and a stored failure clears; on failure the failure blocks autosave
    /// until a manual save clears it; a skipped write changes nothing. Returns the next queued
    /// save, if any.
    pub fn save_finished(&mut self, outcome: SaveOutcome) -> Option<SaveRequest> {
        self.in_flight.take()?;
        match outcome {
            SaveOutcome::Saved { latest_version } => {
                self.saved_version = latest_version;
                self.save_failure = None;
            }
            SaveOutcome::Failed(failure) => {
                self.save_failure = Some(failure);
            }
            SaveOutcome::Skipped => {}
        }
        self.start_next()
    }

    /// `disposeAutosave`: stops the debounce and drops queued requests; a save in flight cannot
    /// start another.
    pub fn dispose(&mut self) {
        self.disposed = true;
        self.requested_version = None;
        self.debounce_deadline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic_write::WriteDocumentErrorCode;

    fn ready(version: f64) -> AutosaveMachine {
        let mut machine = AutosaveMachine::new(0.0);
        machine.set_has_writable_source(true);
        machine.content_changed(version, 0);
        machine
    }

    #[test]
    fn fires_three_seconds_after_the_last_change_with_no_max_wait() {
        let mut machine = ready(1.0);
        assert_eq!(machine.tick(2999), None);
        assert_eq!(machine.tick(3000), Some(SaveRequest { version: 1.0 }));
        assert_eq!(machine.tick(3000), None);

        // T8: continuous editing under 3 s never fires, however long it goes on.
        let mut machine = AutosaveMachine::new(0.0);
        machine.set_has_writable_source(true);
        let mut now = 0;
        for step in 1..=10 {
            let version = step as f64;
            machine.content_changed(version, now);
            now += 1000;
            assert_eq!(machine.tick(now), None);
        }
        // A pause of 3 s after the last edit fires once with the newest revision.
        now -= 1000;
        assert_eq!(machine.tick(now + 2999), None);
        assert_eq!(
            machine.tick(now + 3000),
            Some(SaveRequest { version: 10.0 })
        );
    }

    #[test]
    fn skips_until_every_condition_holds() {
        let mut machine = AutosaveMachine::new(0.0);
        assert!(!machine.can_save(1.0));
        machine.set_has_writable_source(true);
        assert!(machine.can_save(1.0));
        assert!(!machine.can_save(0.0), "not newer than the saved version");
        machine.set_autosave_enabled(false);
        assert!(!machine.can_save(1.0));
        machine.set_autosave_enabled(true);
        machine.set_save_failure(Some(SaveFailure {
            code: None,
            error: "disk full".into(),
        }));
        assert!(!machine.can_save(1.0));
        machine.clear_save_failure();
        assert!(machine.can_save(1.0));
        assert_eq!(machine.request_save(0.0), None);
    }

    #[test]
    fn coalesces_requests_and_the_newest_version_wins() {
        let mut machine = ready(1.0);
        let first = machine.request_save(1.0).unwrap();
        assert_eq!(first, SaveRequest { version: 1.0 });
        assert!(machine.is_saving());
        // Requests during a save queue; the newest requested revision wins.
        assert_eq!(machine.request_save(2.0), None);
        assert_eq!(machine.request_save(3.0), None);
        assert_eq!(machine.request_save(2.0), None);
        assert_eq!(machine.requested_version(), Some(3.0));
        let next = machine
            .save_finished(SaveOutcome::Saved {
                latest_version: 1.0,
            })
            .unwrap();
        assert_eq!(next, SaveRequest { version: 3.0 });
        assert_eq!(machine.saved_version(), 1.0);
        assert_eq!(
            machine.save_finished(SaveOutcome::Saved {
                latest_version: 3.0
            }),
            None
        );
        assert_eq!(machine.saved_version(), 3.0);
        assert!(!machine.is_saving());
    }

    #[test]
    fn a_failed_autosave_blocks_until_a_manual_save_clears_it() {
        let mut machine = ready(1.0);
        assert_eq!(
            machine.request_save(1.0),
            Some(SaveRequest { version: 1.0 })
        );
        assert_eq!(
            machine.save_finished(SaveOutcome::Failed(SaveFailure {
                code: Some(WriteDocumentErrorCode::DiskFull),
                error: "full".into(),
            })),
            None
        );
        assert!(machine.save_failure().is_some());
        assert_eq!(machine.request_save(1.0), None);
        assert_eq!(machine.flush(), None);
        // A manual save that lands clears the failure and records the saved version.
        machine.set_saved_version(1.0);
        machine.clear_save_failure();
        machine.content_changed(2.0, 10_000);
        assert_eq!(machine.tick(13_000), Some(SaveRequest { version: 2.0 }));
    }

    #[test]
    fn a_skipped_write_keeps_the_document_dirty_and_retries_a_queued_save() {
        let mut machine = ready(1.0);
        assert_eq!(
            machine.request_save(1.0),
            Some(SaveRequest { version: 1.0 })
        );
        assert_eq!(machine.request_save(2.0), None);
        let next = machine.save_finished(SaveOutcome::Skipped).unwrap();
        assert_eq!(next, SaveRequest { version: 2.0 });
        assert_eq!(machine.saved_version(), 0.0);
        assert!(machine.save_failure().is_none());
    }

    #[test]
    fn flush_writes_the_latest_edit_now() {
        let mut machine = ready(7.0);
        assert_eq!(machine.flush(), Some(SaveRequest { version: 7.0 }));
    }

    #[test]
    fn dispose_drops_queued_work_and_stops_the_debounce() {
        let mut machine = ready(1.0);
        assert_eq!(
            machine.request_save(1.0),
            Some(SaveRequest { version: 1.0 })
        );
        assert_eq!(machine.request_save(2.0), None);
        machine.dispose();
        assert_eq!(
            machine.save_finished(SaveOutcome::Saved {
                latest_version: 1.0
            }),
            None
        );
        assert_eq!(machine.requested_version(), None);
        assert!(machine.is_disposed());
        let mut machine = ready(1.0);
        machine.dispose();
        assert_eq!(machine.tick(3000), None);
        assert_eq!(machine.flush(), None);
    }
}
