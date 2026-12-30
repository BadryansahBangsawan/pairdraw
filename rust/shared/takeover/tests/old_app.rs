//! A takeover of what the released 0.22.5 wrote (`rust/parity/takeover/old-app.py`), with
//! `expected.json`, the same data as the app itself read it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use desktop_services::WriteRoots;
use desktop_services::drafts::DraftStore as _;
use desktop_services::recovery::RecoveryStore as _;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use takeover::{Brought, From, Places, Profile, Takeover, Web, progress};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `TAKEOVER_PROFILE=<folder>` takes over another folder of `old-app.py`, such as its large one.
#[test]
fn everything_of_the_released_app_comes() {
    let fixture = match std::env::var_os("TAKEOVER_PROFILE") {
        Some(folder) => PathBuf::from(folder),
        None => {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/takeover/fixtures/webkitgtk")
        }
    };
    let text = fs::read(fixture.join("expected.json")).unwrap();
    let expected: Value = serde_json::from_slice(&text).unwrap();
    let folder = std::env::temp_dir().join(format!("pairdraw-old-app-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let scratch = Scratch(folder);
    let places = Places::new(WriteRoots {
        data: scratch.0.join("data"),
        ..WriteRoots::for_home(&scratch.0)
    });
    let earlier = Web(Profile::webkit(fixture.join("profile")));
    let takeover = Takeover::open(places.clone(), From::Web, Box::new(earlier))
        .unwrap()
        .unwrap();

    let file = places.folder.join("local-storage.json");
    assert!(takeover.settings_into(&file, "en").unwrap());
    let stored: BTreeMap<String, String> =
        serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let old = |key: &str| expected["localStorage"][key].as_str().unwrap();
    assert_eq!(stored["pairdraw:locale"], old("pairdraw-locale"));
    assert_eq!(stored["pairdraw:theme"], old("pairdraw:theme"));
    let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    // The files that were open come back at the first start.
    let tabs = "pairdraw:session-tabs";
    for key in ["pairdraw:preferences:v1", "pairdraw:recent-documents", tabs] {
        assert_eq!(json(&stored[key]), json(old(key)), "{key}");
    }
    for key in stored.keys() {
        let known = expected["localStorage"].get(key).is_some();
        assert!(known || key == "pairdraw:locale", "{key} is new");
        let session = key.contains("session") && key != tabs;
        assert!(!key.contains("cloud") && !session, "{key}");
    }

    let outcome = takeover.documents(&mut |_, _| {});
    assert_eq!(outcome.problems, []);
    let rows = |database: &str, store: &str| {
        let rows = &expected["databases"][database]["stores"][store];
        rows.as_array().cloned().unwrap_or_default()
    };
    let drafts = rows("pairdraw-cloud-local", "meta");
    let copies = rows("pairdraw-recovery", "meta");
    assert!(!drafts.is_empty() && !copies.is_empty());
    let brought = Brought {
        drafts: drafts.len(),
        recovery: copies.len(),
        ..Brought::default()
    };
    assert_eq!(outcome.brought, brought);
    let content = |database: &str, id: &Value| {
        let rows = rows(database, "fig");
        let row = rows.iter().find(|row| row["key"] == *id).unwrap();
        row["value"]["sha256"].as_str().unwrap().to_owned()
    };
    for row in &drafts {
        let (id, row) = (&row["key"], &row["value"]);
        let draft = places.drafts().read(id.as_str().unwrap());
        let draft = draft.unwrap().unwrap();
        assert_eq!(draft.meta.name, row["name"]);
        assert_eq!(draft.meta.updated_at, row["updatedAt"]);
        assert_eq!(
            sha256(&draft.fig_bytes),
            content("pairdraw-cloud-local", id)
        );
    }
    for row in &copies {
        let (id, row) = (&row["key"], &row["value"]);
        let copy = places.recovery().read(id.as_str().unwrap());
        let copy = copy.unwrap().unwrap();
        assert_eq!(copy.meta.document_name, row["documentName"]);
        assert_eq!(copy.meta.updated_at, row["updatedAt"]);
        let path = copy.meta.source.and_then(|source| source.path);
        assert_eq!(path.as_deref(), row["source"]["path"].as_str());
        assert_eq!(sha256(&copy.fig_bytes), content("pairdraw-recovery", id));
    }
    assert!(!takeover.close(&[]).unwrap());
    assert!(progress(&places, From::Web).finished);
}
