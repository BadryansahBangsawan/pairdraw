//! The functions the worker calls. It writes a question, `name argument`, and a file's bytes where
//! `take` says, and reads one JSON answer. A trap ends the worker, which the page starts anew.
#![allow(unsafe_code)]

use std::cell::RefCell;

use crate::document::Document;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
    static OPEN: RefCell<Option<Document>> = const { RefCell::new(None) };
}

/// Makes room for `length` bytes and gives their address.
#[unsafe(no_mangle)]
pub extern "C" fn take(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; length];
        input.as_mut_ptr()
    })
}

/// Answers the question in the first `question` bytes of the input about the bytes after it.
/// Gives the answer's length, negative when it is an error's text.
#[unsafe(no_mangle)]
pub extern "C" fn ask(question: usize) -> i32 {
    let input = INPUT.take();
    let (question, bytes) = input.split_at(question.min(input.len()));
    let question = String::from_utf8_lossy(question);
    let (name, argument) = question.split_once(' ').unwrap_or((&question, ""));
    let result = OPEN.with_borrow_mut(|open| crate::answer(open, name, argument, bytes));
    OUTPUT.with_borrow_mut(|out| {
        let sign = if result.is_ok() { 1 } else { -1 };
        *out = result.map_or_else(|error| error, |value| value.to_string());
        sign * i32::try_from(out.len()).unwrap_or(0)
    })
}

/// Where the last answer stands.
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    OUTPUT.with_borrow(|text| text.as_ptr())
}
