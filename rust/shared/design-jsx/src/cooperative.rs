//! `packages/design-jsx/src/cooperative.ts`: a long render hands the page a turn every so often
//! so input and frames keep running. The Rust render loops are synchronous, so the scheduler
//! decides and the caller yields: `yield_if_due` answers whether this layer must yield, and
//! `resumed` is called once the yield finished, as the TS version resets its clock after awaiting.

#![forbid(unsafe_code)]

/// How long a render works before handing the main thread back to the page.
pub const RENDER_YIELD_INTERVAL_MS: f64 = 48.0;

/// Wider yield budget while the window is hidden and WebKit throttles background tasks.
pub const HIDDEN_RENDER_YIELD_INTERVAL_MS: f64 = 250.0;

/// A render's yield clock, `createCooperativeRender`'s state.
#[derive(Clone, Copy, Debug)]
pub struct CooperativeRender {
    last_yield_at: f64,
}

impl CooperativeRender {
    /// `createCooperativeRender(scheduler)` at `now`.
    #[must_use]
    pub fn new(now: f64) -> Self {
        Self { last_yield_at: now }
    }

    /// Whether this layer must yield, given the clock and whether the page is hidden.
    #[must_use]
    pub fn yield_if_due(&self, now: f64, hidden: bool) -> bool {
        let interval = if hidden {
            HIDDEN_RENDER_YIELD_INTERVAL_MS
        } else {
            RENDER_YIELD_INTERVAL_MS
        };
        now - self.last_yield_at >= interval
    }

    /// The yield finished: start the next slice now, so time spent yielding does not make the
    /// very next layer yield again.
    pub fn resumed(&mut self, now: f64) {
        self.last_yield_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yields_after_the_interval_and_resets_after_resuming() {
        let mut render = CooperativeRender::new(0.0);
        assert!(!render.yield_if_due(47.9, false));
        assert!(render.yield_if_due(48.0, false));
        render.resumed(48.0);
        assert!(!render.yield_if_due(60.0, false));
        assert!(render.yield_if_due(96.0, false));
        render.resumed(96.0);
        // Hidden pages get the wider budget.
        assert!(!render.yield_if_due(200.0, true));
        assert!(render.yield_if_due(346.0, true));
    }
}
