//! Putting a package in the place of an app, on folders made for it.
#![cfg(target_os = "macos")]

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::Command,
};

use app_update::{UpdateError, install, open_after};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("pairdraw-install-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn app(at: &Path, says: &str) {
    let contents = at.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).expect("a folder");
    fs::write(contents.join("Info.plist"), "<plist/>").expect("a file");
    let program = contents.join("MacOS/Pairdraw");
    fs::write(&program, format!("#!/bin/sh\necho {says}\n")).expect("a file");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("a program");
}

fn says(app: &Path) -> String {
    let answer = Command::new(app.join("Contents/MacOS/Pairdraw"))
        .output()
        .expect("the app runs");
    String::from_utf8_lossy(&answer.stdout).trim().to_owned()
}

/// `names` of `folder` as the release tools pack them. Not through a pipe: `tar` fills that up
/// with zeros, and half of the package would still hold the whole app.
fn package(folder: &Path, names: &[&str]) -> Vec<u8> {
    let file = folder.join("package.tar.gz");
    let done = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&file)
        .arg("-C")
        .arg(folder)
        .args(names)
        .status()
        .expect("tar");
    assert!(done.success());
    fs::read(&file).expect("the package")
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn the_new_app_takes_the_place_of_the_old_one() {
    let (made, place) = (Folder::new("made"), Folder::new("place"));
    app(&made.0.join("Pairdraw.app"), "new");
    // The person renamed the app: it keeps their name.
    let here = place.0.join("My Pairdraw.app");
    app(&here, "old");
    fs::write(here.join("Contents/only-in-the-old-one"), "").expect("a file");

    let installed = install(&package(&made.0, &["Pairdraw.app"]), &here).expect("installed");

    assert_eq!(installed.app, here);
    assert_eq!(says(&here), "new");
    assert!(!here.join("Contents/only-in-the-old-one").exists());
    assert_eq!(names(&place.0), ["My Pairdraw.app"]);
    // `package` uses the `tar` of macOS, which adds a `._` file for each one with attributes.
    assert_eq!(names(&here), ["Contents"]);
    assert_eq!(names(&here.join("Contents")), ["Info.plist", "MacOS"]);
    let mode = fs::metadata(&here).expect("the app").permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn a_package_that_is_no_app_leaves_the_old_one_alone() {
    let (made, place) = (Folder::new("bad-made"), Folder::new("bad-place"));
    app(&made.0.join("One.app"), "one");
    app(&made.0.join("Two.app"), "two");
    fs::create_dir_all(made.0.join("Empty.app/Contents")).expect("a folder");
    fs::write(made.0.join("readme.txt"), "").expect("a file");
    let here = place.0.join("Pairdraw.app");
    app(&here, "old");

    let whole = package(&made.0, &["One.app"]);
    let bad = [
        package(&made.0, &["One.app", "Two.app"]),
        package(&made.0, &["Empty.app"]),
        package(&made.0, &["readme.txt"]),
        whole[..whole.len() / 2].to_vec(),
        // Everything but the checksum at its end.
        whole[..whole.len() - 8].to_vec(),
        b"not a package".to_vec(),
        Vec::new(),
    ];
    for (number, package) in bad.iter().enumerate() {
        let answer = install(package, &here);
        assert!(
            matches!(answer, Err(UpdateError::Install(_))),
            "package {number}: {answer:?}"
        );
        assert_eq!(says(&here), "old");
        assert_eq!(names(&place.0), ["Pairdraw.app"]);
    }
}

#[test]
fn an_app_run_from_a_download_is_told_to_move() {
    let place = Folder::new("AppTranslocation");
    let here = place.0.join("AppTranslocation/Pairdraw.app");
    app(&here, "old");
    let why = install(b"", &here).expect_err("refused").to_string();
    assert!(why.contains("Applications folder"), "{why}");
}

#[test]
fn the_restart_waits_for_the_running_app() {
    let place = Folder::new("restart");
    let mut running = Command::new("/bin/sleep")
        .arg("1")
        .spawn()
        .expect("a process");
    // `open` fails on a folder that is no app; what counts is that it is not asked before.
    let started = std::time::Instant::now();
    open_after(running.id(), &place.0.join("Missing.app")).expect("a helper");
    assert!(started.elapsed().as_millis() < 500, "it must not block");
    assert!(running.wait().expect("it ends").success());
}
