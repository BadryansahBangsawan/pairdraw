//! The names of record fields. A file has a few hundred, each in hundreds of thousands of records,
//! so a name is kept once for the whole program.

use std::sync::{Arc, OnceLock};

/// How many names are kept, at most, and how long each may be: a file may bring any.
const KEPT: usize = 2048;
const LONGEST: usize = 48;
/// How many places a name may stand in.
const TRIES: usize = 8;

static NAMES: [OnceLock<String>; KEPT] = [const { OnceLock::new() }; KEPT];

#[derive(Clone, Debug)]
pub enum Name {
    Kept(&'static String),
    Own(Arc<String>),
}

fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// Two texts whose prints differ are not equal.
fn print_of(hash: u32) -> u16 {
    ((hash >> 16) ^ hash) as u16
}

impl Name {
    /// The name, and its print.
    pub fn of(text: &str) -> (Name, u16) {
        let hash = hash(text);
        (Self::kept(text, hash), print_of(hash))
    }

    pub fn print(text: &str) -> u16 {
        print_of(hash(text))
    }

    fn kept(text: &str, hash: u32) -> Name {
        if text.len() <= LONGEST {
            for at in 0..TRIES {
                let place = (hash as usize).wrapping_add(at) % KEPT;
                let Some(slot) = NAMES.get(place) else {
                    break;
                };
                let name = slot.get_or_init(|| text.to_owned());
                if name == text {
                    return Name::Kept(name);
                }
            }
        }
        Name::Own(Arc::new(text.to_owned()))
    }

    pub fn text(&self) -> &str {
        match self {
            Name::Kept(name) => name,
            Name::Own(name) => name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_kept_once_and_any_number_can_be_told_apart() {
        let (one, first) = Name::of("fillPaints");
        let (two, second) = Name::of(&String::from("fillPaints"));
        assert_eq!(first, second);
        assert!(matches!((&one, &two), (Name::Kept(a), Name::Kept(b)) if std::ptr::eq(*a, *b)));
        for at in 0..3 * KEPT {
            let text = format!("name {at}");
            assert_eq!(Name::of(&text).0.text(), text);
        }
        let long = "n".repeat(LONGEST + 1);
        assert!(matches!(Name::of(&long).0, Name::Own(name) if *name == long));
    }
}
