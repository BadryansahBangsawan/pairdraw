//! The rules of a takeover, over a made-up profile of the web-based app and a beta's folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use desktop_services::WriteRoots;
use desktop_services::drafts::{DraftStore, DraftWriteInput};
use desktop_services::recovery::RecoveryStore;
use serde_json::json;
use takeover::{
    Beta, Bytes, Cause, Earlier, From, Kind, Outcome, Own, Places, ReadError, Record, Source,
    Takeover, Value, Web, What, has_beta, merge, progress,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("pairdraw-takeover-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn roots(&self) -> WriteRoots {
        WriteRoots {
            data: self.0.join("data"),
            ..WriteRoots::for_home(&self.0)
        }
    }

    fn places(&self) -> Places {
        Places::new(self.roots())
    }

    fn open(&self, web: &Fake) -> Takeover {
        let earlier = Box::new(Web(web.clone()));
        Takeover::open(self.places(), From::Web, earlier)
            .unwrap()
            .unwrap()
    }

    /// A whole run, as the app makes one at a start.
    fn run(&self, web: &Fake) -> (Outcome, bool) {
        let takeover = self.open(web);
        let outcome = takeover.documents(&mut |_, _| {});
        let news = takeover.close(&outcome.problems).unwrap();
        (outcome, news)
    }

    fn drafts(&self) -> Vec<(String, String, String)> {
        let mut store = self.places().drafts();
        let mut drafts: Vec<_> = store
            .list()
            .unwrap()
            .into_iter()
            .map(|meta| (meta.id, meta.name, meta.updated_at))
            .collect();
        drafts.sort();
        drafts
    }

    fn draft(&self, id: &str) -> Vec<u8> {
        let draft = self.places().drafts().read(id).unwrap();
        draft.map(|draft| draft.fig_bytes).unwrap_or_default()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Rows = Vec<(Value, Result<Value, ReadError>)>;

/// What the web-based app kept.
#[derive(Clone, Default)]
struct Fake {
    settings: Vec<(String, String)>,
    unreadable_settings: bool,
    stores: BTreeMap<(String, String), Result<Rows, ReadError>>,
}

impl Source for Fake {
    fn local_storage(&self) -> Result<Vec<(String, String)>, ReadError> {
        if self.unreadable_settings {
            return Err(ReadError::new("damaged"));
        }
        Ok(self.settings.clone())
    }

    fn records(&self, database: &str, store: &str) -> Result<Option<Vec<Record>>, ReadError> {
        match self.stores.get(&(database.into(), store.into())) {
            None => Ok(None),
            Some(Err(error)) => Err(error.clone()),
            Some(Ok(rows)) => Ok(Some(
                rows.iter()
                    .cloned()
                    .map(|(key, value)| Record { key, value })
                    .collect(),
            )),
        }
    }
}

const TIME: &str = "2026-03-04T05:06:07.008Z";

fn string(text: &str) -> Value {
    Value::String(text.into())
}

fn object(members: &[(&str, Value)]) -> Value {
    let members = members.iter();
    Value::Object(
        members
            .map(|(name, value)| ((*name).into(), value.clone()))
            .collect(),
    )
}

fn fig(content: &str) -> Vec<u8> {
    format!("fig-kiwi {content}").into_bytes()
}

impl Fake {
    fn put(&mut self, at: (&str, &str), key: Value, value: Result<Value, ReadError>) {
        let store = self
            .stores
            .entry((at.0.into(), at.1.into()))
            .or_insert_with(|| Ok(Vec::new()));
        if let Ok(rows) = store {
            rows.push((key, value));
        }
    }

    fn canvas(&mut self, id: &str, provider: &str, status: &str, more: &[(&str, Value)]) {
        let mut row = vec![
            ("id", string(id)),
            ("providerId", string(provider)),
            ("name", string(&format!("Name of {id}"))),
            ("updatedAt", string(TIME)),
            ("syncStatus", string(status)),
            ("tombstoned", Value::Bool(false)),
            ("hasFig", Value::Bool(true)),
        ];
        row.retain(|(name, _)| more.iter().all(|(other, _)| other != name));
        row.extend(more.iter().cloned());
        self.put(CANVAS_META, string(id), Ok(object(&row)));
        self.canvas_fig(id, fig(id));
    }

    fn canvas_fig(&mut self, id: &str, bytes: Vec<u8>) {
        self.put(
            CANVAS_FIG,
            string(id),
            Ok(Value::Bytes(Bytes::Inline(bytes))),
        );
    }

    fn draft(&mut self, id: &str) {
        self.canvas(id, "draft", "synced", &[]);
    }
}

const CANVAS_META: (&str, &str) = ("pairdraw-cloud-local", "meta");
const CANVAS_FIG: (&str, &str) = ("pairdraw-cloud-local", "fig");

#[test]
fn drafts_and_recovery_copies_come_with_their_name_time_and_source() {
    let scratch = Scratch::new("all");
    let mut web = Fake::default();
    // One as a Blob, which is a file of its own, with bytes behind it that are not the value's.
    let blob = scratch.0.join("blob");
    fs::write(&blob, [fig("large"), b"rest".to_vec()].concat()).unwrap();
    web.canvas("d1", "draft", "synced", &[("hasFig", Value::Bool(true))]);
    if let Some(Ok(rows)) = web
        .stores
        .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
    {
        rows[0].1 = Ok(Value::Bytes(Bytes::File {
            path: blob,
            length: fig("large").len() as u64,
        }));
    }
    web.draft("d2");
    web.put(
        ("pairdraw-recovery", "meta"),
        string("r1"),
        Ok(object(&[
            ("id", string("r1")),
            ("documentName", string("Poster")),
            ("updatedAt", string(TIME)),
            ("byteLength", Value::Number(fig("r1").len() as f64)),
            ("formatVersion", Value::Number(1.0)),
            (
                "source",
                object(&[
                    ("handleName", Value::Null),
                    ("path", string("/home/me/Poster.fig")),
                ]),
            ),
        ])),
    );
    web.put(
        ("pairdraw-recovery", "fig"),
        string("r1"),
        Ok(Value::Bytes(Bytes::Inline(fig("r1")))),
    );
    let takeover = scratch.open(&web);
    let mut told = Vec::new();
    let outcome = takeover.documents(&mut |kind, id| told.push((kind, id.to_owned())));
    let expected = [
        (Kind::Draft, "d1"),
        (Kind::Draft, "d2"),
        (Kind::Recovery, "r1"),
    ];
    assert_eq!(told, expected.map(|(kind, id)| (kind, id.to_owned())));
    assert_eq!((outcome.brought.drafts, outcome.brought.recovery), (2, 1));
    assert_eq!(outcome.problems, []);
    assert!(!takeover.close(&[]).unwrap());
    assert!(takeover.progress().finished);
    let expected = ["d1", "d2"].map(|id| (id.into(), format!("Name of {id}"), TIME.into()));
    assert_eq!(scratch.drafts(), expected);
    assert_eq!(scratch.draft("d1"), fig("large"));
    let copy = scratch.places().recovery().read("r1").unwrap().unwrap();
    assert_eq!(copy.fig_bytes, fig("r1"));
    assert_eq!(
        (
            copy.meta.document_name.as_str(),
            copy.meta.updated_at.as_str()
        ),
        ("Poster", TIME)
    );
    let source = copy.meta.source.unwrap();
    assert_eq!(source.path.as_deref(), Some("/home/me/Poster.fig"));
}

#[test]
fn a_cloud_copy_comes_only_when_it_is_the_only_one() {
    let scratch = Scratch::new("cloud");
    let mut web = Fake::default();
    for status in ["synced", "pending", "error", "conflict"] {
        web.canvas(status, "s3", status, &[]);
    }
    web.canvas(
        "deleted",
        "s3",
        "pending",
        &[("tombstoned", Value::Bool(true))],
    );
    web.canvas(
        "deleted-draft",
        "draft",
        "pending",
        &[("tombstoned", Value::Bool(true))],
    );
    web.canvas("listed", "s3", "pending", &[("hasFig", Value::Bool(false))]);
    let (outcome, _) = scratch.run(&web);
    assert_eq!(outcome.problems, []);
    assert_eq!(
        (outcome.brought.cloud_copies, outcome.brought.drafts),
        (3, 0)
    );
    let ids: Vec<String> = scratch.drafts().into_iter().map(|draft| draft.0).collect();
    assert_eq!(ids, ["conflict", "error", "pending"]);
}

#[test]
fn what_is_here_stays_and_nothing_comes_twice() {
    let scratch = Scratch::new("twice");
    let mut web = Fake::default();
    web.draft("d1");
    web.draft("d2");
    let mine = DraftWriteInput {
        id: "d1".into(),
        name: "Mine".into(),
        fig_bytes: fig("mine"),
    };
    scratch.places().drafts().write(mine).unwrap();
    assert_eq!(scratch.run(&web).0.brought.drafts, 1);
    assert_eq!(scratch.draft("d1"), fig("mine"));
    // The person deletes one; even with work left to do it does not come back.
    scratch.places().drafts().remove("d2").unwrap();
    let (again, news) = scratch.run(&web);
    assert!(again.brought.is_empty() && !news);
    assert_eq!(scratch.drafts().len(), 1);
}

/// The web-based app runs and saves the draft while it is read: the file that the first look named
/// is gone, the second look finds the new one.
#[test]
fn a_draft_saved_meanwhile_is_read_again() {
    struct Running(std::sync::Mutex<usize>, Fake, Fake);
    impl Source for Running {
        fn local_storage(&self) -> Result<Vec<(String, String)>, ReadError> {
            Ok(Vec::new())
        }
        fn records(&self, database: &str, store: &str) -> Result<Option<Vec<Record>>, ReadError> {
            let mut looks = self.0.lock().unwrap();
            *looks += usize::from((database, store) == CANVAS_META);
            let now = if *looks == 1 { &self.1 } else { &self.2 };
            now.records(database, store)
        }
    }
    let scratch = Scratch::new("saved");
    let blob = scratch.0.join("blob");
    fs::write(&blob, fig("new")).unwrap();
    let web = |path: PathBuf| {
        let mut web = Fake::default();
        web.draft("d1");
        web.canvas("d2", "draft", "synced", &[]);
        if let Some(Ok(rows)) = web
            .stores
            .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
        {
            let length = fig("new").len() as u64;
            rows[1].1 = Ok(Value::Bytes(Bytes::File { path, length }));
        }
        web
    };
    let gone = web(scratch.0.join("gone"));
    let running = Running(Default::default(), gone.clone(), web(blob));
    let takeover = Takeover::open(scratch.places(), From::Web, Box::new(Web(running)))
        .unwrap()
        .unwrap();
    let mut told = Vec::new();
    let outcome = takeover.documents(&mut |_, id| told.push(id.to_owned()));
    assert_eq!(
        (outcome.problems, told),
        (vec![], vec!["d1".into(), "d2".into()])
    );
    assert_eq!(scratch.draft("d2"), fig("new"));
    drop(takeover);
    // One that stays away is one problem, however often it was looked for.
    let other = Scratch::new("stays-away");
    let problems = other.run(&gone).0.problems;
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].what, What::Document("Name of d2".into()));
}

#[test]
fn one_unreadable_record_does_not_stop_the_others() {
    let scratch = Scratch::new("unreadable");
    let mut web = Fake::default();
    let wrong = || Err(ReadError::new("damaged"));
    web.put(CANVAS_META, string("nameless"), wrong());
    web.canvas_fig("nameless", fig("nameless"));
    web.put(
        CANVAS_META,
        string("gone"),
        Ok(object(&[
            ("name", string("Gone")),
            ("providerId", string("draft")),
        ])),
    );
    web.put(
        CANVAS_META,
        string("broken"),
        Ok(object(&[
            ("name", string("Broken")),
            ("providerId", string("draft")),
        ])),
    );
    web.put(CANVAS_FIG, string("broken"), wrong());
    web.canvas(
        "short",
        "draft",
        "synced",
        &[("figSize", Value::Number(900.0))],
    );
    web.canvas("text", "draft", "synced", &[]);
    if let Some(Ok(rows)) = web
        .stores
        .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
    {
        rows.last_mut().unwrap().1 = Ok(Value::Bytes(Bytes::Inline(b"not a design".to_vec())));
    }
    web.draft("whole");
    web.stores.insert(
        ("pairdraw-recovery".into(), "meta".into()),
        Err(ReadError::new("no such file")),
    );
    let (outcome, news) = scratch.run(&web);
    assert_eq!(outcome.brought.drafts, 2);
    let names: Vec<What> = outcome
        .problems
        .iter()
        .map(|problem| problem.what.clone())
        .collect();
    let document = |name: &str| What::Document(name.into());
    for what in [
        document("Gone"),
        document("Broken"),
        document("Name of short"),
        document("Name of text"),
        What::Documents(Kind::Recovery),
    ] {
        assert!(names.contains(&what), "{what:?} in {names:?}");
    }
    assert_eq!(names.len(), 5);
    assert_eq!(scratch.drafts()[0].1, "Untitled");
    assert!(news);
    // The next starts try again without repeating it, and at last it is left.
    assert!(!progress(&scratch.places(), From::Web).finished);
    assert!(!scratch.run(&web).1);
    assert!(!scratch.run(&web).1);
    assert!(progress(&scratch.places(), From::Web).finished);
}

/// A damaged page of the database: which records it held is lost, the readable ones are not.
#[test]
fn a_document_whose_row_is_lost_comes_without_its_name() {
    let scratch = Scratch::new("page");
    let mut web = Fake::default();
    web.draft("d1");
    web.canvas("uploaded", "s3", "synced", &[]);
    let damaged = || Err(ReadError::new("a damaged page"));
    web.put(CANVAS_META, Value::Undefined, damaged());
    web.canvas_fig("rowless", fig("rowless"));
    let (outcome, _) = scratch.run(&web);
    let what: Vec<What> = outcome.problems.into_iter().map(|one| one.what).collect();
    assert_eq!(what, [What::Documents(Kind::Draft)]);
    let drafts = scratch.drafts();
    let names: Vec<(&str, &str)> = drafts
        .iter()
        .map(|draft| (draft.0.as_str(), draft.1.as_str()))
        .collect();
    assert_eq!(names, [("d1", "Name of d1"), ("rowless", "Untitled")]);

    // The same for the documents: that one is missing says it already.
    let scratch = Scratch::new("page-of-documents");
    let mut web = Fake::default();
    web.draft("d1");
    web.put(CANVAS_FIG, Value::Undefined, damaged());
    let (outcome, _) = scratch.run(&web);
    let what: Vec<What> = outcome.problems.into_iter().map(|one| one.what).collect();
    assert_eq!(what, [What::Documents(Kind::Draft)]);
    assert_eq!(scratch.drafts().len(), 1);
}

#[test]
fn a_killed_takeover_goes_on() {
    let scratch = Scratch::new("killed");
    let mut web = Fake::default();
    for id in ["d1", "d2", "d3"] {
        web.draft(id);
    }
    // Killed while it wrote the second one: the first is whole and noted, of the second there is a
    // document without its meta and a part, and of the notes a part.
    let mut first = web.clone();
    if let Some(Ok(rows)) = first
        .stores
        .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
    {
        rows.truncate(1);
    }
    let takeover = scratch.open(&first);
    takeover.documents(&mut |_, _| {});
    drop(takeover);
    let folder = scratch.places().folder.join("drafts");
    fs::write(folder.join("d2.0.fig"), b"fig-kiwi d").unwrap();
    fs::write(folder.join(".d3.0.fig.1.1.tmp"), b"fig-").unwrap();
    assert!(!progress(&scratch.places(), From::Web).finished);

    let (outcome, _) = scratch.run(&web);
    assert_eq!((outcome.brought.drafts, outcome.problems.len()), (2, 0));
    for id in ["d1", "d2", "d3"] {
        assert_eq!(scratch.draft(id), fig(id));
    }
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 6);
    // Without its notes it only finds everything here.
    fs::write(scratch.places().folder.join("takeover.json"), b"{\"web\"").unwrap();
    assert!(scratch.run(&web).0.brought.is_empty());
    assert!(progress(&scratch.places(), From::Web).finished);
}

#[test]
fn a_full_disk_is_said_every_time_and_never_given_up() {
    let scratch = Scratch::new("space");
    let takeover = scratch.open(&Fake::default());
    let full = takeover::Problem {
        space: true,
        ..takeover::Problem::new(What::Document("Poster".into()), "no space")
    };
    for _ in 0..5 {
        assert!(takeover.close(std::slice::from_ref(&full)).unwrap());
        assert!(!takeover.progress().finished);
    }
}

/// The web-based app's database is copied before it is read, and a run may find no room for that, or
/// the app at work in it.
#[test]
fn what_could_not_be_read_for_now_is_never_given_up() {
    for cause in [Cause::Space, Cause::Busy] {
        let scratch = Scratch::new(&format!("{cause:?}"));
        let mut web = Fake::default();
        web.draft("d1");
        let whole = web.clone();
        let error = ReadError {
            cause,
            ..ReadError::new("not now")
        };
        web.stores.insert(
            ("pairdraw-cloud-local".into(), "meta".into()),
            Err(error.clone()),
        );
        for run in 0..5 {
            let (outcome, news) = scratch.run(&web);
            assert_eq!(outcome.problems[0].space, cause == Cause::Space);
            // A full disk is said every time, an app that runs once.
            assert_eq!(news, run == 0 || cause == Cause::Space, "{cause:?}");
            assert!(!progress(&scratch.places(), From::Web).finished);
        }
        assert_eq!(scratch.run(&whole).0.brought.drafts, 1);
        assert!(!progress(&scratch.places(), From::Web).left());
    }
}

#[test]
fn what_was_given_up_is_still_left() {
    let scratch = Scratch::new("left");
    let mut whole = Fake::default();
    whole.draft("d1");
    let mut web = whole.clone();
    web.stores.insert(
        ("pairdraw-cloud-local".into(), "fig".into()),
        Err(ReadError::new("damaged")),
    );
    let state = || progress(&scratch.places(), From::Web);
    for _ in 0..3 {
        scratch.run(&web);
    }
    assert!(state().finished && state().left());
    // When the person asks once more it may have become readable.
    assert_eq!(scratch.run(&whole).0.brought.drafts, 1);
    assert!(state().finished && !state().left());
}

/// With a real file system of 1 MB. `cargo test -- --ignored` as root runs it.
#[cfg(target_os = "linux")]
#[ignore = "mounts a small file system, which needs root"]
#[test]
fn a_full_disk_stops_the_copies_and_they_go_on_later() {
    let scratch = Scratch::new("full");
    let mut web = Fake::default();
    let large = [fig("d0"), vec![7; 3 << 20]].concat();
    web.canvas("d0", "draft", "synced", &[]);
    if let Some(Ok(rows)) = web
        .stores
        .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
    {
        rows[0].1 = Ok(Value::Bytes(Bytes::Inline(large.clone())));
    }
    web.draft("d1");
    let folder = scratch.places().folder.join("drafts");
    let small = SmallDisk::at(&folder);
    let (outcome, news) = scratch.run(&web);
    assert!(news && outcome.problems[0].space, "{outcome:?}");
    assert_eq!((outcome.problems.len(), outcome.brought.drafts), (1, 0));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    drop(small);
    let (outcome, _) = scratch.run(&web);
    assert_eq!((outcome.brought.drafts, outcome.problems.len()), (2, 0));
    assert_eq!(scratch.draft("d0"), large);
}

#[cfg(target_os = "linux")]
struct SmallDisk(PathBuf);

#[cfg(target_os = "linux")]
impl SmallDisk {
    fn at(folder: &Path) -> Self {
        fs::create_dir_all(folder).unwrap();
        let mounted = std::process::Command::new("mount")
            .args(["-t", "tmpfs", "-o", "size=1m", "tmpfs"])
            .arg(folder)
            .status();
        assert!(mounted.unwrap().success());
        Self(folder.to_owned())
    }
}

#[cfg(target_os = "linux")]
impl Drop for SmallDisk {
    fn drop(&mut self) {
        let _ = std::process::Command::new("umount").arg(&self.0).status();
    }
}

const CHILD: &str = "PAIRDRAW_TAKEOVER_TEST_CHILD";

/// Large documents, each a file of its own as a Blob is.
fn large_drafts(folder: &Path) -> Fake {
    let mut web = Fake::default();
    for at in 0..12 {
        let id = format!("large-{at}");
        web.canvas(&id, "draft", "synced", &[]);
        if let Some(Ok(rows)) = web
            .stores
            .get_mut(&("pairdraw-cloud-local".into(), "fig".into()))
        {
            rows.last_mut().unwrap().1 = Ok(Value::Bytes(Bytes::File {
                path: folder.join(&id),
                length: LARGE + 9,
            }));
        }
    }
    web
}

const LARGE: u64 = 4 << 20;

/// The process that `a_takeover_survives_being_killed` kills. By itself it does nothing.
#[test]
fn the_killed_process() {
    if let Some(folder) = std::env::var_os(CHILD).map(PathBuf::from) {
        let web = large_drafts(&folder.join("blobs"));
        let scratch = std::mem::ManuallyDrop::new(Scratch(folder));
        scratch.run(&web);
    }
}

#[test]
fn a_takeover_survives_being_killed() {
    let scratch = Scratch::new("sigkill");
    let blobs = scratch.0.join("blobs");
    fs::create_dir_all(&blobs).unwrap();
    for at in 0..12 {
        let content = [b"fig-kiwi ".to_vec(), vec![at; LARGE as usize]].concat();
        fs::write(blobs.join(format!("large-{at}")), content).unwrap();
    }
    for after in [5, 20, 35, 50, 65, 80] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "the_killed_process"])
            .env(CHILD, &scratch.0)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(after));
        child.kill().unwrap();
        child.wait().unwrap();
        // Whatever is listed is whole.
        for (id, ..) in scratch.drafts() {
            assert_eq!(scratch.draft(&id), fs::read(blobs.join(&id)).unwrap());
        }
    }
    let (outcome, _) = scratch.run(&large_drafts(&blobs));
    assert_eq!(outcome.problems, []);
    assert_eq!(scratch.drafts().len(), 12);
    for (id, ..) in scratch.drafts() {
        assert_eq!(scratch.draft(&id), fs::read(blobs.join(&id)).unwrap());
    }
    let left: Vec<_> = fs::read_dir(scratch.places().folder.join("drafts"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 24, "{left:?}");
    assert!(progress(&scratch.places(), From::Web).finished);
}

#[test]
fn only_one_process_takes_over() {
    let scratch = Scratch::new("lock");
    let first = scratch.open(&Fake::default());
    let open = || {
        let earlier = Box::new(Web(Fake::default()));
        Takeover::open(scratch.places(), From::Web, earlier).unwrap()
    };
    assert!(open().is_none());
    drop(first);
    assert!(open().is_some());
}

#[test]
fn nothing_to_bring_is_finished_without_a_word() {
    let scratch = Scratch::new("nothing");
    let (outcome, news) = scratch.run(&Fake::default());
    assert_eq!((outcome, news), (Outcome::default(), false));
    assert!(progress(&scratch.places(), From::Web).finished);
}

fn settings(web: &Fake, own: &[(&str, &str)]) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> = own
        .iter()
        .map(|(key, value)| ((*key).into(), (*value).into()))
        .collect();
    let earlier = Web(web.clone()).settings().unwrap();
    let own = Own {
        values: &values,
        unchosen_locale: "en",
    };
    let changes = merge(&own, &earlier);
    values.extend(changes);
    values
}

fn web_with(settings: &[(&str, &str)]) -> Fake {
    let settings = settings
        .iter()
        .map(|(key, value)| ((*key).into(), (*value).into()));
    Fake {
        settings: settings.collect(),
        ..Fake::default()
    }
}

#[test]
fn the_open_files_come_over_an_empty_list_only() {
    let key = "pairdraw:session-tabs";
    let list = |path: &str| format!("{{\"tabs\":[{{\"path\":\"{path}\"}}],\"activeIndex\":0}}");
    let (earlier, own) = (list("/a/Menu.fig"), list("/a/Poster.fig"));
    let web = web_with(&[(key, &earlier)]);
    // The app has written its list before this comes.
    let empty = "{\"tabs\":[],\"activeIndex\":0}";
    assert_eq!(settings(&web, &[(key, empty)])[key], earlier);
    assert_eq!(settings(&web, &[(key, &own)])[key], own);
}

#[test]
fn settings_come_under_the_keys_this_app_reads() {
    let web = web_with(&[
        ("pairdraw:theme", "light"),
        ("pairdraw-locale", "de"),
        ("op-font-providers", "{\"google\":false}"),
        (
            "pairdraw:library-preferences",
            "{\"catalogSource\":\"storage\",\"priorities\":{\"a\":2}}",
        ),
        ("pairdraw:html-export", "{}"),
        // Secrets and what has no page here.
        ("pairdraw:openrouter-api-key", "sk-secret"),
        ("ai-key:openai", "sk-secret"),
        ("pairdraw:cloud-servers", "[]"),
        (
            "pairdraw:session-tabs",
            "{\"tabs\":[{\"path\":\"/a/Menu.fig\",\"pageId\":\"0:1\"}],\"activeIndex\":0}",
        ),
    ]);
    let expected = [
        ("pairdraw:font-providers", "{\"google\":false}"),
        ("pairdraw:html-export", "{}"),
        (
            "pairdraw:library-preferences",
            "{\"catalogSource\":\"local\",\"priorities\":{\"a\":2}}",
        ),
        ("pairdraw:locale", "de"),
        (
            "pairdraw:session-tabs",
            "{\"tabs\":[{\"path\":\"/a/Menu.fig\",\"pageId\":\"0:1\"}],\"activeIndex\":0}",
        ),
        ("pairdraw:theme", "light"),
    ];
    let expected = expected.map(|(key, value)| (key.to_owned(), value.to_owned()));
    assert_eq!(settings(&web, &[]), BTreeMap::from(expected));
    // A language this app does not have, and a theme that never was, are left.
    let odd = web_with(&[("pairdraw-locale", "xx"), ("pairdraw:theme", "sepia")]);
    assert!(settings(&odd, &[]).is_empty());
}

#[test]
fn what_the_person_changed_here_wins() {
    let mut first = app_documents::default_app_preferences();
    let mut own = first.clone();
    let mut old = first.clone();
    own["files"]["recentLimit"] = json!(50);
    old["files"]["recentLimit"] = json!(5);
    let sections: Vec<String> = first.as_object_mut().unwrap().keys().cloned().collect();
    // Some switch the person changed only in the earlier app.
    let (section, switch) = sections
        .iter()
        .find_map(|section| {
            let fields = first[section].as_object()?;
            let switch = fields.iter().find(|(_, value)| value.is_boolean())?;
            Some((section.clone(), switch.0.clone()))
        })
        .unwrap();
    let flipped = !first[&section][&switch].as_bool().unwrap();
    old[&section][&switch] = json!(flipped);
    let web = web_with(&[
        ("pairdraw:preferences:v1", &old.to_string()),
        ("pairdraw:theme", "auto"),
        ("pairdraw-locale", "fr"),
        ("pairdraw:home-files-view", "list"),
    ]);
    let merged = settings(
        &web,
        &[
            ("pairdraw:preferences:v1", &own.to_string()),
            ("pairdraw:theme", "light"),
            ("pairdraw:locale", "en"),
            ("pairdraw:home-files-view", "grid"),
        ],
    );
    let preferences: serde_json::Value =
        serde_json::from_str(&merged["pairdraw:preferences:v1"]).unwrap();
    assert_eq!(preferences["files"]["recentLimit"], 50);
    assert_eq!(preferences[&section][&switch], flipped);
    assert_eq!(merged["pairdraw:theme"], "light");
    assert_eq!(merged["pairdraw:home-files-view"], "grid");
    // English is what this app shows until a language is chosen.
    assert_eq!(merged["pairdraw:locale"], "fr");
}

#[test]
fn recent_files_are_joined_and_the_own_ones_stay() {
    let recent = |path: &str, time: &str| {
        app_documents::RecentDocument::Local {
            id: format!("local:{path}"),
            name: path.into(),
            path: path.into(),
            updated_at: time.into(),
            created_at: time.into(),
        }
        .to_json()
    };
    let old = json!([
        recent("/b.fig", "2026-05-01T00:00:00.000Z"),
        recent("/a.fig", "2026-01-01T00:00:00.000Z"),
    ]);
    let own = json!([recent("/a.fig", "2026-06-01T00:00:00.000Z")]);
    let web = web_with(&[("pairdraw:recent-documents", &old.to_string())]);
    let merged = settings(&web, &[("pairdraw:recent-documents", &own.to_string())]);
    let merged: serde_json::Value =
        serde_json::from_str(&merged["pairdraw:recent-documents"]).unwrap();
    assert_eq!(merged, json!([own[0], old[0]]));
}

#[test]
fn the_settings_file_keeps_everything_else() {
    let scratch = Scratch::new("file");
    let file = scratch.places().folder.join("local-storage.json");
    let web = web_with(&[("pairdraw:theme", "light"), ("pairdraw:html-export", "{}")]);
    let takeover = scratch.open(&web);
    fs::write(&file, "{\"pairdraw:html-export\":\"own\",\"later\":[1]}").unwrap();
    assert!(takeover.settings_into(&file, "en").unwrap());
    let stored: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let expected = json!({"pairdraw:html-export": "own", "later": [1], "pairdraw:theme": "light"});
    assert_eq!(stored, expected);
    assert!(takeover.progress().settings);
    drop(takeover);

    let other = Scratch::new("file-unreadable");
    let web = Fake {
        unreadable_settings: true,
        ..Fake::default()
    };
    let takeover = other.open(&web);
    let file = other.places().folder.join("local-storage.json");
    let problem = takeover.settings_into(&file, "en").unwrap_err();
    assert_eq!(problem.what, What::Settings);
    assert!(!file.exists() && !takeover.progress().settings);
}

#[test]
fn a_settings_file_that_is_not_understood_is_kept() {
    let scratch = Scratch::new("file-damaged");
    let folder = scratch.places().folder;
    let file = folder.join("local-storage.json");
    let web = web_with(&[("pairdraw:theme", "light")]);
    let takeover = scratch.open(&web);
    fs::write(&file, "{\"pairdraw:libraries").unwrap();
    assert!(takeover.settings_into(&file, "en").unwrap());
    let kept = fs::read_to_string(folder.join("local-storage.json.damaged")).unwrap();
    assert_eq!(kept, "{\"pairdraw:libraries");

    // One that cannot be read stays, and the settings are brought another time.
    drop(takeover);
    let other = Scratch::new("file-refused");
    let file = other.places().folder.join("local-storage.json");
    let takeover = other.open(&web);
    fs::create_dir(&file).unwrap();
    assert!(takeover.settings_into(&file, "en").is_err());
    assert!(file.is_dir() && !takeover.progress().settings);
}

#[test]
fn libraries_and_linked_style_sheets_come_as_entries() {
    let scratch = Scratch::new("entries");
    let mut web = Fake::default();
    let location = |key: &str, more: &[(&str, Value)]| {
        let all = [
            &[("key", string(key)), ("watching", Value::Bool(true))],
            more,
        ]
        .concat();
        Ok(object(&all))
    };
    let sources = ("pairdraw-token-sources", "locations");
    web.put(
        sources,
        string("doc:1"),
        location("doc:1", &[("path", string("/a.css"))]),
    );
    web.put(sources, string("doc:2"), location("doc:2", &[]));
    let revision = |content: Value| {
        Ok(object(&[
            ("libraryId", string("lib")),
            ("revisionId", string("rev")),
            ("revision", content),
        ]))
    };
    let content = object(&[
        ("manifest", object(&[("libraryId", string("lib"))])),
        (
            "overrides",
            Value::Map(vec![(string("a"), Value::Number(1.0))]),
        ),
        ("image", Value::Bytes(Bytes::Inline(vec![1, 2]))),
    ]);
    web.put(
        ("pairdraw-libraries", "revisions"),
        Value::Array(vec![string("lib"), string("rev")]),
        revision(content),
    );
    for id in ["lib", "lost"] {
        let summary = [
            ("name", string("Buttons")),
            ("latestRevisionId", string("rev")),
        ];
        web.put(
            ("pairdraw-libraries", "latest"),
            string(id),
            Ok(object(&summary)),
        );
    }
    let entries: BTreeMap<String, String> = scratch.run(&web).0.entries.into_iter().collect();
    let keys: Vec<&String> = entries.keys().collect();
    assert_eq!(
        keys,
        [
            "pairdraw:libraries/lib/latest",
            "pairdraw:libraries/lib/revisions/rev",
            "pairdraw:token-source:doc:1"
        ]
    );
    let source = &entries["pairdraw:token-source:doc:1"];
    assert_eq!(
        source,
        "{\"key\":\"doc:1\",\"path\":\"/a.css\",\"watching\":true}"
    );
    let content = js_value::from_marker_json(&entries["pairdraw:libraries/lib/revisions/rev"]);
    let js_value::JsValue::Object(content) = content.unwrap() else {
        panic!("not an object");
    };
    assert!(
        matches!(content.get("overrides"), Some(js_value::JsValue::Map(entries)) if entries.len() == 1)
    );
    assert_eq!(
        content.get("image"),
        Some(&js_value::JsValue::Bytes(vec![1, 2]))
    );
}

/// The files of a folder with their bytes and times.
fn state_of(folder: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(state_of(&path));
        } else {
            let time = fs::metadata(&path).unwrap().modified().unwrap();
            found.push((path.clone(), fs::read(&path).unwrap(), time));
        }
    }
    found.sort();
    found
}

#[test]
fn the_beta_is_read_and_left_as_it_was() {
    let scratch = Scratch::new("beta");
    let folder = takeover::beta_folder(&scratch.roots());
    assert!(!has_beta(&folder));
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("local-storage.json"),
        "{\"pairdraw:theme\":\"light\"}",
    )
    .unwrap();
    let beta = Places {
        roots: scratch.roots(),
        folder: folder.clone(),
    };
    for id in ["b1", "b2"] {
        let draft = DraftWriteInput {
            id: id.into(),
            name: id.to_uppercase(),
            fig_bytes: fig(id),
        };
        beta.drafts().write(draft).unwrap();
    }
    // Damage in its bytes is found when it is copied.
    let damaged = folder.join("drafts/b2.0.fig");
    let length = fs::metadata(&damaged).unwrap().len();
    fs::write(&damaged, vec![b'x'; length as usize]).unwrap();
    assert!(has_beta(&folder));
    let before = state_of(&folder);
    let earlier = Beta {
        roots: scratch.roots(),
        folder: folder.clone(),
    };
    let takeover = Takeover::open(scratch.places(), From::Beta, Box::new(earlier))
        .unwrap()
        .unwrap();
    let expected = [("pairdraw:theme".to_owned(), "light".to_owned())];
    assert_eq!(takeover.earlier_settings().unwrap(), expected);
    takeover.answered(true).unwrap();
    assert!(takeover.progress().offered && takeover.progress().wanted);
    let outcome = takeover.documents(&mut |_, _| {});
    assert_eq!(outcome.brought.drafts, 1);
    assert_eq!(outcome.problems[0].what, What::Document("B2".into()));
    takeover.close(&outcome.problems).unwrap();
    assert_eq!(scratch.draft("b1"), fig("b1"));
    assert_eq!(state_of(&folder), before);
    // The other takeover has progress of its own.
    assert_eq!(progress(&scratch.places(), From::Web), Default::default());
}
