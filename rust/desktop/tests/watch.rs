//! Integration tests for OS file watching via `notify` 8.2.0 + `notify-debouncer-full` 0.6.0
//! (`FileWatcher` + `DocumentServices::drain_watch_events` + `OutsideWatch`):
//! - atomic replace -> `WatchOutcome::DiskChange`
//! - own write within `RECENT_WRITE_MS` -> ignored
//! - move/rename within folder -> `WatchOutcome::Moved(new_path)`
//! - delete -> `WatchOutcome::Gone`

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use desktop_services::watch::{RECENT_WRITE_MS, WatchOutcome};
use pairdraw_desktop::services::DocumentServices;

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-u5-watch-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn wait_for_outcome(
    services: &mut DocumentServices,
    timeout: Duration,
    predicate: impl Fn(&WatchOutcome) -> bool,
) -> Option<WatchOutcome> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        for outcome in services.drain_watch_events() {
            if predicate(&outcome) {
                return Some(outcome);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

#[test]
fn notify_watcher_detects_atomic_replace_and_skips_own_write() {
    let dir = temp_dir("atomic");
    let target = dir.join("doc.fig");
    std::fs::write(&target, b"initial").expect("write initial");
    let target_str = target.to_string_lossy().into_owned();
    let mut services = DocumentServices::new_for_path(&target_str, 0, true, true);
    // Let OS watcher register before mutating.
    std::thread::sleep(Duration::from_millis(200));

    // Own write within RECENT_WRITE_MS is ignored.
    services.note_write_started();
    let tmp_own = dir.join(".doc.fig.own.tmp");
    std::fs::write(&tmp_own, b"own-save").expect("write own tmp");
    std::fs::rename(&tmp_own, &target).expect("rename own");
    services.note_saved(&target_str, 1);
    let spurious = wait_for_outcome(&mut services, Duration::from_millis(900), |o| {
        !matches!(o, WatchOutcome::None)
    });
    assert!(
        spurious.is_none(),
        "own write must be ignored, got {spurious:?}"
    );

    // Advance past RECENT_WRITE_MS and perform an external atomic replace.
    services.advance_clock(RECENT_WRITE_MS as u64 + 200);
    let tmp_ext = dir.join(".doc.fig.ext.tmp");
    std::fs::write(&tmp_ext, b"external-update").expect("write ext tmp");
    std::fs::rename(&tmp_ext, &target).expect("rename ext");
    let seen = wait_for_outcome(&mut services, Duration::from_secs(5), |o| {
        matches!(o, WatchOutcome::DiskChange)
    });
    assert_eq!(seen, Some(WatchOutcome::DiskChange));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn notify_watcher_detects_move_and_follows_new_path() {
    let dir = temp_dir("move");
    let target = dir.join("doc.fig");
    let moved = dir.join("renamed.fig");
    std::fs::write(&target, b"content").expect("write initial");
    let target_str = target.to_string_lossy().into_owned();
    let mut services = DocumentServices::new_for_path(&target_str, 0, true, true);
    std::thread::sleep(Duration::from_millis(200));
    services.advance_clock(RECENT_WRITE_MS as u64 + 200);

    std::fs::rename(&target, &moved).expect("move file");
    let seen = wait_for_outcome(&mut services, Duration::from_secs(5), |o| {
        matches!(o, WatchOutcome::Moved(_))
    });
    let expected = std::fs::canonicalize(&moved).expect("canonical moved");
    match seen {
        Some(WatchOutcome::Moved(path)) => {
            let actual = std::fs::canonicalize(&path).expect("canonical actual");
            assert_eq!(actual, expected);
        }
        other => panic!("expected Moved, got {other:?}"),
    }
    // Watcher must have followed the moved file: deleting the moved file yields Gone.
    services.advance_clock(RECENT_WRITE_MS as u64 + 200);
    std::fs::remove_file(&moved).expect("delete moved");
    let gone = wait_for_outcome(&mut services, Duration::from_secs(5), |o| {
        matches!(o, WatchOutcome::Gone)
    });
    assert_eq!(gone, Some(WatchOutcome::Gone));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn notify_watcher_detects_delete_as_gone() {
    let dir = temp_dir("delete");
    let target = dir.join("doc.fig");
    std::fs::write(&target, b"content").expect("write initial");
    let target_str = target.to_string_lossy().into_owned();
    let mut services = DocumentServices::new_for_path(&target_str, 0, true, true);
    std::thread::sleep(Duration::from_millis(200));
    services.advance_clock(RECENT_WRITE_MS as u64 + 200);

    std::fs::remove_file(&target).expect("delete file");
    let seen = wait_for_outcome(&mut services, Duration::from_secs(5), |o| {
        matches!(o, WatchOutcome::Gone)
    });
    assert_eq!(seen, Some(WatchOutcome::Gone));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_change_made_while_the_file_was_read_counts() {
    let dir = temp_dir("read");
    let target = dir.join("doc.fig");
    let target_str = target.to_string_lossy().into_owned();
    std::fs::write(&target, b"read").expect("write");
    let before = desktop_services::watch::read_file_fingerprint(&target);
    std::fs::write(&target, b"written meanwhile").expect("write");
    let mut services = DocumentServices::new_for_read(&target_str, before, 0, true, true);
    assert!(services.disk_differs(&target_str), "a save asks");
    assert_eq!(
        services.drain_watch_events().first(),
        Some(&WatchOutcome::DiskChange)
    );

    let before = desktop_services::watch::read_file_fingerprint(&target);
    let mut services = DocumentServices::new_for_read(&target_str, before, 0, true, true);
    assert!(!services.disk_differs(&target_str));
    assert_eq!(services.drain_watch_events(), Vec::new());

    let _ = std::fs::remove_dir_all(&dir);
}
