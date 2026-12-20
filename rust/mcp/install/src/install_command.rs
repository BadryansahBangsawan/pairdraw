//! How to install this server version globally with the package manager that runs it:
//! `packages/mcp/src/server/install-command.ts` and the parts of `package-manager-detector`
//! 1.8.0 it uses (`getUserAgent`, `detect` and `resolveCommand(agent, 'global', ...)`).

use std::path::{Path, PathBuf};

const AGENTS: [&str; 10] = [
    "npm",
    "yarn",
    "yarn@berry",
    "pnpm",
    "pnpm@6",
    "pnpm-rush",
    "bun",
    "deno",
    "nub",
    "aube",
];

/// Install metadata paths in the order the detector checks them; the third is whether it is a
/// directory (paths ending in `/`).
const INSTALL_METADATA: [(&str, &str, bool); 10] = [
    ("node_modules/.aube/", "aube", true),
    ("node_modules/.deno/", "deno", true),
    ("node_modules/.pnpm/", "pnpm", true),
    ("node_modules/.yarn-state.yml", "yarn", false),
    ("node_modules/.yarn_integrity", "yarn", false),
    ("node_modules/.package-lock.json", "npm", false),
    (".pnp.cjs", "yarn", false),
    (".pnp.js", "yarn", false),
    ("bun.lock", "bun", false),
    ("bun.lockb", "bun", false),
];

const LOCKS: [(&str, &str); 11] = [
    ("aube-lock.yaml", "aube"),
    ("aube-workspace.yaml", "aube"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
    ("deno.lock", "deno"),
    ("nub.lock", "nub"),
    ("pnpm-lock.yaml", "pnpm"),
    ("pnpm-workspace.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
];

const STRATEGIES: [&str; 4] = [
    "install-metadata",
    "lockfile",
    "packageManager-field",
    "devEngines-field",
];

fn path_exists(path: &Path, dir: bool) -> bool {
    std::fs::metadata(path)
        .map(|metadata| {
            if dir {
                metadata.is_dir()
            } else {
                metadata.is_file()
            }
        })
        .unwrap_or(false)
}

fn agents_contains(name: &str) -> bool {
    AGENTS.contains(&name)
}

/// `getUserAgent()`: the package manager npm reports running it, when known.
fn get_user_agent(user_agent: Option<&str>) -> Option<&'static str> {
    let user_agent = user_agent.filter(|value| !value.is_empty())?;
    let name = user_agent.split('/').next().unwrap_or("");
    AGENTS.iter().copied().find(|agent| *agent == name)
}

/// A version string reduced to its first `\d+(\.\d+){0,2}` match, or the whole string when it
/// has no digits.
fn handle_version(version: &str) -> String {
    let bytes = version.as_bytes();
    let mut start = None;
    for (index, byte) in bytes.iter().enumerate() {
        if byte.is_ascii_digit() {
            start = Some(index);
            break;
        }
    }
    let Some(start) = start else {
        return version.to_owned();
    };
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    for _ in 0..2 {
        if end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
            end += 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
        } else {
            break;
        }
    }
    version[start..end].to_owned()
}

/// `Number.parseInt(text)`: leading whitespace, optional sign and digits; `None` for NaN.
fn parse_int_prefix(text: &str) -> Option<i64> {
    let trimmed = text.trim_start();
    let (sign, rest) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok().map(|value| value * sign)
}

/// `getNameAndVer(pkg)` for a parsed `package.json`.
fn name_and_version(pkg: &serde_json::Value) -> Result<Option<(String, Option<String>)>, ()> {
    if let Some(package_manager) = pkg.get("packageManager").and_then(|value| value.as_str()) {
        let raw = package_manager.strip_prefix('^').unwrap_or(package_manager);
        let mut parts = raw.split('@');
        let name = parts.next().unwrap_or("").to_owned();
        let version = parts.next().map(handle_version);
        return Ok(Some((name, version)));
    }
    let dev_engines = pkg
        .get("devEngines")
        .and_then(|value| value.get("packageManager"));
    if let Some(name) = dev_engines
        .and_then(|value| value.get("name"))
        .and_then(|value| value.as_str())
    {
        let version = match dev_engines.and_then(|value| value.get("version")) {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(text)) => Some(handle_version(text)),
            // A non-string version throws inside the detector's try block.
            Some(_) => return Err(()),
        };
        return Ok(Some((name.to_owned(), version)));
    }
    Ok(None)
}

/// `handlePackageManager(filepath)`: reads `package.json` and resolves the agent it names.
fn handle_package_manager(package_json: &Path) -> Option<(String, String)> {
    let content = std::fs::read_to_string(package_json).ok()?;
    let pkg: serde_json::Value = serde_json::from_str(&content).ok()?;
    let (name, version) = name_and_version(&pkg).ok()??;
    if name == "yarn"
        && let Some(version) = &version
        && parse_int_prefix(version).is_some_and(|major| major > 1)
    {
        return Some(("yarn".to_owned(), "yarn@berry".to_owned()));
    }
    if name == "pnpm"
        && version.is_some()
        && parse_int_prefix(version.as_deref().unwrap_or("")).is_some_and(|major| major < 7)
    {
        return Some(("pnpm".to_owned(), "pnpm@6".to_owned()));
    }
    if agents_contains(&name) {
        return Some((name.clone(), name));
    }
    None
}

/// `parsePackageJson(filepath)`: `None` when there is no package.json or it names no agent.
fn parse_package_json(dir: &Path) -> Option<(String, String)> {
    let file = dir.join("package.json");
    if !path_exists(&file, false) {
        return None;
    }
    handle_package_manager(&file)
}

/// `path.resolve`: an absolute, lexically normalised path without following symlinks.
fn resolve_path(cwd: &Path) -> PathBuf {
    let joined = if cwd.is_absolute() {
        cwd.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(cwd)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            std::path::Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            std::path::Component::RootDir => out.push(std::path::MAIN_SEPARATOR_STR),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::Normal(part) => out.push(part),
        }
    }
    out
}

/// The directories `path.resolve(cwd)` names and its ancestors, excluding the filesystem root.
fn lookup(cwd: &Path) -> Vec<PathBuf> {
    let mut directory = resolve_path(cwd);
    let mut out = Vec::new();
    while let Some(parent) = directory.parent() {
        out.push(directory.clone());
        directory = parent.to_path_buf();
    }
    out
}

/// `detect({ strategies })`: `(name, agent)` of the package manager that runs here.
fn detect(cwd: &Path) -> Option<(String, String)> {
    for directory in lookup(cwd) {
        for strategy in STRATEGIES {
            match strategy {
                "lockfile" => {
                    if path_exists(&directory.join("rush.json"), false) {
                        return Some(("pnpm".to_owned(), "pnpm-rush".to_owned()));
                    }
                    for (lock, name) in LOCKS {
                        if path_exists(&directory.join(lock), false) {
                            return Some(match parse_package_json(&directory) {
                                Some(result) => result,
                                None => (name.to_owned(), name.to_owned()),
                            });
                        }
                    }
                }
                "packageManager-field" | "devEngines-field" => {
                    if let Some(result) = parse_package_json(&directory) {
                        return Some(result);
                    }
                }
                "install-metadata" => {
                    for (metadata, name, dir) in INSTALL_METADATA {
                        if path_exists(&directory.join(metadata), dir) {
                            let agent = if name == "yarn" {
                                if metadata.ends_with(".yarn_integrity") {
                                    "yarn"
                                } else {
                                    "yarn@berry"
                                }
                            } else {
                                name
                            };
                            return Some((name.to_owned(), agent.to_owned()));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// `resolveCommand(agent, 'global', [package])`, joined with spaces; `None` when the agent has
/// no global command.
fn resolve_global_command(agent: &str, package: &str) -> Option<String> {
    let (command, args): (&str, &[&str]) = match agent {
        "npm" | "yarn@berry" => ("npm", &["i", "-g"]),
        "yarn" => ("yarn", &["global", "add"]),
        "pnpm" | "pnpm@6" => ("pnpm", &["add", "-g"]),
        "pnpm-rush" => ("rush-pnpm", &["add", "-g"]),
        "bun" => ("bun", &["add", "-g"]),
        "aube" => ("aube", &["add", "-g"]),
        "deno" => ("deno", &["install", "-g"]),
        "nub" => ("nub", &["add", "-g"]),
        _ => return None,
    };
    let mut parts = Vec::with_capacity(args.len() + 2);
    parts.push(command);
    parts.extend_from_slice(args);
    parts.push(package);
    Some(parts.join(" "))
}

/// How to install `version` globally, with the given npm user agent (if any) and working folder.
pub fn install_command_in(version: &str, user_agent: Option<&str>, cwd: &Path) -> String {
    let package = format!("@pairdraw/mcp@{version}");
    let agent = get_user_agent(user_agent)
        .map(str::to_owned)
        .or_else(|| detect(cwd).map(|(_, agent)| agent))
        .unwrap_or_else(|| "npm".to_owned());
    resolve_global_command(&agent, &package).unwrap_or_else(|| format!("npm install -g {package}"))
}

/// How to install `version` globally with the package manager that runs this process.
pub fn install_command(version: &str) -> String {
    let user_agent = std::env::var("npm_config_user_agent").ok();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    install_command_in(version, user_agent.as_deref(), &cwd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let base = std::env::temp_dir()
                .join(format!("pairdraw-mcp-command-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).expect("create scratch");
            Self(base)
        }

        fn file(&self, path: &str, content: &str) {
            let file = self.0.join(path);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent).expect("dir");
            }
            fs::write(file, content).expect("write");
        }

        fn dir(&self, path: &str) {
            fs::create_dir_all(self.0.join(path)).expect("dir");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn command(scratch: &Scratch, version: &str) -> String {
        install_command_in(version, None, &scratch.0)
    }

    #[test]
    fn user_agent_wins_when_known_and_falls_through_otherwise() {
        let scratch = Scratch::new();
        assert_eq!(
            install_command_in("1.2.3", Some("pnpm/10.0.0 npm/? node/v22"), &scratch.0),
            "pnpm add -g @pairdraw/mcp@1.2.3"
        );
        assert_eq!(
            install_command_in("1.2.3", Some("yarn/1.22.0"), &scratch.0),
            "yarn global add @pairdraw/mcp@1.2.3"
        );
        assert_eq!(
            install_command_in("1.2.3", Some("yarn@berry/4.0.0"), &scratch.0),
            "npm i -g @pairdraw/mcp@1.2.3"
        );
        scratch.file("package-lock.json", "{}");
        assert_eq!(
            install_command_in("1.2.3", Some("unknown/1.0"), &scratch.0),
            "npm i -g @pairdraw/mcp@1.2.3"
        );
        assert_eq!(
            install_command_in("1.2.3", Some(""), &scratch.0),
            "npm i -g @pairdraw/mcp@1.2.3"
        );
    }

    #[test]
    fn package_manager_field_resolves_versions() {
        let scratch = Scratch::new();
        scratch.file("package.json", "{\"packageManager\":\"bun@1.4.2\"}");
        assert_eq!(
            command(&scratch, "0.22.5"),
            "bun add -g @pairdraw/mcp@0.22.5"
        );
        scratch.file("package.json", "{\"packageManager\":\"yarn@4.5.0\"}");
        assert_eq!(command(&scratch, "0.22.5"), "npm i -g @pairdraw/mcp@0.22.5");
        scratch.file("package.json", "{\"packageManager\":\"^pnpm@6.1.2\"}");
        assert_eq!(
            command(&scratch, "0.22.5"),
            "pnpm add -g @pairdraw/mcp@0.22.5"
        );
        scratch.file("package.json", "{\"packageManager\":\"deno@2.1.0\"}");
        assert_eq!(
            command(&scratch, "0.22.5"),
            "deno install -g @pairdraw/mcp@0.22.5"
        );
    }

    #[test]
    fn dev_engines_field_resolves() {
        let scratch = Scratch::new();
        scratch.file(
            "package.json",
            "{\"devEngines\":{\"packageManager\":{\"name\":\"nub\",\"version\":\"0.1.0\"}}}",
        );
        assert_eq!(command(&scratch, "1.0.0"), "nub add -g @pairdraw/mcp@1.0.0");
    }

    #[test]
    fn lockfiles_and_install_metadata_detect() {
        let scratch = Scratch::new();
        scratch.file("yarn.lock", "");
        assert_eq!(
            command(&scratch, "1.0.0"),
            "yarn global add @pairdraw/mcp@1.0.0"
        );

        let pnpm = Scratch::new();
        pnpm.file("pnpm-lock.yaml", "");
        assert_eq!(command(&pnpm, "1.0.0"), "pnpm add -g @pairdraw/mcp@1.0.0");

        let rush = Scratch::new();
        rush.file("rush.json", "{}");
        assert_eq!(
            command(&rush, "1.0.0"),
            "rush-pnpm add -g @pairdraw/mcp@1.0.0"
        );

        let meta = Scratch::new();
        meta.dir("node_modules/.pnpm");
        assert_eq!(command(&meta, "1.0.0"), "pnpm add -g @pairdraw/mcp@1.0.0");

        let pnp = Scratch::new();
        pnp.file(".pnp.cjs", "");
        assert_eq!(command(&pnp, "1.0.0"), "npm i -g @pairdraw/mcp@1.0.0");

        let bun = Scratch::new();
        bun.file("bun.lockb", "");
        assert_eq!(command(&bun, "1.0.0"), "bun add -g @pairdraw/mcp@1.0.0");
    }

    #[test]
    fn lockfile_with_package_json_uses_its_agent() {
        let scratch = Scratch::new();
        scratch.file("yarn.lock", "");
        scratch.file("package.json", "{\"packageManager\":\"yarn@1.22.0\"}");
        assert_eq!(
            command(&scratch, "1.0.0"),
            "yarn global add @pairdraw/mcp@1.0.0"
        );
        scratch.file("package.json", "{\"packageManager\":\"yarn@4.0.0\"}");
        assert_eq!(command(&scratch, "1.0.0"), "npm i -g @pairdraw/mcp@1.0.0");
        scratch.file("package.json", "{ broken");
        assert_eq!(
            command(&scratch, "1.0.0"),
            "yarn global add @pairdraw/mcp@1.0.0"
        );
    }

    #[test]
    fn walks_up_to_a_parent_folder_and_falls_back_to_npm() {
        let scratch = Scratch::new();
        scratch.file("package.json", "{\"packageManager\":\"bun@1.4.2\"}");
        scratch.dir("packages/app");
        let nested = scratch.0.join("packages/app");
        assert_eq!(
            install_command_in("1.0.0", None, &nested),
            "bun add -g @pairdraw/mcp@1.0.0"
        );
        let empty = Scratch::new();
        assert_eq!(command(&empty, "1.0.0"), "npm i -g @pairdraw/mcp@1.0.0");
    }

    #[test]
    fn install_metadata_order_and_yarn_classic() {
        let scratch = Scratch::new();
        scratch.file("node_modules/.yarn_integrity", "");
        assert_eq!(
            command(&scratch, "1.0.0"),
            "yarn global add @pairdraw/mcp@1.0.0"
        );
        let berry = Scratch::new();
        berry.file("node_modules/.yarn-state.yml", "");
        assert_eq!(command(&berry, "1.0.0"), "npm i -g @pairdraw/mcp@1.0.0");
        let aube = Scratch::new();
        aube.file("aube-lock.yaml", "");
        assert_eq!(command(&aube, "1.0.0"), "aube add -g @pairdraw/mcp@1.0.0");
    }
}
