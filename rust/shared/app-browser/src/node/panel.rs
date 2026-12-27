//! Editing a browser snapshot from the panel (`src/app/browser/node/panel.ts`).

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Offset, TimeZone, Timelike};
use icu_datetime::DateTimeFormatter;
use icu_datetime::DateTimeFormatterPreferences;
use icu_datetime::fieldsets::YMD;
use icu_datetime::input::UtcOffset;
use icu_datetime::input::ZonedDateTime;
use icu_datetime::options::YearStyle;
use icu_datetime::preferences::HourCycle;
use icu_locale::Locale;

use crate::browser_node::{BrowserNodeRecord, read_browser_node, with_browser_node};
use crate::editor::BrowserEditor;
use crate::node::failure::code;
use crate::node::picture::{browser_node_address, browser_node_preset};
use crate::node::session::BrowserNodeSession;
use crate::state::{BrowserSessionState, current_device, set_device};
use crate::webview::Webview;
use crate::window::open_browser_window;

const UNDO_LABEL: &str = "Edit browser snapshot";

fn stored_record(
    editor: &dyn BrowserEditor,
    node_id: &str,
) -> Result<(crate::editor::NodeSnapshot, BrowserNodeRecord), &'static str> {
    let Some(node) = editor.node(node_id) else {
        return Err(code::MISSING_LAYER);
    };
    let Some(stored) = read_browser_node(&node.plugin_data) else {
        return Err(code::NOT_SNAPSHOT);
    };
    Ok((node, stored))
}

/// Writes a snapshot's address in one undo step. The same address, or one the window would
/// refuse, leaves the layer alone. Nothing here loads a page.
pub fn save_browser_node_address(
    editor: &mut dyn BrowserEditor,
    node_id: &str,
    draft: &str,
) -> Result<(), &'static str> {
    let (node, stored) = stored_record(editor, node_id)?;
    let address = browser_node_address(draft)?;
    if address == stored.url {
        return Ok(());
    }
    let next = BrowserNodeRecord {
        url: address,
        ..stored
    };
    let plugin_data = with_browser_node(&node.plugin_data, Some(&next.to_json()));
    if read_browser_node(&plugin_data).is_none() {
        return Err(code::INVALID_ADDRESS);
    }
    editor.update_plugin_data_with_undo(node_id, plugin_data, UNDO_LABEL);
    Ok(())
}

/// Writes a snapshot's device preset in one undo step, then selects that preset on the toolbar.
/// The open desktop window is resized to match. A closed window is not opened, and the picture
/// stays until the next refresh. The desktop preset's size is the window's own size.
pub fn save_browser_node_preset<F>(
    editor: &mut dyn BrowserEditor,
    state: &mut BrowserSessionState,
    desktop: bool,
    node_id: &str,
    preset: &str,
    mut resize: F,
) -> Result<(), &'static str>
where
    F: FnMut(f64, f64) -> Result<(), String>,
{
    let (node, stored) = stored_record(editor, node_id)?;
    let next = browser_node_preset(preset);
    if next != stored.preset {
        let record = BrowserNodeRecord {
            preset: next.clone(),
            ..stored
        };
        let plugin_data = with_browser_node(&node.plugin_data, Some(&record.to_json()));
        if read_browser_node(&plugin_data).is_none() {
            return Err(code::NOT_SNAPSHOT);
        }
        editor.update_plugin_data_with_undo(node_id, plugin_data, UNDO_LABEL);
    }
    set_device(state, &next);
    let session = BrowserNodeSession {
        desktop,
        open: state.open,
        url: state.url.clone(),
        preset: state.device.clone(),
    };
    if session.desktop && session.open {
        let device = current_device(state);
        let _ = resize(f64::from(device.width), f64::from(device.height));
    }
    Ok(())
}

/// Opens the snapshot's page in the built-in window. Outside the desktop app this refuses
/// before the webview is asked. It does not replace the stored picture.
pub fn open_browser_node_page(
    webview: &dyn Webview,
    state: &mut BrowserSessionState,
    desktop: bool,
    url: &str,
) -> Result<(), &'static str> {
    if !desktop {
        return Err(code::DESKTOP_ONLY);
    }
    let address = browser_node_address(url)?;
    match open_browser_window(webview, state, &address) {
        Ok(()) => Ok(()),
        Err(error) => Err(crate::node::picture::browser_node_action_error(&error)),
    }
}

/// A stored instant as a clock reading, or the stored text when it is not an instant.
///
/// `new Intl.DateTimeFormat(undefined, {year:'numeric', month:'short', day:'numeric',
/// hour:'2-digit', minute:'2-digit', hourCycle:'h23'}).format(new Date(iso))`.
pub fn browser_node_refreshed_time(iso: &str) -> String {
    refreshed_time_of(iso, default_locale())
}

/// [`browser_node_refreshed_time`] as `language` writes it. An app opened from the Dock or the
/// Start menu has no language in its environment; its caller asks the system.
pub fn browser_node_refreshed_time_in(iso: &str, language: &str) -> String {
    refreshed_time_of(
        iso,
        locale_of(language)
            .or_else(|| locale_of("en-US"))
            .unwrap_or(Locale::UNKNOWN),
    )
}

fn refreshed_time_of(iso: &str, locale: Locale) -> String {
    let Some(instant) = parse_js_date(iso) else {
        return iso.to_owned();
    };
    format_refreshed(instant, locale)
}

/// The locale of `id_ID.UTF-8` or `id-ID`.
fn locale_of(name: &str) -> Option<Locale> {
    let base = name.split(['.', '@']).next().unwrap_or(name);
    Locale::try_from_str(&base.replace('_', "-")).ok()
}

/// The default locale the environment names, as `Intl.DateTimeFormat` resolves `undefined`.
fn default_locale() -> Locale {
    for key in ["LC_ALL", "LANG"] {
        let Ok(value) = std::env::var(key) else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() || value == "C" || value == "POSIX" {
            continue;
        }
        if let Some(locale) = locale_of(value) {
            return locale;
        }
    }
    Locale::UNKNOWN
}

fn format_refreshed(instant: NaiveDateTime, locale: Locale) -> String {
    let utc = instant.and_utc();
    let offset = Local
        .offset_from_utc_datetime(&instant)
        .fix()
        .local_minus_utc();
    let Ok(utc_offset) = UtcOffset::try_from_seconds(offset) else {
        return utc.to_rfc3339();
    };
    // Intl.DateTimeFormat without an era prints a year at or before 0 as its 1-based era year
    // (`0000` as 1, astronomical -1 as 2), never BCE/CE.
    let local = instant + Duration::seconds(i64::from(offset));
    let local_naive = if local.year() <= 0 {
        let adjusted = 1 - local.year();
        NaiveDate::from_ymd_opt(adjusted, local.month(), local.day())
            .and_then(|date| {
                date.and_hms_milli_opt(
                    local.hour(),
                    local.minute(),
                    local.second(),
                    local.nanosecond() / 1_000_000,
                )
            })
            .and_then(|date| date.checked_sub_signed(Duration::seconds(i64::from(offset))))
            .unwrap_or(instant)
    } else {
        instant
    };
    let utc_ms = local_naive.and_utc().timestamp_millis();
    let zoned = ZonedDateTime::from_epoch_milliseconds_and_utc_offset(utc_ms, utc_offset);
    let mut preferences: DateTimeFormatterPreferences = locale.into();
    preferences.hour_cycle = Some(HourCycle::H23);
    let Ok(formatter) = DateTimeFormatter::try_new(
        preferences,
        YMD::medium()
            .with_time_hm()
            .with_year_style(YearStyle::NoEra),
    ) else {
        return utc.to_rfc3339();
    };
    formatter.format(&zoned).to_string()
}

fn digits_at(text: &str, range: std::ops::Range<usize>) -> Option<u32> {
    let bytes = text.as_bytes();
    let slice = bytes.get(range)?;
    if slice.is_empty() || !slice.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(slice).ok()?.parse().ok()
}

/// V8 normalizes an ISO day up to 31 (Feb 30 is Mar 2) but refuses an out-of-range month or
/// hour (hour 24 is the next midnight).
fn normalize_date(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    first.checked_add_signed(Duration::days(i64::from(day) - 1))
}

/// The year prefix of an ISO date: four digits, or a sign and six digits for an extended year.
fn parse_year_prefix(text: &str) -> Option<(i32, usize)> {
    let bytes = text.as_bytes();
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        let digits = digits_at(text, 1..7)?;
        if bytes.get(7) != Some(&b'-') {
            return None;
        }
        let year = i32::try_from(digits).ok()?;
        let year = if bytes.first() == Some(&b'-') {
            -year
        } else {
            year
        };
        Some((year, 8))
    } else {
        let digits = digits_at(text, 0..4)?;
        if bytes.get(4) != Some(&b'-') {
            return None;
        }
        Some((i32::try_from(digits).ok()?, 5))
    }
}

/// `Date.parse` for the ISO forms a stored instant or typed test uses; a date-only form is UTC
/// midnight, a date-time without an offset is local time.
fn parse_js_date(text: &str) -> Option<NaiveDateTime> {
    let text = text.trim_matches(crate::js::is_js_space);
    let bytes = text.as_bytes();
    if text.len() == 4 && bytes.iter().all(u8::is_ascii_digit) {
        let year = digits_at(text, 0..4)?;
        let year = i32::try_from(year).ok()?;
        return normalize_date(year, 1, 1)?.and_hms_opt(0, 0, 0);
    }
    let (year, date_start) = parse_year_prefix(text)?;
    let month = digits_at(text, date_start..date_start + 2)?;
    if bytes.len() == date_start + 2 {
        return normalize_date(year, month, 1)?.and_hms_opt(0, 0, 0);
    }
    if bytes.get(date_start + 2) != Some(&b'-') {
        return None;
    }
    let day = digits_at(text, date_start + 3..date_start + 5)?;
    let date_end = date_start + 5;
    let date = normalize_date(year, month, day)?;
    if bytes.len() == date_end {
        return date.and_hms_opt(0, 0, 0);
    }
    if !matches!(bytes.get(date_end), Some(b'T' | b' ')) {
        return None;
    }
    if bytes.get(date_end + 3) != Some(&b':') {
        return None;
    }
    let hour = digits_at(text, date_end + 1..date_end + 3)?;
    let minute = digits_at(text, date_end + 4..date_end + 6)?;
    let mut at = date_end + 6;
    let mut second = 0;
    if bytes.get(at) == Some(&b':') {
        second = digits_at(text, at + 1..at + 3)?;
        at += 3;
    }
    let mut fraction_ms = 0u32;
    if bytes.get(at) == Some(&b'.') {
        let start = at + 1;
        let mut end = start;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end == start {
            return None;
        }
        let digits = &text[start..end];
        let padded = format!("{:0<3}", &digits[..digits.len().min(3)]);
        fraction_ms = padded.parse().ok()?;
        at = end;
    }
    let mut offset_seconds: Option<i64> = None;
    let rest = &text[at..];
    if !rest.is_empty() {
        if rest == "Z" || rest == "z" {
            offset_seconds = Some(0);
        } else if rest.len() == 5 || rest.len() == 6 {
            let sign = match rest.as_bytes().first() {
                Some(b'+') => 1i64,
                Some(b'-') => -1i64,
                _ => return None,
            };
            let offset_hours = digits_at(rest, 1..3)?;
            let offset_minutes = if rest.len() == 5 {
                digits_at(rest, 3..5)?
            } else if rest.as_bytes().get(3) == Some(&b':') {
                digits_at(rest, 4..6)?
            } else {
                return None;
            };
            if offset_hours > 23 || offset_minutes > 59 {
                return None;
            }
            offset_seconds =
                Some(sign * i64::from(offset_hours) * 3600 + sign * i64::from(offset_minutes) * 60);
        } else {
            return None;
        }
    }
    if minute > 59 || second > 59 {
        return None;
    }
    let mut date = date;
    let hour = if hour == 24 {
        if minute != 0 || second != 0 || fraction_ms != 0 {
            return None;
        }
        date = date.checked_add_signed(Duration::days(1))?;
        0
    } else if hour <= 23 {
        hour
    } else {
        return None;
    };
    let naive = date.and_hms_milli_opt(hour, minute, second, fraction_ms)?;
    match offset_seconds {
        Some(0) => Some(naive),
        Some(offset) => Some(naive - Duration::seconds(offset)),
        None => {
            // JS treats a date-time without an offset as local time.
            let utc = Local.from_local_datetime(&naive).earliest()?.naive_utc();
            Some(utc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_instants_stay_as_written() {
        assert_eq!(browser_node_refreshed_time("not-a-date"), "not-a-date");
    }

    #[test]
    fn an_instant_reads_as_its_language_writes_it() {
        // Noon, so that the day is the same almost everywhere.
        let day = |language| browser_node_refreshed_time_in("2026-11-13T12:00:00.000Z", language);
        assert!(day("en-US").starts_with("Nov 1"), "{}", day("en-US"));
        assert!(day("id_ID.UTF-8").contains(" Nov 2026"), "{}", day("id"));
    }

    #[test]
    fn v8_iso_dates_roll_over_days_and_accept_compact_offsets() {
        assert_eq!(
            parse_js_date("2026-02-30T00:00:00.000Z"),
            Some(
                NaiveDate::from_ymd_opt(2026, 3, 2)
                    .and_then(|date| date.and_hms_opt(0, 0, 0))
                    .unwrap_or_default()
            )
        );
        assert_eq!(
            parse_js_date("2026-11-13T00:00:00+0700"),
            Some(
                NaiveDate::from_ymd_opt(2026, 11, 12)
                    .and_then(|date| date.and_hms_opt(17, 0, 0))
                    .unwrap_or_default()
            )
        );
        assert_eq!(
            parse_js_date("2026-11-13T24:00:00.000Z"),
            Some(
                NaiveDate::from_ymd_opt(2026, 11, 14)
                    .and_then(|date| date.and_hms_opt(0, 0, 0))
                    .unwrap_or_default()
            )
        );
        assert!(parse_js_date("2026-11-13T24:00:01.000Z").is_none());
    }
}
