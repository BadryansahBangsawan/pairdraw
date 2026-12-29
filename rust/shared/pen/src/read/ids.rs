//! `generateId()` of `packages/scene-graph/src/ids.ts`. A program draws the session once for each
//! thread; the parity hook (`rust/parity/ids/hooks.mjs`) and its Rust drivers set it, and reset
//! the counter before each script, so the reader's own ids (variable modes, collections,
//! variables) are the same in both languages.

use std::cell::Cell;

use scene_graph::scene::uuid::{component_property_id, random_uuid_bytes};

/// Sessions 0 and 1 are those of a FIG document's own records, and Figma reads a session as a
/// signed 32-bit integer.
const FIRST_RANDOM_SESSION: u64 = 2;
const MAX_SESSION: u64 = 0x7fff_ffff;

thread_local! {
    /// 0 until one is set or drawn.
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

/// `createComponentPropertyId()`.
pub fn create_component_property_id() -> String {
    let count = PROPERTIES.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    component_property_id(count)
}

/// The session [`generate_id`] mints in. A program that has a random source never mints in one
/// that another program, or another run of it, would mint in too.
pub fn session() -> u64 {
    let session = SESSION.with(Cell::get);
    if session != 0 {
        return session;
    }
    let Some(&[a, b, c, d, ..]) = random_uuid_bytes().as_ref().map(<[u8; 16]>::as_slice) else {
        return session;
    };
    let drawn = u64::from(u32::from_be_bytes([a, b, c, d]));
    let session = FIRST_RANDOM_SESSION + drawn % (MAX_SESSION - FIRST_RANDOM_SESSION + 1);
    reset(session);
    session
}

/// `generateId()`: `"<session>:<n>"`.
pub fn generate_id() -> String {
    let session = session();
    let next = NEXT.with(|n| {
        let value = n.get();
        n.set(value + 1);
        value
    });
    format!("{session}:{next}")
}
