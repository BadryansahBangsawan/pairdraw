//! The rows of a list on the screen. `VecModel` keeps one mark for all rows that bindings read by their index
//! (`layers[i]`, as the layer tree does): when one row changes, each binding on another row runs again, and what it
//! draws is made anew. These rows keep a mark for each of those on the screen.

use std::cell::RefCell;

use slint::{Model, ModelNotify, ModelPeer, ModelTracker};

/// More rows than a list shows at a time, so that no two of them share a mark.
const MARKS: usize = 128;

pub struct ListRows<T> {
    rows: RefCell<Vec<T>>,
    /// Tells the repeaters.
    list: ModelNotify,
    /// Tell the bindings on row `i`, `i + MARKS`, …
    marks: [ModelNotify; MARKS],
}

impl<T> From<Vec<T>> for ListRows<T> {
    fn from(rows: Vec<T>) -> Self {
        Self {
            rows: RefCell::new(rows),
            list: ModelNotify::default(),
            marks: std::array::from_fn(|_| ModelNotify::default()),
        }
    }
}

impl<T: Clone + 'static> Model for ListRows<T> {
    type Data = T;

    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn row_data(&self, row: usize) -> Option<T> {
        self.rows.borrow().get(row).cloned()
    }

    fn set_row_data(&self, row: usize, data: T) {
        match self.rows.borrow_mut().get_mut(row) {
            Some(held) => *held = data,
            None => return,
        }
        self.list.row_changed(row);
        self.marks[row % MARKS].row_changed(row);
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl<T> ModelTracker for ListRows<T> {
    fn attach_peer(&self, peer: ModelPeer) {
        self.list.attach_peer(peer);
    }

    fn track_row_count_changes(&self) {
        self.list.track_row_count_changes();
    }

    fn track_row_data_changes(&self, row: usize) {
        self.marks[row % MARKS].track_row_data_changes(row);
    }
}
