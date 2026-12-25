//! The words of Home's time line: the day of a file, or its month when the files are many.

use chrono::{DateTime, Datelike as _, Local};

struct Names {
    locale: &'static str,
    today: &'static str,
    yesterday: &'static str,
    this_week: &'static str,
    earlier: &'static str,
    /// From Monday on.
    days: [&'static str; 7],
    months: [&'static str; 12],
}

const NAMES: [Names; 10] = [
    Names {
        locale: "en",
        today: "Today",
        yesterday: "Yesterday",
        this_week: "This week",
        earlier: "Earlier",
        days: [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ],
        months: [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
    },
    Names {
        locale: "de",
        today: "Heute",
        yesterday: "Gestern",
        this_week: "Diese Woche",
        earlier: "Früher",
        days: [
            "Montag",
            "Dienstag",
            "Mittwoch",
            "Donnerstag",
            "Freitag",
            "Samstag",
            "Sonntag",
        ],
        months: [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
    },
    Names {
        locale: "es",
        today: "Hoy",
        yesterday: "Ayer",
        this_week: "Esta semana",
        earlier: "Antes",
        days: [
            "Lunes",
            "Martes",
            "Miércoles",
            "Jueves",
            "Viernes",
            "Sábado",
            "Domingo",
        ],
        months: [
            "Enero",
            "Febrero",
            "Marzo",
            "Abril",
            "Mayo",
            "Junio",
            "Julio",
            "Agosto",
            "Septiembre",
            "Octubre",
            "Noviembre",
            "Diciembre",
        ],
    },
    Names {
        locale: "fr",
        today: "Aujourd’hui",
        yesterday: "Hier",
        this_week: "Cette semaine",
        earlier: "Avant",
        days: [
            "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche",
        ],
        months: [
            "Janvier",
            "Février",
            "Mars",
            "Avril",
            "Mai",
            "Juin",
            "Juillet",
            "Août",
            "Septembre",
            "Octobre",
            "Novembre",
            "Décembre",
        ],
    },
    Names {
        locale: "id",
        today: "Hari ini",
        yesterday: "Kemarin",
        this_week: "Minggu ini",
        earlier: "Sebelumnya",
        days: [
            "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
        ],
        months: [
            "Januari",
            "Februari",
            "Maret",
            "April",
            "Mei",
            "Juni",
            "Juli",
            "Agustus",
            "September",
            "Oktober",
            "November",
            "Desember",
        ],
    },
    Names {
        locale: "it",
        today: "Oggi",
        yesterday: "Ieri",
        this_week: "Questa settimana",
        earlier: "Prima",
        days: [
            "Lunedì",
            "Martedì",
            "Mercoledì",
            "Giovedì",
            "Venerdì",
            "Sabato",
            "Domenica",
        ],
        months: [
            "Gennaio",
            "Febbraio",
            "Marzo",
            "Aprile",
            "Maggio",
            "Giugno",
            "Luglio",
            "Agosto",
            "Settembre",
            "Ottobre",
            "Novembre",
            "Dicembre",
        ],
    },
    Names {
        locale: "ja",
        today: "今日",
        yesterday: "昨日",
        this_week: "今週",
        earlier: "それ以前",
        days: [
            "月曜日",
            "火曜日",
            "水曜日",
            "木曜日",
            "金曜日",
            "土曜日",
            "日曜日",
        ],
        months: [
            "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月",
        ],
    },
    Names {
        locale: "pl",
        today: "Dzisiaj",
        yesterday: "Wczoraj",
        this_week: "W tym tygodniu",
        earlier: "Wcześniej",
        days: [
            "Poniedziałek",
            "Wtorek",
            "Środa",
            "Czwartek",
            "Piątek",
            "Sobota",
            "Niedziela",
        ],
        months: [
            "Styczeń",
            "Luty",
            "Marzec",
            "Kwiecień",
            "Maj",
            "Czerwiec",
            "Lipiec",
            "Sierpień",
            "Wrzesień",
            "Październik",
            "Listopad",
            "Grudzień",
        ],
    },
    Names {
        locale: "ru",
        today: "Сегодня",
        yesterday: "Вчера",
        this_week: "На этой неделе",
        earlier: "Раньше",
        days: [
            "Понедельник",
            "Вторник",
            "Среда",
            "Четверг",
            "Пятница",
            "Суббота",
            "Воскресенье",
        ],
        months: [
            "Январь",
            "Февраль",
            "Март",
            "Апрель",
            "Май",
            "Июнь",
            "Июль",
            "Август",
            "Сентябрь",
            "Октябрь",
            "Ноябрь",
            "Декабрь",
        ],
    },
    Names {
        locale: "zh",
        today: "今天",
        yesterday: "昨天",
        this_week: "本周",
        earlier: "更早",
        days: [
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日",
        ],
        months: [
            "一月",
            "二月",
            "三月",
            "四月",
            "五月",
            "六月",
            "七月",
            "八月",
            "九月",
            "十月",
            "十一月",
            "十二月",
        ],
    },
];

fn names(locale: &str) -> &'static Names {
    let language = locale.split(['-', '_']).next().unwrap_or_default();
    NAMES
        .iter()
        .find(|names| names.locale == language)
        .unwrap_or(&NAMES[0])
}

fn days_ago(at: DateTime<Local>, now: DateTime<Local>) -> i64 {
    (now.date_naive() - at.date_naive()).num_days()
}

/// `December`, with its year when that is another one.
fn month(at: DateTime<Local>, now: DateTime<Local>, names: &Names) -> String {
    let month = names.months[at.month0() as usize];
    if at.year() == now.year() {
        month.to_owned()
    } else if matches!(names.locale, "ja" | "zh") {
        format!("{}年{month}", at.year())
    } else {
        format!("{month} {}", at.year())
    }
}

/// `Today`, `Yesterday`, `Tuesday`, then the month.
pub fn day(at: Option<DateTime<Local>>, now: DateTime<Local>, locale: &str) -> String {
    let names = names(locale);
    let Some(at) = at else {
        return names.earlier.to_owned();
    };
    match days_ago(at, now) {
        ..=0 => names.today.to_owned(),
        1 => names.yesterday.to_owned(),
        2..=6 => names.days[at.weekday().num_days_from_monday() as usize].to_owned(),
        _ => month(at, now, names),
    }
}

/// `This week`, then the month.
pub fn period(at: Option<DateTime<Local>>, now: DateTime<Local>, locale: &str) -> String {
    let names = names(locale);
    match at {
        None => names.earlier.to_owned(),
        Some(at) if days_ago(at, now) < 7 => names.this_week.to_owned(),
        Some(at) => month(at, now, names),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    fn at(year: i32, month: u32, day: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, 18, 0, 0)
            .single()
            .expect("time")
    }

    #[test]
    fn a_day_has_its_word() {
        let now = at(2026, 12, 25);
        for (then, words) in [
            (at(2026, 12, 26), "Today"),
            (at(2026, 12, 25), "Today"),
            (at(2026, 12, 24), "Yesterday"),
            (at(2026, 12, 22), "Tuesday"),
            (at(2026, 12, 18), "December"),
            (at(2025, 11, 2), "November 2025"),
        ] {
            assert_eq!(day(Some(then), now, "en"), words);
        }
        assert_eq!(day(Some(at(2026, 12, 22)), now, "id"), "Selasa");
        assert_eq!(day(None, now, "de"), "Früher");
    }

    #[test]
    fn many_files_go_by_month() {
        let now = at(2026, 12, 25);
        assert_eq!(period(Some(at(2026, 12, 19)), now, "en"), "This week");
        assert_eq!(period(Some(at(2026, 12, 18)), now, "en"), "December");
        assert_eq!(period(Some(at(2025, 12, 18)), now, "zh"), "2025年十二月");
    }

    #[test]
    fn every_language_of_the_app_has_its_names() {
        for locale in app_documents::preferences::AVAILABLE_LOCALES {
            assert_eq!(names(locale).locale, locale.split('-').next().unwrap_or(""));
        }
    }
}
