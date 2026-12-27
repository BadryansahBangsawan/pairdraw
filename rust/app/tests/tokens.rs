//! `tokens --import`, `--project`, `--check` and `--sync`. The words are those of the TS CLI on the
//! same files; it lists a folder in the order the system gives it, this one by name.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("tokens-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("mkdir");
        let folder = Self(path);
        folder.write(
            "in.pen",
            r##"{"version":"2.8","children":[{"type":"frame","id":"a","name":"A","width":100,"height":50,"fill":"#ff0000"}]}"##,
        );
        folder
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    /// What a command prints, its errors and its exit code.
    fn run(&self, args: &str) -> (String, String, i32) {
        let output = Command::new(env!("CARGO_BIN_EXE_pairdraw"))
            .arg("tokens")
            .args(args.split(' '))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("NO_COLOR", "1")
            .env("PAIRDRAW_RUST_ONLY", "1")
            .output()
            .expect("run pairdraw");
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code().expect("an exit code"),
        )
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn said(out: &str) -> (String, String, i32) {
    (out.to_owned(), String::new(), 0)
}

#[test]
fn a_stylesheet_becomes_the_variables_and_later_changes_come_in() {
    let folder = Folder::new("import");
    folder.write("a.css", ":root{--brand:#123456;--gap:4px}");
    let imported = "✓ Imported 2 variables into 1 collections\n";
    assert_eq!(folder.run("in.pen --import a.css"), said(imported));
    assert!(
        folder.run("in.pen").1.contains("No variables found."),
        "without --write nothing is saved"
    );
    assert_eq!(
        folder.run("in.pen --import a.css --output b.fig"),
        said(imported)
    );
    let css = ":root {\n  --brand: #123456;\n  --gap: 4px;\n}\n";
    assert_eq!(folder.run("b.fig"), said(css));

    folder.write("a.css", ":root{--brand:#abcdef;--gap:4px}");
    let left = "[0] Tokens / brand (Default): conflict, code #ABCDEF, canvas #123456\n";
    assert_eq!(
        folder.run("b.fig --check a.css"),
        (left.to_owned(), String::new(), 1)
    );
    assert_eq!(
        folder.run("b.fig --sync a.css"),
        said(&format!(
            "✓ 0 tokens would come in from a.css; pass --write to save them\n{left}"
        ))
    );
    assert_eq!(
        folder.run("b.fig --sync a.css --conflicts code --write"),
        said("✓ Brought in 1 tokens from a.css\n")
    );
    assert_eq!(
        folder.run("b.fig --check a.css"),
        said("✓ Variables match a.css\n")
    );
}

#[test]
fn a_project_is_read_without_its_scripts_and_not_outside_its_folder() {
    let folder = Folder::new("project");
    folder.write(
        "web/src/app.css",
        "@theme { --color-brand: #ff0066; --shadow-x: 0 0 4px red; }",
    );
    folder.write("web/node_modules/n.css", ":root{--n:1px}");
    folder.write("web/tailwind.config.js", "module.exports = {}");
    folder.write("web/components/ui/button.tsx", "");
    folder.write(
        "web/big.css",
        &format!(":root{{--a:{}}}", "1".repeat(1_100_000)),
    );
    let mut issues = vec![
        "big.css: file is larger than the read limit",
        "tailwind.config.js: project config is not executed",
        "components/ui: components from source are not imported",
        "src/app.css: shadow/x was left out (unsupported-type)",
    ];
    #[cfg(unix)]
    {
        folder.write("secret.css", ":root{--secret:1px}");
        std::os::unix::fs::symlink("../secret.css", folder.0.join("web/link.css")).expect("link");
        issues.insert(1, "link.css: path leaves the project folder");
    }
    let (out, err, code) = folder.run("in.pen --project web --output b.fig");
    assert_eq!(out, "✓ Imported 1 variables into 1 collections\n");
    let lines: Vec<String> = issues
        .iter()
        .enumerate()
        .map(|(at, line)| format!("[{at}] {line}"))
        .collect();
    assert_eq!((err.trim_end(), code), (lines.join("\n").as_str(), 0));
    assert_eq!(
        folder.run("b.fig --format tailwind").0,
        "@theme {\n  --color-brand: #FF0066;\n}\n"
    );
}

#[test]
fn a_source_that_is_not_there_is_named() {
    let folder = Folder::new("missing");
    for (args, message) in [
        (
            "in.pen --project nowhere",
            "Cannot read project folder: nowhere",
        ),
        (
            "in.pen --project in.pen",
            "Project folder is not a directory: in.pen",
        ),
        (
            "in.pen --check nowhere",
            "ENOENT: no such file or directory, stat 'nowhere'",
        ),
        (
            "in.pen --sync in.pen --conflicts all",
            "--conflicts takes skip, code, or canvas.",
        ),
    ] {
        let (out, err, code) = folder.run(args);
        assert_eq!((out.as_str(), code), ("", 1), "{args}: {err}");
        assert!(err.contains(message), "{args}: {err}");
    }
}
