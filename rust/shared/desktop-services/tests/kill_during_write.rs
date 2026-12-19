//! persistence.md §5 "Atomic replace" and "Recovery survives a crash": a child process saves in a
//! loop; the parent SIGKILLs it at varying offsets and the target (or recovery entry) must hold a
//! whole old or new state, never a partial one.

#![cfg(unix)]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use desktop_services::atomic_write::write_document_bytes_with_roots;
use desktop_services::recovery::{FileRecoveryStore, RecoverySnapshotInput, RecoveryStore};
use desktop_services::scope::WriteRoots;

const ORIGINAL: &[u8] = b"ORIGINAL-DOCUMENT";
const PAYLOAD_SIZE: usize = 1024 * 1024;

fn payload(seed: u8) -> Vec<u8> {
    (0..PAYLOAD_SIZE)
        .map(|index| ((index % 251) as u8) ^ seed)
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("pairdraw-kill-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("scratch dir");
    path
}

fn spawn_child(mode: &str, path: &PathBuf, home: &PathBuf) -> Child {
    let exe = env::current_exe().expect("test binary");
    Command::new(exe)
        .arg("--exact")
        .arg("kill_child")
        .arg("--nocapture")
        .env("PAIRDRAW_KILL_MODE", mode)
        .env("PAIRDRAW_KILL_PATH", path)
        .env("PAIRDRAW_KILL_HOME", home)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("child process")
}

/// Child mode: writes alternating full payloads until the parent kills it.
#[test]
fn kill_child() {
    let Ok(mode) = env::var("PAIRDRAW_KILL_MODE") else {
        return;
    };
    let path = PathBuf::from(env::var("PAIRDRAW_KILL_PATH").unwrap_or_default());
    let home = PathBuf::from(env::var("PAIRDRAW_KILL_HOME").unwrap_or_default());
    let roots = WriteRoots::for_home(&home);
    let a = payload(1);
    let b = payload(2);
    let mut flip = false;
    loop {
        flip = !flip;
        let bytes = if flip { &b } else { &a };
        if mode == "save" {
            let _ = write_document_bytes_with_roots(&path, bytes, &roots);
        } else {
            let mut store = FileRecoveryStore::new(roots.clone());
            let _ = store.write(RecoverySnapshotInput {
                id: "crash".into(),
                document_name: "Crash".into(),
                fig_bytes: bytes.clone(),
                source: None,
            });
        }
    }
}

#[test]
fn a_killed_save_leaves_the_old_or_the_new_document_never_a_partial() {
    let home = scratch("save");
    let roots = WriteRoots::for_home(&home);
    let path = home.join("design.fig");
    let a = payload(1);
    let b = payload(2);
    write_document_bytes_with_roots(&path, ORIGINAL, &roots).expect("initial write");

    let mut previous = fs::read(&path).expect("target readable");
    for round in 0..6u64 {
        let mut child = spawn_child("save", &path, &home);
        // Wait until a child write landed (so it is running), then kill it during the next one.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut changed = false;
        while std::time::Instant::now() < deadline && !changed {
            let current = fs::read(&path).expect("target readable");
            changed = current != previous;
            if !changed {
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(changed, "round {round}: child landed no write");
        thread::sleep(Duration::from_millis(round % 4));
        let _ = child.kill();
        let _ = child.wait();
        let bytes = fs::read(&path).expect("target readable");
        let is_old = bytes == ORIGINAL;
        let is_a = bytes == a;
        let is_b = bytes == b;
        assert!(
            is_old || is_a || is_b,
            "round {round}: target was partial ({} bytes)",
            bytes.len()
        );
        assert!(!bytes.is_empty());
        previous = bytes;
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_killed_recovery_write_leaves_a_readable_entry() {
    let home = scratch("recovery");
    let roots = WriteRoots::for_home(&home);
    let path = home.join("design.fig");
    let a = payload(1);
    let b = payload(2);

    let recovery_dir = desktop_services::scope::app_data_dir(&roots).join("recovery");
    let mut saw_entry = false;
    for round in 0..6u64 {
        let mut child = spawn_child("recovery", &path, &home);
        // Wait for the child to finish at least one write, then kill it during a later one.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut has_meta = false;
        while std::time::Instant::now() < deadline && !has_meta {
            has_meta = fs::read_dir(&recovery_dir).is_ok_and(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
            });
            if !has_meta {
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(has_meta, "round {round}: child wrote no recovery entry");
        thread::sleep(Duration::from_millis(round % 4));
        let _ = child.kill();
        let _ = child.wait();
        let mut store = FileRecoveryStore::new(roots.clone());
        let listed = store.list().expect("list after kill");
        assert!(listed.len() <= 1, "round {round}: {listed:?}");
        if let Some(meta) = listed.first() {
            saw_entry = true;
            assert_eq!(meta.id, "crash");
            let snapshot = store
                .read("crash")
                .expect("read after kill")
                .expect("listed copy reads");
            assert!(
                snapshot.fig_bytes == a || snapshot.fig_bytes == b,
                "round {round}: recovery bytes partial ({} bytes)",
                snapshot.fig_bytes.len()
            );
        }
    }
    assert!(saw_entry, "no recovery write landed before the kill");
    let _ = fs::remove_dir_all(&home);
}
