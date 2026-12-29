//! Program-wide choice of UUID source: parity drivers and recordings count ids from one, while a
//! shipped program installs the OS random source with [`use_random_uuids`] before it opens any
//! document. Each site keeps its own counted spelling; only the random branch changes.

use std::sync::{Mutex, OnceLock};

/// A source of 16 random bytes, normally the program's `getrandom` wrapper.
pub type UuidSource = fn() -> [u8; 16];

fn installed() -> &'static Mutex<Option<UuidSource>> {
    static SOURCE: OnceLock<Mutex<Option<UuidSource>>> = OnceLock::new();
    SOURCE.get_or_init(|| Mutex::new(None))
}

/// Switches this process's UUID sites from counted ids to real version 4 UUIDs from `source`.
/// Call once at program start, before any document opens.
pub fn use_random_uuids(source: UuidSource) {
    let mut slot = installed()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *slot = Some(source);
}

/// Raw version 4 bytes from the installed random source, or `None` in counted mode.
#[must_use]
pub fn random_uuid_bytes() -> Option<[u8; 16]> {
    let source = {
        let slot = installed()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot
    }?;
    Some(version4(source()))
}

/// A lowercase hyphenated version 4 UUID from the installed source, or `None` in counted mode.
#[must_use]
pub fn random_uuid() -> Option<String> {
    random_uuid_bytes().map(format_uuid)
}

/// `createComponentPropertyId()`: `prop:` and eight random bytes. Without a random source they are
/// `count`, how many ids the caller made.
#[must_use]
pub fn component_property_id(count: u64) -> String {
    let drawn = random_uuid_bytes()
        .and_then(|drawn| drawn.last_chunk::<8>().copied())
        .map(u64::from_be_bytes);
    format!("prop:{:016x}", drawn.unwrap_or(count))
}

fn version4(mut bytes: [u8; 16]) -> [u8; 16] {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes
}

fn format_uuid(bytes: [u8; 16]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(36);
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_variant_bits_are_set() {
        let uuid = format_uuid(version4([0xff; 16]));
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "4");
        assert!(matches!(&uuid[19..20], "8" | "9" | "a" | "b"));
        assert_eq!(&uuid[8..9], "-");
    }
}
