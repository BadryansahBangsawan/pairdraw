//! Reads what a real WebKitGTK stored (`fixtures/webkit`, made by the `drive.py` there). WebKit only
//! exists on macOS and Linux, and its paths are too long for Windows.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use tempfile::TempDir;
use webview_storage::{Bytes, Engine, ReadError, Record, Value, local_storage, records};

const ORIGIN: &str = "tauri://localhost";
const PROFILES: [&str; 3] = ["older-killed", "older-closed", "newer-killed"];
const STORES: [(&str, &str); 11] = [
    ("pairdraw-cloud-local", "meta"),
    ("pairdraw-cloud-local", "fig"),
    ("pairdraw-cloud-local", "thumb"),
    ("pairdraw-recovery", "meta"),
    ("pairdraw-recovery", "fig"),
    ("pairdraw-libraries", "revisions"),
    ("pairdraw-libraries", "latest"),
    ("shapes", "any"),
    ("shapes", "counted"),
    ("shapes", "none"),
    ("Datenbank \"ü\"/1", "revisions"),
];

fn profile(name: &str) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webkit");
    let packed = fs::File::open(fixtures.join(format!("{name}.tar.gz"))).unwrap();
    tar::Archive::new(flate2::read::GzDecoder::new(packed))
        .unpack(folder.path())
        .unwrap();
    folder
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn stored(root: &Path, database: &str, store: &str) -> Vec<Record> {
    records(Engine::WebKit, root, ORIGIN, database, store)
        .unwrap()
        .unwrap()
}

fn by_key(records: Vec<Record>) -> BTreeMap<String, Result<Value, ReadError>> {
    records
        .into_iter()
        .map(|record| (record.key.as_str().unwrap().to_owned(), record.value))
        .collect()
}

fn text(text: &str) -> Value {
    Value::String(text.to_owned())
}

fn inline(bytes: &[u8]) -> Value {
    Value::Bytes(Bytes::Inline(bytes.to_vec()))
}

fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::Object(
        members
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// The bytes the page stored: `pattern` in page.html.
fn pattern(length: usize, seed: usize) -> Vec<u8> {
    (0..length)
        .map(|i| (i * 31 + (i >> 8) * 7 + seed) as u8)
        .collect()
}

/// The bytes of a value, out of its file when it has one.
fn bytes(value: &Value) -> Vec<u8> {
    match value {
        Value::Bytes(Bytes::Inline(bytes)) => bytes.clone(),
        Value::Bytes(Bytes::File { path, length }) => {
            let bytes = fs::read(path).unwrap();
            assert_eq!(bytes.len() as u64, *length);
            bytes
        }
        other => panic!("{other:?} is not binary"),
    }
}

#[test]
fn local_storage_of_every_profile() {
    for name in PROFILES {
        let profile = profile(name);
        let mut items = local_storage(Engine::WebKit, profile.path(), ORIGIN).unwrap();
        items.sort();
        let large = "é".repeat(9000);
        let expected = [
            ("empty", ""),
            ("large", &large),
            ("pairdraw:theme", "dark"),
            ("recent", r#"[{"path":"/home/ö/デザイン 🎨.fig","at":1}]"#),
            ("rewritten", "two"),
            ("ключ 🗝", "значение"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned()));
        assert_eq!(items, expected, "{name}");
    }
}

#[test]
fn drafts_with_their_bytes() {
    for name in PROFILES {
        let profile = profile(name);
        let metas = by_key(stored(profile.path(), "pairdraw-cloud-local", "meta"));
        assert_eq!(metas.len(), 4, "{name}");
        let blob = metas["blob"].clone().unwrap();
        assert_eq!(
            blob,
            object([
                ("id", text("blob")),
                ("providerId", text("local")),
                ("name", text("Название — 設計 🎨")),
                ("updatedAt", text("2026-12-01T10:20:30.456Z")),
                ("revision", Value::Number(3.0)),
                ("syncStatus", text("pending")),
                ("lastSyncedAt", Value::Null),
                ("lastSyncError", Value::Null),
                ("tombstoned", Value::Bool(false)),
                ("hasFig", Value::Bool(true)),
                ("hasThumb", Value::Bool(true)),
                ("figSize", Value::Number(6000.0)),
                ("remoteRevision", Value::Undefined),
                ("conflictRevision", Value::Null),
                ("profileId", Value::Undefined),
            ]),
            "{name}"
        );
        let number = |id: &str| metas[id].as_ref().unwrap().get("revision").cloned();
        assert_eq!(number("view"), Some(Value::Number(4_294_967_296.0)));
        assert_eq!(number("buffer"), Some(Value::Number(-7.0)));

        let figs = by_key(stored(profile.path(), "pairdraw-cloud-local", "fig"));
        assert_eq!(figs.len(), 4, "{name}");
        let fig = |id: &str| figs[id].as_ref().unwrap();
        assert!(matches!(
            fig("blob"),
            Value::Bytes(Bytes::File { path, length: 6000 }) if path.starts_with(profile.path())
        ));
        assert_eq!(bytes(fig("blob")), pattern(6000, 3), "{name}");
        assert_eq!(bytes(fig("view")), pattern(40000, 9)[5000..30000], "{name}");
        assert_eq!(bytes(fig("buffer")), pattern(300, 3), "{name}");
        assert_eq!(bytes(fig("empty")), b"", "{name}");

        let thumbs = by_key(stored(profile.path(), "pairdraw-cloud-local", "thumb"));
        assert_eq!(bytes(thumbs["blob"].as_ref().unwrap()), pattern(700, 3));
    }
}

#[test]
fn recovery_copies() {
    for name in PROFILES {
        let profile = profile(name);
        let metas = by_key(stored(profile.path(), "pairdraw-recovery", "meta"));
        let source = metas["r1"].as_ref().unwrap().get("source");
        let expected = object([
            ("handleName", Value::Null),
            ("path", text("/tmp/a é.fig")),
            (
                "file",
                object([
                    ("size", Value::Number(12.0)),
                    ("lastModified", Value::Number(1_733_000_000_123.5)),
                ]),
            ),
        ]);
        assert_eq!(source, Some(&expected), "{name}");
        let figs = by_key(stored(profile.path(), "pairdraw-recovery", "fig"));
        assert_eq!(bytes(figs["r1"].as_ref().unwrap()), pattern(1200, 5));
    }
}

#[test]
fn libraries_with_maps_and_shared_objects() {
    let number = |number: f64| Value::Number(number);
    let fill = object([
        ("type", text("SOLID")),
        (
            "color",
            object([
                ("r", number(0.5)),
                ("g", number(0.0)),
                ("b", number(1.0)),
                ("a", number(1.0)),
            ]),
        ),
    ]);
    let overrides = Value::Map(vec![
        (
            text("1:2"),
            Value::Map(vec![
                (text("text"), text("Überschrift")),
                (text("fills"), Value::Array(vec![fill.clone()])),
            ]),
        ),
        (
            text("1:3"),
            Value::Map(vec![
                (text("fills"), Value::Array(vec![fill.clone()])),
                (text("again"), fill.clone()),
            ]),
        ),
        (text("1:4"), Value::Map(vec![])),
    ]);
    let vector = inline(&pattern(40000, 9)[10..20]);
    let revision = object([
        (
            "layers",
            Value::Array(vec![
                object([
                    ("id", text("1:1")),
                    ("overrides", overrides.clone()),
                    (
                        "vectors",
                        object([("blob", vector.clone()), ("copy", vector)]),
                    ),
                ]),
                object([("id", text("1:5")), ("overrides", overrides)]),
            ]),
        ),
        (
            "images",
            Value::Map(vec![(text("a"), inline(&[1, 2])), (text("b"), inline(&[]))]),
        ),
        (
            "modes",
            Value::Array(vec![text("light"), text("dark"), fill.clone()]),
        ),
        (
            "keyed",
            Value::Map(vec![(number(1.0), text("n")), (fill.clone(), fill)]),
        ),
    ]);
    for name in PROFILES {
        let profile = profile(name);
        let revisions = stored(profile.path(), "pairdraw-libraries", "revisions");
        assert_eq!(revisions.len(), 1);
        assert_eq!(revisions[0].key, Value::Array(vec![text("l1"), text("v2")]));
        let value = revisions[0].value.as_ref().unwrap();
        assert_eq!(value.get("revision"), Some(&revision), "{name}");
        let latest = by_key(stored(profile.path(), "pairdraw-libraries", "latest"));
        assert_eq!(latest["l1"], Ok(text("v2")));
    }
}

#[test]
fn every_kind_of_value() {
    let number = |number: f64| Ok(Value::Number(number));
    for name in PROFILES {
        let profile = profile(name);
        let mut all = stored(profile.path(), "shapes", "any");
        let other_keys = all.split_off(all.len() - 4);
        let any = by_key(all);
        assert_eq!(any.len(), 26);
        assert_eq!(any["undefined"], Ok(Value::Undefined));
        assert_eq!(any["null"], Ok(Value::Null));
        assert_eq!(any["true"], Ok(Value::Bool(true)));
        assert_eq!(any["false"], Ok(Value::Bool(false)));
        assert_eq!(any["zero"], number(0.0));
        assert_eq!(any["minus zero"], number(0.0));
        assert_eq!(any["one"], number(1.0));
        assert_eq!(any["int"], number(-5.0));
        assert_eq!(any["double"], number(0.1));
        assert_eq!(any["boxed"], number(4.0));
        assert!(matches!(any["nan"], Ok(Value::Number(n)) if n.is_nan()));
        assert_eq!(any["empty string"], Ok(text("")));
        assert_eq!(any["latin"], Ok(text("plain")));
        assert_eq!(any["wide"], Ok(text("é🎨\u{fffd}")));
        assert_eq!(any["date"], Ok(Value::Date(1_733_000_000_123.0)));
        assert_eq!(
            any["array"],
            Ok(Value::Array(vec![
                Value::Number(1.0),
                text("two"),
                Value::Array(vec![Value::Number(3.0)]),
                object([]),
            ]))
        );
        assert_eq!(
            any["sparse"],
            Ok(Value::Array(vec![
                Value::Undefined,
                text("hole"),
                Value::Undefined
            ]))
        );
        let shared = || object([("a", Value::Number(1.0))]);
        assert_eq!(
            any["shared"],
            Ok(object([
                ("one", shared()),
                ("two", shared()),
                ("three", Value::Array(vec![shared()])),
            ]))
        );
        let many = any["many strings"].as_ref().unwrap();
        for i in 0..300 {
            let expected = text(&format!("member{}", 299 - i));
            assert_eq!(many.get(&format!("member{i}")), Some(&expected));
        }
        let map = Value::Map(vec![(Value::Number(1.0), Value::Number(2.0))]);
        assert_eq!(any["map"], Ok(map));
        assert_eq!(any["words"], Ok(inline(&[2, 0, 255, 255])));
        let whole = pattern(8, 9);
        assert_eq!(
            any["one buffer"],
            Ok(object([
                ("first", inline(&whole[..4])),
                ("second", inline(&whole[4..]))
            ]))
        );
        assert_eq!(bytes(any["file"].as_ref().unwrap()), pattern(50, 2));
        let two = any["two blobs"].as_ref().unwrap();
        assert_eq!(bytes(two.get("old").unwrap()), pattern(10, 1));
        let Some(Value::Array(more)) = two.get("more") else {
            panic!("{two:?}")
        };
        assert_eq!(bytes(&more[0]), pattern(20, 2));
        // WebKit stores the whole blob of a slice, so its bytes cannot be told.
        assert!(any["slice"].is_err());
        assert!(any["loop"].is_err());

        let keys: Vec<_> = other_keys.into_iter().map(|record| record.key).collect();
        assert_eq!(
            keys,
            [
                Value::Number(3.5),
                Value::Date(1000.0),
                Value::Array(vec![
                    text("a"),
                    Value::Number(1.0),
                    Value::Array(vec![Value::Date(2.0)])
                ]),
                inline(&[1, 2, 3]),
            ]
        );
        let counted = stored(profile.path(), "shapes", "counted");
        assert_eq!(counted[1].key, Value::Number(2.0));
        assert_eq!(counted[1].value, Ok(text("second")));
        assert_eq!(stored(profile.path(), "shapes", "none"), []);
        assert_eq!(
            stored(profile.path(), "Datenbank \"ü\"/1", "revisions").len(),
            1
        );
    }
}

#[test]
fn what_is_not_there() {
    let empty = tempfile::tempdir().unwrap();
    for root in [empty.path(), &empty.path().join("missing")] {
        assert_eq!(local_storage(Engine::WebKit, root, ORIGIN), Ok(vec![]));
        let found = records(Engine::WebKit, root, ORIGIN, "shapes", "any");
        assert_eq!(found, Ok(None));
    }
    for name in PROFILES {
        let profile = profile(name);
        let read = |origin, database, store| {
            records(Engine::WebKit, profile.path(), origin, database, store)
        };
        assert_eq!(read(ORIGIN, "shapes", "other"), Ok(None));
        assert_eq!(read(ORIGIN, "other", "any"), Ok(None));
        for other in ["tauri://other", "http://localhost:1420"] {
            assert_eq!(read(other, "shapes", "any"), Ok(None));
            let items = local_storage(Engine::WebKit, profile.path(), other);
            assert_eq!(items, Ok(vec![]));
        }
        assert!(read("localhost", "shapes", "any").is_err());
    }
}

/// An `origin` file a crash left empty: the folder's own name says the same, with the salt.
#[test]
fn an_origin_file_that_is_gone() {
    let profile = profile("newer-killed");
    let named = |name: &str| {
        files(profile.path())
            .into_iter()
            .find(|path| path.file_name().is_some_and(|file| file == name))
            .unwrap()
    };
    let read = || local_storage(Engine::WebKit, profile.path(), ORIGIN);
    fs::write(named("origin"), b"").unwrap();
    assert_eq!(read().unwrap().len(), 6);
    let other = local_storage(Engine::WebKit, profile.path(), "tauri://other");
    assert_eq!(other, Ok(vec![]));
    fs::remove_file(named("salt")).unwrap();
    assert!(read().is_err());
}

#[test]
fn a_blob_file_that_is_cut_short_or_gone() {
    let profile = profile("older-closed");
    let blob = files(profile.path())
        .into_iter()
        .find(|path| fs::metadata(path).unwrap().len() == 6000)
        .unwrap();
    let fig = || by_key(stored(profile.path(), "pairdraw-cloud-local", "fig"));
    fs::write(&blob, pattern(5999, 3)).unwrap();
    assert!(fig()["blob"].is_err());
    assert!(fig()["view"].is_ok());
    fs::remove_file(&blob).unwrap();
    assert!(fig()["blob"].is_err());
}

#[test]
fn nothing_in_the_profile_changes() {
    for name in PROFILES {
        let profile = profile(name);
        let state = || {
            files(profile.path())
                .into_iter()
                .map(|path| {
                    let modified = fs::metadata(&path).unwrap().modified().unwrap();
                    let folder = fs::metadata(path.parent().unwrap()).unwrap();
                    (
                        fs::read(&path).unwrap(),
                        path,
                        modified,
                        folder.modified().unwrap(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let before = state();
        local_storage(Engine::WebKit, profile.path(), ORIGIN).unwrap();
        for (database, store) in STORES {
            stored(profile.path(), database, store);
        }
        assert!(state() == before, "{name}");
    }
}

/// The old app still runs, and writes its log back and empties it while it is read.
#[test]
fn a_database_in_use() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tauri_localhost_0.localstorage");
    let mut writer = Connection::open(&path).unwrap();
    writer
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE ItemTable (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB NOT NULL);",
        )
        .unwrap();
    let mut write = move |round: u32| {
        // Large enough that every value is on pages of its own.
        let value: Vec<u8> = format!("{round:08}")
            .repeat(2000)
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let transaction = writer.transaction().unwrap();
        for key in ["a", "b", "c"] {
            transaction
                .execute("INSERT INTO ItemTable VALUES (?1, ?2)", (key, &value))
                .unwrap();
        }
        transaction.commit().unwrap();
        if round.is_multiple_of(7) {
            writer
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .unwrap();
        }
    };
    write(1);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for round in 2.. {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                write(round);
                std::thread::sleep(Duration::from_millis(3));
            }
        });
        let mut last = String::new();
        let mut read = 0;
        for _ in 0..60 {
            // "Being written to" is an answer too, a mix of two rounds is not.
            if let Ok(items) = local_storage(Engine::WebKit, folder.path(), ORIGIN) {
                let values: Vec<_> = items.into_iter().map(|(_, value)| value).collect();
                assert_eq!(values.len(), 3);
                assert!(values.iter().all(|value| *value == values[0]));
                assert!(values[0] >= last);
                last = values[0].clone();
                read += 1;
            }
        }
        stop.store(true, Ordering::Relaxed);
        assert!(read > 30, "{read} of 60");
    });
}

/// xorshift, so that a failure can be repeated.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit.max(1) as u64) as usize
    }

    fn damage(&mut self, bytes: &mut Vec<u8>) {
        if self.below(5) == 0 {
            bytes.truncate(self.below(bytes.len()));
        }
        for _ in 0..=self.below(4) {
            let length = bytes.len();
            let value = [0, 1, 0x7f, 0x80, 0xfe, 0xff, self.below(256) as u8][self.below(7)];
            let run = [1, 1, 4, 8][self.below(4)];
            let start = self.below(length);
            for byte in bytes.iter_mut().skip(start).take(run) {
                *byte = value;
            }
        }
    }
}

/// Damage in any file: an answer or an error, soon.
#[test]
fn damaged_files() {
    for (seed, name) in PROFILES.into_iter().enumerate() {
        let profile = profile(name);
        let mut random = Random(0x9e37_79b9 + seed as u64);
        let all: Vec<_> = files(profile.path())
            .into_iter()
            .filter(|path| !path.ends_with("salt") && fs::metadata(path).unwrap().len() > 0)
            .collect();
        for _ in 0..100 {
            let path = &all[random.below(all.len())];
            let whole = fs::read(path).unwrap();
            let mut damaged = whole.clone();
            random.damage(&mut damaged);
            fs::write(path, &damaged).unwrap();
            let start = Instant::now();
            let _ = local_storage(Engine::WebKit, profile.path(), ORIGIN);
            for (database, store) in STORES {
                let _ = records(Engine::WebKit, profile.path(), ORIGIN, database, store);
            }
            assert!(start.elapsed() < Duration::from_secs(5), "{path:?}");
            fs::write(path, whole).unwrap();
        }
    }
}

/// Damage in the keys and values alone, of a database that is whole.
#[test]
fn damaged_values() {
    let profile = profile("older-closed");
    let mut random = Random(77);
    for path in files(profile.path()) {
        if !path.ends_with("IndexedDB.sqlite3") {
            continue;
        }
        // The same tables without WebKit's index on the keys, whose order only WebKit has.
        let whole = profile.path().join("whole");
        fs::rename(&path, &whole).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("ATTACH ?1 AS whole", [whole.to_str().unwrap()])
            .unwrap();
        for (table, columns) in [
            ("ObjectStoreInfo", "id, name"),
            ("BlobFiles", "blobURL, fileName"),
            ("Records", "objectStoreID, key, value"),
        ] {
            connection
                .execute_batch(&format!(
                    "CREATE TABLE {table} ({columns});
                     INSERT INTO {table} SELECT {columns} FROM whole.{table} NOT INDEXED"
                ))
                .unwrap();
        }
        connection
            .execute_batch("DETACH whole; PRAGMA synchronous = OFF")
            .unwrap();
        let rows: Vec<(i64, Vec<u8>, Vec<u8>)> = connection
            .prepare("SELECT rowid, CAST(key AS BLOB), value FROM Records")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for _ in 0..100 {
            let transaction = connection.unchecked_transaction().unwrap();
            for (id, key, value) in &rows {
                let (mut key, mut value) = (key.clone(), value.clone());
                if random.below(4) == 0 {
                    random.damage(&mut key);
                }
                random.damage(&mut value);
                transaction
                    .execute(
                        "UPDATE Records SET key = ?2, value = ?3 WHERE rowid = ?1",
                        (id, key, value),
                    )
                    .unwrap();
            }
            transaction.commit().unwrap();
            let start = Instant::now();
            for (database, store) in STORES {
                let _ = records(Engine::WebKit, profile.path(), ORIGIN, database, store).unwrap();
            }
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }
}

/// A page that is lost takes the records on it, not those after it, and it is said.
#[test]
fn a_damaged_page() {
    let folder = tempfile::tempdir().unwrap();
    // Named as before 2019, by the database itself.
    let place = folder.path().join("IndexedDB/v0/tauri_localhost_0/drafts");
    fs::create_dir_all(&place).unwrap();
    let path = place.join("IndexedDB.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE ObjectStoreInfo (id INTEGER, name TEXT);
             INSERT INTO ObjectStoreInfo VALUES (4, 'fig');
             CREATE TABLE Records (objectStoreID INTEGER, key TEXT, value);",
        )
        .unwrap();
    for i in 0..200u32 {
        let key = [&[0, 0x20][..], &f64::from(i).to_le_bytes()].concat();
        let length = 1000 | 0x8000_0000u32;
        let value = [&[6, 0, 0, 0, 16][..], &length.to_le_bytes(), &[b'x'; 1000]].concat();
        connection
            .execute("INSERT INTO Records VALUES (4, ?1, ?2)", (key, value))
            .unwrap();
    }
    drop(connection);
    let read = || stored(folder.path(), "drafts", "fig");
    assert_eq!(read().len(), 200);
    let mut bytes = fs::read(&path).unwrap();
    let middle = bytes.len() / 4096 / 2 * 4096;
    bytes[middle..middle + 4096].fill(0xff);
    fs::write(&path, bytes).unwrap();
    let records = read();
    let lost: Vec<_> = records
        .iter()
        .filter(|record| record.value.is_err())
        .collect();
    assert_eq!(lost.len(), 1);
    assert!(records.len() > 190, "{}", records.len());
}

/// What the released 0.22.5 itself wrote before it was killed (`rust/parity/takeover/old-app.py`,
/// whose `compare` checks every byte).
#[test]
fn a_profile_of_the_released_app() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../parity/takeover/fixtures/webkitgtk/profile");
    assert!(
        !local_storage(Engine::WebKit, &root, ORIGIN)
            .unwrap()
            .is_empty()
    );
    for (database, size) in [
        ("pairdraw-cloud-local", "figSize"),
        ("pairdraw-recovery", "byteLength"),
    ] {
        let figs = by_key(stored(&root, database, "fig"));
        let metas = by_key(stored(&root, database, "meta"));
        assert!(!metas.is_empty());
        for (id, meta) in metas {
            let length = bytes(figs[&id].as_ref().unwrap()).len();
            let expected = Value::Number(length as f64);
            assert_eq!(meta.unwrap().get(size), Some(&expected), "{id}");
        }
    }
}

#[cfg(target_os = "linux")]
const SMALL: &str = "PAIRDRAW_STORAGE_TEST_SMALL";

/// The process of `no_room_for_the_copy_is_said_as_that`. By itself it does nothing.
#[cfg(target_os = "linux")]
#[test]
fn the_process_with_a_small_temporary_folder() {
    if let Some(root) = std::env::var_os(SMALL).map(PathBuf::from) {
        let error = records(Engine::WebKit, &root, ORIGIN, "pairdraw-cloud-local", "fig");
        let error = error.expect_err("no room");
        assert_eq!(error.cause, webview_storage::Cause::Space, "{error}");
    }
}

/// With a real file system of 8 kB. `cargo test -- --ignored` as root runs it.
#[cfg(target_os = "linux")]
#[ignore = "mounts a small file system, which needs root"]
#[test]
fn no_room_for_the_copy_is_said_as_that() {
    let profile = profile("older-closed");
    let small = tempfile::tempdir().unwrap();
    let mount = std::process::Command::new("mount")
        .args(["-t", "tmpfs", "-o", "size=8k", "tmpfs"])
        .arg(small.path())
        .status();
    assert!(mount.unwrap().success());
    let read = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_process_with_a_small_temporary_folder"])
        .env(SMALL, profile.path())
        .env("TMPDIR", small.path())
        .output();
    let unmount = std::process::Command::new("umount")
        .arg(small.path())
        .status();
    assert!(unmount.unwrap().success());
    let read = read.unwrap();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stdout)
    );
}
