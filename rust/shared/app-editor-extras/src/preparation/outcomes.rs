//! `src/app/editor/preparation/outcomes.ts`: recording each preparation's outcome for diagnostics.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::preparation::{EditorPreparationEvent, EditorPreparationEvents};

/// One recorded outcome (`PreparationDiagnosticInput`).
#[derive(Clone, Debug, PartialEq)]
pub struct PreparationOutcome {
    pub kind: String,
    pub outcome: String,
    pub cancellation_reason: Option<String>,
    pub failure_code: Option<String>,
    pub terminal_phase: String,
    pub duration_ms: f64,
}

/// Where outcomes go (`recordPreparationOutcome`).
pub trait OutcomeRecorder {
    fn record(&mut self, outcome: PreparationOutcome);
}

#[derive(Clone)]
struct Lifecycle {
    phase: String,
    started_at: f64,
}

/// `recordPreparationOutcomes(preparationEvents)`: records each preparation's outcome, the
/// phase reached, and its duration. `now` is `performance.now`; the recorder keeps the outcomes
/// after this returns.
pub fn record_preparation_outcomes(
    events: &mut EditorPreparationEvents,
    recorder: Rc<RefCell<dyn OutcomeRecorder>>,
    now: impl Fn() -> f64 + Clone + 'static,
) {
    let lifecycle: Rc<RefCell<BTreeMap<u64, Lifecycle>>> = Rc::new(RefCell::new(BTreeMap::new()));

    let started = lifecycle.clone();
    events.on("preparation:started", move |event| {
        if let EditorPreparationEvent::Started(preparation) = event {
            started.borrow_mut().insert(
                preparation.id as u64,
                Lifecycle {
                    phase: preparation.phase.clone(),
                    started_at: preparation.started_at,
                },
            );
        }
    });
    let updated = lifecycle.clone();
    events.on("preparation:updated", move |event| {
        if let EditorPreparationEvent::Updated { preparation, .. } = event
            && let Some(entry) = updated.borrow_mut().get_mut(&(preparation.id as u64))
        {
            entry.phase = preparation.phase.clone();
        }
    });
    let finished = lifecycle.clone();
    let finished_recorder = recorder.clone();
    let finished_now = now.clone();
    events.on("preparation:finished", move |event| {
        let EditorPreparationEvent::Finished(result) = event else {
            return;
        };
        let Some(entry) = finished.borrow_mut().remove(&(result.id() as u64)) else {
            return;
        };
        finished_recorder.borrow_mut().record(PreparationOutcome {
            kind: result.kind().to_owned(),
            outcome: result.status().to_owned(),
            cancellation_reason: match result {
                crate::preparation::EditorPreparationResult::Cancelled { reason, .. } => {
                    Some(reason.clone())
                }
                _ => None,
            },
            failure_code: None,
            terminal_phase: entry.phase,
            duration_ms: finished_now() - entry.started_at,
        });
    });
    let failed = lifecycle;
    events.on("preparation:failed", move |event| {
        let EditorPreparationEvent::Failed(failure) = event else {
            return;
        };
        let Some(entry) = failed.borrow_mut().remove(&(failure.id as u64)) else {
            return;
        };
        recorder.borrow_mut().record(PreparationOutcome {
            kind: failure.kind.clone(),
            outcome: "failed".to_owned(),
            cancellation_reason: None,
            failure_code: Some(failure.code.clone()),
            terminal_phase: entry.phase,
            duration_ms: now() - entry.started_at,
        });
    });
}
