//! Millisecond timestamps and the ISO-8601 strings `Date.prototype.toISOString` writes.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch, truncated like `Date.now()`.
pub fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as i64,
        Err(error) => -(error.duration().as_millis() as i64),
    }
}

/// Milliseconds since the Unix epoch for a filesystem time, at the millisecond resolution
/// `tauri-plugin-fs` stat reports (persistence.md T11).
pub fn system_time_ms(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_millis()).ok(),
        Err(error) => i64::try_from(error.duration().as_millis())
            .ok()
            .map(|value| -value),
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The proleptic Gregorian date for a count of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// The string `new Date(ms).toISOString()` returns for dates in years 0000-9999.
pub fn iso_string_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let hour = rest / 3_600_000;
    let minute = (rest % 3_600_000) / 60_000;
    let second = (rest % 60_000) / 1000;
    let millisecond = rest % 1000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millisecond:03}Z")
}

fn digits(bytes: &[u8], start: usize, len: usize) -> Option<i64> {
    let slice = bytes.get(start..start + len)?;
    let mut value = 0i64;
    for byte in slice {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + i64::from(*byte - b'0');
    }
    Some(value)
}

/// Milliseconds for the ISO-8601 timestamps the recovery meta files hold (`...Z`), or an offset
/// form. `Date.parse` accepts more shapes; these are the ones the app writes and reads.
fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

pub fn ms_from_iso(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let (year, mut index) = match bytes.first() {
        Some(sign @ (b'+' | b'-')) => {
            let value = digits(bytes, 1, 6)?;
            let year = if *sign == b'-' { -value } else { value };
            (year, 7)
        }
        _ => (digits(bytes, 0, 4)?, 4),
    };
    let mut month = 1i64;
    let mut day = 1i64;
    let mut hour = 0i64;
    let mut minute = 0i64;
    let mut second = 0i64;
    let mut millisecond = 0i64;
    let mut has_date = false;
    let mut has_time = false;
    if bytes.get(index) == Some(&b'-') {
        month = digits(bytes, index + 1, 2)?;
        if !(1..=12).contains(&month) {
            return None;
        }
        index += 3;
        has_date = true;
        if bytes.get(index) == Some(&b'-') {
            day = digits(bytes, index + 1, 2)?;
            if !(1..=days_in_month(year, month)).contains(&day) {
                return None;
            }
            index += 3;
        }
    }
    if matches!(bytes.get(index), Some(b'T' | b't' | b' ')) {
        index += 1;
        hour = digits(bytes, index, 2)?;
        if bytes.get(index + 2).copied() != Some(b':') {
            return None;
        }
        minute = digits(bytes, index + 3, 2)?;
        index += 5;
        if bytes.get(index) == Some(&b':') {
            second = digits(bytes, index + 1, 2)?;
            index += 3;
        }
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let start = index;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            let count = index - start;
            if count == 0 {
                return None;
            }
            let first = digits(bytes, start, 3.min(count))?;
            millisecond = if count >= 3 {
                first
            } else if count == 2 {
                first * 10
            } else {
                first * 100
            };
        }
        has_time = true;
    }
    let offset_minutes = match bytes.get(index) {
        None => 0,
        Some(b'Z') | Some(b'z') => {
            index += 1;
            0
        }
        Some(sign @ (b'+' | b'-')) => {
            let hours = digits(bytes, index + 1, 2)?;
            let (minutes, consumed) = if bytes.get(index + 3) == Some(&b':') {
                (digits(bytes, index + 4, 2)?, 6)
            } else if bytes.get(index + 3).is_some_and(u8::is_ascii_digit) {
                (digits(bytes, index + 3, 2)?, 5)
            } else {
                (0, 3)
            };
            let total = hours * 60 + minutes;
            index += consumed;
            if *sign == b'+' { total } else { -total }
        }
        Some(_) => return None,
    };
    if index != bytes.len() || (!has_date && !has_time) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let day_ms =
        days * 86_400_000 + hour * 3_600_000 + minute * 60_000 + second * 1000 + millisecond;
    Some(day_ms - offset_minutes * 60_000)
}

/// The date's civil day at UTC, for tests and cleanup rules.
pub fn civil_day(days_since_epoch: i64) -> (i64, i64, i64) {
    civil_from_days(days_since_epoch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_the_iso_string_javascript_writes() {
        assert_eq!(iso_string_from_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso_string_from_ms(1_700_000_000_123),
            "2023-11-14T22:13:20.123Z"
        );
        assert_eq!(iso_string_from_ms(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn parses_iso_strings_back_to_milliseconds() {
        for ms in [0, 1_700_000_000_123, -1, 4_102_444_800_000] {
            let text = iso_string_from_ms(ms);
            assert_eq!(ms_from_iso(&text), Some(ms), "{text}");
        }
        assert_eq!(
            ms_from_iso("2023-11-14T22:13:20.123Z"),
            Some(1_700_000_000_123)
        );
        assert_eq!(ms_from_iso("2023-11-14T22:13:20Z"), Some(1_700_000_000_000));
        assert_eq!(
            ms_from_iso("2023-11-15T01:13:20+03:00"),
            Some(1_700_000_000_000)
        );
        assert_eq!(
            ms_from_iso("-000001-01-01T00:00:00Z"),
            Some(-62_198_755_200_000)
        );
        assert_eq!(ms_from_iso("2026-01-01"), Some(1_767_225_600_000));
        assert_eq!(ms_from_iso("2026-01-01T00:00Z"), Some(1_767_225_600_000));
        assert_eq!(ms_from_iso("2026-11-25T23:59:60Z"), None);
        assert_eq!(ms_from_iso("2026-02-30T00:00:00Z"), None);
        assert_eq!(ms_from_iso("not a date"), None);
    }
}
