//! Every text of the app follows the chosen language.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    MainWindow, Panels, Props, U4, headless_app, headless_shell, headless_window,
    open_headless_session, snapshot_headless,
};
use slint::ComponentHandle as _;
use slint::platform::WindowEvent;
use ui_theme::locales_data::LOCALE_MESSAGES;
use ui_theme::messages::{MessageValue, Translation};
use ui_theme::native_messages::NATIVE_MESSAGES;

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

/// An empty design, and where it is.
fn design(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("pairdraw-language-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join(format!("{name}.pen"));
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");
    path.to_string_lossy().into_owned()
}

fn open_design(name: &str) {
    open_headless_session(
        Some(&design(name)),
        1280.0,
        900.0,
        ui_theme::theme::AppTheme::Light,
        LocalStorage::memory(),
    )
    .expect("open");
}

fn shows(label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .next()
        .is_some()
}

#[test]
fn the_open_design_panel_follows_each_change_of_language() {
    open_design("follow");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let app = headless_app().expect("app");
    app.borrow_mut()
        .add_rectangle(200.0, 150.0, 200.0, 150.0)
        .expect("layer");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().refresh_workspace();
    // The hand shares the dock's first button, which shows the tool in use.
    for event in [
        WindowEvent::KeyPressed { text: "h".into() },
        WindowEvent::KeyReleased { text: "h".into() },
    ] {
        window().window().dispatch_event(event);
    }
    // A text of the panel's file, and one that Rust sends.
    for (code, opacity, hand) in [
        ("en", "Opacity", "Hand"),
        ("id", "Opasitas", "Tangan"),
        ("ja", "不透明度", "手のひらツール"),
        ("de", "Deckkraft", "Hand"),
        ("en", "Opacity", "Hand"),
    ] {
        shell.borrow_mut().set_language(code);
        snapshot_headless(1.0).expect("frame");
        assert!(shows(opacity), "{code}: {opacity}");
        assert!(shows(hand), "{code}: {hand}");
    }
    the_page_panel_counts_the_variables_and_their_groups();
}

/// In the thread of the test above: a program has one window backend.
fn the_page_panel_counts_the_variables_and_their_groups() {
    open_design("counts");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let shell = headless_shell().expect("shell");
    for (code, one, two) in [
        ("en", "14 in 1 group", "292 in 2 groups"),
        ("de", "14 in 1 Gruppe", "292 in 2 Gruppen"),
        ("es", "14 en 1 grupo", "292 en 2 grupos"),
        ("fr", "14 dans 1 groupe", "292 dans 2 groupes"),
        ("id", "14 di 1 grup", "292 di 2 grup"),
        ("it", "14 in 1 gruppo", "292 in 2 gruppi"),
        ("ja", "1 グループに 14 件", "2 グループに 292 件"),
        ("pl", "14 w 1 grupie", "292 w grupach: 2"),
        ("ru", "14 в 1 группе", "292 в группах: 2"),
        ("zh-CN", "1 组共 14 个", "2 组共 292 个"),
    ] {
        shell.borrow_mut().set_language(code);
        for (variables, groups, text) in [(14, 1, one), (292, 2, two)] {
            let window = window();
            window.global::<U4>().set_var_count(variables);
            window.global::<Props>().set_variable_groups(groups);
            snapshot_headless(1.0).expect("frame");
            assert!(shows(text), "{code}: {text}");
        }
    }
}

/// The English messages of one language that read differently in it. A text that some message
/// keeps in English (`Frame` in Indonesian) says nothing, so it is left out.
struct English {
    texts: HashMap<&'static str, String>,
    /// Messages with `{name}` slots: the parts between the slots, and whether they hold numbers.
    parts: Vec<(Vec<&'static str>, bool, String)>,
}

impl English {
    fn of(locale: &str) -> Self {
        let translated: HashMap<(&str, &str), Vec<&'static str>> = LOCALE_MESSAGES
            .iter()
            .filter(|catalog| catalog.locale == locale)
            .flat_map(|catalog| {
                catalog.messages.iter().map(|(key, value)| {
                    let texts = match value {
                        Translation::Text(text) => vec![*text],
                        Translation::Plural(forms) => forms.iter().map(|(_, text)| *text).collect(),
                    };
                    ((catalog.namespace, *key), texts)
                })
            })
            .collect();
        let own = NATIVE_MESSAGES
            .iter()
            .flat_map(|message| match message.translation(locale) {
                Some(Translation::Text(text)) => vec![*text],
                Some(Translation::Plural(forms)) => forms.iter().map(|(_, text)| *text).collect(),
                None => Vec::new(),
            });
        let written: HashSet<&str> = translated.values().flatten().copied().chain(own).collect();
        let (mut texts, mut parts) = (HashMap::new(), Vec::new());
        let mut note = |text: &'static str, name: String| {
            if written.contains(text) {
                return;
            }
            if !text.contains('{') {
                texts.entry(text).or_insert(name);
                return;
            }
            let pieces: Vec<&'static str> = text
                .split('{')
                .map(|piece| piece.split_once('}').map_or(piece, |(_, rest)| rest))
                .collect();
            let letters: usize = pieces
                .iter()
                .map(|piece| piece.chars().filter(|c| c.is_alphabetic()).count())
                .sum();
            if letters >= 6 {
                let number = ["{count}", "{number}", "{used}", "{tokens}", "{children}"]
                    .iter()
                    .any(|slot| text.contains(slot));
                parts.push((pieces, number, name));
            }
        };
        for namespace in ui_theme::strings_data::MESSAGES {
            for message in namespace.messages {
                if !translated.contains_key(&(namespace.name, message.key)) {
                    continue;
                }
                let name = format!("{}.{}", namespace.name, message.key);
                let english: Vec<&'static str> = match message.value {
                    MessageValue::Text(text) | MessageValue::Params(text) => vec![text],
                    MessageValue::Count(forms) => forms.iter().map(|(_, text)| *text).collect(),
                };
                for text in english {
                    note(text, name.clone());
                }
            }
        }
        // The texts only the native app has.
        for message in NATIVE_MESSAGES {
            note(message.english, format!("native.{}", message.key));
        }
        Self { texts, parts }
    }

    /// The message `text` is the English of.
    fn message(&self, text: &str) -> Option<&str> {
        let whole = self.texts.get(text).map(String::as_str);
        whole.or_else(|| {
            let found = self.parts.iter().find(|(pieces, number, _)| {
                fits(text, pieces) && (!number || text.contains(|c: char| c.is_ascii_digit()))
            });
            found.map(|(_, _, name)| name.as_str())
        })
    }
}

/// Whether `text` is the pieces of a message with something in each slot.
fn fits(text: &str, pieces: &[&str]) -> bool {
    let [first, middle @ .., last] = pieces else {
        return false;
    };
    let Some(mut rest) = text
        .strip_prefix(first)
        .and_then(|rest| rest.strip_suffix(last))
    else {
        return false;
    };
    for piece in middle {
        let Some((_, after)) = rest.split_once(piece) else {
            return false;
        };
        rest = after;
    }
    true
}

/// Content that reads like a message, by the start of the places that show it: what the scenes name
/// their layers, properties, files and variables, and the styles of a font.
const CONTENT: &[(&str, &[&str])] = &[
    ("ctx-", &["Archive", "Button", "Regular", "Toolbar"]),
    ("dp-", &["Regular", "Slice", "Text"]),
    ("recovery", &["Design tokens", "Landing page"]),
    // The names of the actions are the agent's, in English.
    ("set-actions", &["Export"]),
    // The key, as it is printed on keyboards, like Backspace and Shift.
    #[cfg(not(target_os = "macos"))]
    ("sh-shortcuts", &["Delete"]),
    ("u13-", &["Regular", "Title"]),
    (
        "u14-",
        &[
            "Action", "Button", "Content", "Icon", "Regular", "Size", "Small", "Switch", "Type",
        ],
    ),
    (
        "u15-",
        &[
            "Dark", "Default", "Light", "Sign in", "Theme", "label", "tokens",
        ],
    ),
    ("u16-", &["Button", "Home", "List"]),
    ("u17-", &["Medium", "Regular", "Sticky", "Title"]),
    (
        "u3-",
        &[
            "Black", "Bold", "Frame", "Light", "Medium", "Regular", "Thin", "Title",
        ],
    ),
    ("u4-", &["New collection"]),
    ("u9-", &["Button"]),
    ("ui5-", &["Regular", "https://example.com/docs"]),
    ("ui5-home", &["Mobile app"]),
    (
        "ui5-layers-kinds",
        &[
            "Component",
            "Group",
            "Hidden",
            "Line",
            "Mask",
            "Section",
            "Star",
            "Text",
            "Triangle",
            "Vector",
        ],
    ),
];

/// Panels, menus and dialogs, by the shot state that opens each.
const PLACES: &[&str] = &[
    "ctx-auto-frame",
    "ctx-component",
    "ctx-corner-sub",
    "ctx-empty",
    "ctx-guide",
    "ctx-image",
    "ctx-instance",
    "ctx-layers",
    "ctx-pages",
    "ctx-pages-hover",
    "ctx-rect",
    "ctx-sub-arrange",
    "ctx-sub-copy-paste-as",
    "ctx-text",
    "disk-change",
    "dp-al-child",
    "dp-autolayout",
    "dp-component",
    "dp-empty",
    "dp-frame",
    "dp-image",
    "dp-layer-type",
    "dp-multi",
    "dp-rect",
    "dp-section",
    "dp-slice",
    "dp-star",
    "dp-text",
    "dp-to-frame",
    "home-empty",
    "home-recent",
    "icon-picker-empty",
    "icon-picker-failed",
    "icon-picker-hint",
    "icon-picker-loading",
    "icon-swap",
    "icon-tour",
    "palette",
    "palette-search",
    "recovery",
    "save-failure",
    "set-actions",
    "set-assistants",
    "set-assistants-error",
    "set-assistants-off",
    "set-canvas",
    "set-files",
    "set-fonts",
    "set-images",
    "set-images-keys",
    "set-images-locked",
    "set-images-testing",
    "set-images-wrong",
    "set-log",
    "set-log-empty",
    "set-look",
    "set-nothing",
    "set-search",
    "set-shortcuts",
    "set-toolbar",
    "settings",
    "sh-appearance",
    "sh-editor",
    "sh-shortcuts",
    "sh-zoom",
    "topbar",
    "u13-color-hsb",
    "u13-color-hsl",
    "u13-effect-drop-shadow",
    "u13-effect-noise-mono",
    "u13-gradient-type-menu",
    "u13-image-error",
    "u13-image-set",
    "u13-image-tile",
    "u13-image-upload",
    "u13-image-url",
    "u13-mesh",
    "u13-selection-colors",
    "u13-selection-colors-picker",
    "u13-stroke-dash",
    "u13-stroke-gradient",
    "u13-style-definition",
    "u13-style-fill-list",
    "u13-style-fill-name",
    "u13-style-text-list",
    "u13-wide-gamut",
    "u14-behaviour-add",
    "u14-bound-row",
    "u14-component-add-menu",
    "u14-component-rows",
    "u14-component-swap-popover",
    "u14-component-text-popover",
    "u14-exposed-nested",
    "u14-instance-overridden",
    "u14-instance-properties",
    "u14-link-menu",
    "u14-override-marker",
    "u14-set-rows",
    "u14-slot-add-popover",
    "u14-slot-authoring",
    "u14-slot-settings",
    "u14-swap-picker",
    "u14-value-list",
    "u14-variant-conflict",
    "u14-variant-instance",
    "u15-binding-picker",
    "u15-binding-picker-bound",
    "u15-bound-field-tooltip",
    "u15-bound-fields",
    "u15-css-sync-drift",
    "u15-css-sync-menu-linked",
    "u15-css-sync-review",
    "u15-dialog-add-menu",
    "u15-dialog-alias",
    "u15-dialog-cell-edit",
    "u15-dialog-collection-menu",
    "u15-dialog-empty",
    "u15-dialog-formula",
    "u15-dialog-complete",
    "u15-dialog-mode-menu",
    "u15-dialog-multi-select",
    "u15-dialog-name-edit",
    "u15-dialog-row-menu",
    "u15-dialog-row-menu-move",
    "u15-export-format-menu",
    "u15-export-menu",
    "u15-import-mapping",
    "u15-mode-menu",
    "u16-action-list",
    "u16-animation-list",
    "u16-conditional",
    "u16-destination-list",
    "u16-easing-list",
    "u16-empty",
    "u16-navigate",
    "u16-preview-bar",
    "u16-scroll-needs-clip",
    "u16-scroll-position",
    "u16-scroll-settings",
    "u16-set-variable-number",
    "u16-trigger-list",
    "u17-code",
    "u17-export-empty",
    "u17-export-several",
    "u17-lint",
    "u17-lint-empty",
    "u17-lint-hover",
    "u17-lint-open",
    "u17-lint-rules",
    "u17-memory-learn",
    "u17-memory-rules",
    "u17-missing-font",
    "u17-missing-font-open",
    "u17-opentype",
    "u17-opentype-all",
    "u17-replace-fonts",
    "u17-shape-picker",
    "u17-shape-with-text",
    "u17-sticky",
    "u17-typography",
    "u18-about",
    "u18-canvas-failed",
    "u18-home-context-menu",
    "u18-home-design-systems",
    "u18-home-draft-question",
    "u18-home-drafts",
    "u18-home-entry-menu",
    "u18-home-list",
    "u18-home-multi-select",
    "u18-home-open-failed",
    "u18-home-search-none",
    "u18-loading",
    "u18-tab-rename",
    "u18-tabs-overflow",
    "u18-toolbar-menu",
    "u18-toolbar-settings",
    "u18-wide-gamut",
    "u18b-composer",
    "u18b-delete",
    "u18b-empty",
    "u18b-filters",
    "u18b-long",
    "u18b-panel",
    "u18b-pin-hover",
    "u18b-pin-menu",
    "u18b-region",
    "u18b-resolved",
    "u18b-row-hover",
    "u18b-row-menu",
    "u18b-stroke",
    "u18b-thread",
    "u3-autolayout",
    "u3-color",
    "u3-font",
    "u3-layers",
    "u3-multi",
    "u3-pages",
    "u3-rect",
    "u3-text",
    "u3-weight",
    "u4-comment",
    "u4-component",
    "u4-lint",
    "u4-prototype",
    "u4-variables",
    "u6-code-tab",
    "u6-color-model-menu",
    "u6-import-prompt",
    "u7-browser-open",
    "u7-browser-shot",
    "u8-photos",
    "u8-prompt",
    "u9-assets",
    "u9-library",
    "u9-update",
    "ui5-find-empty",
    "ui5-find-list",
    "ui5-find-no-match",
    "ui5-home",
    "ui5-layers-kinds",
    "ui5-layers-tab",
    "ui5-link-existing",
    "ui5-link-new",
    "ui5-menu-add",
    "ui5-menu-linked",
    "ui5-rename-initial",
    "ui5-sidebar",
    "ui5-sidebar-text",
    "ui5-ui-hidden",
    "unsaved",
];

/// The texts of `place` after the language changed to `locale` while it showed.
fn texts_of(place: &str, locale: &str, file: &str) -> Vec<String> {
    let picture = std::env::temp_dir().join(format!(
        "pairdraw-language-{}/{locale}-{place}.png",
        std::process::id()
    ));
    let run = Command::new(env!("CARGO_BIN_EXE_pairdraw-desktop"))
        .args(["--theme", "light", "--size", "1280x900", "--texts"])
        .args(["--locale", locale, "--shot"])
        .arg(&picture)
        .args([place, file])
        .output()
        .expect("run");
    assert!(
        run.status.success(),
        "{place}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("text "))
        .map(str::to_owned)
        .collect()
}

/// The English texts of every place in `locale`, as `place: text (message)`.
fn english_left(locale: &str) -> Vec<String> {
    let english = English::of(locale);
    let file = design(&format!("left-{locale}"));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut left: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut left = Vec::new();
                    loop {
                        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(place) = PLACES.get(at) else {
                            return left;
                        };
                        let texts = texts_of(place, locale, &file);
                        assert!(!texts.is_empty(), "{place} shows no text");
                        for text in texts {
                            let content = CONTENT.iter().any(|(start, words)| {
                                place.starts_with(start) && words.contains(&text.as_str())
                            });
                            if content {
                                continue;
                            }
                            if let Some(message) = english.message(&text) {
                                left.push(format!("{place}: {text:?} ({message})"));
                            }
                        }
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("worker"))
            .collect()
    });
    left.sort();
    left.dedup();
    left
}

#[test]
fn no_english_is_left_in_indonesian() {
    let left = english_left("id");
    assert!(left.is_empty(), "{}", left.join("\n"));
}

#[test]
fn no_english_is_left_in_japanese() {
    let left = english_left("ja");
    assert!(left.is_empty(), "{}", left.join("\n"));
}

/// The files with `extension` below `folder` that make the window, not its shots.
fn sources(folder: &std::path::Path, extension: &str, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("folder") {
        let path = entry.expect("entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // `gallery.slint` and `samples/` draw the parts with the drawings' words for `ui-shot.sh`;
        // the app shows neither.
        if name == "gallery.slint" || name == "samples" {
            continue;
        }
        if path.is_dir() {
            sources(&path, extension, found);
        } else if path.extension().is_some_and(|held| held == extension)
            && !name.contains("shot")
            && !name.contains("tests")
        {
            found.push(path);
        }
    }
}

/// A native text stands in the sources only as the English of its own message. Some of its places
/// show in no shot (a notice, a file dialog), so the sources are read.
#[test]
fn no_native_text_is_written_without_its_message() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut files, mut left) = (Vec::new(), Vec::new());
    sources(&root.join("ui"), "slint", &mut files);
    sources(&root.join("src/shell"), "rs", &mut files);
    files.extend(["shell.rs", "clipboard.rs"].map(|name| root.join("src").join(name)));
    assert!(files.len() > 40, "{}", files.len());
    for file in files {
        let source = std::fs::read_to_string(&file).expect("read");
        let source = source.split("#[cfg(test)]").next().unwrap_or_default();
        for message in NATIVE_MESSAGES {
            // One word is also a name or a key (`Menu`, `image`). Of a text with slots, a
            // `format!` would hold the start and a slot.
            let start = message.english.split('{').next().unwrap_or_default();
            if !start.trim().contains(' ') && message.key != "exported" {
                continue;
            }
            let end = if start == message.english { '"' } else { '{' };
            let quoted = format!("\"{start}{end}");
            for (at, _) in source.match_indices(&quoted) {
                let line = source[..at].rsplit('\n').next().unwrap_or_default();
                // The key stands before it, or after it where an engine's text picks the key.
                let near = |text: &str| {
                    let keys = NATIVE_MESSAGES
                        .iter()
                        .filter(|other| other.english.starts_with(start));
                    { keys }.any(|other| text.contains(&format!("\"{}\"", other.key)))
                };
                let before = source[..at]
                    .char_indices()
                    .rev()
                    .nth(200)
                    .map_or(0, |(at, _)| at);
                let after = source[at..].find('\n').map_or(source.len(), |end| at + end);
                if !near(&source[before..after]) && !line.trim_start().starts_with("//") {
                    let line = source[..at].matches('\n').count() + 1;
                    let name = file.strip_prefix(root).unwrap_or(&file).display();
                    left.push(format!("{name}:{line}: {quoted} (native.{})", message.key));
                }
            }
        }
    }
    assert!(left.is_empty(), "{}", left.join("\n"));
}

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// The first frame of a window and the opening of the design panel, in milliseconds
/// (`cargo test --test language -- --ignored --nocapture`).
#[test]
#[ignore = "prints times, asserts nothing"]
fn time_the_first_frame_and_the_design_panel() {
    let (mut first, mut panel) = (Vec::new(), Vec::new());
    for _ in 0..25 {
        let start = Instant::now();
        open_design("time");
        snapshot_headless(1.0).expect("frame");
        first.push(start.elapsed().as_secs_f64() * 1000.0);
        let ui = window();
        let panels = ui.global::<Panels>();
        panels.invoke_choose_view("file".into());
        let app = headless_app().expect("app");
        app.borrow_mut()
            .add_rectangle(200.0, 150.0, 200.0, 150.0)
            .expect("layer");
        snapshot_headless(1.0).expect("frame");
        mock_elapsed_time(Duration::from_millis(500));
        let start = Instant::now();
        panels.invoke_choose_view("design".into());
        snapshot_headless(1.0).expect("frame");
        panel.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "first frame {:.2} ms, design panel {:.2} ms (medians of {})",
        median(first.clone()),
        median(panel),
        first.len()
    );
}
