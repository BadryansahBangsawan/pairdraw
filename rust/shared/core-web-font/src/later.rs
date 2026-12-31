//! Work a call needs that takes long, for a thread that must not wait for it. The app answers an agent's call on the
//! thread of its window; what the call lacks (a list from the web, a picture, the layers a script makes) is made on
//! other threads. The call is taken back, waits without holding the window, and runs again from the start with what
//! came.
//!
//! Without a [`hold`], as in the CLI and the headless server, [`need`] does the work where it is asked for.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

type Answer = Box<dyn Any + Send>;
type Work = Box<dyn FnOnce() -> Answer + Send>;
type Look = Box<dyn FnMut() -> Option<Answer>>;

/// What one call lacked so far, and what came of it.
pub struct Later {
    answers: HashMap<String, Answer>,
    asked: HashMap<String, Work>,
    /// What is looked for here, on the thread of the call.
    waits: HashMap<String, Look>,
    /// Work under way.
    running: HashSet<String>,
    /// What did not come in time; the call makes do without it.
    forgone: HashSet<String>,
    sender: Sender<(String, Answer)>,
    receiver: Receiver<(String, Answer)>,
    /// The call no longer waits for anything.
    last: bool,
}

impl Default for Later {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            answers: HashMap::new(),
            asked: HashMap::new(),
            waits: HashMap::new(),
            running: HashSet::new(),
            forgone: HashSet::new(),
            sender,
            receiver,
            last: false,
        }
    }
}

thread_local! {
    static HELD: RefCell<Option<Later>> = const { RefCell::new(None) };
}

/// The call that runs on this thread lacks nothing it did not note in its [`Later`], until this ends.
#[must_use]
pub struct Held(());

pub fn hold(later: Later) -> Held {
    HELD.with(|held| *held.borrow_mut() = Some(later));
    Held(())
}

impl Held {
    pub fn end(self) -> Later {
        HELD.with(|held| held.borrow_mut().take())
            .unwrap_or_default()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        HELD.with(|held| *held.borrow_mut() = None);
    }
}

/// The answer of `work`, which says what it does with `key`. `None` when it is not here: the call that runs is taken
/// back, or gave up waiting.
pub fn need<T: Clone + Send + 'static>(
    key: String,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        let Some(later) = held.as_mut() else {
            drop(held);
            return Some(work());
        };
        if let Some(answer) = later.answers.get(&key) {
            return answer.downcast_ref::<T>().cloned();
        }
        if !later.last && !later.forgone.contains(&key) {
            later
                .asked
                .entry(key)
                .or_insert_with(|| Box::new(move || Box::new(work()) as Answer));
        }
        None
    })
}

/// The call that runs is to wait until `ready`, which is asked when nothing is borrowed.
pub fn wait_for(key: String, ready: impl Fn() -> bool + 'static) {
    HELD.with(|held| {
        if let Some(later) = held.borrow_mut().as_mut()
            && !later.last
            && !later.forgone.contains(&key)
        {
            let look = move || ready().then(|| Box::new(()) as Answer);
            later.waits.entry(key).or_insert_with(|| Box::new(look));
        }
    });
}

/// As [`need`], for an answer that comes on this thread: `ask` returns what looks for it, again and again while the call
/// waits and not once more after it came. Only for a call that is held.
pub fn look_for<T: Clone + Send + 'static, L: FnMut() -> Option<T> + 'static>(
    key: String,
    ask: impl FnOnce() -> L,
) -> Option<T> {
    let known = HELD.with(|held| {
        let held = held.borrow();
        let later = held.as_ref()?;
        if let Some(answer) = later.answers.get(&key) {
            return Some(answer.downcast_ref::<T>().cloned());
        }
        (later.last || later.forgone.contains(&key) || later.waits.contains_key(&key))
            .then_some(None)
    });
    if let Some(known) = known {
        return known;
    }
    let mut look = ask();
    let here = look();
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        let later = held.as_mut()?;
        if let Some(answer) = &here {
            later.answers.insert(key, Box::new(answer.clone()));
        } else {
            let look = move || look().map(|answer| Box::new(answer) as Answer);
            later.waits.insert(key, Box::new(look));
        }
        here
    })
}

/// Whether a call runs that keeps its answers.
pub fn is_held() -> bool {
    HELD.with(|held| held.borrow().is_some())
}

/// The call that runs does something now that cannot be taken back: from here on nothing holds it.
pub fn go_through() {
    HELD.with(|held| *held.borrow_mut() = None);
}

/// The call that runs is done and what it changed stays: whatever it asks for from here on, it does not run again.
pub fn settle() {
    HELD.with(|held| {
        if let Some(later) = held.borrow_mut().as_mut() {
            later.last = true;
        }
    });
}

/// Whether a call runs that can wait.
pub fn can_wait() -> bool {
    HELD.with(|held| held.borrow().as_ref().is_some_and(|later| !later.last))
}

/// Whether the call that runs lacks something: what it did is taken back.
pub fn lacks() -> bool {
    HELD.with(|held| held.borrow().as_ref().is_some_and(Later::lacks))
}

impl Later {
    #[must_use]
    pub fn lacks(&self) -> bool {
        !self.asked.is_empty() || !self.waits.is_empty()
    }

    /// Starts the work that was asked for, each on a thread of its own; `wake` is told of every end.
    pub fn start(&mut self, wake: impl Fn() + Clone + Send + 'static) {
        for (key, work) in self.asked.drain() {
            let (sender, wake, name) = (self.sender.clone(), wake.clone(), key.clone());
            let started = std::thread::Builder::new()
                .name("pairdraw-later".to_owned())
                .spawn(move || {
                    let _ = sender.send((key, work()));
                    wake();
                });
            if started.is_ok() {
                self.running.insert(name);
            } else {
                self.forgone.insert(name);
            }
        }
    }

    /// Whether everything is here. Asks nothing that is known already.
    pub fn is_ready(&mut self) -> bool {
        for (key, answer) in self.receiver.try_iter() {
            self.running.remove(&key);
            self.answers.insert(key, answer);
        }
        let mut found = Vec::new();
        self.waits.retain(|key, look| match look() {
            Some(answer) => {
                found.push((key.clone(), answer));
                false
            }
            None => true,
        });
        self.answers.extend(found);
        self.running.is_empty() && self.waits.is_empty()
    }

    /// Whether the call waits for what is named `key`.
    #[must_use]
    pub fn is_running(&self, key: &str) -> bool {
        self.running.contains(key) || self.waits.contains_key(key)
    }

    /// What the call waits for now took too long: it goes on without it, and may wait for something else.
    pub fn give_up(&mut self) {
        self.forgone.extend(self.running.drain());
        self.forgone.extend(self.waits.drain().map(|(key, _)| key));
    }

    /// The call runs once more and takes what is here.
    pub fn run_last(&mut self) {
        self.last = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_done_at_once_when_nobody_can_wait() {
        assert_eq!(need("a".to_owned(), || 1), Some(1));
        assert!(!lacks());
    }

    #[test]
    fn a_call_lacks_what_is_made_on_another_thread_and_has_it_the_next_time() {
        let here = std::thread::current().id();
        let work = move || std::thread::current().id() != here;
        let held = hold(Later::default());
        assert_eq!(need("a".to_owned(), work), None);
        assert!(lacks());
        let mut later = held.end();
        assert!(!lacks());
        let (sender, woken) = channel();
        later.start(move || {
            let _ = sender.send(());
        });
        woken.recv().expect("woken");
        assert!(later.is_ready());
        let held = hold(later);
        assert_eq!(need("a".to_owned(), work), Some(true));
        assert!(!held.end().lacks());
    }

    #[test]
    fn a_call_looks_for_what_comes_on_its_own_thread() {
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let ask = || {
            asked.set(asked.get() + 1);
            let mut looks = 0;
            move || {
                looks += 1;
                (looks == 3).then_some(looks)
            }
        };
        let held = hold(Later::default());
        assert_eq!(look_for("page".to_owned(), ask), None);
        let mut later = held.end();
        assert!(later.lacks() && !later.is_ready() && later.is_ready());
        let held = hold(later);
        assert_eq!(look_for("page".to_owned(), ask), Some(3));
        assert!(!held.end().lacks());
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn a_call_that_is_done_waits_for_nothing_more() {
        let held = hold(Later::default());
        settle();
        wait_for("font".to_owned(), || false);
        assert_eq!(need("a".to_owned(), || 1), None);
        assert!(!lacks() && !can_wait());
        assert!(!held.end().lacks());
    }

    #[test]
    fn a_call_does_without_what_it_gave_up() {
        let held = hold(Later::default());
        wait_for("font".to_owned(), || false);
        let mut later = held.end();
        assert!(later.lacks() && !later.is_ready());
        later.give_up();
        let held = hold(later);
        wait_for("font".to_owned(), || false);
        assert!(!lacks());
        assert_eq!(need("a".to_owned(), || 1), None);
        assert!(lacks(), "it may wait for something else");
        let mut later = held.end();
        later.asked.clear();
        later.run_last();
        let held = hold(later);
        assert_eq!(need("a".to_owned(), || 1), None);
        assert!(!held.end().lacks());
    }
}
