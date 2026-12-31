//! `packages/fig/src/zip.ts`: a `.fig` ZIP read with its checks. Every entry's bytes must match
//! the CRC-32 the central directory records, and what the archive may inflate to is limited.

use fflate::inflate_sync_into;
use js_json::number_to_string;

use crate::text::{decode_utf8, megabytes};

const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const END_OF_CENTRAL_DIRECTORY_SIGNATURE: u32 = 0x0605_4b50;
const END_OF_CENTRAL_DIRECTORY_SIZE: usize = 22;
const MAX_ZIP_COMMENT: usize = 0xffff;

/// `ArchiveLimits`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArchiveLimits {
    pub max_entries: f64,
    pub max_entry_bytes: f64,
    pub max_total_bytes: f64,
    pub compression_ratio_from_bytes: Option<f64>,
    pub max_compression_ratio: Option<f64>,
}

/// `DEFAULT_ARCHIVE_LIMITS`.
pub const DEFAULT_ARCHIVE_LIMITS: ArchiveLimits = ArchiveLimits {
    max_entries: 100_000.0,
    max_entry_bytes: 1024.0 * 1024.0 * 1024.0,
    max_total_bytes: 2.0 * 1024.0 * 1024.0 * 1024.0,
    compression_ratio_from_bytes: Some(64.0 * 1024.0 * 1024.0),
    max_compression_ratio: Some(200.0),
};

fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for (index, slot) in table.iter_mut().enumerate() {
        let mut value = index as u32;
        for _ in 0..8 {
            value = if value & 1 == 1 {
                0xedb8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
        }
        *slot = value;
    }
    table
}

/// The CRC-32 of decompressed ZIP entry data.
pub fn crc32(data: &[u8]) -> u32 {
    let table = crc_table();
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc = table[usize::from((crc as u8) ^ byte)] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

struct ZipEntry {
    name: String,
    crc: u32,
    compression: u16,
    local_offset: usize,
    compressed_size: u32,
    uncompressed_size: u32,
}

fn u16_at(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// `readCentralDirectory`.
fn read_central_directory(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let len = bytes.len();
    let start = len.saturating_sub(END_OF_CENTRAL_DIRECTORY_SIZE + MAX_ZIP_COMMENT);
    let mut end = None;
    if len >= END_OF_CENTRAL_DIRECTORY_SIZE {
        for offset in (start..=len - END_OF_CENTRAL_DIRECTORY_SIZE).rev() {
            if u32_at(bytes, offset) == END_OF_CENTRAL_DIRECTORY_SIGNATURE {
                end = Some(offset);
                break;
            }
        }
    }
    let Some(end) = end else {
        return Err("Corrupted .fig file: the ZIP directory is missing".into());
    };
    let count = u16_at(bytes, end + 10);
    let size = u32_at(bytes, end + 12) as usize;
    let offset = u32_at(bytes, end + 16) as usize;
    if offset + size > len {
        return Err("Corrupted .fig file: the ZIP directory points outside the file".into());
    }

    let mut entries = Vec::new();
    let mut record = offset;
    while entries.len() < count {
        if record + 46 > len {
            return Err("Corrupted .fig file: the ZIP directory ends early".into());
        }
        if u32_at(bytes, record) != CENTRAL_SIGNATURE {
            return Err("Corrupted .fig file: a ZIP directory entry has no header".into());
        }
        let name_length = u16_at(bytes, record + 28);
        let extra_length = u16_at(bytes, record + 30);
        let comment_length = u16_at(bytes, record + 32);
        let local_offset = u32_at(bytes, record + 42) as usize;
        if local_offset + 4 > len || u32_at(bytes, local_offset) != LOCAL_SIGNATURE {
            return Err("Corrupted .fig file: a ZIP entry has no local header".into());
        }
        let name_start = (record + 46).min(len);
        let name_end = (record + 46 + name_length).min(len);
        entries.push(ZipEntry {
            name: decode_utf8(&bytes[name_start..name_end]),
            crc: u32_at(bytes, record + 16),
            compression: u16::from_le_bytes([bytes[record + 10], bytes[record + 11]]),
            local_offset,
            compressed_size: u32_at(bytes, record + 20),
            uncompressed_size: u32_at(bytes, record + 24),
        });
        record += 46 + name_length + extra_length + comment_length;
    }
    Ok(entries)
}

/// `assertEntryAllowed`: refuses an entry whose declared expansion is a bomb.
fn assert_entry_allowed(entry: &ZipEntry, limits: &ArchiveLimits) -> Result<(), String> {
    let uncompressed = f64::from(entry.uncompressed_size);
    let compressed = f64::from(entry.compressed_size);
    if uncompressed > limits.max_entry_bytes {
        return Err(format!(
            "Archive entry \"{}\" is larger than {} bytes ({}); the limit is {}",
            entry.name,
            number_to_string(limits.max_entry_bytes),
            megabytes(uncompressed),
            megabytes(limits.max_entry_bytes)
        ));
    }
    if let (Some(from), Some(max_ratio)) = (
        limits.compression_ratio_from_bytes,
        limits.max_compression_ratio,
    ) && uncompressed > from
        && compressed > 0.0
        && uncompressed / compressed > max_ratio
    {
        return Err(format!(
            "Archive entry \"{}\" expands {} from {} (over {}:1); the limit for entries over {} is {}:1",
            entry.name,
            megabytes(uncompressed),
            megabytes(compressed),
            number_to_string(max_ratio),
            megabytes(from),
            number_to_string(max_ratio)
        ));
    }
    Ok(())
}

/// `readEntryData`: stored data as it lies in the file, and deflated data expanded into a buffer
/// of the size the directory records.
fn read_entry_data(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, String> {
    let len = bytes.len();
    let local = entry.local_offset;
    if local + 30 > len {
        return Err(format!(
            "Corrupted .fig file: the entry \"{}\" has no local header",
            entry.name
        ));
    }
    let name_length = u16_at(bytes, local + 26);
    let extra_length = u16_at(bytes, local + 28);
    let start = local + 30 + name_length + extra_length;
    let end = start + entry.compressed_size as usize;
    if end > len {
        return Err(format!(
            "Corrupted .fig file: the entry \"{}\" ends outside the file",
            entry.name
        ));
    }
    let compressed = &bytes[start..end];
    if entry.compression == 0 {
        if entry.compressed_size != entry.uncompressed_size {
            return Err(format!(
                "Corrupted .fig file: the stored entry \"{}\" has two sizes",
                entry.name
            ));
        }
        return Ok(compressed.to_vec());
    }
    if entry.compression != 8 {
        return Err(format!(
            "Corrupted .fig file: the entry \"{}\" uses unsupported compression {}",
            entry.name, entry.compression
        ));
    }
    let expanded = inflate_sync_into(compressed, entry.uncompressed_size as usize)?;
    if expanded.len() != entry.uncompressed_size as usize {
        return Err(format!(
            "Corrupted .fig file: the entry \"{}\" is shorter than it records",
            entry.name
        ));
    }
    Ok(expanded)
}

/// Whether `name` is a JavaScript array index: a canonical integer below 2^32 - 1.
fn is_array_index(name: &str) -> bool {
    let canonical = name == "0" || (!name.starts_with('0') && !name.is_empty());
    canonical
        && name.bytes().all(|b| b.is_ascii_digit())
        && name.parse::<u64>().is_ok_and(|n| n < 4_294_967_295)
}

/// An object's own keys in JavaScript order: array indexes ascending, then the rest as inserted.
fn js_key_order(names: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let (mut indexes, rest): (Vec<_>, Vec<_>) = names
        .into_iter()
        .partition(|(name, _)| is_array_index(name));
    indexes.sort_by_key(|(name, _)| name.parse::<u64>().unwrap_or(0));
    indexes.into_iter().chain(rest).collect()
}

/// `readVerifiedArchive`: the archive's entries in `Object.entries` order, after checking that
/// the file is a ZIP at all and that every entry's bytes match the CRC-32 its central directory
/// records. A repeated name keeps the first one's place and the last one's bytes; `__proto__`
/// sets the result's prototype in JavaScript and is not an entry.
pub fn read_verified_archive(
    bytes: &[u8],
    limits: &ArchiveLimits,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let signature = (bytes.len() >= 4).then(|| u32_at(bytes, 0));
    if signature != Some(LOCAL_SIGNATURE) {
        return Err("Not a .fig file: it does not start with a ZIP signature".into());
    }
    let entries = read_central_directory(bytes)?;
    if entries.len() as f64 > limits.max_entries {
        return Err(format!(
            "Archive has more than {} entries",
            number_to_string(limits.max_entries)
        ));
    }
    let mut total = 0.0;
    for entry in &entries {
        assert_entry_allowed(entry, limits)?;
        total += f64::from(entry.uncompressed_size);
        if total > limits.max_total_bytes {
            return Err(format!(
                "Archive is larger than {} bytes ({}); the limit is {}",
                number_to_string(limits.max_total_bytes),
                megabytes(total),
                megabytes(limits.max_total_bytes)
            ));
        }
    }
    let mut unzipped: Vec<(String, Vec<u8>)> = Vec::new();
    for entry in &entries {
        let data = read_entry_data(bytes, entry)?;
        if crc32(&data) != entry.crc {
            return Err(format!(
                "Corrupted .fig file: the entry \"{}\" fails its checksum",
                entry.name
            ));
        }
        if entry.name == "__proto__" {
            continue;
        }
        match unzipped.iter_mut().find(|(name, _)| *name == entry.name) {
            Some(slot) => slot.1 = data,
            None => unzipped.push((entry.name.clone(), data)),
        }
    }
    Ok(js_key_order(unzipped))
}

/// The bytes of the entry `name` alone, the last one's when the archive repeats the name.
pub fn read_archive_entry(
    bytes: &[u8],
    limits: &ArchiveLimits,
    name: &str,
) -> Result<Option<Vec<u8>>, String> {
    let entries = read_central_directory(bytes)?;
    let Some(entry) = entries.iter().rev().find(|entry| entry.name == name) else {
        return Ok(None);
    };
    assert_entry_allowed(entry, limits)?;
    read_entry_data(bytes, entry).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_a_known_string() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn array_index_keys() {
        assert!(is_array_index("0"));
        assert!(is_array_index("12"));
        assert!(!is_array_index("012"));
        assert!(!is_array_index("4294967295"));
        assert!(is_array_index("4294967294"));
        assert!(!is_array_index("1.5"));
        assert!(!is_array_index(""));
    }

    #[test]
    fn refuses_data_that_is_not_a_zip() {
        let error = read_verified_archive(b"nope", &DEFAULT_ARCHIVE_LIMITS)
            .err()
            .unwrap_or_default();
        assert!(error.starts_with("Not a .fig file"));
    }
}
