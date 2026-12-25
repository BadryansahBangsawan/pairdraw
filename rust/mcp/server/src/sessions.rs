//! Which `/mcp` sessions are idle, so a newcomer can take a slot nobody uses
//! (`evictionCandidate`, `packages/mcp/src/server/sessions.ts`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

struct Use {
    active: usize,
    last_seen: Instant,
}

#[derive(Clone, Default)]
pub struct SessionUse {
    sessions: Arc<Mutex<HashMap<String, Use>>>,
}

/// One request of a session, held until it is answered.
pub struct ActiveRequest {
    uses: SessionUse,
    id: String,
}

impl Drop for ActiveRequest {
    fn drop(&mut self) {
        self.uses.change(&self.id, |session| {
            session.active = session.active.saturating_sub(1);
        });
    }
}

impl SessionUse {
    fn change(&self, id: &str, change: impl FnOnce(&mut Use)) {
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let session = sessions.entry(id.to_owned()).or_insert(Use {
            active: 0,
            last_seen: Instant::now(),
        });
        change(session);
        session.last_seen = Instant::now();
    }

    /// The session answered or was opened just now.
    pub fn seen(&self, id: &str) {
        self.change(id, |_| {});
    }

    pub fn begin(&self, id: &str) -> ActiveRequest {
        self.change(id, |session| session.active += 1);
        ActiveRequest {
            uses: self.clone(),
            id: id.to_owned(),
        }
    }

    /// The session left idle the longest, and for at least `idle`, of those still `open`.
    pub fn longest_idle(&self, open: &[String], idle: Duration) -> Option<String> {
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        sessions.retain(|id, _| open.contains(id));
        sessions
            .iter()
            .filter(|(_, session)| session.active == 0 && session.last_seen.elapsed() >= idle)
            .min_by_key(|(_, session)| session.last_seen)
            .map(|(id, _)| id.clone())
    }
}
