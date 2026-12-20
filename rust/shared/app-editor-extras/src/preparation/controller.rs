//! `src/app/editor/preparation/controller.ts`: the preparation controller as plain state over
//! the editor state, the events, a clock, a timer seam and the page's visibility.

use std::collections::BTreeMap;

use crate::preparation::{
    BeginEditorPreparation, EditorPreparation, EditorPreparationEvent, EditorPreparationEvents,
    EditorPreparationProgress, EditorPreparationResult, EditorPreparationUpdate, ProgressUnit,
    page_progress_unit,
};

/// The presentation timeout (`PRESENTATION_TIMEOUT_MS`).
pub const PRESENTATION_TIMEOUT_MS: f64 = 10_000.0;

/// The timers and clock the controller waits on (`setTimeout`, `clearTimeout`, `Date.now`).
/// A scheduled timer is fired by the UI (or a test clock) through
/// [`EditorPreparationController::fire_timer`].
pub trait PreparationClock {
    fn now_ms(&self) -> f64;
    /// Schedules a timer after `delay_ms`; returns the timer handle.
    fn set_timeout(&mut self, delay_ms: f64) -> u64;
    fn clear_timeout(&mut self, handle: u64);
}

/// The editor state the controller reads and writes (`AppEditorState.preparation`).
pub trait PreparationState {
    fn preparation(&self) -> Option<&EditorPreparation>;
    fn set_preparation(&mut self, preparation: Option<EditorPreparation>);
}

/// The page's visibility (`documentVisibility.value`).
pub trait Visibility {
    fn is_hidden(&self) -> bool;
}

/// What waiting for presentation failed with.
#[derive(Clone, Debug, PartialEq)]
pub enum PresentationError {
    /// `es-toolkit`'s `TimeoutError`.
    Timeout,
    /// A canvas could not start (`failCanvas`).
    Canvas(String),
}

struct PresentationWaiter {
    scene_version: f64,
    timer: Option<u64>,
    started_at: f64,
    remaining_ms: f64,
}

/// A begun preparation (`EditorPreparationHandle`), as the driver sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparationHandle {
    pub id: f64,
    pub kind: String,
    /// The abort controller the handle's signal reads; `is_aborted` says whether it aborted.
    pub abort: u64,
}

/// What a begun preparation's handle does, after `begin` sets the controller's active one.
impl EditorPreparationController<'_> {
    /// Whether the active preparation's signal is aborted.
    pub fn signal_aborted(&self) -> bool {
        self.aborted.contains(&self.abort)
    }
}

/// `createEditorPreparationController(state, events, options)`.
pub struct EditorPreparationController<'a> {
    state: &'a mut dyn PreparationState,
    events: Option<&'a mut EditorPreparationEvents>,
    clock: &'a mut dyn PreparationClock,
    visibility: &'a dyn Visibility,
    presentation_timeout_ms: f64,
    next_id: f64,
    abort: u64,
    aborted: Vec<u64>,
    active: Option<f64>,
    presented_scene_version: f64,
    canvases: u32,
    canvas_failure: Option<String>,
    waiters: BTreeMap<u64, PresentationWaiter>,
    timers: BTreeMap<u64, u64>,
    /// What each wait settled with, in order, for the UI's promises.
    pub settled: Vec<(u64, Result<(), PresentationError>)>,
}

impl<'a> EditorPreparationController<'a> {
    pub fn new(
        state: &'a mut dyn PreparationState,
        events: Option<&'a mut EditorPreparationEvents>,
        clock: &'a mut dyn PreparationClock,
        visibility: &'a dyn Visibility,
        presentation_timeout_ms: Option<f64>,
    ) -> Self {
        Self {
            state,
            events,
            clock,
            visibility,
            presentation_timeout_ms: presentation_timeout_ms.unwrap_or(PRESENTATION_TIMEOUT_MS),
            next_id: 0.0,
            abort: 0,
            aborted: Vec::new(),
            active: None,
            presented_scene_version: -1.0,
            canvases: 0,
            canvas_failure: None,
            waiters: BTreeMap::new(),
            timers: BTreeMap::new(),
            settled: Vec::new(),
        }
    }

    fn timing(&self) -> bool {
        self.canvases > 0 && !self.visibility.is_hidden()
    }

    fn emit(&mut self, event: EditorPreparationEvent) {
        if let Some(events) = self.events.as_deref_mut() {
            events.emit(&event);
        }
    }

    fn is_active(&self, id: f64) -> bool {
        self.active == Some(id)
            && self
                .state
                .preparation()
                .is_some_and(|preparation| preparation.id == id)
    }

    /// `begin(options)`: the previous preparation is superseded.
    pub fn begin(&mut self, options: BeginEditorPreparation) -> PreparationHandle {
        if let Some(previous) = self.active {
            self.cancel(previous, "superseded");
        }
        self.abort += 1;
        let abort = self.abort;
        self.next_id += 1.0;
        let id = self.next_id;
        let kind = options.kind.clone();
        let preparation = EditorPreparation {
            id,
            kind: kind.clone(),
            phase: options.phase.unwrap_or_else(|| "reading".to_owned()),
            subject: options.subject,
            detail: None,
            progress: None,
            started_at: self.clock.now_ms(),
        };
        self.state.set_preparation(Some(preparation.clone()));
        self.active = Some(id);
        self.emit(EditorPreparationEvent::Started(preparation));
        PreparationHandle { id, kind, abort }
    }

    /// `cancel(reason)`.
    pub fn cancel(&mut self, id: f64, reason: &str) {
        if !self.is_active(id) {
            return;
        }
        self.aborted.push(self.abort);
        let kind = self
            .state
            .preparation()
            .map(|preparation| preparation.kind.clone())
            .unwrap_or_default();
        self.clear(id);
        self.emit(EditorPreparationEvent::Finished(
            EditorPreparationResult::Cancelled {
                id,
                kind,
                reason: reason.to_owned(),
            },
        ));
    }

    fn clear(&mut self, id: f64) {
        self.settle(id as u64, Ok(()));
        if self.is_active(id) {
            self.state.set_preparation(None);
        }
        self.active = None;
    }

    /// `update(update)`.
    pub fn update(&mut self, id: f64, update: EditorPreparationUpdate) {
        if !self.is_active(id) || self.signal_aborted() {
            return;
        }
        let has_progress = update.completed.is_some()
            && update.total.is_some()
            && update.total.is_some_and(|total| total > 0.0);
        let Some(previous) = self.state.preparation().cloned() else {
            return;
        };
        let next = EditorPreparation {
            phase: update.phase.clone(),
            detail: update.detail.clone(),
            progress: has_progress.then(|| EditorPreparationProgress {
                completed: update.completed.unwrap_or(0.0),
                total: update.total.unwrap_or(0.0),
                unit: update.unit.unwrap_or(ProgressUnit::Fonts),
            }),
            ..previous.clone()
        };
        self.state.set_preparation(Some(next.clone()));
        self.emit(EditorPreparationEvent::Updated {
            preparation: next,
            previous,
        });
    }

    /// `complete()`: a document open finishes before its first frame; the phase stays until the
    /// pane draws or fails.
    pub fn complete(&mut self, id: f64) {
        if !self.is_active(id) || self.waiters.contains_key(&(id as u64)) {
            return;
        }
        let kind = self
            .state
            .preparation()
            .map(|preparation| preparation.kind.clone())
            .unwrap_or_default();
        self.clear(id);
        self.emit(EditorPreparationEvent::Finished(
            EditorPreparationResult::Completed { id, kind },
        ));
    }

    /// `fail(failure)`: false when this preparation already finished or was cancelled.
    pub fn fail(&mut self, id: f64, code: &str, message: &str, retryable: bool) -> bool {
        if !self.is_active(id) {
            return false;
        }
        let kind = self
            .state
            .preparation()
            .map(|preparation| preparation.kind.clone())
            .unwrap_or_default();
        let event = crate::preparation::EditorPreparationFailure {
            id,
            kind,
            code: code.to_owned(),
            message: message.to_owned(),
            retryable,
        };
        self.clear(id);
        self.emit(EditorPreparationEvent::Failed(event));
        true
    }

    /// `acknowledgePresentation(sceneVersion)`.
    pub fn acknowledge_presentation(&mut self, scene_version: f64) {
        self.presented_scene_version = self.presented_scene_version.max(scene_version);
        let ids: Vec<u64> = self
            .waiters
            .iter()
            .filter(|(_, waiter)| waiter.scene_version <= self.presented_scene_version)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.settle(id, Ok(()));
        }
    }

    /// `waitForPresentation(id, sceneVersion)`: the wait's id, or `None` when the scene is
    /// already presented.
    pub fn wait_for_presentation(&mut self, id: f64, scene_version: f64) -> Option<u64> {
        if !self.is_active(id) || self.presented_scene_version >= scene_version {
            return None;
        }
        let wait_id = id as u64;
        self.settle(wait_id, Ok(()));
        self.waiters.insert(
            wait_id,
            PresentationWaiter {
                scene_version,
                timer: None,
                started_at: 0.0,
                remaining_ms: self.presentation_timeout_ms,
            },
        );
        if self.canvases > 0 {
            if self.timing() {
                self.start_timer(wait_id);
            }
        } else if let Some(failure) = self.canvas_failure.clone() {
            // A failed canvas fails the wait only when no other canvas can present the scene.
            self.settle(wait_id, Err(PresentationError::Canvas(failure)));
        } else {
            self.start_timer(wait_id);
        }
        Some(wait_id)
    }

    fn start_timer(&mut self, id: u64) {
        let now = self.clock.now_ms();
        let Some(waiter) = self.waiters.get_mut(&id) else {
            return;
        };
        if waiter.timer.is_some() {
            return;
        }
        waiter.started_at = now;
        let remaining = waiter.remaining_ms;
        let handle = self.clock.set_timeout(remaining);
        waiter.timer = Some(handle);
        self.timers.insert(handle, id);
    }

    fn pause_timer(&mut self, id: u64) {
        let now = self.clock.now_ms();
        let Some(waiter) = self.waiters.get_mut(&id) else {
            return;
        };
        let Some(handle) = waiter.timer.take() else {
            return;
        };
        self.clock.clear_timeout(handle);
        self.timers.remove(&handle);
        waiter.remaining_ms = (waiter.remaining_ms - (now - waiter.started_at)).max(0.0);
    }

    fn settle(&mut self, id: u64, outcome: Result<(), PresentationError>) {
        let Some(waiter) = self.waiters.remove(&id) else {
            return;
        };
        if let Some(handle) = waiter.timer {
            self.clock.clear_timeout(handle);
            self.timers.remove(&handle);
        }
        self.settled.push((id, outcome));
    }

    /// A timer the clock has reached: settles its wait (a timeout only when a canvas draws).
    pub fn fire_timer(&mut self, handle: u64) {
        let Some(id) = self.timers.remove(&handle) else {
            return;
        };
        if let Some(waiter) = self.waiters.get_mut(&id) {
            waiter.timer = None;
        }
        let outcome = if self.canvases > 0 {
            Err(PresentationError::Timeout)
        } else {
            Ok(())
        };
        self.settle(id, outcome);
    }

    /// A visibility change (`watch(visibility, ...)`): a hidden tab draws no frames, so presents
    /// nothing, and the limit runs only while it is shown.
    pub fn visibility_changed(&mut self) {
        let timing = self.timing();
        let canvases = self.canvases;
        let ids: Vec<u64> = self.waiters.keys().copied().collect();
        for id in ids {
            // A scene no canvas shows still stops waiting after its limit, whatever the tab shows.
            if canvases == 0 || timing {
                self.start_timer(id);
            } else {
                self.pause_timer(id);
            }
        }
    }

    /// `attachCanvas()`: the detach is [`detach_canvas`](Self::detach_canvas).
    pub fn attach_canvas(&mut self) {
        self.canvases += 1;
        self.canvas_failure = None;
        if self.timing() {
            let ids: Vec<u64> = self.waiters.keys().copied().collect();
            for id in ids {
                self.start_timer(id);
            }
        }
    }

    /// The detach `attachCanvas` returns.
    pub fn detach_canvas(&mut self) {
        if self.canvases == 0 {
            return;
        }
        self.canvases -= 1;
        if self.canvases > 0 {
            return;
        }
        if let Some(failure) = self.canvas_failure.clone() {
            let ids: Vec<u64> = self.waiters.keys().copied().collect();
            for id in ids {
                self.settle(id, Err(PresentationError::Canvas(failure.clone())));
            }
            return;
        }
        let ids: Vec<u64> = self.waiters.keys().copied().collect();
        for id in ids {
            self.pause_timer(id);
        }
    }

    /// `failCanvas(error)`.
    pub fn fail_canvas(&mut self, error: &str) {
        self.canvas_failure = Some(error.to_owned());
        if self.canvases > 0 {
            return;
        }
        let ids: Vec<u64> = self.waiters.keys().copied().collect();
        for id in ids {
            self.settle(id, Err(PresentationError::Canvas(error.to_owned())));
        }
    }

    /// `dispose()`.
    pub fn dispose(&mut self) {
        if let Some(id) = self.active {
            self.cancel(id, "tab-closed");
        } else {
            self.aborted.push(self.abort);
        }
        let ids: Vec<u64> = self.waiters.keys().copied().collect();
        for id in ids {
            self.settle(id, Ok(()));
        }
        self.state.set_preparation(None);
    }

    /// `pageProgressUnit(phase)`.
    pub fn progress_unit(&self, phase: &str) -> Option<ProgressUnit> {
        page_progress_unit(phase)
    }
}
