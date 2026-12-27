//! The ids of `createImportedGraph` (`materialize.ts`): the document record's GUID for the root,
//! counter ids `0:N` that skip every GUID the archive's records keep, and the production
//! allocator's `<session>:<counter>` for anything created after the graph is built.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use scene_graph::scene::{Graph, IdGen, Sink};

/// The id session the parity runs mint in (`rust/parity/ids/load.mjs`, `reset(2)`).
const GENERATED_SESSION: u32 = 2;

thread_local! {
    static GENERATED: Cell<u64> = const { Cell::new(0) };
}

/// Restarts the production allocator's counter, as a script start does in the TS driver.
pub fn reset_generated_ids() {
    GENERATED.with(|c| c.set(0));
}

/// `generateId()`.
fn generate_id() -> String {
    let next = GENERATED.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    format!("{GENERATED_SESSION}:{next}")
}

/// `mintImportedId`'s state: the next counter and the GUIDs the records keep.
pub struct Mint {
    pub next: usize,
    pub record_ids: HashSet<String>,
}

impl Mint {
    pub fn id(&mut self) -> String {
        loop {
            let id = format!("0:{}", self.next);
            self.next += 1;
            if !self.record_ids.contains(&id) {
                return id;
            }
        }
    }
}

/// The generator `applyImportedStateDuring` takes for imported entities.
pub fn imported_generator(mint: &Rc<RefCell<Mint>>) -> IdGen {
    let mint = Rc::clone(mint);
    Rc::new(RefCell::new(move |_: &Graph| mint.borrow_mut().id()))
}

/// `createImportedGraph(rootId, recordIds)`: the root takes `root_id` when there is one, the
/// first page an imported id, every later entity the production allocator's. Its journal takes the
/// events of the graph while `opened` says so: nothing listens to a document that is being opened,
/// and each event holds a copy of its layer.
pub fn imported_graph(
    root_id: Option<String>,
    record_ids: HashSet<String>,
    opened: Rc<Cell<bool>>,
) -> Result<(Graph, Rc<RefCell<Mint>>), String> {
    let mint = Rc::new(RefCell::new(Mint {
        next: 1,
        record_ids,
    }));
    let initializing = Rc::new(Cell::new(true));
    let root = Rc::new(RefCell::new(root_id));
    let generator: IdGen = {
        let mint = Rc::clone(&mint);
        let initializing = Rc::clone(&initializing);
        Rc::new(RefCell::new(move |_: &Graph| {
            if !initializing.get() {
                return generate_id();
            }
            match root.borrow_mut().take() {
                Some(id) => id,
                None => mint.borrow_mut().id(),
            }
        }))
    };
    let journal = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&journal);
    let sink: Sink = Box::new(move |delivery, flags| {
        if opened.get() {
            log.borrow_mut().push((delivery.clone(), flags));
        }
        Ok(())
    });
    let graph = Graph::with_sink(generator, sink, journal)?;
    initializing.set(false);
    Ok((graph, mint))
}
