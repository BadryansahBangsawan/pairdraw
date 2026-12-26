//! `String(date)` as ECMAScript's `Date.prototype.toString` writes it: the local time, the
//! weekday and month in English, the offset, and the localized GMT name in parentheses (V8's
//! format, e.g. `Thu Jan 01 1970 09:00:00 GMT+0900 (GMT+09:00)`). The local offset comes from the
//! host's TZif zones, as the JS engine reads the OS zone; `Invalid` is `"Invalid Date"`.

#![forbid(unsafe_code)]

#[cfg(not(windows))]
use std::path::PathBuf;

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `String(date)` for a `Date` marker's `toISOString()` text.
#[must_use]
pub fn date_text(iso: &str) -> String {
    let time = crate::ops::date_time(iso);
    if time.is_nan() || !time.is_finite() {
        return "Invalid Date".to_owned();
    }
    let (actual, standard) = local_offsets_seconds(time);
    date_text_at(time, actual, standard)
}

/// `Date.prototype.toString` at a fixed offset, in seconds east of UTC; `standard` names the
/// zone in the parenthetical part, as ICU prints the zone's standard offset there.
#[must_use]
pub fn date_text_at(time: f64, offset: i64, standard: i64) -> String {
    let local = (time + (offset as f64) * 1000.0) / 1000.0;
    let seconds = local.floor() as i64;
    let days = seconds.div_euclid(86_400);
    let within = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = within / 3_600;
    let minute = (within % 3_600) / 60;
    let second = within % 60;
    // V8 truncates the offset to whole minutes, so a +00:53:28 LMT reads `GMT+0053`.
    let off_min = offset / 60;
    let (sign, absolute) = if off_min < 0 {
        ('-', -off_min)
    } else {
        ('+', off_min)
    };
    let (off_hour, off_minute) = (absolute / 60, absolute % 60);
    let name_min = standard / 60;
    let (name_sign, name_absolute) = if name_min < 0 {
        ('-', -name_min)
    } else {
        ('+', name_min)
    };
    let (name_hour, name_minute) = (name_absolute / 60, name_absolute % 60);
    let spelled_year = if year < 0 {
        format!("-{:04}", -year)
    } else {
        format!("{year:04}")
    };
    format!(
        "{} {} {:02} {} {:02}:{:02}:{:02} GMT{}{:02}{:02} (GMT{}{:02}:{:02})",
        WEEKDAYS[(days + 4).rem_euclid(7) as usize],
        MONTHS[(month as usize) - 1],
        day,
        spelled_year,
        hour,
        minute,
        second,
        sign,
        off_hour,
        off_minute,
        name_sign,
        name_hour,
        name_minute
    )
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm, inverted).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}

#[cfg(not(windows))]
fn zone_path() -> PathBuf {
    if let Some(tz) = std::env::var_os("TZ")
        && !tz.is_empty()
    {
        let named = PathBuf::from(&tz);
        if named.is_absolute() && named.exists() {
            return named;
        }
        for root in ["/usr/share/zoneinfo/", "/var/db/timezone/zoneinfo/"] {
            let path = PathBuf::from(format!("{root}{}", named.display()));
            if path.exists() {
                return path;
            }
        }
    }
    PathBuf::from("/etc/localtime")
}

/// Minutes the host's zone is ahead of UTC at `time` (`-new Date(time).getTimezoneOffset()`).
#[must_use]
pub fn local_offset_minutes(time: f64) -> i32 {
    (local_offsets_seconds(time).0 / 60) as i32
}

/// The zone's offset in seconds east of UTC at `time` and its standard offset, read from its
/// TZif file. The standard offset is the zone's modern standard time: the last type the file
/// lists that is not a DST type.
#[cfg(not(windows))]
fn local_offsets_seconds(time: f64) -> (i64, i64) {
    std::fs::read(zone_path())
        .ok()
        .and_then(|bytes| tzif_offsets(&bytes, time))
        .unwrap_or((0, 0))
}

#[cfg(windows)]
fn local_offsets_seconds(time: f64) -> (i64, i64) {
    crate::windows_zone::offsets_seconds(time).unwrap_or((0, 0))
}

#[cfg(not(windows))]
fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(not(windows))]
fn be64(bytes: &[u8], at: usize) -> Option<i64> {
    let slice = bytes.get(at..at + 8)?;
    Some(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(not(windows))]
struct Header {
    time_count: usize,
    type_count: usize,
    char_count: usize,
    leap_count: usize,
    std_count: usize,
    ut_count: usize,
}

#[cfg(not(windows))]
impl Header {
    fn parse(bytes: &[u8], at: usize) -> Option<Self> {
        if bytes.get(at..at + 4)? != b"TZif" {
            return None;
        }
        let field = |index: usize| be32(bytes, at + 20 + index * 4).map(|v| v as usize);
        Some(Self {
            ut_count: field(0)?,
            std_count: field(1)?,
            leap_count: field(2)?,
            time_count: field(3)?,
            type_count: field(4)?,
            char_count: field(5)?,
        })
    }

    fn data_len(&self, wide: bool) -> usize {
        let transition = if wide { 8 } else { 4 };
        let leap = if wide { 12 } else { 8 };
        self.time_count * transition
            + self.time_count
            + self.type_count * 6
            + self.char_count
            + self.leap_count * leap
            + self.std_count
            + self.ut_count
    }
}

#[cfg(not(windows))]
fn tzif_offsets(bytes: &[u8], time: f64) -> Option<(i64, i64)> {
    let first = Header::parse(bytes, 0)?;
    let version = *bytes.get(4)?;
    let (wide, header, data) = if matches!(version, b'2' | b'3' | b'4') {
        let at = 44 + first.data_len(false);
        (true, Header::parse(bytes, at)?, at + 44)
    } else {
        (false, first, 44)
    };
    let transition_at = data;
    let index_at = transition_at + header.time_count * if wide { 8 } else { 4 };
    let types_at = index_at + header.time_count;
    let seconds = time / 1000.0;
    let mut chosen = 0usize;
    if header.time_count > 0 {
        let first_time = |index: usize| {
            if wide {
                be64(bytes, transition_at + index * 8).map(|v| v as f64)
            } else {
                be32(bytes, transition_at + index * 4).map(|v| v as f64)
            }
        };
        let before_first = first_time(0).is_some_and(|first| seconds < first);
        if before_first {
            // Before the first transition the zone uses its first standard type.
            chosen = (0..header.type_count)
                .find(|index| bytes.get(types_at + index * 6 + 4) == Some(&0))
                .unwrap_or(0);
        } else {
            for index in 0..header.time_count {
                let Some(at_time) = first_time(index) else {
                    break;
                };
                if at_time <= seconds {
                    chosen = usize::from(*bytes.get(index_at + index)?);
                } else {
                    break;
                }
            }
        }
    }
    let type_at = types_at + chosen * 6;
    let actual = be32(bytes, type_at).map(|offset| i64::from(offset as i32))?;
    let mut standard = None;
    for index in 0..header.type_count {
        let at = types_at + index * 6;
        if bytes.get(at + 4) == Some(&0)
            && let Some(offset) = be32(bytes, at)
        {
            standard = Some(i64::from(offset as i32));
        }
    }
    Some((actual, standard.unwrap_or(actual)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_a_local_time() {
        assert_eq!(
            date_text_at(0.0, 32_400, 32_400),
            "Thu Jan 01 1970 09:00:00 GMT+0900 (GMT+09:00)"
        );
        assert_eq!(
            date_text_at(1_717_243_200_000.0, 32_400, 32_400),
            "Sat Jun 01 2024 21:00:00 GMT+0900 (GMT+09:00)"
        );
        assert_eq!(
            date_text_at(0.0, -28_800, -28_800),
            "Wed Dec 31 1969 16:00:00 GMT-0800 (GMT-08:00)"
        );
        assert_eq!(date_text("Invalid"), "Invalid Date");
    }

    #[cfg(windows)]
    #[test]
    fn asks_the_system_for_the_zone() {
        // Read by name in a process of its own, because `TZ` belongs to the whole program.
        if std::env::var("PAIRDRAW_ZONE_TEST").is_ok() {
            assert_eq!(
                local_offsets_seconds(1_717_243_200_000.0),
                (-14_400, -18_000)
            );
            assert_eq!(local_offset_minutes(1_704_067_200_000.0), -300);
            return;
        }
        let run = std::process::Command::new(std::env::current_exe().expect("the test program"))
            .arg("asks_the_system_for_the_zone")
            .env("PAIRDRAW_ZONE_TEST", "1")
            .env("TZ", "America/New_York")
            .status()
            .expect("it starts");
        assert!(run.success());
    }

    #[test]
    fn truncates_the_offset_to_minutes() {
        // A +00:53:28 LMT offset reads `GMT+0053`, and the name is the zone's standard offset.
        assert_eq!(
            date_text_at(0.0, 3_208, 3_600),
            "Thu Jan 01 1970 00:53:28 GMT+0053 (GMT+01:00)"
        );
        // Jakarta's LMT was +07:07:12; the zone's standard offset lives on as the name.
        assert_eq!(
            date_text_at(-3_773_779_200_000.0, 25_632, 25_200),
            "Sat Jun 01 1850 07:07:12 GMT+0707 (GMT+07:00)"
        );
    }
}
