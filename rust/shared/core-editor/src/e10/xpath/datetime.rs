//! xs:date/time/dateTime/g* and xs:duration values: lexical parsing, canonical form, comparison
//! and the arithmetic the function library runs.

use std::cmp::Ordering;

use super::value::AKind;

#[derive(Clone, Debug)]
pub(crate) struct DateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: f64,
    /// Offset in minutes; `None` when the lexical form has no timezone.
    pub offset: Option<i32>,
}

impl PartialEq for DateTime {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other) == Some(Ordering::Equal)
    }
}

impl DateTime {
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        let a = self.instant()?;
        let b = other.instant()?;
        a.partial_cmp(&b)
    }

    /// Seconds since 1970 in UTC.
    fn instant(&self) -> Option<f64> {
        let days = days_from_civil(self.year, self.month, self.day);
        let seconds = self.hour as f64 * 3600.0 + self.minute as f64 * 60.0 + self.second;
        let offset = self.offset.unwrap_or(0);
        Some(days as f64 * 86_400.0 + seconds - offset as f64 * 60.0)
    }

    pub fn lexical(&self) -> String {
        let mut out = String::new();
        let year = self.year;
        if year < 0 {
            out.push('-');
        }
        out.push_str(&format!("{:04}", year.abs()));
        out.push('-');
        out.push_str(&format!("{:02}", self.month));
        out.push('-');
        out.push_str(&format!("{:02}", self.day));
        out.push('T');
        out.push_str(&format!("{:02}:{:02}", self.hour, self.minute));
        out.push_str(&format_seconds(self.second));
        out.push_str(&offset_text(self.offset));
        out
    }

    pub fn date_lexical(&self) -> String {
        let mut out = String::new();
        if self.year < 0 {
            out.push('-');
        }
        out.push_str(&format!(
            "{:04}-{:02}-{:02}",
            self.year.abs(),
            self.month,
            self.day
        ));
        out.push_str(&offset_text(self.offset));
        out
    }

    pub fn time_lexical(&self) -> String {
        let mut out = format!("{:02}:{:02}", self.hour, self.minute);
        out.push_str(&format_seconds(self.second));
        out.push_str(&offset_text(self.offset));
        out
    }

    pub fn add_seconds(&self, seconds: f64) -> DateTime {
        let Some(base) = self.instant() else {
            return self.clone();
        };
        let moved = base + seconds + self.offset.unwrap_or(0) as f64 * 60.0;
        let days = (moved / 86_400.0).floor();
        let rest = moved - days * 86_400.0;
        let (year, month, day) = civil_from_days(days as i64);
        DateTime {
            year,
            month,
            day,
            hour: (rest / 3600.0).floor() as u32,
            minute: ((rest % 3600.0) / 60.0).floor() as u32,
            second: round_seconds(rest % 60.0),
            offset: self.offset,
        }
    }

    pub fn add_months(&self, months: i64) -> DateTime {
        let total = self.year * 12 + self.month as i64 - 1 + months;
        let year = total.div_euclid(12);
        let month = (total.rem_euclid(12) + 1) as u32;
        let day = self.day.min(days_in_month(year, month));
        DateTime {
            year,
            month,
            day,
            ..self.clone()
        }
    }
}

fn round_seconds(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        rounded.round()
    } else {
        rounded
    }
}

fn format_seconds(second: f64) -> String {
    let rounded = round_seconds(second);
    let text = format!("{rounded:.3}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    let seconds = if trimmed.len() == 1 {
        format!("0{trimmed}")
    } else {
        trimmed.to_owned()
    };
    format!(":{seconds}")
}

fn offset_text(offset: Option<i32>) -> String {
    match offset {
        None => String::new(),
        Some(0) => "Z".to_owned(),
        Some(minutes) => {
            let sign = if minutes < 0 { '-' } else { '+' };
            let abs = minutes.unsigned_abs();
            format!("{sign}{:02}:{:02}", abs / 60, abs % 60)
        }
    }
}

pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub(crate) fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn split_timezone(text: &str) -> Option<(&str, Option<i32>)> {
    if let Some(body) = text.strip_suffix('Z') {
        return Some((body, Some(0)));
    }
    let bytes = text.as_bytes();
    if bytes.len() >= 6 {
        let at = bytes.len() - 6;
        if matches!(bytes[at], b'+' | b'-') && bytes[at + 3] == b':' {
            let sign = if bytes[at] == b'-' { -1 } else { 1 };
            let hours: i32 = text[at + 1..at + 3].parse().ok()?;
            let minutes: i32 = text[at + 4..at + 6].parse().ok()?;
            if hours > 14 || minutes > 59 || (hours == 14 && minutes != 0) {
                return None;
            }
            return Some((&text[..at], Some(sign * (hours * 60 + minutes))));
        }
    }
    Some((text, None))
}

fn parse_ymd(text: &str) -> Option<(i64, u32, u32)> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut parts = body.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(if negative { -year } else { year }, month) {
        return None;
    }
    Some((if negative { -year } else { year }, month, day))
}

fn parse_hms(text: &str) -> Option<(u32, u32, f64)> {
    let mut parts = text.split(':');
    let hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = parts.next()?.parse().ok()?;
    let second: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || hour > 24 || minute > 59 || second >= 60.0 || second < 0.0 {
        return None;
    }
    if hour == 24 && (minute != 0 || second != 0.0) {
        return None;
    }
    Some((hour, minute, second))
}

pub(crate) fn parse_like(kind: AKind, text: &str) -> Option<DateTime> {
    let (body, offset) = split_timezone(text.trim_matches([' ', '\t', '\n', '\r']))?;
    let mut date = DateTime {
        year: 0,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0.0,
        offset,
    };
    match kind {
        AKind::Date => {
            let (year, month, day) = parse_ymd(body)?;
            date.year = year;
            date.month = month;
            date.day = day;
        }
        AKind::Time => {
            let (hour, minute, second) = parse_hms(body)?;
            date.hour = hour;
            date.minute = minute;
            date.second = second;
        }
        AKind::DateTime | AKind::DateTimeStamp => {
            let (date_part, time_part) = body.split_once('T')?;
            let (year, month, day) = parse_ymd(date_part)?;
            let (hour, minute, second) = parse_hms(time_part)?;
            date.year = year;
            date.month = month;
            date.day = day;
            date.hour = hour;
            date.minute = minute;
            date.second = second;
        }
        AKind::GYear => {
            let year: i64 = body.parse().ok()?;
            date.year = year;
        }
        AKind::GYearMonth => {
            let (year, month) = body.split_once('-')?;
            date.year = year.parse().ok()?;
            date.month = month.parse().ok()?;
            if !(1..=12).contains(&date.month) {
                return None;
            }
        }
        AKind::GMonth => {
            let month = body.strip_prefix("--")?;
            date.month = month.parse().ok()?;
            if !(1..=12).contains(&date.month) {
                return None;
            }
        }
        AKind::GMonthDay => {
            let rest = body.strip_prefix("--")?;
            let (month, day) = rest.split_once('-')?;
            date.month = month.parse().ok()?;
            date.day = day.parse().ok()?;
            if !(1..=12).contains(&date.month)
                || date.day == 0
                || date.day > days_in_month(2000, date.month)
            {
                return None;
            }
        }
        AKind::GDay => {
            let day = body.strip_prefix("---")?;
            date.day = day.parse().ok()?;
            if !(1..=31).contains(&date.day) {
                return None;
            }
        }
        _ => return None,
    }
    Some(date)
}

#[derive(Clone, Debug)]
pub(crate) struct Duration {
    pub months: i64,
    pub seconds: f64,
}

impl PartialEq for Duration {
    fn eq(&self, other: &Self) -> bool {
        self.months == other.months && self.seconds == other.seconds
    }
}

impl Duration {
    pub fn compare(&self, other: &Self, left: AKind, right: AKind) -> Option<Ordering> {
        let day_time = |kind: AKind| kind == AKind::DayTimeDuration;
        let year_month = |kind: AKind| kind == AKind::YearMonthDuration;
        if day_time(left) && day_time(right) {
            return self.seconds.partial_cmp(&other.seconds);
        }
        if year_month(left) && year_month(right) {
            return self.months.partial_cmp(&other.months);
        }
        // xs:duration ordering uses the (months, seconds) pair as a mixed value; compare the
        // reference-point approximation the spec defines.
        let a = self.months as f64 * 30.436_875 * 86_400.0 + self.seconds;
        let b = other.months as f64 * 30.436_875 * 86_400.0 + other.seconds;
        a.partial_cmp(&b)
    }

    pub fn lexical(&self, kind: AKind) -> String {
        let mut out = String::new();
        if self.months < 0 || self.seconds < 0.0 {
            out.push('-');
        }
        out.push('P');
        let months = self.months.abs();
        let seconds = self.seconds.abs();
        let years = months / 12;
        let month_part = months % 12;
        let mut any = false;
        if years > 0 {
            out.push_str(&format!("{years}Y"));
            any = true;
        }
        if month_part > 0 && kind != AKind::DayTimeDuration {
            out.push_str(&format!("{month_part}M"));
            any = true;
        }
        let days = (seconds / 86_400.0).floor() as i64;
        let rest = seconds - days as f64 * 86_400.0;
        if days > 0 && kind != AKind::YearMonthDuration {
            out.push_str(&format!("{days}D"));
            any = true;
        }
        if kind != AKind::YearMonthDuration {
            let hours = (rest / 3600.0).floor() as i64;
            let minutes = ((rest - hours as f64 * 3600.0) / 60.0).floor() as i64;
            let secs = rest - hours as f64 * 3600.0 - minutes as f64 * 60.0;
            let mut time = String::new();
            if hours > 0 {
                time.push_str(&format!("{hours}H"));
            }
            if minutes > 0 {
                time.push_str(&format!("{minutes}M"));
            }
            if secs > 0.0 || time.is_empty() && !any {
                if (secs - secs.round()).abs() < 1e-9 {
                    time.push_str(&format!("{}S", secs.round() as i64));
                } else {
                    let text = format!("{secs:.3}");
                    time.push_str(text.trim_end_matches('0').trim_end_matches('.'));
                    time.push('S');
                }
            }
            if !time.is_empty() {
                out.push('T');
                out.push_str(&time);
            }
        }
        if !any && out.ends_with('P') && !out.contains('T') {
            if kind == AKind::YearMonthDuration {
                out.push_str("0M");
            } else {
                out.push_str("T0S");
            }
        }
        out
    }

    pub fn add(&self, other: &Duration) -> Duration {
        Duration {
            months: self.months + other.months,
            seconds: self.seconds + other.seconds,
        }
    }

    pub fn multiply(&self, factor: f64) -> Duration {
        Duration {
            months: (self.months as f64 * factor).round() as i64,
            seconds: self.seconds * factor,
        }
    }
}

pub(crate) fn parse_duration(text: &str) -> Option<Duration> {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
    let (negative, body) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    let body = body.strip_prefix('P')?;
    if body.is_empty() {
        return None;
    }
    let (date_part, time_part) = match body.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (body, None),
    };
    if let Some(time) = time_part {
        if time.is_empty() {
            return None;
        }
        // Ensure the time part only holds H/M/S.
        if time.contains('Y') || time.contains('D') {
            return None;
        }
    }
    let mut months = 0_i64;
    let mut seconds = 0.0_f64;
    let mut number = String::new();
    let mut field_open = false;
    for c in date_part.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            field_open = true;
            continue;
        }
        let value: i64 = number.parse().ok()?;
        number.clear();
        field_open = false;
        match c {
            'Y' => months += value * 12,
            'M' => months += value,
            'D' => seconds += value as f64 * 86_400.0,
            _ => return None,
        }
    }
    if field_open || !number.is_empty() {
        return None;
    }
    if let Some(time) = time_part {
        for c in time.chars() {
            if c.is_ascii_digit() || c == '.' {
                number.push(c);
                continue;
            }
            if number.is_empty() {
                return None;
            }
            let value: f64 = number.parse().ok()?;
            number.clear();
            match c {
                'H' => seconds += value * 3600.0,
                'M' => seconds += value * 60.0,
                'S' => seconds += value,
                _ => return None,
            }
        }
        if !number.is_empty() {
            return None;
        }
    }
    let sign = if negative { -1.0 } else { 1.0 };
    Some(Duration {
        months: (months as f64 * sign) as i64,
        seconds: seconds * sign,
    })
}
