//! A few threads for work that comes in many small parts. They stay while there is some.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

pub type Job = Box<dyn FnOnce() + Send>;

/// A record nests as deep as its document says.
const STACK: usize = 64 << 20;
const MOST: usize = 4;
/// How long a thread waits for more work before it ends. A thread that stays keeps the memory it worked in, also what
/// nothing uses any more.
const STAY: Duration = Duration::from_secs(1);

struct Pool {
    work: Mutex<Work>,
    news: Condvar,
}

struct Work {
    jobs: VecDeque<Job>,
    threads: usize,
}

impl Pool {
    const fn new() -> Self {
        let work = Work {
            jobs: VecDeque::new(),
            threads: 0,
        };
        Self {
            work: Mutex::new(work),
            news: Condvar::new(),
        }
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn help(&self) {
        let mut work = self.work();
        loop {
            if let Some(job) = work.jobs.pop_front() {
                drop(work);
                // One that panics sends no answer, which its sender tells.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                work = self.work();
                continue;
            }
            let (now, waited) = self
                .news
                .wait_timeout(work, STAY)
                .unwrap_or_else(PoisonError::into_inner);
            work = now;
            if waited.timed_out() && work.jobs.is_empty() {
                work.threads -= 1;
                return;
            }
        }
    }

    /// As [`run`], with so many threads beside the one that asks.
    fn run(&'static self, jobs: Vec<Job>, helpers: usize) {
        let mut work = self.work();
        work.jobs.extend(jobs);
        while work.threads < helpers {
            let named = thread::Builder::new().name(format!("records {}", work.threads + 1));
            if named.stack_size(STACK).spawn(|| self.help()).is_err() {
                break;
            }
            work.threads += 1;
        }
        drop(work);
        self.news.notify_all();
        loop {
            let Some(job) = self.work().jobs.pop_front() else {
                return;
            };
            job();
        }
    }
}

static POOL: Pool = Pool::new();

/// How many threads work, the one that asks among them.
pub fn count() -> usize {
    thread::available_parallelism().map_or(1, |cores| cores.get().min(MOST))
}

/// Gives the jobs to the threads and works on them too, until none waits. The last may still run.
pub fn run(jobs: Vec<Job>) {
    POOL.run(jobs, count() - 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Barrier};
    use std::time::Instant;

    #[test]
    fn threads_end_without_work_and_come_back_with_it() {
        static POOL: Pool = Pool::new();
        for _ in 0..2 {
            // Each waits for the three others: four threads work at once.
            let all = Arc::new(Barrier::new(4));
            let (done, news) = channel();
            let jobs = (0..4).map(|at| {
                let (all, done) = (Arc::clone(&all), done.clone());
                Box::new(move || {
                    all.wait();
                    done.send(at).expect("it is waited for");
                }) as Job
            });
            POOL.run(jobs.collect(), 3);
            drop(done);
            let mut made: Vec<i32> = news.into_iter().collect();
            made.sort_unstable();
            assert_eq!(made, [0, 1, 2, 3]);
            let since = Instant::now();
            while POOL.work().threads > 0 {
                assert!(since.elapsed() < 30 * STAY, "a thread stays");
                thread::sleep(STAY / 10);
            }
        }
    }
}
