//! The one live runner for `pairdraw-mcp-npm-install`: a thin `std::process::Command` wrapper
//! with no installer logic. The app and the Rust tests use this; the gated parity port injects a
//! scripted fake instead.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use pairdraw_mcp_npm_install::{
    CommandRunner, InstallError, NpmCommand, RunnerError, RunningCommand, install_with_npm,
    install_with_npm_for,
};

/// Runs the command with `std::process::Command`, `PATH` set to `NpmCommand::path_env` (the
/// `augmentPath` result), `PAIRDRAW_*` variables removed and stdio ignored, as `spawnFixed` does.
pub struct StdCommandRunner;

struct StdChild(Child);

impl RunningCommand for StdChild {
    fn try_wait(&mut self) -> Result<Option<bool>, RunnerError> {
        match self.0.try_wait() {
            Ok(Some(status)) => Ok(Some(status.success())),
            Ok(None) => Ok(None),
            Err(_) => Err(RunnerError::CouldNotStart),
        }
    }

    fn kill(&mut self) {
        let _ = self.0.kill();
    }

    fn wait(&mut self) {
        let _ = self.0.wait();
    }
}

fn build_command(command: &NpmCommand) -> Result<Command, RunnerError> {
    // SPAWNS: the original starts npm with child_process.spawn
    #[cfg(windows)]
    let mut built = {
        use std::os::windows::process::CommandExt as _;
        let name = command
            .program
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_lowercase();
        if name.ends_with(".cmd") || name.ends_with(".bat") {
            let resolved_text = command.program.display().to_string();
            if resolved_text
                .chars()
                .any(|c| matches!(c, '"' | '%' | '^' | '&' | '|' | '<' | '>'))
                || command.args.iter().any(|arg| {
                    arg.chars().any(|c| {
                        matches!(c, '"' | '%' | '^' | '&' | '|' | '<' | '>') || c.is_whitespace()
                    })
                })
            {
                return Err(RunnerError::ProgramNotFound(command.name.clone()));
            }
            let comspec = std::env::var("ComSpec").unwrap_or_else(|_| "cmd.exe".to_owned());
            let mut cmd = Command::new(comspec);
            let line = format!(
                "\"\"{}\" {}\"",
                command.program.display(),
                command.args.join(" ")
            );
            cmd.args(["/d", "/s"]);
            cmd.raw_arg(format!("/c {line}"));
            cmd.creation_flags(0x0800_0000);
            cmd
        } else {
            let mut cmd = Command::new(&command.program);
            cmd.args(&command.args);
            cmd
        }
    };
    #[cfg(not(windows))]
    let mut built = {
        let mut cmd = Command::new(&command.program);
        cmd.args(&command.args);
        cmd
    };
    built
        .current_dir(&command.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let remove: Vec<OsString> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.to_string_lossy().starts_with("PAIRDRAW_"))
        .collect();
    for name in remove {
        built.env_remove(name);
    }
    built.env("PATH", &command.path_env);
    Ok(built)
}

impl CommandRunner for StdCommandRunner {
    fn spawn(&mut self, command: &NpmCommand) -> Result<Box<dyn RunningCommand>, RunnerError> {
        let mut built = build_command(command)?;
        let child = built.spawn().map_err(|_| RunnerError::CouldNotStart)?;
        Ok(Box::new(StdChild(child)))
    }
}

/// Installs `package_name` globally with npm using the live std runner.
pub fn install_with_std_npm(
    package_name: &str,
    search_path: &str,
    cwd: &std::path::Path,
) -> Result<(), InstallError> {
    install_with_npm(package_name, search_path, cwd, &mut StdCommandRunner)
}

/// Installs with an explicit timeout (for tests of the timeout handling).
pub fn install_with_std_npm_for(
    package_name: &str,
    search_path: &str,
    cwd: &std::path::Path,
    timeout: Duration,
) -> Result<(), InstallError> {
    install_with_npm_for(
        package_name,
        search_path,
        cwd,
        &mut StdCommandRunner,
        timeout,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use pairdraw_mcp_npm_install::{INSTALL_TIMEOUT_MS, agent_search_path};
    use std::fs;
    #[cfg(unix)]
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};
    #[cfg(unix)]
    use std::time::Instant;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// One test at a time: a program started while another test still writes its `npm` takes the open file along, and
    /// Linux does not run a program that is open for writing.
    static ALONE: Mutex<()> = Mutex::new(());

    struct Scratch(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

    impl Scratch {
        fn new() -> Self {
            let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let base = std::env::temp_dir().join(format!(
                "pairdraw-mcp-npm-runner-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).expect("create scratch");
            Self(base, alone)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::io::Write as _;
        let path = dir.join(name);
        // Another process writes it. A file this one has open for writing is open in the child of
        // any test that starts a program at that moment, and Linux does not run such a file.
        let mut writer = Command::new("/bin/sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "script"])
            .arg(&path)
            .stdin(Stdio::piped())
            .spawn()
            .expect("start a shell");
        let mut input = writer.stdin.take().expect("its input");
        write!(input, "#!/bin/sh\n{body}\n").expect("write script");
        drop(input);
        assert!(writer.wait().expect("script written").success());
        path
    }

    #[cfg(unix)]
    #[test]
    fn runs_npm_with_the_fixed_args_augmented_path_and_cwd() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        let captured = scratch.0.join("captured.txt");
        script(
            &bin,
            "npm",
            &format!(
                "{{\n  printf 'cwd=%s\\n' \"$PWD\"\n  printf 'path=%s\\n' \"$PATH\"\n  for arg in \"$@\"; do printf 'arg=%s\\n' \"$arg\"; done\n}} > '{}'\nexit 0",
                captured.display()
            ),
        );
        let raw = bin.display().to_string();
        let search = agent_search_path(&raw);
        assert!(search.starts_with(&raw));
        assert_eq!(
            install_with_std_npm("@pairdraw/mcp", &search, &work),
            Ok(())
        );
        let text = fs::read_to_string(&captured).expect("captured");
        let lines: Vec<&str> = text.lines().collect();
        let cwd = lines
            .iter()
            .find_map(|l| l.strip_prefix("cwd="))
            .expect("cwd");
        assert_eq!(
            fs::canonicalize(cwd).expect("canonical cwd"),
            fs::canonicalize(&work).expect("canonical work")
        );
        let path = lines
            .iter()
            .find_map(|l| l.strip_prefix("path="))
            .expect("path");
        assert_eq!(path, search);
        let args: Vec<&str> = lines
            .iter()
            .filter_map(|l| l.strip_prefix("arg="))
            .collect();
        assert_eq!(
            args,
            [
                "install",
                "--global",
                "@pairdraw/mcp",
                "--registry=https://registry.npmjs.org"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn reports_a_non_zero_exit_as_failed() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        script(&bin, "npm", "exit 3");
        let search = bin.display().to_string();
        assert_eq!(
            install_with_std_npm("@pairdraw/mcp", &search, &work),
            Err(InstallError::Failed)
        );
    }

    #[test]
    fn reports_npm_missing_as_program_not_found() {
        let scratch = Scratch::new();
        let search = scratch.0.join("bin");
        fs::create_dir_all(&search).expect("dir");
        let search_text = search.display().to_string();
        assert_eq!(
            install_with_std_npm("@pairdraw/mcp", &search_text, &scratch.0),
            Err(InstallError::ProgramNotFound("npm".to_owned()))
        );
    }

    #[cfg(unix)]
    #[test]
    fn reports_a_spawn_failure_as_could_not_start() {
        let scratch = Scratch::new();
        let bin = scratch.0.join("bin");
        let work = scratch.0.join("work");
        fs::create_dir_all(&bin).expect("dir");
        fs::create_dir_all(&work).expect("dir");
        script(&bin, "npm", "");
        // Replace with an executable whose interpreter does not exist.
        use std::os::unix::fs::PermissionsExt;
        fs::write(bin.join("npm"), "#!/pairdraw/no-such-interpreter\n").expect("write bad script");
        fs::set_permissions(bin.join("npm"), fs::Permissions::from_mode(0o755)).expect("chmod");
        let search = bin.display().to_string();
        assert_eq!(
            install_with_std_npm("@pairdraw/mcp", &search, &work),
            Err(InstallError::CouldNotStart)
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
        // The folder with `npm` is all of its PATH.
        script(&bin, "npm", "exec /bin/sleep 5");
        let search = bin.display().to_string();
        let started = Instant::now();
        let error =
            install_with_std_npm_for("@pairdraw/mcp", &search, &work, Duration::from_millis(100))
                .expect_err("times out");
        assert_eq!(error, InstallError::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(INSTALL_TIMEOUT_MS, 120_000);
    }
}
