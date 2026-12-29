//! CRC-32C (Castagnoli) as LevelDB stores it: masked, because it checks data that holds checksums.

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut value = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            value = (value >> 1) ^ if value & 1 == 1 { 0x82f6_3b78 } else { 0 };
            bit += 1;
        }
        table[byte] = value;
        byte += 1;
    }
    table
};

/// Whether `stored` is the masked checksum of `parts` in a row.
pub fn matches(stored: u32, parts: [&[u8]; 2]) -> bool {
    let crc = !parts.iter().copied().flatten().fold(!0_u32, |crc, byte| {
        let entry = usize::from(crc as u8 ^ byte);
        (crc >> 8) ^ TABLE.get(entry).copied().unwrap_or_default()
    });
    stored == crc.rotate_right(15).wrapping_add(0xa282_ead8)
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn the_check_value_of_the_castagnoli_polynomial() {
        let masked = 0xe306_9283_u32.rotate_right(15).wrapping_add(0xa282_ead8);
        assert!(matches(masked, [b"1234", b"56789"]));
        assert!(!matches(masked, [b"1234", b"56788"]));
    }
}
