//! `formatRelativeTime` (`src/app/i18n/date.ts`): how long ago something was, in the language of
//! the app. The words are those of `Intl.RelativeTimeFormat` (numeric "auto", style "short") and
//! `Intl.DateTimeFormat` (short month and day), which Rust's standard library does not carry.

use chrono::{DateTime, Local, Utc};

/// A language's words; `{}` stands for the number.
struct Words {
    now: &'static str,
    minutes: &'static str,
    hours: &'static str,
    yesterday: &'static str,
    /// Two days ago, where the language has a word of its own for it.
    before_yesterday: Option<&'static str>,
    days: &'static str,
    /// The day of each month.
    dates: [&'static str; 12],
}

const ENGLISH: Words = Words {
    now: "now",
    minutes: "{} min. ago",
    hours: "{} hr. ago",
    yesterday: "yesterday",
    before_yesterday: None,
    days: "{} days ago",
    dates: [
        "Jan {}", "Feb {}", "Mar {}", "Apr {}", "May {}", "Jun {}", "Jul {}", "Aug {}", "Sep {}",
        "Oct {}", "Nov {}", "Dec {}",
    ],
};

const TRANSLATED: [(&str, Words); 9] = [
    (
        "de",
        Words {
            now: "jetzt",
            minutes: "vor {} Min.",
            hours: "vor {} Std.",
            yesterday: "gestern",
            before_yesterday: Some("vorgestern"),
            days: "vor {} Tagen",
            dates: [
                "{}. Jan.",
                "{}. Feb.",
                "{}. März",
                "{}. Apr.",
                "{}. Mai",
                "{}. Juni",
                "{}. Juli",
                "{}. Aug.",
                "{}. Sept.",
                "{}. Okt.",
                "{}. Nov.",
                "{}. Dez.",
            ],
        },
    ),
    (
        "es",
        Words {
            now: "ahora",
            minutes: "hace {} min",
            hours: "hace {} h",
            yesterday: "ayer",
            before_yesterday: Some("anteayer"),
            days: "hace {} d",
            dates: [
                "{} ene", "{} feb", "{} mar", "{} abr", "{} may", "{} jun", "{} jul", "{} ago",
                "{} sept", "{} oct", "{} nov", "{} dic",
            ],
        },
    ),
    (
        "fr",
        Words {
            now: "maintenant",
            minutes: "il y a {}\u{a0}min",
            hours: "il y a {}\u{a0}h",
            yesterday: "hier",
            before_yesterday: Some("avant-hier"),
            days: "il y a {}\u{a0}j",
            dates: [
                "{} janv.",
                "{} févr.",
                "{} mars",
                "{} avr.",
                "{} mai",
                "{} juin",
                "{} juil.",
                "{} août",
                "{} sept.",
                "{} oct.",
                "{} nov.",
                "{} déc.",
            ],
        },
    ),
    (
        "id",
        Words {
            now: "sekarang",
            minutes: "{} mnt lalu",
            hours: "{} jam lalu",
            yesterday: "kemarin",
            before_yesterday: Some("selumbari"),
            days: "{} h lalu",
            dates: [
                "{} Jan", "{} Feb", "{} Mar", "{} Apr", "{} Mei", "{} Jun", "{} Jul", "{} Agu",
                "{} Sep", "{} Okt", "{} Nov", "{} Des",
            ],
        },
    ),
    (
        "it",
        Words {
            now: "ora",
            minutes: "{} min fa",
            hours: "{} h fa",
            yesterday: "ieri",
            before_yesterday: Some("l’altro ieri"),
            days: "{} gg fa",
            dates: [
                "{} gen", "{} feb", "{} mar", "{} apr", "{} mag", "{} giu", "{} lug", "{} ago",
                "{} set", "{} ott", "{} nov", "{} dic",
            ],
        },
    ),
    (
        "ja",
        Words {
            now: "今",
            minutes: "{} 分前",
            hours: "{} 時間前",
            yesterday: "昨日",
            before_yesterday: Some("一昨日"),
            days: "{} 日前",
            dates: [
                "1月{}日",
                "2月{}日",
                "3月{}日",
                "4月{}日",
                "5月{}日",
                "6月{}日",
                "7月{}日",
                "8月{}日",
                "9月{}日",
                "10月{}日",
                "11月{}日",
                "12月{}日",
            ],
        },
    ),
    (
        "pl",
        Words {
            now: "teraz",
            minutes: "{} min temu",
            hours: "{} godz. temu",
            yesterday: "wczoraj",
            before_yesterday: Some("przedwczoraj"),
            days: "{} dni temu",
            dates: [
                "{} sty", "{} lut", "{} mar", "{} kwi", "{} maj", "{} cze", "{} lip", "{} sie",
                "{} wrz", "{} paź", "{} lis", "{} gru",
            ],
        },
    ),
    (
        "ru",
        Words {
            now: "сейчас",
            minutes: "{} мин. назад",
            hours: "{} ч назад",
            yesterday: "вчера",
            before_yesterday: Some("позавчера"),
            days: "{} дн. назад",
            dates: [
                "{} янв.",
                "{} февр.",
                "{} мар.",
                "{} апр.",
                "{} мая",
                "{} июн.",
                "{} июл.",
                "{} авг.",
                "{} сент.",
                "{} окт.",
                "{} нояб.",
                "{} дек.",
            ],
        },
    ),
    (
        "zh-CN",
        Words {
            now: "现在",
            minutes: "{}分钟前",
            hours: "{}小时前",
            yesterday: "昨天",
            before_yesterday: Some("前天"),
            days: "{}天前",
            dates: [
                "1月{}日",
                "2月{}日",
                "3月{}日",
                "4月{}日",
                "5月{}日",
                "6月{}日",
                "7月{}日",
                "8月{}日",
                "9月{}日",
                "10月{}日",
                "11月{}日",
                "12月{}日",
            ],
        },
    ),
];

/// "now", "5 min. ago", "3 hr. ago", then "yesterday" or "3 days ago" by the days on the calendar,
/// then a short date; empty for a bad date.
pub(super) fn relative_time(iso: &str, now: DateTime<Utc>, locale: &str) -> String {
    let Ok(at) = DateTime::parse_from_rfc3339(iso) else {
        return String::new();
    };
    let words = TRANSLATED
        .iter()
        .find(|(code, _)| *code == locale)
        .map_or(&ENGLISH, |(_, words)| words);
    let counted = |words: &str, count: i64| words.replace("{}", &count.to_string());
    let at = at.with_timezone(&Utc);
    let elapsed = (now - at).num_seconds().max(0);
    match elapsed {
        ..60 => words.now.to_owned(),
        60..3600 => counted(words.minutes, elapsed / 60),
        3600..86_400 => counted(words.hours, elapsed / 3600),
        _ => {
            let day = |time: DateTime<Utc>| time.with_timezone(&Local).date_naive();
            match (
                (day(now) - day(at)).num_days().max(1),
                words.before_yesterday,
            ) {
                (1, _) => words.yesterday.to_owned(),
                (2, Some(word)) => word.to_owned(),
                (days @ 2..7, _) => counted(words.days, days),
                _ => {
                    use chrono::Datelike as _;
                    let date = day(at);
                    counted(words.dates[date.month0() as usize], date.day().into())
                }
            }
        }
    }
}

/// Languages whose decimals are written with a point.
const POINT_DECIMALS: [&str; 3] = ["en", "ja", "zh-CN"];

/// `number`, written in English, with the decimal mark of `locale`.
pub(super) fn decimal(number: &str, locale: &str) -> String {
    if POINT_DECIMALS.contains(&locale) {
        number.to_owned()
    } else {
        number.replace('.', ",")
    }
}

/// `dates.format(date, 'dateTime')`: `Dec 20, 2026, 6:00 PM`, as `Intl.DateTimeFormat` writes a
/// medium date with a short time in `locale`.
pub(super) fn date_time(at: DateTime<Local>, locale: &str) -> String {
    use chrono::Datelike as _;
    let written = |format: &str| at.format(format).to_string();
    // The day and month of the short date, without the points German and French put after the day.
    let day = |months: [&str; 12]| format!("{} {}", at.day(), months[at.month0() as usize]);
    match locale {
        "de" => written("%d.%m.%Y, %H:%M"),
        "es" => {
            let day = day([
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
            ]);
            format!("{day} {}", written("%Y, %-H:%M"))
        }
        "fr" => {
            let day = day([
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc.",
            ]);
            format!("{day} {}", written("%Y, %H:%M"))
        }
        "id" => {
            let day = day([
                "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
            ]);
            format!("{day} {}", written("%Y, %H.%M"))
        }
        "it" => {
            let day = day([
                "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
            ]);
            format!("{day} {}", written("%Y, %H:%M"))
        }
        "ja" => written("%Y/%m/%d %-H:%M"),
        "pl" => {
            let day = day([
                "sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru",
            ]);
            format!("{day} {}", written("%Y, %H:%M"))
        }
        "ru" => {
            let day = day([
                "янв.",
                "февр.",
                "мар.",
                "апр.",
                "мая",
                "июн.",
                "июл.",
                "авг.",
                "сент.",
                "окт.",
                "нояб.",
                "дек.",
            ]);
            format!("{day} {}", written("%Y г., %H:%M"))
        }
        "zh-CN" => written("%Y年%-m月%-d日 %H:%M"),
        _ => written("%b %-d, %Y, %-I:%M %p"),
    }
}

/// A `16:05:12` of the diagnostics list as `locale` writes it.
pub(super) fn clock(time: &str, locale: &str) -> String {
    match locale {
        "id" => time.replace(':', "."),
        "es" | "ja" => time.strip_prefix('0').unwrap_or(time).to_owned(),
        _ => time.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_with_a_time_read_as_intl_writes_them() {
        use chrono::TimeZone as _;
        let at = Local
            .with_ymd_and_hms(2026, 3, 5, 9, 5, 0)
            .single()
            .expect("time");
        for (locale, expected) in [
            ("en", "Mar 5, 2026, 9:05 AM"),
            ("de", "05.03.2026, 09:05"),
            ("es", "5 mar 2026, 9:05"),
            ("fr", "5 mars 2026, 09:05"),
            ("id", "5 Mar 2026, 09.05"),
            ("it", "5 mar 2026, 09:05"),
            ("ja", "2026/03/05 9:05"),
            ("pl", "5 mar 2026, 09:05"),
            ("ru", "5 мар. 2026 г., 09:05"),
            ("zh-CN", "2026年3月5日 09:05"),
        ] {
            assert_eq!(date_time(at, locale), expected, "{locale}");
        }
        assert_eq!(clock("09:05:12", "id"), "09.05.12");
        assert_eq!(clock("09:05:12", "ja"), "9:05:12");
        assert_eq!(decimal("1.5 MB", "de"), "1,5 MB");
        assert_eq!(decimal("1.5 MB", "ja"), "1.5 MB");
    }

    fn at(iso: &str, locale: &str) -> String {
        let now: DateTime<Utc> = "2026-12-20T12:00:00Z".parse().expect("now");
        relative_time(iso, now, locale)
    }

    #[test]
    fn times_read_as_in_the_reference() {
        let at = |iso| at(iso, "en");
        assert_eq!(at("2026-12-20T11:59:30.000Z"), "now");
        assert_eq!(at("2026-12-20T12:03:00.000Z"), "now");
        assert_eq!(at("2026-12-20T11:55:00.000Z"), "5 min. ago");
        assert_eq!(at("2026-12-20T09:00:00.000Z"), "3 hr. ago");
        assert_eq!(at("2026-12-19T11:59:00.000Z"), "yesterday");
        assert_eq!(at("2026-12-18T11:59:00.000Z"), "2 days ago");
        assert_eq!(at("2026-12-17T11:59:00.000Z"), "3 days ago");
        assert_eq!(at("2026-10-19T12:00:00.000Z"), "Oct 19");
        assert_eq!(at("someday"), "");
    }

    #[test]
    fn times_read_in_the_chosen_language() {
        for (locale, minutes, before, date) in [
            ("id", "5 mnt lalu", "selumbari", "19 Okt"),
            ("de", "vor 5 Min.", "vorgestern", "19. Okt."),
            ("ja", "5 分前", "一昨日", "10月19日"),
            ("zh-CN", "5分钟前", "前天", "10月19日"),
        ] {
            assert_eq!(at("2026-12-20T11:55:00.000Z", locale), minutes);
            assert_eq!(at("2026-12-18T11:59:00.000Z", locale), before);
            assert_eq!(at("2026-10-19T12:00:00.000Z", locale), date);
        }
    }

    #[test]
    fn every_language_of_the_app_has_its_words() {
        for locale in ui_theme::locale::TRANSLATED_LOCALES {
            assert!(
                TRANSLATED.iter().any(|(code, _)| *code == locale),
                "{locale}"
            );
        }
    }
}
