//! A few threads that stay, for work that comes in many small parts.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;

pub type Job = Box<dyn FnOnce() + Send>;

/// A record nests as deep as its document says.
const STACK: usize = 64 << 20;
const MOST: usize = 4;

struct Pool {
    jobs: Mutex<VecDeque<Job>>,
    news: Condvar,
}

impl Pool {
    fn jobs(&self) -> MutexGuard<'_, VecDeque<Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut jobs = self.jobs();
        loop {
            if let Some(job) = jobs.pop_front() {
                drop(jobs);
                // One that panics sends no answer, which its sender tells.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                jobs = self.jobs();
            } else {
                jobs = self.news.wait(jobs).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

static POOL: Pool = Pool {
    jobs: Mutex::new(VecDeque::new()),
    news: Condvar::new(),
};

/// How many threads work, the one that asks among them: 1 where a program has only one.
pub fn count() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| {
        let wanted = thread::available_parallelism().map_or(1, |cores| cores.get().min(MOST));
        let start = |at: &usize| {
            let named = thread::Builder::new().name(format!("records {at}"));
            let started = named.stack_size(STACK).spawn(|| POOL.work());
            started.is_ok()
        };
        1 + (1..wanted).take_while(start).count()
    })
}

/// Gives the jobs to the threads and works on them too, until none waits. The last may still run.
pub fn run(jobs: Vec<Job>) {
    POOL.jobs().extend(jobs);
    POOL.news.notify_all();
    loop {
        let Some(job) = POOL.jobs().pop_front() else {
            return;
        };
        job();
    }
}
