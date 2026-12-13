//! `random.ts`: the entropy-backed id helpers. The graph draws its own ids through the injected
//! `IdGen`; these port the three exported helpers, with the entropy bytes injected so a replay
//! can pin them.

/// `randomHex(bytes)` (`random.ts:1`): lowercase hex of `bytes` entropy bytes.
pub fn random_hex(bytes: f64, fill: &mut dyn FnMut(&mut [u8])) -> Result<Vec<u16>, String> {
    if !(bytes.is_finite() && bytes.fract() == 0.0 && bytes >= 0.0) {
        return Err("RangeError: bytes must be a non-negative integer".to_owned());
    }
    let mut buffer = vec![0u8; bytes as usize];
    fill(&mut buffer);
    let mut out = Vec::with_capacity(buffer.len() * 2);
    for byte in buffer {
        out.push(hex_digit(byte >> 4));
        out.push(hex_digit(byte & 0xf));
    }
    Ok(out)
}

fn hex_digit(value: u8) -> u16 {
    u16::from(if value < 10 {
        b'0' + value
    } else {
        b'a' + value - 10
    })
}

/// `randomInt()` (`random.ts:9`): one Int32 from four entropy bytes, read little-endian.
pub fn random_int(fill: &mut dyn FnMut(&mut [u8])) -> f64 {
    let mut buffer = [0u8; 4];
    fill(&mut buffer);
    f64::from(i32::from_le_bytes(buffer))
}

/// `randomIndex(length)` (`random.ts:13`): a uniform index in `0..length` by rejection sampling.
pub fn random_index(length: f64, fill: &mut dyn FnMut(&mut [u8])) -> Result<f64, String> {
    if !(length.is_finite() && length.fract() == 0.0 && length > 0.0) {
        return Err("RangeError: length must be a positive integer".to_owned());
    }
    // `const max = 0x1_0000_0000`, `limit = max - (max % length)`.
    let max = 4_294_967_296.0;
    let limit = max - (max % length);
    let mut buffer = [0u8; 4];
    loop {
        fill(&mut buffer);
        let value = f64::from(u32::from_le_bytes(buffer));
        if value < limit {
            return Ok(value % length);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting(start: u8) -> impl FnMut(&mut [u8]) {
        let mut next = start;
        move |buffer: &mut [u8]| {
            for byte in buffer {
                *byte = next;
                next = next.wrapping_add(1);
            }
        }
    }

    #[test]
    fn checks_arguments_and_formats_hex() {
        assert_eq!(
            random_hex(2.0, &mut counting(0)),
            Ok(vec![
                u16::from(b'0'),
                u16::from(b'0'),
                u16::from(b'0'),
                u16::from(b'1')
            ])
        );
        assert_eq!(
            random_hex(-1.0, &mut counting(0)),
            Err("RangeError: bytes must be a non-negative integer".to_owned())
        );
        assert_eq!(
            random_hex(1.5, &mut counting(0)),
            Err("RangeError: bytes must be a non-negative integer".to_owned())
        );
    }

    #[test]
    fn samples_a_signed_int_and_an_index() {
        assert_eq!(random_int(&mut counting(0)), f64::from(0x03020100));
        assert_eq!(random_index(1.0, &mut counting(7)), Ok(0.0));
        assert_eq!(
            random_index(0.0, &mut counting(0)),
            Err("RangeError: length must be a positive integer".to_owned())
        );
    }
}
