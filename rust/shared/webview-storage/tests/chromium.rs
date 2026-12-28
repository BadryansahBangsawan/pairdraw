//! Profiles a real Chromium wrote (`chromium/make-profiles.mjs`), against what its page read back.

#[path = "chromium/repr.rs"]
mod repr;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use repr::{quote, repr};
use webview_storage::{Bytes, Engine, ReadError, Value, local_storage, records};

const ORIGIN: &str = "http://tauri.localhost";
const LEVELDB: &str = "IndexedDB/http_tauri.localhost_0.indexeddb.leveldb";

const STORES: [(&str, &str); 9] = [
    ("pairdraw-cloud-local", "fig"),
    ("pairdraw-cloud-local", "meta"),
    ("pairdraw-cloud-local", "thumb"),
    ("pairdraw-gone", "probe"),
    ("pairdraw-libraries", "latest"),
    ("pairdraw-libraries", "revisions"),
    ("pairdraw-recovery", "fig"),
    ("pairdraw-recovery", "meta"),
    ("pairdraw-shapes", "values"),
];

fn profile(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/chromium")
        .join(name)
}

/// Everything the profile holds, as the page that wrote it says it.
fn dump(root: &Path) -> Result<String, ReadError> {
    let mut lines = Vec::new();
    for (key, value) in local_storage(Engine::Chromium, root, ORIGIN)? {
        lines.push(format!("localStorage {} = {}", quote(&key), quote(&value)));
    }
    for (database, store) in STORES {
        let Some(records) = records(Engine::Chromium, root, ORIGIN, database, store)? else {
            continue;
        };
        lines.push(format!("store {} {}", quote(database), quote(store)));
        for record in records {
            lines.push(format!(
                "record {} {} {} = {}",
                quote(database),
                quote(store),
                repr(&record.key),
                repr(&record.value?)
            ));
        }
    }
    lines.sort();
    Ok(lines.join("\n") + "\n")
}

fn assert_expected(root: &Path) {
    let expected = fs::read_to_string(root.join("expected.txt")).unwrap();
    let read = dump(root).unwrap();
    let lines = |text: &str| text.lines().map(str::to_owned).collect::<BTreeSet<_>>();
    let (expected, read) = (lines(&expected), lines(&read));
    let missing: Vec<_> = expected.difference(&read).collect();
    let extra: Vec<_> = read.difference(&expected).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing {missing:#?}\nextra {extra:#?}"
    );
}

#[test]
fn a_profile_that_was_closed_and_compacted() {
    assert_expected(&profile("closed"));
}

#[test]
fn a_profile_whose_newest_data_is_in_the_log_only() {
    assert_expected(&profile("killed"));
}

#[test]
fn a_transaction_that_was_not_finished_did_not_happen() {
    assert_expected(&profile("undone"));
}

/// `make-profiles.mjs <folder> --large`, which is too large for the repository.
#[test]
#[ignore = "needs a folder of profiles in WEBVIEW_PROFILES"]
fn other_profiles() {
    for entry in fs::read_dir(env::var_os("WEBVIEW_PROFILES").unwrap()).unwrap() {
        let root = entry.unwrap().path();
        println!("{}", root.display());
        assert_expected(&root);
    }
}

/// A copy of a profile in a folder of its own, removed afterwards.
struct Copy(PathBuf);

impl Copy {
    fn of(name: &str, purpose: &str) -> Self {
        let folder =
            env::temp_dir().join(format!("webview-storage-{}-{purpose}", std::process::id()));
        copy(&profile(name), &folder).unwrap();
        Self(folder)
    }

    fn files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut folders = vec![self.0.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with("expected.txt") {
                    files.push(path);
                }
            }
        }
        files.sort();
        files
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let (from, to) = (entry.as_ref().unwrap().path(), to.join(entry?.file_name()));
        if from.is_dir() {
            copy(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

#[test]
fn a_profile_without_storage_holds_nothing() {
    let root = profile("nowhere");
    assert_eq!(
        local_storage(Engine::Chromium, &root, ORIGIN),
        Ok(Vec::new())
    );
    let read = |root: &Path, origin, database, store| {
        records(Engine::Chromium, root, origin, database, store).unwrap()
    };
    assert_eq!(read(&root, ORIGIN, "pairdraw-recovery", "meta"), None);
    let root = profile("closed");
    assert_eq!(
        read(
            &root,
            "https://tauri.localhost",
            "pairdraw-recovery",
            "meta"
        ),
        None
    );
    assert_eq!(read(&root, ORIGIN, "pairdraw-recover", "meta"), None);
    assert_eq!(read(&root, ORIGIN, "pairdraw-recovery", "met"), None);
    // Removed, with its data still in the files.
    assert_eq!(read(&root, ORIGIN, "pairdraw-gone", "probe"), None);
}

#[test]
fn an_origin_cannot_name_a_folder_elsewhere() {
    for origin in [
        "http://../..",
        "http://a/b",
        "http://a\\b",
        "file://",
        "tauri",
        "http://",
    ] {
        assert!(records(Engine::Chromium, &profile("closed"), origin, "a", "b").is_err());
    }
}

/// Chromium can keep the data in SQLite instead, which must not look like a profile without data.
#[test]
fn the_sqlite_stores_are_named() {
    let copy = Copy::of("closed", "sqlite");
    fs::write(copy.0.join("LocalStorage"), "SQLite format 3").unwrap();
    let error = local_storage(Engine::Chromium, &copy.0, ORIGIN).unwrap_err();
    assert!(error.0.contains("SQLite"), "{error}");

    let read = || {
        records(
            Engine::Chromium,
            &copy.0,
            ORIGIN,
            "pairdraw-recovery",
            "meta",
        )
    };
    let folder = copy.0.join("IndexedDB/http_tauri.localhost_0");
    fs::create_dir(&folder).unwrap();
    fs::write(
        folder.join("CVNDPPOBH3ME7IDZN2YFET6Z5HHGCQWDANCFSBMJDJPPG4UMGIWQ"),
        "",
    )
    .unwrap();
    // LevelDB is in charge where it exists.
    assert!(read().unwrap().is_some());
    fs::remove_dir_all(copy.0.join(LEVELDB)).unwrap();
    assert!(read().unwrap_err().0.contains("SQLite"));
}

/// Large binary values stay on the disk until someone asks for them.
#[test]
fn a_blob_is_given_as_its_file() {
    let root = profile("killed");
    let found = records(Engine::Chromium, &root, ORIGIN, "pairdraw-recovery", "fig");
    let value = found.unwrap().unwrap().remove(0).value.unwrap();
    let Value::Bytes(Bytes::File { path, length }) = value else {
        panic!("{value:?}");
    };
    assert_eq!((fs::metadata(path).unwrap().len(), length), (4000, 4000));
}

/// One lost blob costs the record it belongs to, and no other.
#[test]
fn a_missing_blob_is_an_error_of_its_record() {
    let copy = Copy::of("killed", "missing-blob");
    fs::remove_dir_all(
        copy.0
            .join("IndexedDB/http_tauri.localhost_0.indexeddb.blob/1"),
    )
    .unwrap();
    let found = records(
        Engine::Chromium,
        &copy.0,
        ORIGIN,
        "pairdraw-cloud-local",
        "fig",
    );
    let read: Vec<_> = found
        .unwrap()
        .unwrap()
        .iter()
        .map(|record| record.value.is_ok())
        .collect();
    // `a` and `deleted` are blobs, `b` and `c` are bytes in the record.
    assert_eq!(read, [false, true, true, false]);
}

#[test]
fn reading_changes_nothing() {
    let copy = Copy::of("undone", "unchanged");
    let state = |copy: &Copy| -> Vec<_> {
        let files = copy.files();
        files
            .into_iter()
            .map(|path| {
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                (fs::read(&path).unwrap(), modified, path)
            })
            .collect()
    };
    let before = state(&copy);
    assert_expected(&copy.0);
    assert!(before == state(&copy));
}

#[test]
fn a_missing_table_or_manifest_is_an_error() {
    let copy = Copy::of("closed", "missing-table");
    for file in copy.files() {
        let name = file.file_name().unwrap().to_string_lossy();
        if file.starts_with(copy.0.join(LEVELDB)) && !name.ends_with(".log") {
            let content = fs::read(&file).unwrap();
            fs::remove_file(&file).unwrap();
            assert!(dump(&copy.0).is_err(), "{name}");
            fs::write(&file, content).unwrap();
        }
    }
    assert_expected(&copy.0);
}

/// Every file cut at some places and with single bits flipped at others. Whatever comes of it must
/// be the truth, less of it (a log that ends early is one the app did not finish), or an error.
#[test]
fn damaged_files_never_give_a_wrong_answer() {
    for name in ["closed", "killed"] {
        let copy = Copy::of(name, &format!("damaged-{name}"));
        let truth = fs::read_to_string(copy.0.join("expected.txt")).unwrap();
        for file in copy.files() {
            let blob = file.to_string_lossy().contains(".indexeddb.blob");
            let log = file.extension().is_some_and(|extension| extension == "log");
            let content = fs::read(&file).unwrap();
            let step = (content.len() / 4).max(1);
            for at in (0..content.len()).step_by(step) {
                fs::write(&file, &content[..at]).unwrap();
                let read = dump(&copy.0);
                // The end of a log is where the app stopped, and an older state is what it holds.
                assert!(log || read.is_err(), "{} cut at {at}", file.display());

                let mut flipped = content.clone();
                flipped[at] ^= 1 << (at % 8);
                fs::write(&file, flipped).unwrap();
                match dump(&copy.0) {
                    // Chromium keeps no checksum of a blob.
                    Ok(_) if blob => {}
                    Ok(read) if log => {
                        // Only a length that reaches past the end looks like an unfinished record.
                        assert!(read.lines().count() <= truth.lines().count());
                    }
                    Ok(read) => assert!(read == truth, "{} flipped at {at}", file.display()),
                    Err(_) => {}
                }
            }
            fs::write(&file, content).unwrap();
        }
    }
}
