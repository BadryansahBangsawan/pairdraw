//! The look has one home, `ui/theme.slint`, and its text can be read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pairdraw_desktop::{Theme, headless_window};
use slint::ComponentHandle as _;

fn ui() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}

/// Whether a line gives a colour, a font size or a corner of its own instead of naming one.
fn is_loose(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default();
    let hex = code.match_indices('#').any(|(at, _)| {
        code[at + 1..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .count()
            >= 3
    });
    let number_after = |name: &str| {
        code.match_indices(name).any(|(at, _)| {
            code[at + name.len()..]
                .trim_start()
                .starts_with(|c: char| c.is_ascii_digit() && c != '0')
        })
    };
    hex || number_after("font-size:") || number_after("radius:")
}

fn loose_lines(file: &Path) -> Vec<String> {
    let source = std::fs::read_to_string(file).expect("read markup");
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| is_loose(line))
        .map(|(at, line)| format!("{}:{}: {}", file.display(), at + 1, line.trim()))
        .collect()
}

#[test]
fn a_loose_value_is_seen() {
    assert!(is_loose("background: #FF5B2E;"));
    assert!(is_loose("font-size: 12px;"));
    assert!(is_loose("border-radius: 8px;"));
    assert!(!is_loose(
        "border-radius: self.height / 2; // was 8px, #fff"
    ));
    assert!(!is_loose("font-size: Type.body;"));
}

#[test]
fn shared_parts_take_every_value_from_the_theme() {
    let mut loose = Vec::new();
    for entry in std::fs::read_dir(ui().join("parts")).expect("ui/parts") {
        loose.extend(loose_lines(&entry.expect("entry").path()));
    }
    assert!(loose.is_empty(), "{}", loose.join("\n"));
}

/// The files of the first native look still hold values of their own, as many as `fixtures/loose.txt`
/// says. A file may only lose some; one that did takes its new number there, and at 0 its line goes.
#[test]
fn older_files_only_lose_loose_values() {
    let allowed: BTreeMap<&str, usize> = include_str!("fixtures/loose.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(count, name)| (name, count.parse().expect("a count")))
        .collect();
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(ui()).expect("ui") {
        let path = entry.expect("entry").path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if name == "theme.slint" || !name.ends_with(".slint") {
            continue;
        }
        let count = loose_lines(&path).len();
        let limit = allowed.get(name.as_str()).copied().unwrap_or(0);
        if count > limit {
            wrong.push(format!("{count} {name} (allowed {limit})"));
        }
    }
    assert!(wrong.is_empty(), "loose values:\n{}", wrong.join("\n"));
}

fn luminance(color: slint::Color) -> f64 {
    let line = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * line(color.red()) + 0.7152 * line(color.green()) + 0.0722 * line(color.blue())
}

fn contrast(a: slint::Color, b: slint::Color) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Text 4.5:1 and the edges and icons of controls 3:1, on every surface they stand on, light and dark.
#[test]
fn text_and_controls_can_be_read() {
    let file = std::env::temp_dir().join(format!("pairdraw-look-{}.pen", std::process::id()));
    std::fs::write(&file, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&file.to_string_lossy(), 1280.0, 800.0).expect("open");
    let window = headless_window().expect("window");
    let theme = window.global::<Theme>();
    let mut low = Vec::new();
    for dark in [false, true] {
        theme.set_dark(dark);
        macro_rules! on {
            ($least:literal, $front:ident, [$($back:ident),*]) => {$(
                let ratio = contrast(theme.$front(), theme.$back());
                if ratio < $least {
                    low.push(format!(
                        "dark {dark}: {} on {} is {ratio:.2}, needs {}",
                        stringify!($front), stringify!($back), $least
                    ));
                }
            )*};
        }
        on!(
            4.5,
            get_ink,
            [
                get_canvas,
                get_panel,
                get_inset,
                get_selected,
                get_accent_soft
            ]
        );
        on!(
            4.5,
            get_ink_2,
            [get_canvas, get_panel, get_inset, get_selected]
        );
        on!(4.5, get_on_ink, [get_ink, get_ink_hover]);
        on!(4.5, get_on_accent, [get_accent, get_accent_hover]);
        on!(
            4.5,
            get_accent_text,
            [get_panel, get_inset, get_accent_soft]
        );
        on!(4.5, get_on_danger, [get_danger, get_danger_hover]);
        on!(
            4.5,
            get_danger_text,
            [get_panel, get_inset, get_danger_soft]
        );
        on!(4.5, get_warning, [get_panel, get_inset, get_warning_bg]);
        on!(4.5, get_success, [get_panel, get_inset]);
        on!(4.5, get_on_dock, [get_dock, get_dock_2, get_dock_3]);
        on!(4.5, get_on_dock_2, [get_dock, get_dock_2]);
        on!(4.5, get_on_dock_danger, [get_dock]);
        on!(4.5, get_on_paper, [get_paper]);
        on!(4.5, get_on_paper_2, [get_paper]);
        on!(4.5, get_code_keyword, [get_panel, get_inset]);
        on!(4.5, get_code_string, [get_panel, get_inset]);
        on!(4.5, get_code_number, [get_panel, get_inset]);
        on!(4.5, get_ruler_text, [get_ruler_bg]);
        on!(3.0, get_control, [get_panel, get_inset]);
        on!(3.0, get_accent, [get_panel, get_dock]);
        on!(3.0, get_danger_edge, [get_panel]);
    }
    std::fs::remove_file(&file).ok();
    assert!(low.is_empty(), "{}", low.join("\n"));
}

/// With animations off nothing glides: every length of an animation is a multiple of `Theme.motion`, and what
/// turns by the clock looks at it first. `CLOCK` are the older files whose screens are still to be rebuilt.
#[test]
fn nothing_moves_with_animations_off() {
    const CLOCK: [&str; 2] = ["icons.slint", "states.slint"];
    let mut wrong = Vec::new();
    for folder in [ui(), ui().join("parts")] {
        for entry in std::fs::read_dir(folder).expect("ui") {
            let path = entry.expect("entry").path();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if name == "theme.slint" || !name.ends_with(".slint") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("read markup");
            let lines: Vec<&str> = source.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                let timed = line.contains("animate ") && line.contains("duration:");
                let clocked = line.contains("animation-tick()") && !CLOCK.contains(&name.as_str());
                let before = at
                    .checked_sub(1)
                    .and_then(|before| lines.get(before))
                    .copied();
                let looks = [Some(*line), before]
                    .into_iter()
                    .flatten()
                    .any(|line| line.contains("Theme.motion") || line.contains("Motion."));
                if (timed || clocked) && !looks {
                    wrong.push(format!("{name}:{}: {}", at + 1, line.trim()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
