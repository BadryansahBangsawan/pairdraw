//! One app per person outside macOS, which sees to that itself (the web app's desktop shell has
//! `tauri_plugin_single_instance`): a second start hands its files to the app that runs and ends. Two running apps
//! would offer and delete each other's copies of unsaved changes.
//!
//! The first app holds a lock beside those copies and listens on this computer only. Beside the lock is where it
//! listens and a word that a start has to know, readable by the person alone.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// How long a start waits for the app that runs; that one may itself have just started.
const PATIENCE: Duration = Duration::from_secs(5);
const LARGEST_REQUEST: u64 = 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Address {
    port: u16,
    word: String,
    process: u32,
}

#[derive(Serialize, Deserialize)]
struct Request {
    word: String,
    files: Vec<PathBuf>,
}

/// The app that runs. Another start is an app of its own again once this is dropped.
pub struct Running {
    listener: TcpListener,
    word: String,
    _lock: File,
}

pub enum Start {
    /// No other app runs.
    First(Running),
    /// The app that runs has the files.
    HandedOver,
    /// It cannot be told, so this start goes on as if it were alone.
    Unknown(String),
}

/// Where the lock is: beside the copies of unsaved changes that it protects.
pub fn system_folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("PAIRDRAW_DESKTOP_RECOVERY_DIR") {
        return Some(PathBuf::from(dir));
    }
    let roots = desktop_services::system_roots().ok()?;
    Some(desktop_services::app_data_dir(&roots))
}

pub fn start(folder: &Path, files: &[PathBuf]) -> Start {
    match claim(folder) {
        Ok(Some(running)) => Start::First(running),
        Ok(None) => match hand_over(folder, files) {
            Ok(()) => Start::HandedOver,
            Err(error) => Start::Unknown(format!("the app that runs does not answer: {error}")),
        },
        Err(error) => Start::Unknown(format!("{}: {error}", folder.display())),
    }
}

fn address_path(folder: &Path) -> PathBuf {
    folder.join("running.json")
}

/// `None` when another app has the lock.
fn claim(folder: &Path) -> io::Result<Option<Running>> {
    std::fs::create_dir_all(folder)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("running.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    let word: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let address = Address {
        port: listener.local_addr()?.port(),
        word: word.clone(),
        process: std::process::id(),
    };
    // A new file, so that nobody holds it open from before; complete before it has its name.
    let being_written = folder.join("running.json.new");
    let _ = std::fs::remove_file(&being_written);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&being_written)?
        .write_all(&serde_json::to_vec(&address)?)?;
    std::fs::rename(being_written, address_path(folder))?;
    Ok(Some(Running {
        listener,
        word,
        _lock: lock,
    }))
}

fn hand_over(folder: &Path, files: &[PathBuf]) -> io::Result<()> {
    let until = Instant::now() + PATIENCE;
    loop {
        // The address of an app that ended may still be there while the next one starts.
        let result = ask(folder, files);
        if result.is_ok() || Instant::now() > until {
            return result;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn ask(folder: &Path, files: &[PathBuf]) -> io::Result<()> {
    let address: Address = serde_json::from_slice(&std::fs::read(address_path(folder))?)?;
    let at = SocketAddrV4::new(Ipv4Addr::LOCALHOST, address.port);
    let mut stream = TcpStream::connect_timeout(&at.into(), PATIENCE)?;
    // Longer than the app needs from its lock to its first window.
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let request = Request {
        word: address.word,
        files: files
            .iter()
            .map(std::path::absolute)
            .collect::<io::Result<_>>()?,
    };
    allow_to_the_front(address.process);
    let mut line = serde_json::to_vec(&request)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    if answer == "ok" {
        Ok(())
    } else {
        Err(io::Error::other("refused"))
    }
}

/// Windows lets the app in front choose who comes in front next.
fn allow_to_the_front(process: u32) {
    #[cfg(windows)]
    // SAFETY: takes a number and answers whether it was allowed.
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(process) };
    #[cfg(not(windows))]
    let _ = process;
}

impl Running {
    /// Calls `open`, on a thread of its own, with the files of every later start; none is a start without a file.
    pub fn listen(self, open: impl Fn(Vec<PathBuf>) + Send + 'static) {
        std::thread::spawn(move || {
            while let Ok((stream, _)) = self.listener.accept() {
                if let Ok(files) = self.answer(stream) {
                    open(files);
                }
            }
        });
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<Vec<PathBuf>> {
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut line = Vec::new();
        BufReader::new((&stream).take(LARGEST_REQUEST)).read_until(b'\n', &mut line)?;
        let request: Request = serde_json::from_slice(&line)?;
        if request.word != self.word {
            return Err(io::Error::other("a request without the word"));
        }
        stream.write_all(b"ok")?;
        Ok(request.files)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("pairdraw-one-app-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_second_start_hands_its_files_to_the_first() {
        let folder = folder("hands");
        let Start::First(running) = start(&folder, &[]) else {
            panic!("the first start is alone");
        };
        let (send, receive) = mpsc::channel();
        running.listen(move |files| send.send(files).expect("the test listens"));
        let file = folder.join("a name, with \u{8a2d}.pen");
        assert!(matches!(
            start(&folder, std::slice::from_ref(&file)),
            Start::HandedOver
        ));
        assert_eq!(receive.recv_timeout(PATIENCE), Ok(vec![file]));
        assert!(matches!(start(&folder, &[]), Start::HandedOver));
        assert_eq!(receive.recv_timeout(PATIENCE), Ok(Vec::new()));
    }

    #[test]
    fn an_app_that_ended_leaves_the_next_start_alone() {
        let folder = folder("ended");
        let first = start(&folder, &[]);
        assert!(matches!(first, Start::First(_)));
        drop(first);
        assert!(matches!(start(&folder, &[]), Start::First(_)));
    }

    #[test]
    fn a_stranger_without_the_word_is_not_heard() {
        let folder = folder("stranger");
        let Start::First(running) = start(&folder, &[]) else {
            panic!("the first start is alone");
        };
        let port = running.listener.local_addr().expect("bound").port();
        let (send, receive) = mpsc::channel();
        running.listen(move |files| send.send(files).expect("the test listens"));
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
        stream
            .write_all(b"{\"word\":\"\",\"files\":[\"/etc/hosts\"]}\n")
            .expect("write");
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        assert_eq!(answer, "");
        assert!(receive.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
