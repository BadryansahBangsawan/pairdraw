//! A row that changes leaves what is drawn of the other rows alone.

use std::cell::RefCell;
use std::rc::Rc;

use pairdraw_desktop::list_rows::ListRows;
use slint::{Model as _, ModelRc};

slint::slint! {
    #[edition = "1.19"]
    export component Rows inherits Window {
        in property <[string]> names;
        // Tells which row is read, and gives its name back.
        pure callback read(int, string) -> string;
        out property <string> first: root.read(0, root.names[0]);
        out property <string> second: root.read(1, root.names[1]);
        out property <int> count: root.names.length;
        out property <string> repeated;
        for name in root.names: Rectangle { init => { root.repeated += name; } }
    }
}

#[test]
fn a_changed_row_leaves_the_others_alone() {
    i_slint_backend_testing::init_no_event_loop();
    let list = Rows::new().unwrap();
    let read = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&read);
    list.on_read(move |row, name| {
        seen.borrow_mut().push(row);
        name
    });
    let names = ["a", "b", "c"].map(slint::SharedString::from).to_vec();
    let rows = ModelRc::new(ListRows::from(names));
    list.set_names(rows.clone());
    assert_eq!([list.get_first(), list.get_second()], ["a", "b"]);
    assert_eq!(list.get_count(), 3);
    read.borrow_mut().clear();

    rows.set_row_data(1, "changed".into());
    assert_eq!([list.get_first(), list.get_second()], ["a", "changed"]);
    assert_eq!(*read.borrow(), [1], "only the changed row is read again");
    assert_eq!(rows.row_data(1).as_deref(), Some("changed"));

    rows.set_row_data(9, "nowhere".into());
    assert_eq!(rows.row_count(), 3);
}
