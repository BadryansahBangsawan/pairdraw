//! What a command leaves on disk. Expected results come from the TS CLI on the same input
//! (`writeFileAtomic` and `writeDocumentFile`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn pairdraw(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pairdraw"))
        .args(args)
        .current_dir(folder)
        .env("HOME", folder)
        .env("NO_COLOR", "1")
        .env("PAIRDRAW_RUST_ONLY", "1")
        .env(
            "PAIRDRAW_MCP_DISCOVERY_PATH",
            "/nonexistent/pairdraw/mcp.json",
        )
        .output()
        .expect("run pairdraw")
}

fn done(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
}

/// A folder of one test, removed with it.
struct Folder(PathBuf);

impl Folder {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A folder with `in.pen`, one empty frame.
fn folder(name: &str) -> Folder {
    let path =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("mkdir");
    let dir = Folder(path);
    std::fs::write(
        dir.path().join("in.pen"),
        r##"{"version":"2.8","children":[{"type":"frame","id":"a","name":"A","width":100,"height":50,"fill":"#ff0000"}]}"##,
    )
    .expect("write");
    dir
}

#[test]
fn an_import_writes_the_format_its_output_name_asks_for() {
    let dir = folder("import");
    let at = |name: &str| dir.path().join(name);
    std::fs::write(at("page.html"), "<div>Hello</div>").expect("write");
    std::fs::write(
        at("card.tsx"),
        "export default () => <div className=\"p-4\">Hello</div>",
    )
    .expect("write");
    for input in ["page.html", "card.tsx"] {
        done(&pairdraw(dir.path(), &["import", input, "-o", "out.pen"]));
        let text = std::fs::read_to_string(at("out.pen")).expect("a .pen file is text");
        let document: serde_json::Value = serde_json::from_str(&text).expect("a .pen file is JSON");
        assert!(document["children"].is_array(), "{input}");
        assert!(text.contains("Hello"), "{input}: {text}");
        done(&pairdraw(dir.path(), &["import", input, "-o", "out.fig"]));
        assert_eq!(
            &std::fs::read(at("out.fig")).expect("read")[..2],
            b"PK",
            "{input}"
        );

        let refused = pairdraw(dir.path(), &["import", input, "-o", "out.txt"]);
        assert_eq!(refused.status.code(), Some(1), "{input}");
        let stderr = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(
            stderr.contains("out.txt: its name asks for no document format (fig, pen, drawio)"),
            "{input}: {stderr}"
        );
        assert!(!at("out.txt").exists());
    }
}

/// A layer copied from one of them to the other must not meet its own id there.
#[test]
fn two_imports_name_their_layers_apart() {
    let dir = folder("apart");
    let at = |name: &str| dir.path().join(name);
    std::fs::write(at("page.html"), "<div>Hello</div>").expect("write");
    let card = "export default () => <div className=\"p-4\">Hello</div>";
    std::fs::write(at("card.tsx"), card).expect("write");
    for input in ["page.html", "card.tsx"] {
        let layer = || {
            done(&pairdraw(dir.path(), &["import", input, "-o", "out.pen"]));
            let text = std::fs::read_to_string(at("out.pen")).expect("read");
            let document: serde_json::Value = serde_json::from_str(&text).expect("JSON");
            let id = document["children"][0]["id"].as_str();
            id.expect("a layer with an id").to_owned()
        };
        assert_ne!(layer(), layer(), "{input}");
    }
}

#[test]
fn a_pen_document_brings_the_files_beside_it() {
    let dir = folder("beside");
    std::fs::create_dir(dir.path().join("library")).expect("mkdir");
    std::fs::copy(
        dir.path().join("in.pen"),
        dir.path().join("library/photo.png"),
    )
    .expect("copy");
    std::fs::write(
        dir.path().join("library/ui.pen"),
        r##"{"version":"2.8","children":[{"type":"frame","id":"button","name":"Library button","reusable":true,"width":50,"height":20,"fill":"#00ff00"}]}"##,
    )
    .expect("write");
    std::fs::write(
        dir.path().join("in.pen"),
        r##"{"version":"2.21","imports":{"ui":"./library/ui.pen","no":"./library/none.pen"},"children":[
            {"type":"ref","id":"a","ref":"ui:button","x":0,"y":0},
            {"type":"ref","id":"b","ref":"no:button","x":0,"y":30},
            {"type":"rectangle","id":"p","x":0,"y":60,"width":9,"height":9,
             "fill":{"type":"image","url":"./library/photo.png","mode":"fill"}},
            {"type":"rectangle","id":"q","x":0,"y":90,"width":9,"height":9,
             "fill":{"type":"image","url":"./library/gone.png","mode":"fill"}}]}"##,
    )
    .expect("write");
    let output = pairdraw(dir.path(), &["tree", "in.pen"]);
    done(&output);
    let shown = String::from_utf8_lossy(&output.stdout);
    assert!(shown.contains("Library button"), "{shown}");
    let said = String::from_utf8_lossy(&output.stderr);
    for missing in [
        "the libraries it imports (./library/none.pen)",
        "image files it cannot read (./library/gone.png)",
    ] {
        assert!(said.contains(missing), "{said}");
    }
}

#[test]
fn a_document_that_cannot_be_read_fails_with_the_reason() {
    let dir = folder("damaged");
    std::fs::create_dir(dir.path().join("folder")).expect("mkdir");
    std::fs::write(dir.path().join("cut.fig"), b"PK\x03\x04 and no directory").expect("write");
    for (name, text) in [
        ("empty.fig", ""),
        ("keys.pen", r#"{"version":"2.8"}"#),
        ("sequence.mmd", "sequenceDiagram\n  A->>B: hi\n"),
        ("other.drawio", "<html></html>"),
        ("empty.html", ""),
        ("words.tsx", "just some words"),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write");
    }
    for (args, message) in [
        (
            vec!["info", "cut.fig"],
            "Corrupted .fig file: the ZIP directory is missing",
        ),
        (
            vec!["info", "empty.fig"],
            "Not a .fig file: it does not start with a ZIP signature",
        ),
        (
            vec!["info", "keys.pen"],
            "Not a .pen document: × Invalid key: Expected \"children\" but received undefined",
        ),
        (
            vec!["info", "sequence.mmd"],
            "This file holds no Mermaid flowchart",
        ),
        (
            vec!["info", "other.drawio"],
            "This file holds no draw.io diagram",
        ),
        (
            vec!["import", "empty.html"],
            "No layers found in this HTML document; check that it is HTML with visible content.",
        ),
        (
            vec!["import", "words.tsx"],
            "This text does not draw a layout: paste JSX, TSX, or HTML markup.",
        ),
        (
            vec!["info", "folder"],
            "EISDIR: illegal operation on a directory, read",
        ),
    ] {
        let output = pairdraw(dir.path(), &args);
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(
            stderr.starts_with(&format!("✗ {message}")),
            "{args:?}: {stderr}"
        );
    }
}

#[cfg(unix)]
mod replaced_files {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn mode(path: &Path) -> u32 {
        std::fs::symlink_metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o7777
    }

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }

    #[test]
    fn a_link_stays_and_the_file_it_points_at_is_written() {
        let dir = folder("link");
        let at = |name: &str| dir.path().join(name);
        std::fs::create_dir(at("real")).expect("mkdir");
        std::fs::write(at("real/r.pen"), "old").expect("write");
        symlink("real/r.pen", at("link.pen")).expect("link");
        symlink("real/new.pen", at("dangling.pen")).expect("link");
        for (link, target) in [("link.pen", "real/r.pen"), ("dangling.pen", "real/new.pen")] {
            done(&pairdraw(
                dir.path(),
                &["convert", "in.pen", "-f", "pen", "-o", link],
            ));
            assert_eq!(
                std::fs::read_link(at(link)).expect("still a link"),
                Path::new(target)
            );
            assert!(
                std::fs::read_to_string(at(target))
                    .expect("read")
                    .contains("\"A\"")
            );
        }
    }

    #[test]
    fn a_replaced_file_keeps_its_mode() {
        let dir = folder("mode");
        let private = dir.path().join("private.pen");
        std::fs::write(&private, "old").expect("write");
        set_mode(&private, 0o600);
        done(&pairdraw(
            dir.path(),
            &["convert", "in.pen", "-f", "pen", "-o", "private.pen"],
        ));
        assert!(
            std::fs::read_to_string(&private)
                .expect("read")
                .contains("\"A\"")
        );
        assert_eq!(mode(&private), 0o600);
    }

    #[test]
    fn a_file_in_a_folder_that_takes_no_new_files_is_written_in_place() {
        let dir = folder("closed");
        let closed = dir.path().join("closed");
        std::fs::create_dir(&closed).expect("mkdir");
        std::fs::write(closed.join("m.pen"), "old").expect("write");
        set_mode(&closed, 0o555);
        let output = pairdraw(
            dir.path(),
            &["convert", "in.pen", "-f", "pen", "-o", "closed/m.pen"],
        );
        let missing = pairdraw(
            dir.path(),
            &["convert", "in.pen", "-f", "pen", "-o", "closed/n.pen"],
        );
        set_mode(&closed, 0o755);
        done(&output);
        assert!(
            std::fs::read_to_string(closed.join("m.pen"))
                .expect("read")
                .contains("\"A\"")
        );
        assert_eq!(missing.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&missing.stderr).contains("EACCES: permission denied, open")
        );
    }
}
