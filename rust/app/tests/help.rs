//! The CLI's own help: the web app's, without the commands this app does not have (ADR-002, ADR-004).

use std::process::{Command, Output};

const REMOVED: [&str; 3] = ["agent", "eval", "models"];

fn pairdraw(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pairdraw"))
        .args(args)
        .env("NO_COLOR", "1")
        .env("PAIRDRAW_RUST_ONLY", "1")
        .output()
        .expect("run pairdraw")
}

/// The help as recorded from the web app's CLI, less what names a dropped command.
fn recorded(case: &str) -> String {
    let file = format!(
        "{}/../app-cases/out-of-scope/{case}.stdout",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(file).expect("the recorded help");
    let names = |line: &str| {
        let first = line.split_whitespace().next().unwrap_or_default();
        REMOVED.contains(&first.trim_matches('`'))
    };
    let mut text: String = text
        .split_inclusive('\n')
        .filter(|line| !names(line))
        .collect();
    for name in REMOVED {
        text = text.replacen(&format!("{name}|"), "", 1);
    }
    text
}

#[test]
fn the_help_names_every_command_there_is() {
    for (args, case) in [(vec![], "no-args"), (vec!["--help"], "example-023-help")] {
        let output = pairdraw(&args);
        assert_eq!(String::from_utf8_lossy(&output.stdout), recorded(case));
    }
}

#[test]
fn a_dropped_command_is_unknown() {
    for name in REMOVED {
        let output = pairdraw(&[name]);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(1), "{name}: {said}");
        assert!(
            said.contains(&format!("Unknown command `{name}`")),
            "{said}"
        );
    }
}
