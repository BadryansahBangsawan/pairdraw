//! Room for documents whose layers nest deeply. The readers, the layout and the canvas call themselves once per level,
//! as the web app does; the CLI runs on a thread with a stack of its own for them, and the window has to stay on the
//! thread it starts on.

/// What the thread of the window and the thread that reads files for Home get.
#[cfg(not(target_os = "macos"))]
pub const BYTES: usize = 120 << 20;
#[cfg(target_os = "macos")]
pub const BYTES: usize = 8 << 20;

/// How many brackets a document may open at once: a layer in a layer is two. Drawing takes up to 12 KB a level.
#[cfg(not(target_os = "macos"))]
const MOST_BRACKETS: usize = 10_000;
#[cfg(target_os = "macos")]
const MOST_BRACKETS: usize = 1_000;

/// Before the window starts. Linux lets the first thread's stack grow to the limit of the moment, and leaves 128 MB
/// free for it; Windows takes the size from the program file (`build.rs`).
pub fn make_room() {
    #[cfg(target_os = "linux")]
    {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: both calls read or fill the structure that is handed over.
        unsafe {
            if libc::getrlimit(libc::RLIMIT_STACK, &raw mut limit) == 0
                && limit.rlim_cur < BYTES as libc::rlim_t
            {
                limit.rlim_cur = limit.rlim_max.min(BYTES as libc::rlim_t);
                libc::setrlimit(libc::RLIMIT_STACK, &raw const limit);
            }
        }
    }
}

/// Refuses JSON that nests too deep for the stack, with the error the web app's own engine gives then.
pub fn check(json: &str) -> Result<(), String> {
    let (mut depth, mut quoted, mut escaped) = (0_usize, false, false);
    for byte in json.bytes() {
        match (byte, quoted) {
            _ if escaped => escaped = false,
            (b'\\', true) => escaped = true,
            (b'"', _) => quoted = !quoted,
            (b'{' | b'[', false) => {
                depth += 1;
                if depth > MOST_BRACKETS {
                    return Err("RangeError: Maximum call stack size exceeded".to_owned());
                }
            }
            (b'}' | b']', false) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(count: usize) -> String {
        format!(
            r#"{{"version":"2.8","children":{}[]{}}}"#,
            r#"[{"type":"frame","id":"a","name":"[[\"[","children":"#.repeat(count),
            "}]".repeat(count)
        )
    }

    #[test]
    fn a_document_that_would_end_the_stack_is_refused() {
        assert_eq!(check(&frames(MOST_BRACKETS / 2 - 1)), Ok(()));
        assert!(check(&frames(MOST_BRACKETS / 2)).is_err());
    }
}
