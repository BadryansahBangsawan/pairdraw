//! The ZIP container around fflate's raw DEFLATE for design-token archives and token files
//! (`fflate` in the TS app is the only ZIP reader/writer; `rust/shared/fflate` mirrors its raw
//! streams). Entries are stored with method 8 (deflate) when smaller, otherwise method 0.

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes entries (name, bytes) as a ZIP archive, in order.
pub fn write_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let crc = crc32(data);
        let deflated = fflate::deflate_sync(data);
        let (method, stored): (u16, &[u8]) = if deflated.len() < data.len() {
            (8, &deflated)
        } else {
            (0, data)
        };
        let offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        push_u32(&mut out, 0x0403_4b50);
        push_u16(&mut out, 20);
        push_u16(&mut out, 0);
        push_u16(&mut out, method);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u32(&mut out, crc);
        push_u32(&mut out, stored.len() as u32);
        push_u32(&mut out, data.len() as u32);
        push_u16(&mut out, name_bytes.len() as u16);
        push_u16(&mut out, 0);
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(stored);

        push_u32(&mut central, 0x0201_4b50);
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, 0);
        push_u16(&mut central, method);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, crc);
        push_u32(&mut central, stored.len() as u32);
        push_u32(&mut central, data.len() as u32);
        push_u16(&mut central, name_bytes.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend_from_slice(name_bytes);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    push_u32(&mut out, 0x0605_4b50);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, entries.len() as u16);
    push_u16(&mut out, entries.len() as u16);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0);
    out
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// Reads a ZIP archive's entries, in central-directory order, supporting stored and deflated
/// entries. Returns `Err` for data that is not a ZIP archive.
pub fn read_zip(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut eocd = None;
    let min = data.len().saturating_sub(22 + 65_535);
    let mut at = data.len().saturating_sub(22);
    while at >= min {
        if read_u32(data, at) == Some(0x0605_4b50) {
            eocd = Some(at);
            break;
        }
        if at == 0 {
            break;
        }
        at -= 1;
    }
    let Some(eocd) = eocd else {
        return Err("invalid zip data".to_owned());
    };
    let count = read_u16(data, eocd + 10).ok_or_else(|| "invalid zip data".to_owned())? as usize;
    let mut offset =
        read_u32(data, eocd + 16).ok_or_else(|| "invalid zip data".to_owned())? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if read_u32(data, offset) != Some(0x0201_4b50) {
            return Err("invalid zip data".to_owned());
        }
        let method = read_u16(data, offset + 10).ok_or_else(|| "invalid zip data".to_owned())?;
        let compressed =
            read_u32(data, offset + 20).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let uncompressed =
            read_u32(data, offset + 24).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let name_len =
            read_u16(data, offset + 28).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let extra_len =
            read_u16(data, offset + 30).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let comment_len =
            read_u16(data, offset + 32).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let local =
            read_u32(data, offset + 42).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let name = String::from_utf8_lossy(
            data.get(offset + 46..offset + 46 + name_len)
                .ok_or_else(|| "invalid zip data".to_owned())?,
        )
        .into_owned();
        let local_name =
            read_u16(data, local + 26).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let local_extra =
            read_u16(data, local + 28).ok_or_else(|| "invalid zip data".to_owned())? as usize;
        let start = local + 30 + local_name + local_extra;
        let body = data
            .get(start..start + compressed)
            .ok_or_else(|| "invalid zip data".to_owned())?;
        let bytes = match method {
            0 => body.to_vec(),
            8 => fflate::inflate_sync_into(body, uncompressed)?,
            other => return Err(format!("unsupported zip method {other}")),
        };
        out.push((name, bytes));
        offset += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}
