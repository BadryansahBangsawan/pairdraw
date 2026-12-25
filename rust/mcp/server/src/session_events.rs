//! Tells the app when a client connects and when it goes away, as the TS server does
//! (`onSessionOpened` and `onSessionClosed` of `packages/mcp/src/server.ts`): the canvas shows
//! who is there, the app forgets the session's document, and its open questions end.
//!
//! Best effort: an app that is not there shows no agents anyway.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::handler::RpcCaller;

/// How long a bridge that quits waits for the app to hear it.
const GOODBYE: Duration = Duration::from_secs(1);

/// The events of one session. It reports the end once: when [`SessionEvents::close`] is called,
/// else when it is dropped with its session.
pub struct SessionEvents {
    session: String,
    caller: Arc<dyn RpcCaller>,
    open: AtomicBool,
    /// The announcement of the start; the end is told after it.
    announced: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl SessionEvents {
    pub fn new(session: String, caller: Arc<dyn RpcCaller>) -> Self {
        Self {
            session,
            caller,
            open: AtomicBool::new(false),
            announced: Mutex::new(None),
        }
    }

    /// The client introduced itself; `agent` holds its session, kind and name.
    pub(crate) fn opened(&self, agent: Value) {
        if self.open.swap(true, Ordering::SeqCst) {
            return;
        }
        let caller = Arc::clone(&self.caller);
        let task = tokio::spawn(async move {
            let _ = caller
                .call_rpc("agent_session_opened".to_owned(), agent, never())
                .await;
        });
        *self.lock() = Some(task);
    }

    /// The client went away. Returns when the app knows, or did not answer in time.
    pub async fn close(&self) {
        if let Some(goodbye) = self.goodbye() {
            let _ = tokio::time::timeout(GOODBYE, goodbye).await;
        }
    }

    fn goodbye(&self) -> Option<impl Future<Output = ()> + Send + 'static> {
        if !self.open.swap(false, Ordering::SeqCst) {
            return None;
        }
        let announced = self.lock().take();
        let caller = Arc::clone(&self.caller);
        let args = json!({ "session": self.session });
        Some(async move {
            if let Some(announced) = announced {
                let _ = announced.await;
            }
            let _ = caller
                .call_rpc("agent_session_closed".to_owned(), args, never())
                .await;
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<tokio::task::JoinHandle<()>>> {
        self.announced
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for SessionEvents {
    fn drop(&mut self) {
        if let Ok(runtime) = tokio::runtime::Handle::try_current()
            && let Some(goodbye) = self.goodbye()
        {
            runtime.spawn(goodbye);
        }
    }
}

fn never() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
