//! F15 crash-recovery integration test (child-process SIGKILL + relaunch).
//!
//! The flow YAML schema (`rust/parity/flows/ts/schema.ts`, `deny_unknown_fields`) has no
//! kill/relaunch step, so F15 is proven here by spawning a real child process, drawing a shape,
//! letting `RecoveryMachine` persist the snapshot via `FileRecoveryStore`, sending `SIGKILL`,
//! then launching a fresh child process that detects and restores the draft on startup.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use pairdraw_desktop::services::RecoveryStoreHandle;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_app, headless_shell, open_headless_session};
use ui_theme::theme::AppTheme;

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-f15-recovery-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run_child_writer(recovery_dir: PathBuf) {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(recovery_dir);
    shell.borrow_mut().dispatch("new");
    let app = headless_app().expect("active app");
    app.borrow_mut()
        .add_rectangle(120.0, 90.0, 240.0, 140.0)
        .expect("draw rectangle");
    // Advance past the 3 s recovery debounce so FileRecoveryStore commits .fig + .json.
    shell.borrow_mut().advance_services_clock(3500);
    println!("RECOVERY_READY");
    // Flush stdout so the parent receives readiness before killing us.
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    // Stay alive until SIGKILL arrives.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}

fn run_child_relauncher(recovery_dir: PathBuf) {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(recovery_dir);
    shell.borrow_mut().check_startup_recovery();
    assert!(
        shell.borrow().recovery_dialog_open(),
        "relaunch must offer the crashed session's recovery snapshot"
    );
    let snapshot_id = {
        let s = shell.borrow();
        assert_eq!(s.services_ui.recovery_snapshots.len(), 1);
        s.services_ui.recovery_snapshots[0].id.clone()
    };
    shell.borrow_mut().recovery_restore(&snapshot_id);
    assert!(
        !shell.borrow().recovery_dialog_open(),
        "recovery dialog closes after restoring the only snapshot"
    );
    let app = headless_app().expect("restored document must be open");
    let (node_count, unsaved) = {
        let a = app.borrow();
        let page = &a.page_id;
        let children = a
            .document
            .graph()
            .node(page)
            .and_then(|n| n.child_ids.value())
            .map_or(0, Vec::len);
        (children, a.has_unsaved_changes())
    };
    assert_eq!(
        node_count, 1,
        "restored document must contain the drawn rectangle"
    );
    assert!(unsaved, "restored document must be marked unsaved");
    // The document has no file yet, so the copy stays until a draft or a file holds it.
    let kept: Vec<String> = shell
        .borrow()
        .workspace
        .borrow_mut()
        .recovery_store
        .list_all()
        .into_iter()
        .map(|copy| copy.id)
        .collect();
    assert_eq!(kept, [snapshot_id], "the restored document's only copy");
    println!("RECOVERY_RESTORED_OK");
}

#[test]
fn f15_kill_and_relaunch_offers_and_restores_recovery_snapshot() {
    if let Ok(role) = std::env::var("PAIRDRAW_RECOVERY_TEST_ROLE") {
        let dir = PathBuf::from(
            std::env::var("PAIRDRAW_RECOVERY_TEST_DIR").expect("PAIRDRAW_RECOVERY_TEST_DIR"),
        );
        match role.as_str() {
            "write" => run_child_writer(dir),
            "relaunch" => run_child_relauncher(dir),
            other => panic!("unknown role {other}"),
        }
        // As the app ends: Home may still be reading files.
        pairdraw_desktop::end::end_process(0);
    }

    let recovery_dir = temp_dir("sigkill");
    let exe = std::env::current_exe().expect("current test executable");

    let mut writer = Command::new(&exe)
        .arg("--exact")
        .arg("f15_kill_and_relaunch_offers_and_restores_recovery_snapshot")
        .arg("--nocapture")
        .env("PAIRDRAW_RECOVERY_TEST_ROLE", "write")
        .env("PAIRDRAW_RECOVERY_TEST_DIR", &recovery_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn writer child");

    let stdout = writer.stdout.take().expect("writer stdout");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut ready = false;
    while reader.read_line(&mut line).expect("read writer line") > 0 {
        if line.contains("RECOVERY_READY") {
            ready = true;
            break;
        }
        line.clear();
    }
    assert!(ready, "writer child never reported RECOVERY_READY");

    // Verify recovery files actually exist on disk before SIGKILL.
    let files: Vec<String> = std::fs::read_dir(&recovery_dir)
        .expect("read recovery dir")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().any(|name| name.ends_with(".fig"))
            && files.iter().any(|name| name.ends_with(".json")),
        "expected .fig and .json recovery files, got {files:?}"
    );

    // Simulate a hard crash (SIGKILL on Unix).
    writer.kill().expect("kill writer child");
    let status = writer.wait().expect("wait writer child");
    assert!(!status.success(), "killed child must not exit cleanly");

    // Relaunch a fresh process against the same recovery directory.
    let relaunch = Command::new(&exe)
        .arg("--exact")
        .arg("f15_kill_and_relaunch_offers_and_restores_recovery_snapshot")
        .arg("--nocapture")
        .env("PAIRDRAW_RECOVERY_TEST_ROLE", "relaunch")
        .env("PAIRDRAW_RECOVERY_TEST_DIR", &recovery_dir)
        .output()
        .expect("run relaunch child");
    let stdout_text = String::from_utf8_lossy(&relaunch.stdout);
    let stderr_text = String::from_utf8_lossy(&relaunch.stderr);
    assert!(
        relaunch.status.success() && stdout_text.contains("RECOVERY_RESTORED_OK"),
        "relaunch child failed (status {}):\nstdout:\n{stdout_text}\nstderr:\n{stderr_text}",
        relaunch.status
    );

    let _ = std::fs::remove_dir_all(&recovery_dir);
}
