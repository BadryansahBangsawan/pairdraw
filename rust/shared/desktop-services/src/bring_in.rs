//! Copies a whole document from elsewhere into a store's folder: the drafts and recovery copies of
//! an earlier app (ADR-077). The document goes to the disk piece by piece, so a large one is never
//! whole in memory, and it is read back before its meta makes it count.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::atomic_write::commit;
use crate::scope::WriteRoots;

const PIECE: usize = 1 << 20;

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Reads `from` to its end, giving every piece to `take`. Returns the length and the hash.
fn each_piece(
    from: &mut dyn Read,
    mut take: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(u64, String)> {
    let mut piece = vec![0; PIECE];
    let mut hash = Sha256::new();
    let mut length = 0;
    loop {
        let read = match from.read(&mut piece) {
            Ok(0) => return Ok((length, hex(&hash.finalize()))),
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let part = piece.get(..read).unwrap_or_default();
        hash.update(part);
        take(part)?;
        length += part.len() as u64;
    }
}

/// Writes `fig` with exactly `length` bytes of `from`, then `meta`, made from the hash of the
/// bytes. When anything fails neither file is left.
pub(crate) fn store<M: Serialize>(
    (fig, meta): (&Path, &Path),
    roots: &WriteRoots,
    from: &mut dyn Read,
    length: u64,
    make_meta: impl FnOnce(String) -> M,
) -> io::Result<()> {
    let mut written = (0, String::new());
    commit(fig, roots, |file| {
        written = each_piece(from, |part| file.write_all(part))?;
        if written.0 == length {
            return Ok(());
        }
        Err(io::Error::new(
            ErrorKind::UnexpectedEof,
            format!("{} bytes came instead of {length}", written.0),
        ))
    })?;
    let done = (|| {
        let on_disk = each_piece(&mut File::open(fig)?, |_| Ok(()))?;
        if on_disk != written {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "The copy does not read back as it was written.",
            ));
        }
        let text = serde_json::to_vec(&make_meta(written.1))
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        commit(meta, roots, |file| file.write_all(&text))
    })();
    if done.is_err() {
        let _ = fs::remove_file(fig);
    }
    done
}

/// Removes what a killed copy of `id` left in `folder`: a document without its meta, and the parts
/// of either that were still being written. Nothing lists either, and they may be large.
pub(crate) fn clear_unfinished(folder: &Path, id: &str) {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let generation = |name: &str| -> Option<String> {
            let rest = name.strip_prefix(id)?.strip_prefix('.')?;
            let (generation, ending) = rest.split_once('.')?;
            let ours = ending.starts_with("fig") || ending.starts_with("json");
            (digits(generation) && ours).then(|| generation.to_owned())
        };
        let unfinished = match name.strip_prefix('.') {
            Some(part) => part.ends_with(".tmp") && generation(part).is_some(),
            None => {
                name.ends_with(".fig")
                    && generation(name).is_some_and(|generation| {
                        !folder.join(format!("{id}.{generation}.json")).exists()
                    })
            }
        };
        if unfinished {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drafts::{DraftMeta, DraftStore, DraftWriteInput, FileDraftStore};
    use crate::recovery::{FileRecoveryStore, RecoverySnapshotMeta, RecoveryStore};
    use std::path::PathBuf;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("pairdraw-bring-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn roots(&self) -> WriteRoots {
            WriteRoots {
                data: self.0.join("data"),
                ..WriteRoots::for_home(&self.0)
            }
        }
        fn drafts(&self) -> FileDraftStore {
            FileDraftStore::with_dir(self.roots(), self.0.join("drafts"))
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.0.join("drafts"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn meta(byte_length: u64) -> DraftMeta {
        DraftMeta {
            id: "d1".into(),
            name: "Poster".into(),
            updated_at: "2026-01-02T03:04:05.006Z".into(),
            byte_length,
        }
    }

    #[test]
    fn a_draft_keeps_its_time_and_reads_back() {
        let scratch = Scratch::new("draft");
        let mut store = scratch.drafts();
        let bytes: Vec<u8> = (0..3_000_000_u32).map(|at| at as u8).collect();
        store.bring_in(meta(3_000_000), &mut &*bytes).unwrap();
        let read = store.read("d1").unwrap().unwrap();
        assert_eq!((read.meta, read.fig_bytes), (meta(3_000_000), bytes));
        let (_, file) = store.file_of("d1").unwrap().unwrap();
        assert_eq!(fs::metadata(file).unwrap().len(), 3_000_000);
    }

    #[test]
    fn the_draft_that_is_here_stays() {
        let scratch = Scratch::new("own");
        let mut store = scratch.drafts();
        store
            .write(DraftWriteInput {
                id: "d1".into(),
                name: "Mine".into(),
                fig_bytes: b"MINE".to_vec(),
            })
            .unwrap();
        let error = store.bring_in(meta(3), &mut &b"OLD"[..]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(store.read("d1").unwrap().unwrap().fig_bytes, b"MINE");
    }

    #[test]
    fn a_copy_of_another_length_or_with_an_error_leaves_nothing() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ErrorKind::StorageFull.into())
            }
        }
        let scratch = Scratch::new("short");
        let mut store = scratch.drafts();
        for (length, kind, from) in [
            (
                4,
                ErrorKind::UnexpectedEof,
                &mut &b"FIG"[..] as &mut dyn Read,
            ),
            (2, ErrorKind::UnexpectedEof, &mut &b"FIG"[..]),
            (3, ErrorKind::StorageFull, &mut b"FIG".chain(Broken)),
        ] {
            assert_eq!(store.bring_in(meta(length), from).unwrap_err().kind(), kind);
        }
        assert!(scratch.names().is_empty());
    }

    #[test]
    fn what_a_killed_copy_left_goes_with_the_next_one() {
        let scratch = Scratch::new("killed");
        let folder = scratch.0.join("drafts");
        fs::create_dir_all(&folder).unwrap();
        for name in [
            "d1.0.fig",
            ".d1.1.fig.77.3.tmp",
            ".d1.0.json.77.4.tmp",
            // Not of this draft, or not unfinished.
            "d10.0.fig",
            ".d10.1.fig.77.3.tmp",
            ".d10.0.json.77.4.tmp",
            "d1.x.fig",
        ] {
            fs::write(folder.join(name), b"part").unwrap();
        }
        let mut store = scratch.drafts();
        store.bring_in(meta(3), &mut &b"FIG"[..]).unwrap();
        assert_eq!(
            scratch.names(),
            [
                ".d10.0.json.77.4.tmp",
                ".d10.1.fig.77.3.tmp",
                "d1.0.fig",
                "d1.0.json",
                "d1.x.fig",
                "d10.0.fig"
            ]
        );
    }

    #[test]
    fn a_recovery_copy_keeps_its_time_and_source() {
        let scratch = Scratch::new("recovery");
        let mut store = FileRecoveryStore::with_dir(scratch.roots(), scratch.0.join("recovery"));
        let meta = RecoverySnapshotMeta {
            id: "r1".into(),
            document_name: "Poster".into(),
            updated_at: "2026-01-02T03:04:05.006Z".into(),
            byte_length: 3,
            format_version: 1,
            source: Some(crate::recovery::StoredSourceIdentity {
                handle_name: Some("Poster.fig".into()),
                path: Some("/home/me/Poster.fig".into()),
                file: None,
            }),
        };
        store.bring_in(meta.clone(), &mut &b"FIG"[..]).unwrap();
        let read = store.read("r1").unwrap().unwrap();
        assert_eq!((read.meta, read.fig_bytes), (meta.clone(), b"FIG".to_vec()));
        assert!(store.bring_in(meta, &mut &b"FIG"[..]).is_err());
    }
}
