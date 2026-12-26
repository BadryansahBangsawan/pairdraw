//! Installs an agent's adapter package globally with npm; fails when npm did not finish
//! (`packages/mcp/src/agents/install.ts`, `process.ts` and `path.ts`).
//!
//! The installer logic lives here without starting a process: a thin runner crate supplies
//! [`CommandRunner`], and the live one is `pairdraw-mcp-npm-runner`. The app passes
//! [`agent_search_path`] (the `augmentPath` result) as the command's PATH.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const INSTALL_TIMEOUT_MS: u64 = 120_000;

// These are public packages; a person's private project registry may not mirror them.
pub const PUBLIC_REGISTRY: &str = "--registry=https://registry.npmjs.org";

/// The npm arguments that install a package globally, the same the desktop shell scope pins.
pub fn npm_install_args(package_name: &str) -> Vec<String> {
    vec![
        "install".to_owned(),
        "--global".to_owned(),
        package_name.to_owned(),
        PUBLIC_REGISTRY.to_owned(),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    /// `ProgramNotFoundError`: the command is not on the search path.
    ProgramNotFound(String),
    TimedOut,
    CouldNotStart,
    Failed,
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::ProgramNotFound(command) => {
                write!(formatter, "Program not found: {command}")
            }
            InstallError::TimedOut => formatter.write_str("The installation timed out."),
            InstallError::CouldNotStart => formatter.write_str("The installation could not start."),
            InstallError::Failed => formatter.write_str("The installation failed."),
        }
    }
}

impl std::error::Error for InstallError {}

/// What the installer asks a runner to start: the fixed npm command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpmCommand {
    /// The command's bare name (`npm`), for the not-found error.
    pub name: String,
    /// The resolved executable path.
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// The PATH the child gets (the `augmentPath` result on the live path).
    pub path_env: String,
}

/// Why a runner could not start or keep waiting for the child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunnerError {
    ProgramNotFound(String),
    CouldNotStart,
}

/// A started process the installer waits on.
pub trait RunningCommand {
    /// `Ok(Some(true))` exited successfully, `Ok(Some(false))` failed, `Ok(None)` still running.
    fn try_wait(&mut self) -> Result<Option<bool>, RunnerError>;
    fn kill(&mut self);
    fn wait(&mut self);
}

/// The seam that starts a command. The gated crate holds no process-spawning code; the live
/// runner is `pairdraw-mcp-npm-runner` (a thin std::process::Command wrapper), and tests supply a
/// scripted fake.
pub trait CommandRunner {
    fn spawn(&mut self, command: &NpmCommand) -> Result<Box<dyn RunningCommand>, RunnerError>;
}

/// Only bare names are looked up; a path or a name with separators is never resolved.
fn is_bare_command(command: &str) -> bool {
    !command.is_empty()
        && command
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '@' | '-'))
}

/// The absolute folders of a PATH; relative entries would resolve against the caller's folder.
fn absolute_entries(path: &str) -> Vec<&str> {
    let delimiter = if cfg!(windows) { ';' } else { ':' };
    path.split(delimiter)
        .filter(|entry| !entry.is_empty() && Path::new(entry).is_absolute())
        .collect()
}

#[cfg(windows)]
fn windows_extensions() -> Vec<String> {
    let listed: Vec<String> = std::env::var("PATHEXT")
        .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned())
        .split(';')
        .map(|extension| extension.trim().to_lowercase())
        .filter(|extension| extension.starts_with('.'))
        .collect();
    if listed.is_empty() {
        vec![".exe".to_owned(), ".cmd".to_owned()]
    } else {
        listed
    }
}

pub fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    if cfg!(windows) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// The full path `command` runs from on `search_path`, as `which` finds it, or `None`.
pub fn which(command: &str, search_path: &str) -> Option<PathBuf> {
    if !is_bare_command(command) {
        return None;
    }
    #[cfg(windows)]
    let extensions = windows_extensions();
    #[cfg(not(windows))]
    let extensions = vec![String::new()];
    for dir in absolute_entries(search_path) {
        for extension in &extensions {
            let candidate = Path::new(dir).join(format!("{command}{extension}"));
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// The `augmentPath(process.env.PATH ?? '')` result the agent bridge passes to the installer;
/// no process-wide `PATH` mutation is needed.
pub fn agent_search_path(current_path: &str) -> String {
    pairdraw_mcp_install::augment_path(current_path, &pairdraw_mcp_install::candidate_dirs())
}

/// Installs `package_name` globally with npm from `search_path`, in `cwd`, with `timeout` for
/// the child to exit.
pub fn install_with_npm_for(
    package_name: &str,
    search_path: &str,
    cwd: &Path,
    runner: &mut dyn CommandRunner,
    timeout: Duration,
) -> Result<(), InstallError> {
    let program =
        which("npm", search_path).ok_or_else(|| InstallError::ProgramNotFound("npm".to_owned()))?;
    let command = NpmCommand {
        name: "npm".to_owned(),
        program,
        args: npm_install_args(package_name),
        cwd: cwd.to_path_buf(),
        path_env: search_path.to_owned(),
    };
    let child = runner.spawn(&command).map_err(|error| match error {
        RunnerError::ProgramNotFound(name) => InstallError::ProgramNotFound(name),
        RunnerError::CouldNotStart => InstallError::CouldNotStart,
    })?;
    wait_with_timeout(child, timeout)
}

/// Installs `package_name` globally with npm from `search_path`, in `cwd`.
pub fn install_with_npm(
    package_name: &str,
    search_path: &str,
    cwd: &Path,
    runner: &mut dyn CommandRunner,
) -> Result<(), InstallError> {
    install_with_npm_for(
        package_name,
        search_path,
        cwd,
        runner,
        Duration::from_millis(INSTALL_TIMEOUT_MS),
    )
}

/// Stops a child that outlived its deadline and reports the timeout.
fn wait_with_timeout(
    mut child: Box<dyn RunningCommand>,
    timeout: Duration,
) -> Result<(), InstallError> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(true)) => return Ok(()),
            Ok(Some(false)) => return Err(InstallError::Failed),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    child.kill();
                    child.wait();
                    return Err(InstallError::TimedOut);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return Err(InstallError::CouldNotStart),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::fs;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let base =
                std::env::temp_dir().join(format!("pairdraw-mcp-npm-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).expect("create scratch");
            Self(base)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    fn executable(dir: &Path, name: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    #[derive(Clone)]
    #[cfg_attr(not(unix), expect(dead_code))]
    enum FakeOutcome {
        Success,
        Fail,
        CouldNotStart,
        ProgramNotFound(String),
        Running,
    }

    struct FakeState {
        killed: Cell<bool>,
        waited: Cell<bool>,
    }

    struct FakeChild {
        success: bool,
        running: bool,
        state: Rc<FakeState>,
    }

    impl RunningCommand for FakeChild {
        fn try_wait(&mut self) -> Result<Option<bool>, RunnerError> {
            if self.running {
                Ok(None)
            } else {
                Ok(Some(self.success))
            }
        }

        fn kill(&mut self) {
            self.state.killed.set(true);
        }

        fn wait(&mut self) {
            self.state.waited.set(true);
        }
    }

    struct FakeRunner {
        outcome: FakeOutcome,
        captured: Option<NpmCommand>,
        spawns: usize,
        state: Rc<FakeState>,
    }

    impl FakeRunner {
        fn new(outcome: FakeOutcome) -> Self {
            Self {
                outcome,
                captured: None,
                spawns: 0,
                state: Rc::new(FakeState {
                    killed: Cell::new(false),
                    waited: Cell::new(false),
                }),
            }
        }
    }

    impl CommandRunner for FakeRunner {
        fn spawn(&mut self, command: &NpmCommand) -> Result<Box<dyn RunningCommand>, RunnerError> {
            self.spawns += 1;
            match &self.outcome {
                FakeOutcome::CouldNotStart => Err(RunnerError::CouldNotStart),
                FakeOutcome::ProgramNotFound(name) => {
                    Err(RunnerError::ProgramNotFound(name.clone()))
                }
                outcome => {
                    self.captured = Some(command.clone());
                    Ok(Box::new(FakeChild {
                        success: matches!(outcome, FakeOutcome::Success),
                        running: matches!(outcome, FakeOutcome::Running),
                        state: self.state.clone(),
                    }))
                }
            }
        }
    }

    #[test]
    fn installs_the_public_registry_global_package() {
        assert_eq!(
            npm_install_args("@pairdraw/mcp"),
            vec![
                "install",
                "--global",
                "@pairdraw/mcp",
                "--registry=https://registry.npmjs.org"
            ]
        );
        assert_eq!(INSTALL_TIMEOUT_MS, 120_000);
    }

    #[test]
    fn which_finds_only_executables_in_absolute_folders() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        fs::create_dir_all(&bin).expect("dir");
        assert_eq!(which("npm", &scratch.0.display().to_string()), None);
        #[cfg(unix)]
        {
            executable(&bin, "npm");
            let search = format!(".:{}", bin.display());
            assert_eq!(which("npm", &search), Some(bin.join("npm")));
            assert_eq!(which("../npm", &search), None);
            assert_eq!(which("missing", &search), None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn passes_fixed_args_and_the_augmented_path_to_the_runner() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        executable(&bin, "npm");
        let raw = bin.display().to_string();
        let search = agent_search_path(&raw);
        assert!(search.starts_with(&raw));
        assert_eq!(
            search,
            pairdraw_mcp_install::augment_path(&raw, &pairdraw_mcp_install::candidate_dirs())
        );
        let mut runner = FakeRunner::new(FakeOutcome::Success);
        assert_eq!(
            install_with_npm("@pairdraw/mcp", &search, &work, &mut runner),
            Ok(())
        );
        let command = runner.captured.expect("spawned");
        assert_eq!(command.name, "npm");
        assert_eq!(command.program, bin.join("npm"));
        assert_eq!(
            command.args,
            vec![
                "install",
                "--global",
                "@pairdraw/mcp",
                "--registry=https://registry.npmjs.org"
            ]
        );
        assert_eq!(command.cwd, work);
        assert_eq!(command.path_env, search);
    }

    #[test]
    fn maps_runner_failures_and_missing_npm() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        let empty = bin.display().to_string();
        let mut missing = FakeRunner::new(FakeOutcome::Success);
        assert_eq!(
            install_with_npm("@pairdraw/mcp", &empty, &work, &mut missing),
            Err(InstallError::ProgramNotFound("npm".to_owned()))
        );
        assert_eq!(missing.spawns, 0);

        #[cfg(unix)]
        {
            executable(&bin, "npm");
            let search = bin.display().to_string();
            let mut failed = FakeRunner::new(FakeOutcome::Fail);
            assert_eq!(
                install_with_npm("@pairdraw/mcp", &search, &work, &mut failed),
                Err(InstallError::Failed)
            );
            let mut not_started = FakeRunner::new(FakeOutcome::CouldNotStart);
            assert_eq!(
                install_with_npm("@pairdraw/mcp", &search, &work, &mut not_started),
                Err(InstallError::CouldNotStart)
            );
            let mut not_found = FakeRunner::new(FakeOutcome::ProgramNotFound("npm".to_owned()));
            assert_eq!(
                install_with_npm("@pairdraw/mcp", &search, &work, &mut not_found),
                Err(InstallError::ProgramNotFound("npm".to_owned()))
            );
        }
        assert_eq!(InstallError::Failed.to_string(), "The installation failed.");
        assert_eq!(
            InstallError::CouldNotStart.to_string(),
            "The installation could not start."
        );
        assert_eq!(
            InstallError::TimedOut.to_string(),
            "The installation timed out."
        );
        assert_eq!(
            InstallError::ProgramNotFound("npm".to_owned()).to_string(),
            "Program not found: npm"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_child_past_its_deadline_is_stopped() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        executable(&bin, "npm");
        let search = bin.display().to_string();
        let mut runner = FakeRunner::new(FakeOutcome::Running);
        let started = Instant::now();
        let error = install_with_npm_for(
            "@pairdraw/mcp",
            &search,
            &work,
            &mut runner,
            Duration::from_millis(50),
        )
        .expect_err("times out");
        assert_eq!(error, InstallError::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(runner.state.killed.get());
        assert!(runner.state.waited.get());
    }
}
