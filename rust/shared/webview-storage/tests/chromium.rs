//! Profiles a real Chromium wrote (`chromium/make-profiles.mjs`), against what its page read back.

#[path = "chromium/repr.rs"]
mod repr;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use repr::{quote, repr};
use rusqlite::Connection;
use tempfile::TempDir;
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

/// A profile with SQLite databases, unpacked.
fn sqlite(name: &str) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let packed = fs::File::open(profile(&format!("{name}.tar.gz"))).unwrap();
    tar::Archive::new(flate2::read::GzDecoder::new(packed))
        .unpack(folder.path())
        .unwrap();
    folder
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

/// `make-profiles.mjs <folder> large sqlite-large sqlite-closed`, too large for the repository.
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
        files(&self.0)
    }
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_owned()];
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
    let state = |root: &Path| -> Vec<_> {
        let files = files(root);
        files
            .into_iter()
            .map(|path| {
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                (fs::read(&path).unwrap(), modified, path)
            })
            .collect()
    };
    let copy = Copy::of("undone", "unchanged");
    let folder = sqlite("sqlite-killed");
    for root in [copy.0.clone(), folder.path().join("sqlite-killed")] {
        let before = state(&root);
        assert_expected(&root);
        assert!(before == state(&root));
    }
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

#[test]
fn sqlite_databases_whose_newest_data_is_in_the_log_only() {
    let folder = sqlite("sqlite-killed");
    let root = folder.path().join("sqlite-killed");
    let logs = files(&root).into_iter();
    let logs = logs.filter(|file| file.to_string_lossy().ends_with("-wal"));
    assert_eq!(logs.count(), 5);
    assert_expected(&root);
}

/// The blobs LevelDB had beside it stay files, large values among them.
#[test]
fn data_that_chromium_moved_from_leveldb_to_sqlite() {
    let folder = sqlite("sqlite-moved");
    let root = folder.path().join("sqlite-moved");
    assert!(!root.join(LEVELDB).exists());
    assert_expected(&root);
    let found = records(Engine::Chromium, &root, ORIGIN, "pairdraw-recovery", "fig");
    let value = found.unwrap().unwrap().remove(0).value.unwrap();
    assert!(
        matches!(&value, Value::Bytes(Bytes::File { path, length: 4000 }) if path.starts_with(&root)),
        "{value:?}"
    );
}

/// Chromium itself was asked which of the two it reads: `localStorage` of SQLite, and IndexedDB of
/// LevelDB.
#[test]
fn where_both_are_the_one_chromium_uses_counts() {
    let folder = sqlite("both");
    let root = folder.path().join("both");
    let databases = root.join("IndexedDB/http_tauri.localhost_0");
    assert!(root.join(LEVELDB).exists() && databases.join(RECOVERY).exists());
    assert!(
        root.join("Local Storage/leveldb/CURRENT").exists() && root.join("LocalStorage").exists()
    );
    assert_expected(&root);

    // LevelDB is removed when everything is moved.
    fs::remove_dir_all(root.join(LEVELDB)).unwrap();
    let read = dump(&root).unwrap();
    assert!(read.contains(r#""documentName": "SQLite""#), "{read}");
    // A file under this name is still being filled.
    fs::rename(
        root.join("LocalStorage"),
        root.join("LocalStorage.Migrating"),
    )
    .unwrap();
    let read = dump(&root).unwrap();
    assert!(
        read.contains(r#"localStorage "written" = "LevelDB""#),
        "{read}"
    );
}

/// The file of `pairdraw-recovery`.
const RECOVERY: &str = "R7ISYCBKPGLD3S3EMWN3R6NH6VTWTAMI3HRTETM6H6P2HQ5D433A";

/// Changes every database of a profile, or one.
fn change(root: &Path, only: Option<&str>, sql: &str) {
    for file in files(root) {
        if let Ok(content) = fs::read(&file)
            && content.starts_with(b"SQLite format 3\0")
            && only.is_none_or(|name| file.ends_with(name))
        {
            Connection::open(&file).unwrap().execute_batch(sql).unwrap();
        }
    }
}

/// What Chromium 162 does to a database of 159 (`MigrateFromV1ToV2`).
const SECOND_VERSION: &str = "
    DROP INDEX legacy_blobs;
    INSERT INTO meta SELECT 'idb_name', CAST(name AS TEXT) FROM indexed_db_metadata;
    INSERT INTO meta SELECT 'idb_version', version FROM indexed_db_metadata;
    DROP TABLE indexed_db_metadata;
    UPDATE meta SET value = 2 WHERE key IN ('version', 'last_compatible_version');";

#[test]
fn the_second_version_of_indexed_db() {
    let folder = sqlite("sqlite-moved");
    let root = folder.path().join("sqlite-moved");
    change(&root.join("IndexedDB"), None, SECOND_VERSION);
    assert_expected(&root);
}

#[test]
fn an_unknown_version_is_an_error_that_says_so() {
    let folder = sqlite("sqlite-moved");
    let root = folder.path().join("sqlite-moved");
    let local = || local_storage(Engine::Chromium, &root, ORIGIN);
    let recovery = || records(Engine::Chromium, &root, ORIGIN, "pairdraw-recovery", "fig");
    // Newer, and says that this version can read it.
    change(
        &root,
        None,
        "UPDATE meta SET value = 3 WHERE key = 'version'",
    );
    assert!(local().is_ok());
    let unknown = "version 3 of its SQLite format";
    assert!(recovery().unwrap_err().why.contains(unknown));
    change(
        &root,
        None,
        "UPDATE meta SET value = 3 WHERE key = 'last_compatible_version'",
    );
    assert!(local().unwrap_err().why.contains(unknown));
    assert!(recovery().unwrap_err().why.contains(unknown));
    change(&root, None, "DELETE FROM meta");
    assert!(local().is_err() && recovery().is_err());
}

/// As Chromium does with more than 5 MB.
#[test]
fn a_blob_in_several_parts() {
    let folder = sqlite("sqlite-killed");
    let root = folder.path().join("sqlite-killed");
    change(
        &root,
        Some(RECOVERY),
        "INSERT INTO overflow_blob_chunks (blob_row_id, chunk_index, bytes)
            SELECT row_id, 2, substr(bytes, 3001) FROM blobs;
         INSERT INTO overflow_blob_chunks (blob_row_id, chunk_index, bytes)
            SELECT row_id, 1, substr(bytes, 1001, 2000) FROM blobs;
         UPDATE blobs SET bytes = substr(bytes, 1, 1000);",
    );
    assert_expected(&root);
    change(
        &root,
        Some(RECOVERY),
        "DELETE FROM overflow_blob_chunks WHERE chunk_index = 1",
    );
    let found = records(Engine::Chromium, &root, ORIGIN, "pairdraw-recovery", "fig");
    let value = found.unwrap().unwrap().remove(0).value;
    assert!(value.unwrap_err().why.contains("is missing"));
}

/// Values name blobs by their place, so with one gone the others must not move up.
#[test]
fn a_blob_sqlite_lost_is_an_error_of_its_record() {
    for damage in [
        "DELETE FROM blobs WHERE row_id = 1",
        "UPDATE blobs SET size_bytes = 9 WHERE row_id = 1",
        "UPDATE blobs SET size_bytes = -1 WHERE row_id = 1",
        "UPDATE blobs SET bytes = NULL WHERE row_id = 1",
        "UPDATE blobs SET object_type = 7 WHERE row_id = 1",
        "UPDATE blobs SET size_bytes = 9223372036854775807 WHERE row_id = 1",
    ] {
        let folder = sqlite("sqlite-killed");
        let root = folder.path().join("sqlite-killed");
        change(&root, None, "PRAGMA journal_mode = DELETE");
        let shapes = "YNVNSVVMPD3PFXWIXXAXNQQTF43XFXZTELAFNEGYLBZJVGQJHKSQ";
        change(&root, Some(shapes), damage);
        let found = records(Engine::Chromium, &root, ORIGIN, "pairdraw-shapes", "values");
        let found = found.unwrap().unwrap();
        let lost: Vec<_> = found
            .iter()
            .filter(|record| record.value.is_err())
            .collect();
        assert_eq!(lost.len(), 1, "{damage}: {lost:?}");
        assert_eq!(lost[0].key, Value::String("blobs".to_owned()));
    }
}

/// SQLite has no checksums outside its log, so damage can go unseen. It must not cause a panic, and
/// what is left out must be said.
#[test]
fn damaged_sqlite_files_are_read_as_far_as_they_go() {
    for name in ["sqlite-killed", "sqlite-moved"] {
        let folder = sqlite(name);
        let root = folder.path().join(name);
        let truth = dump(&root).unwrap();
        for file in files(&root) {
            let content = fs::read(&file).unwrap();
            let log = file.to_string_lossy().ends_with("-wal");
            let database = content.starts_with(b"SQLite format 3\0");
            for at in [18, 100, 4097, content.len() / 2, content.len() * 9 / 10] {
                if at >= content.len() {
                    continue;
                }
                fs::write(&file, &content[..at]).unwrap();
                let read = dump(&root);
                // Unless the log has all of it.
                assert!(
                    !database || read.is_err() || read.unwrap() == truth,
                    "{} cut at {at}",
                    file.display()
                );
                let mut damaged = content.clone();
                let end = (at + 200).min(content.len());
                damaged[at..end].fill(0xa5);
                fs::write(&file, damaged).unwrap();
                let read = dump(&root);
                // What follows a damaged part of the log did not happen.
                assert!(!log || read.is_ok(), "{} {read:?}", file.display());
            }
            fs::write(&file, content).unwrap();
        }
        assert_expected(&root);
    }
}
