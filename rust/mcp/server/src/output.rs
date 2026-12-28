use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use base64::Engine as _;
use rmcp::model::CallToolResult;
use serde_json::Value;

use crate::discovery::write_file_atomic;
use crate::result::ok_json;

/// Largest document `/files` or inline base64 transfer passes (64 MB).
pub const MAX_FILE_TRANSFER_BYTES: usize = 64 * 1024 * 1024;
/// Largest request body `/rpc` and `/mcp` read (128 MB).
pub const MAX_REQUEST_BODY_BYTES: usize = 2 * MAX_FILE_TRANSFER_BYTES;

/// Why a call with a file `path` is refused by a server that has no MCP root to write in.
pub const NO_ROOT_FILE_OUTPUT_ERROR: &str = "Writing files needs PAIRDRAW_MCP_ROOT, which this server was started without; omit path to get the data in the result";

const MAX_SYMLINK_DEPTH: usize = 16;
const MAX_ANCESTOR_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafePathResult {
    /// The user-provided normalized path (for display/error messages).
    pub resolved: PathBuf,
    /// The canonical realpath-validated path (for filesystem operations).
    pub real_path: PathBuf,
}

fn is_missing_path_error(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    ) || matches!(e.raw_os_error(), Some(2 | 20 | 40 | 62)) // ENOENT, ENOTDIR, ELOOP (Linux/macOS)
}

/// Lexically normalize a path (resolving `.` and `..`) against cwd if relative,
/// matching Node's `path.resolve`.
pub fn lexical_resolve(base: Option<&Path>, p: &Path) -> PathBuf {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(b) = base {
        b.join(p)
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    };
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = out.pop();
            }
            Component::Normal(seg) => out.push(seg),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(std::path::MAIN_SEPARATOR_STR)
    } else {
        out
    }
}

fn assert_narrow_root(root_path: &Path, original: &str) -> Result<(), String> {
    let normalized = lexical_resolve(None, root_path);
    let is_root = normalized.parent().is_none()
        || normalized.as_os_str() == "/"
        || normalized.as_os_str() == std::path::MAIN_SEPARATOR_STR;
    if is_root {
        return Err(format!(
            "Root path is too broad: \"{original}\" (resolved to \"{}\"). Specify a narrower PAIRDRAW_MCP_ROOT directory.",
            normalized.display()
        ));
    }
    Ok(())
}

fn resolve_real_ancestor(p: &Path) -> Result<(PathBuf, Vec<std::ffi::OsString>), String> {
    let mut current = lexical_resolve(None, p);
    let mut remainder: Vec<std::ffi::OsString> = Vec::new();
    for _ in 0..MAX_ANCESTOR_DEPTH {
        match dunce::canonicalize(&current) {
            Ok(real) => {
                remainder.reverse();
                return Ok((real, remainder));
            }
            Err(e) if is_missing_path_error(&e) => {
                let Some(parent) = current.parent().map(Path::to_path_buf) else {
                    remainder.reverse();
                    return Ok((current, remainder));
                };
                if parent == current {
                    remainder.reverse();
                    return Ok((current, remainder));
                }
                if let Some(name) = current.file_name() {
                    remainder.push(name.to_os_string());
                }
                current = parent;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(format!(
        "Path resolution depth limit exceeded (possible circular symlinks): {}",
        p.display()
    ))
}

fn assert_no_symlinks_in_remainder(
    real_ancestor: &Path,
    remainder: &[std::ffi::OsString],
) -> Result<(), String> {
    let mut current = real_ancestor.to_path_buf();
    for seg in remainder {
        current.push(seg);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "Path is outside the allowed root: symlink at {}",
                        current.display()
                    ));
                }
            }
            Err(e) if is_missing_path_error(&e) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

fn resolve_real_path(p: &Path) -> Result<PathBuf, String> {
    match dunce::canonicalize(p) {
        Ok(real) => Ok(real),
        Err(e) if is_missing_path_error(&e) => {
            let parent_dir = p.parent().unwrap_or_else(|| Path::new("/"));
            let base_name = p
                .file_name()
                .ok_or_else(|| format!("Invalid path: {}", p.display()))?;
            match dunce::canonicalize(parent_dir) {
                Ok(real_parent) => Ok(real_parent.join(base_name)),
                Err(e2) if is_missing_path_error(&e2) => {
                    let (real_ancestor, remainder) = resolve_real_ancestor(parent_dir)?;
                    assert_no_symlinks_in_remainder(&real_ancestor, &remainder)?;
                    let mut out = real_ancestor;
                    for seg in remainder {
                        out.push(seg);
                    }
                    out.push(base_name);
                    Ok(out)
                }
                Err(e2) => Err(e2.to_string()),
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

fn resolve_dangling_symlink(
    resolved: &Path,
    root: &str,
    real_root: &Path,
    symlink_depth: usize,
) -> Result<Option<PathBuf>, String> {
    match fs::symlink_metadata(resolved) {
        Ok(meta) => {
            if !meta.file_type().is_symlink() {
                return Ok(None);
            }
            let link_target = fs::read_link(resolved).map_err(|e| e.to_string())?;
            let link_dir = resolved.parent().unwrap_or_else(|| Path::new("/"));
            let resolved_target = if link_target.is_absolute() {
                lexical_resolve(None, &link_target)
            } else {
                lexical_resolve(Some(link_dir), &link_target)
            };
            let target_str = resolved_target.to_string_lossy();
            let target_res =
                resolve_safe_path_internal(&target_str, root, symlink_depth + 1, Some(real_root))?;
            Ok(Some(target_res.real_path))
        }
        Err(e) if is_missing_path_error(&e) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Whether a real path is `root` or lies below it. Windows keeps `\\?\` in front of a path that is too long for a person
/// to use, and its folder has none: both name the same drive.
fn lies_in(real_path: &Path, root: &Path) -> bool {
    match (drive(real_path), drive(root)) {
        (Some((one, below)), Some((other, folder))) => one == other && below.starts_with(folder),
        _ => real_path.starts_with(root),
    }
}

/// The drive of a path on Windows, and what follows it.
fn drive(path: &Path) -> Option<(u8, &Path)> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return None;
    };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            Some((letter.to_ascii_uppercase(), parts.as_path()))
        }
        _ => None,
    }
}

fn resolve_safe_path_internal(
    file_path: &str,
    root: &str,
    symlink_depth: usize,
    real_root_opt: Option<&Path>,
) -> Result<SafePathResult, String> {
    if symlink_depth >= MAX_SYMLINK_DEPTH {
        return Err(format!(
            "Symlink resolution depth limit exceeded (possible circular symlinks): {file_path}"
        ));
    }

    let normalized_root = lexical_resolve(None, Path::new(root));
    let raw_file = Path::new(file_path);
    let resolved = if raw_file.is_absolute() {
        lexical_resolve(None, raw_file)
    } else {
        lexical_resolve(Some(&normalized_root), raw_file)
    };

    let owned_real_root;
    let real_root = match real_root_opt {
        Some(r) => r,
        None => {
            assert_narrow_root(Path::new(root), root)?;
            let rr = match dunce::canonicalize(root) {
                Ok(r) => r,
                Err(e) if is_missing_path_error(&e) => {
                    let (anc, rem) = resolve_real_ancestor(Path::new(root))?;
                    let mut out = anc;
                    for seg in rem {
                        out.push(seg);
                    }
                    out
                }
                Err(e) => return Err(e.to_string()),
            };
            assert_narrow_root(&rr, root)?;
            owned_real_root = rr;
            &owned_real_root
        }
    };

    let real_path = match dunce::canonicalize(&resolved) {
        Ok(rp) => rp,
        Err(e) if is_missing_path_error(&e) => {
            if let Some(sym_real) =
                resolve_dangling_symlink(&resolved, root, real_root, symlink_depth)?
            {
                sym_real
            } else {
                resolve_real_path(&resolved)?
            }
        }
        Err(e) => return Err(e.to_string()),
    };

    if !lies_in(&real_path, real_root) {
        return Err(format!("Path is outside the allowed root: {root}"));
    }

    Ok(SafePathResult {
        resolved,
        real_path,
    })
}

/// Resolve `file_path` and verify it stays within `root` (with symlink & traversal checks),
/// matching `packages/mcp/src/tool/output.ts:resolveSafePath`.
pub fn resolve_safe_path(file_path: &str, root: &str) -> Result<SafePathResult, String> {
    resolve_safe_path_internal(file_path, root, 0, None)
}

/// Whether a tool's `path` argument names a file it writes, rather than data of its own.
pub fn writes_file_output(tool_name: &str) -> bool {
    matches!(
        tool_name,
        "export_svg"
            | "get_jsx"
            | "export_image"
            | "export_pdf"
            | "export_video"
            | "export"
            | "get_code"
    )
}

/// Write `content` to a path inside `root`, creating its folders, and return `{ written, byteLength }`.
pub fn write_inside_root(file_path: &str, root: &str, content: &[u8]) -> Result<Value, String> {
    let safe = resolve_safe_path(file_path, root)?;
    if let Some(parent) = safe.real_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        resolve_safe_path(&parent.to_string_lossy(), root)?;
    }
    write_file_atomic(&safe.real_path, content, false).map_err(|e| e.to_string())?;
    resolve_safe_path(&safe.real_path.to_string_lossy(), root)?;
    let mut obj = serde_json::Map::new();
    obj.insert(
        "written".to_owned(),
        Value::String(safe.resolved.to_string_lossy().into_owned()),
    );
    obj.insert("byteLength".to_owned(), Value::from(content.len() as u64));
    Ok(Value::Object(obj))
}

/// Extract file bytes from a tool result and write them inside `root`.
pub fn write_tool_output(
    tool_name: &str,
    result: &Value,
    file_path: &str,
    root: &str,
) -> Result<Option<CallToolResult>, String> {
    let bytes: Option<Vec<u8>> = match tool_name {
        "export_svg" => result
            .get("svg")
            .and_then(Value::as_str)
            .map(|s| s.as_bytes().to_vec()),
        "get_jsx" => result
            .get("jsx")
            .and_then(Value::as_str)
            .map(|s| s.as_bytes().to_vec()),
        "get_code" => result
            .get("jsx")
            .or_else(|| result.get("css"))
            .or_else(|| result.get("html"))
            .and_then(Value::as_str)
            .map(|s| s.as_bytes().to_vec()),
        "export_image" | "export_pdf" | "export_video" => result
            .get("base64")
            .and_then(Value::as_str)
            .map(|b64| {
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|e| format!("Invalid base64 data: {e}"))
            })
            .transpose()?,
        "export" => {
            if let Some(svg) = result.get("svg").and_then(Value::as_str) {
                Some(svg.as_bytes().to_vec())
            } else if let Some(b64) = result.get("base64").and_then(Value::as_str) {
                Some(
                    base64::engine::general_purpose::STANDARD
                        .decode(b64)
                        .map_err(|e| format!("Invalid base64 data: {e}"))?,
                )
            } else {
                None
            }
        }
        _ => None,
    };
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let summary = write_inside_root(file_path, root, &bytes)?;
    Ok(Some(ok_json(&summary, None)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_outside_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_string_lossy().into_owned();
        let err = resolve_safe_path("/etc/passwd", &root).unwrap_err();
        assert_eq!(err, format!("Path is outside the allowed root: {root}"));
    }

    #[test]
    fn rejects_broad_root() {
        let err = resolve_safe_path("a.fig", "/").unwrap_err();
        assert!(err.contains("Root path is too broad"));
    }

    #[test]
    fn allows_and_writes_inside_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_string_lossy().into_owned();
        let res = write_inside_root("sub/out.svg", &root, b"<svg/>").expect("write");
        assert_eq!(res["byteLength"].as_u64(), Some(6));
        let content = fs::read_to_string(dir.path().join("sub/out.svg")).expect("read");
        assert_eq!(content, "<svg/>");
    }

    /// Windows writes a real path as `\\?\C:\…`, which no agent and no list of files should show.
    #[test]
    fn a_real_path_is_written_as_a_person_writes_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_string_lossy().into_owned();
        fs::write(dir.path().join("there.fig"), "").expect("write");
        for name in ["there.fig", "new.fig"] {
            let found = resolve_safe_path(name, &root).expect("inside").real_path;
            assert!(!found.to_string_lossy().starts_with(r"\\?\"), "{found:?}");
        }
    }
    /// Only Windows writes such a path in another way than its folder.
    #[test]
    fn a_path_longer_than_a_person_can_use_is_written_twice() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_string_lossy().into_owned();
        let name = format!("{0}/{0}/{0}/out.svg", "a".repeat(100));
        for content in ["<svg/>", "<svg></svg>"] {
            write_inside_root(&name, &root, content.as_bytes()).expect("inside");
            let found = fs::read_to_string(dir.path().join(&name)).expect("read");
            assert_eq!(found, content);
        }
        let outside = format!("../{name}");
        let error = write_inside_root(&outside, &root, b"").expect_err("outside");
        assert_eq!(error, format!("Path is outside the allowed root: {root}"));
    }

    #[cfg(windows)]
    #[test]
    fn a_drive_is_the_same_however_it_is_written() {
        let root = Path::new(r"C:\work");
        assert!(lies_in(Path::new(r"\\?\C:\work\aux.svg"), root));
        assert!(lies_in(Path::new(r"C:\work"), root));
        assert!(!lies_in(Path::new(r"\\?\C:\workshop\a.svg"), root));
        assert!(!lies_in(Path::new(r"\\?\D:\work\a.svg"), root));
    }
}
