use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_seconds() -> i64 {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970");
    i64::try_from(since_epoch.as_secs()).expect("fits")
}

/// The text between `start` and `end` in a PDF.
fn between<'a>(pdf: &'a str, start: &str, end: &str) -> &'a str {
    let rest = pdf.split_once(start).expect(start).1;
    rest.split_once(end).expect(end).0
}

/// Exports the fixture in Tokyo's zone, which has no summer time, and gives the PDF's text.
fn export(home: &PathBuf, name: &str) -> String {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixtures/circle-text.fig");
    let responses = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fonts/responses");
    let output = home.join(name);
    let run = Command::new(env!("CARGO_BIN_EXE_pairdraw"))
        .arg("export")
        .arg(&fixture)
        .args(["-f", "pdf", "-o"])
        .arg(&output)
        .env("HOME", home)
        .env("TZ", "Asia/Tokyo")
        .env("PAIRDRAW_RUST_ONLY", "1")
        .env("PAIRDRAW_RUST_FONT_RESPONSES", &responses)
        .env("PAIRDRAW_MCP_DISCOVERY_PATH", "/nonexistent/mcp.json")
        .env("PAIRDRAW_MCP_SOCKET", "/nonexistent/mcp.sock")
        .output()
        .expect("the CLI runs");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let bytes = std::fs::read(&output).expect("the PDF is written");
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A PDF says when it was made, in the maker's own time, and no two share a file identifier
/// (jsPDF's `CreationDate` from `new Date()`, its `/ID` from `Math.random`).
#[test]
fn an_exported_pdf_carries_its_own_moment_and_identifier() {
    let home = std::env::temp_dir().join(format!("pairdraw-pdf-clock-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a home folder");
    let before = now_seconds();
    let first = export(&home, "first.pdf");
    let second = export(&home, "second.pdf");
    let after = now_seconds();
    std::fs::remove_dir_all(&home).expect("the home folder goes");

    let created = between(&first, "/CreationDate (D:", ")");
    assert!(created.ends_with("+09'00'"), "{created}");
    let digits: Vec<i64> = [0..4, 4..6, 6..8, 8..10, 10..12, 12..14]
        .map(|at| created[at].parse().expect("a number"))
        .to_vec();
    let [year, month, day, hour, minute, second_of] = digits[..] else {
        panic!("{created}");
    };
    // Days since 1970 of a civil date (Howard Hinnant's `days_from_civil`).
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    let made = days * 86_400 + (hour - 9) * 3_600 + minute * 60 + second_of;
    assert!(
        (before..=after).contains(&made),
        "{created} is not between {before} and {after}"
    );
    assert_ne!(
        between(&first, "/ID [", "]"),
        between(&second, "/ID [", "]")
    );
}
