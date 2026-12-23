use std::fs;
use std::path::Path;

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repository root")
}

fn call_count(source: &str) -> usize {
    source.matches("use_random_uuids").count()
}

#[test]
fn every_shipped_entry_point_installs_random_uuids() {
    let root = repo_root();
    for relative in ["rust/app/src/main.rs", "rust/mcp/stdio/src/main.rs"] {
        let source = fs::read_to_string(root.join(relative)).expect(relative);
        assert_eq!(
            call_count(&source),
            1,
            "{relative} calls use_random_uuids once"
        );
        let main = source.find("fn main").expect("main");
        let call = source.find("use_random_uuids").expect("call");
        assert!(call > main, "{relative} installs random UUIDs in main");
    }
    let desktop = fs::read_to_string(root.join("rust/desktop/src/main.rs")).expect("desktop main");
    assert_eq!(
        call_count(&desktop),
        1,
        "desktop main calls use_random_uuids once"
    );
    let gui = desktop.find("fn run_gui").expect("run_gui");
    let call = desktop.find("use_random_uuids").expect("call");
    assert!(call > gui, "desktop installs random UUIDs in run_gui");
}
