//! Document path and save-destination rules (`src/app/document/io/names.ts`,
//! `src/app/automation/bridge/file-handlers.ts`).

use std::path::Path;

/// `DOCUMENT_EXTENSIONS[kind]`: Figma's `.fig` for a design, FigJam's `.jam` for a board; an
/// unknown kind stringifies as `undefined`, as the template literal does in TypeScript.
pub fn document_extension(kind: &str) -> &'static str {
    match kind {
        "design" => "fig",
        "board" => "jam",
        _ => "undefined",
    }
}

pub fn is_fig_archive_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".fig") || lower.ends_with(".jam")
}

/// `filename(path)` (pathe/utils): the last segment before its last dot.
pub fn filename(path: &str) -> Option<String> {
    let replaced = path.replace('\\', "/");
    let base = replaced.rsplit('/').next().unwrap_or(&replaced);
    if base.is_empty() {
        return None;
    }
    match base.rfind('.') {
        Some(at) if at > 0 => Some(base[..at].to_owned()),
        _ => Some(base.to_owned()),
    }
}

/// `basename(path)` (pathe): the last non-empty slash segment.
pub fn basename(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    replaced
        .split('/')
        .rev()
        .find(|segment| !segment.is_empty())
        .unwrap_or("")
        .to_owned()
}

/// `dirname(path)` (pathe, POSIX).
pub fn dirname(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let trimmed = replaced.strip_suffix('/').unwrap_or(&replaced);
    let segments: Vec<&str> = trimmed.split('/').collect();
    let joined = if segments.len() <= 1 {
        String::new()
    } else {
        segments[..segments.len() - 1].join("/")
    };
    if joined.is_empty() {
        if path.starts_with('/') {
            "/".to_owned()
        } else {
            ".".to_owned()
        }
    } else {
        joined
    }
}

/// `normalizeString` from pathe's POSIX path implementation.
fn normalize_string(path: &str, allow_above_root: bool) -> String {
    let chars: Vec<char> = path.chars().collect();
    let mut res = String::new();
    let mut last_segment_length: i64 = 0;
    let mut last_slash: i64 = -1;
    let mut dots: i32 = 0;
    let mut current = '\0';
    for index in 0..=chars.len() {
        if index < chars.len() {
            current = chars[index];
        } else if current == '/' {
            break;
        } else {
            current = '/';
        }
        if current == '/' {
            let index_i = index as i64;
            if last_slash == index_i - 1 || dots == 1 {
                // Skip.
            } else if dots == 2 {
                let is_dot_segment =
                    res.len() < 2 || last_segment_length != 2 || !res.ends_with("..");
                if is_dot_segment {
                    if res.len() > 2 {
                        match res.rfind('/') {
                            Some(at) => {
                                res.truncate(at);
                                let previous = res.rfind('/').map_or(-1, |value| value as i64);
                                last_segment_length = res.len() as i64 - 1 - previous;
                            }
                            None => {
                                res.clear();
                                last_segment_length = 0;
                            }
                        }
                        last_slash = index_i;
                        dots = 0;
                        continue;
                    } else if !res.is_empty() {
                        res.clear();
                        last_segment_length = 0;
                        last_slash = index_i;
                        dots = 0;
                        continue;
                    }
                }
                if allow_above_root {
                    if res.is_empty() {
                        res.push_str("..");
                    } else {
                        res.push_str("/..");
                    }
                    last_segment_length = 2;
                }
            } else {
                let start = usize::try_from(last_slash + 1).unwrap_or(0);
                let slice: String = chars[start..index].iter().collect();
                if res.is_empty() {
                    res = slice;
                } else {
                    res.push('/');
                    res.push_str(&slice);
                }
                last_segment_length = index_i - last_slash - 1;
            }
            last_slash = index_i;
            dots = 0;
        } else if current == '.' && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
    }
    res
}

/// `normalize(path)` (pathe, POSIX).
fn is_pathe_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.first() != Some(&b'/') {
        return false;
    }
    if bytes.get(1) != Some(&b'/') {
        return true;
    }
    bytes.get(2).is_some_and(|byte| *byte != b'.')
}

fn normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let path = path.replace('\\', "/");
    let is_unc = path.starts_with("//");
    let is_absolute = is_pathe_absolute(&path);
    let trailing = path.ends_with('/');
    let mut normalized = normalize_string(&path, !is_absolute);
    if normalized.is_empty() {
        if is_absolute {
            return "/".to_owned();
        }
        return if trailing {
            "./".to_owned()
        } else {
            ".".to_owned()
        };
    }
    if trailing {
        normalized.push('/');
    }
    if is_unc {
        if !is_absolute {
            return format!("//./{normalized}");
        }
        return format!("//{normalized}");
    }
    if is_absolute && !normalized.starts_with('/') {
        format!("/{normalized}")
    } else {
        normalized
    }
}

/// `join(...)` (pathe, POSIX).
pub fn join_path(dir: &str, file: &str) -> String {
    let mut path = String::new();
    for segment in [dir, file] {
        if segment.is_empty() {
            continue;
        }
        if path.is_empty() {
            path.push_str(segment);
            continue;
        }
        let path_trailing = path.ends_with('/');
        let segment_leading = segment.starts_with('/');
        if path_trailing && segment_leading {
            path.push_str(&segment[1..]);
        } else if path_trailing || segment_leading {
            path.push_str(segment);
        } else {
            path.push('/');
            path.push_str(segment);
        }
    }
    normalize(&path)
}

pub fn document_file_name(name: &str, kind: &str) -> String {
    format!("{name}.{}", document_extension(kind))
}

/// `documentPathFor(path, kind)`: `notes.pen` -> `notes.fig`.
pub fn document_path_for(path: &str, kind: &str) -> String {
    let name = filename(path)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Untitled".into());
    join_path(&dirname(path), &document_file_name(&name, kind))
}

/// `documentNameFromFigPath(path)`: file name without extension, `Untitled` when empty.
pub fn document_name_from_fig_path(path: &str) -> String {
    filename(path)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Untitled".into())
}

/// `downloadNameFromPath(path)`.
pub fn download_name_from_path(path: &str) -> String {
    let base = basename(path);
    if base.is_empty() {
        "Untitled.fig".into()
    } else {
        base
    }
}

/// `figDownloadName(fileName, sourceFormat)`.
pub fn fig_download_name(file_name: &str, source_format: &str) -> String {
    if source_format == "fig" {
        file_name.to_owned()
    } else {
        let stem = filename(file_name).unwrap_or_else(|| file_name.to_owned());
        format!("{stem}.fig")
    }
}

pub fn has_document_extension(path: &str, kind: &str) -> bool {
    let extension = format!(".{}", document_extension(kind));
    path.to_lowercase().ends_with(&extension)
}

/// `assertAutomationSaveDestination`: saving a document writes only its own extension.
pub fn assert_automation_save_destination(
    path: &str,
    kind: &str,
    current_path: Option<&str>,
) -> Result<(), String> {
    if has_document_extension(path, kind) {
        return Ok(());
    }
    let extension = document_extension(kind);
    let target = document_path_for(path, kind);
    match current_path {
        Some(current) if !current.is_empty() => Err(format!(
            "Cannot save to \"{path}\": only .{extension} files can be saved. Save to \"{target}\" instead."
        )),
        _ => Err(format!(
            "Cannot save to \"{path}\": only .{extension} files can be saved. Save to \"{target}\" instead."
        )),
    }
}

/// `assertAutomationSaveDestination` for a document open from a source of another kind.
pub fn assert_automation_source_save_destination(
    document_name: &str,
    current: &str,
    kind: &str,
) -> Result<(), String> {
    if has_document_extension(current, kind) {
        return Ok(());
    }
    let extension = document_extension(kind);
    let target = document_path_for(current, kind);
    Err(format!(
        "\"{document_name}\" is open from \"{current}\", which cannot be saved: only .{extension} files can be. Save to \"{target}\" instead."
    ))
}

/// `unsavedDocumentError`: an unsaved document has no path to save to.
pub fn unsaved_document_error(name: &str, kind: &str, source_path: Option<&str>) -> String {
    let extension = document_extension(kind);
    match source_path {
        Some(source) if !source.is_empty() => format!(
            "\"{name}\" was opened from \"{source}\", which cannot be saved. Save to \"{}\" instead.",
            document_path_for(source, kind)
        ),
        _ => format!(
            "\"{name}\" has not been saved to a file yet; save it to a path ending in .{extension}"
        ),
    }
}

/// `closeFile` unsaved-change refusal.
pub fn unsaved_close_error(name: &str) -> String {
    format!(
        "\"{name}\" has unsaved changes. Save or discard them: CLI --save or --discard, MCP unsaved \"save\" or \"discard\""
    )
}

/// The file name a document saves under for a given path, or `None` for an unwritable copy.
pub fn in_place_save_name(
    path: Option<&str>,
    handle_name: Option<&str>,
    is_tauri: bool,
) -> Option<String> {
    if is_tauri {
        return path.filter(|path| !path.is_empty()).map(str::to_owned);
    }
    handle_name
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Whether `path` has no directory component (`file_name` is also its parent).
pub fn parent_of(path: &str) -> Option<&Path> {
    Path::new(path).parent()
}

/// Writes document bytes through the desktop services' atomic writer (never a second write path).
pub fn write_document_bytes(
    path: &str,
    bytes: &[u8],
) -> Result<(), desktop_services::atomic_write::WriteDocumentError> {
    desktop_services::atomic_write::write_document_bytes(Path::new(path), bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_match_pathe() {
        assert_eq!(document_name_from_fig_path("/a/b/Design.fig"), "Design");
        assert_eq!(document_name_from_fig_path("/a/b/.fig"), ".fig");
        assert_eq!(document_name_from_fig_path(""), "Untitled");
        assert_eq!(
            document_path_for("/a/b/notes.pen", "design"),
            "/a/b/notes.fig"
        );
        assert_eq!(
            document_path_for("/a/b/notes.pen", "board"),
            "/a/b/notes.jam"
        );
        assert_eq!(document_path_for("notes.pen", "board"), "notes.jam");
        assert!(is_fig_archive_name("X.JAM"));
        assert!(!is_fig_archive_name("a.pen"));
        assert_eq!(download_name_from_path("/a/b/"), "b");
        assert_eq!(download_name_from_path("/"), "Untitled.fig");
        assert_eq!(fig_download_name("a.pen", "pen"), "a.fig");
        assert_eq!(fig_download_name("a.jam", "fig"), "a.jam");
    }

    #[test]
    fn save_destination_messages() {
        assert!(assert_automation_save_destination("/a/b.FIG", "design", None).is_ok());
        assert_eq!(
            assert_automation_save_destination("/a/b.pen", "design", None),
            Err(
                "Cannot save to \"/a/b.pen\": only .fig files can be saved. Save to \"/a/b.fig\" instead."
                    .into()
            )
        );
        assert_eq!(
            unsaved_document_error("Untitled", "design", None),
            "\"Untitled\" has not been saved to a file yet; save it to a path ending in .fig"
        );
        assert_eq!(
            unsaved_close_error("Untitled"),
            "\"Untitled\" has unsaved changes. Save or discard them: CLI --save or --discard, MCP unsaved \"save\" or \"discard\""
        );
    }
}
