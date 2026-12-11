//! `generateId()` of `packages/scene-graph/src/ids.ts` as the parity hook
//! (`rust/parity/ids/hooks.mjs`) makes it: a session and a counter the driver resets before each
//! script, so the reader's own ids (variable modes, collections, variables) are the same in both
//! languages.

use std::cell::Cell;

thread_local! {
    static SESSION: Cell<u64> = const { Cell::new(0) };
    static NEXT: Cell<u64> = const { Cell::new(1) };
    static PROPERTIES: Cell<u64> = const { Cell::new(0) };
}

/// Starts `session` again from local id 1, as the hook's reset does.
pub fn reset(session: u64) {
    SESSION.with(|s| s.set(session));
    NEXT.with(|n| n.set(1));
    PROPERTIES.with(|n| n.set(0));
}

/// `createComponentPropertyId()` under the hook: `prop:` and a counter in 16 hex digits.
pub fn create_component_property_id() -> String {
    let next = PROPERTIES.with(|n| {
        let value = n.get() + 1;
        n.set(value);
        value
    });
    format!("prop:{next:016x}")
}

/// The session [`generate_id`] mints in.
pub fn session() -> u64 {
    SESSION.with(Cell::get)
}

/// `generateId()`: `"<session>:<n>"`.
pub fn generate_id() -> String {
    let session = SESSION.with(Cell::get);
    let next = NEXT.with(|n| {
        let value = n.get();
        n.set(value + 1);
        value
    });
    format!("{session}:{next}")
}
