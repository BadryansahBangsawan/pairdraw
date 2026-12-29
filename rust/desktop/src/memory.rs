//! Memory that nothing uses any more goes back to the system once the app rests. mimalloc gives it back while it is
//! asked for more, a second after it became free: an app that waits for its user asks for nothing, and would keep
//! what opening a file needed for a moment.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mimalloc as _;

unsafe extern "C" {
    /// Gives what is free back to the system, of the thread that calls and of all that ended.
    safe fn mi_collect(force: bool);
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    /// The same for what the C and C++ libraries take, of every thread: the graphics driver, Skia, fontconfig.
    /// glibc alone gives back only what is free at the end of its heap.
    safe fn malloc_trim(keep: usize) -> std::ffi::c_int;
}

/// How long no picture is drawn before the app rests.
const REST: Duration = Duration::from_secs(2);

static PICTURES: AtomicUsize = AtomicUsize::new(0);

/// A window showed a new picture, so the app does something.
pub fn picture_drawn() {
    PICTURES.fetch_add(1, Ordering::Relaxed);
}

/// How many pictures the windows showed so far.
pub fn pictures() -> usize {
    PICTURES.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct Rest {
    pictures: usize,
    since: Option<Instant>,
    gave_back: bool,
}

impl Rest {
    /// `pictures` is how many were drawn until `now`. Whether memory is to be given back: once in each rest.
    fn begins(&mut self, pictures: usize, now: Instant) -> bool {
        let since = *self.since.get_or_insert(now);
        if pictures != self.pictures {
            *self = Self {
                pictures,
                since: Some(now),
                gave_back: false,
            };
            return false;
        }
        let begins = !self.gave_back && now.duration_since(since) >= REST;
        self.gave_back |= begins;
        begins
    }

    /// Looks now and then whether the app rests, and gives back what is free then.
    pub fn look(&mut self) {
        if self.begins(pictures(), Instant::now()) {
            mi_collect(true);
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            malloc_trim(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_given_back_once_in_each_rest() {
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut rest = Rest::default();
        let mut gave = |pictures, seconds| rest.begins(pictures, at(seconds));
        assert!(!gave(1, 0.0));
        assert!(!gave(1, 1.5));
        assert!(!gave(2, 1.9), "a picture came");
        assert!(!gave(2, 3.8));
        assert!(gave(2, 4.0));
        assert!(!gave(2, 60.0), "nothing happened since");
        assert!(!gave(3, 61.0));
        assert!(gave(3, 63.0));
    }
}
