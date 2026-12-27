//! The Unicode scripts a fallback font is picked by: `\p{Script=…}` of `text/fallbacks.ts`, written
//! out for Unicode 17.0. Marks that several scripts share are in none of them.

/// Code points from the first to the last of each pair, in order.
type Ranges = [(u32, u32)];

fn holds(ranges: &Ranges, character: char) -> bool {
    let code = u32::from(character);
    let after = ranges.partition_point(|(first, _)| *first <= code);
    after > 0 && code <= ranges[after - 1].1
}

pub fn is_arabic(character: char) -> bool {
    holds(ARABIC, character)
}

pub fn is_hebrew(character: char) -> bool {
    holds(HEBREW, character)
}

pub fn is_thai(character: char) -> bool {
    holds(THAI, character)
}

pub fn is_devanagari(character: char) -> bool {
    holds(DEVANAGARI, character)
}

pub fn is_hangul(character: char) -> bool {
    holds(HANGUL, character)
}

pub fn is_kana(character: char) -> bool {
    holds(KANA, character)
}

pub fn is_han(character: char) -> bool {
    holds(HAN, character)
}

const ARABIC: &Ranges = &[
    (0x0600, 0x0604),
    (0x0606, 0x060B),
    (0x060D, 0x061A),
    (0x061C, 0x061E),
    (0x0620, 0x063F),
    (0x0641, 0x064A),
    (0x0656, 0x066F),
    (0x0671, 0x06DC),
    (0x06DE, 0x06FF),
    (0x0750, 0x077F),
    (0x0870, 0x0891),
    (0x0897, 0x08E1),
    (0x08E3, 0x08FF),
    (0xFB50, 0xFD3D),
    (0xFD40, 0xFDCF),
    (0xFDF0, 0xFDFF),
    (0xFE70, 0xFE74),
    (0xFE76, 0xFEFC),
    (0x10E60, 0x10E7E),
    (0x10EC2, 0x10EC7),
    (0x10ED0, 0x10ED8),
    (0x10EFA, 0x10EFF),
    (0x1EE00, 0x1EE03),
    (0x1EE05, 0x1EE1F),
    (0x1EE21, 0x1EE22),
    (0x1EE24, 0x1EE24),
    (0x1EE27, 0x1EE27),
    (0x1EE29, 0x1EE32),
    (0x1EE34, 0x1EE37),
    (0x1EE39, 0x1EE39),
    (0x1EE3B, 0x1EE3B),
    (0x1EE42, 0x1EE42),
    (0x1EE47, 0x1EE47),
    (0x1EE49, 0x1EE49),
    (0x1EE4B, 0x1EE4B),
    (0x1EE4D, 0x1EE4F),
    (0x1EE51, 0x1EE52),
    (0x1EE54, 0x1EE54),
    (0x1EE57, 0x1EE57),
    (0x1EE59, 0x1EE59),
    (0x1EE5B, 0x1EE5B),
    (0x1EE5D, 0x1EE5D),
    (0x1EE5F, 0x1EE5F),
    (0x1EE61, 0x1EE62),
    (0x1EE64, 0x1EE64),
    (0x1EE67, 0x1EE6A),
    (0x1EE6C, 0x1EE72),
    (0x1EE74, 0x1EE77),
    (0x1EE79, 0x1EE7C),
    (0x1EE7E, 0x1EE7E),
    (0x1EE80, 0x1EE89),
    (0x1EE8B, 0x1EE9B),
    (0x1EEA1, 0x1EEA3),
    (0x1EEA5, 0x1EEA9),
    (0x1EEAB, 0x1EEBB),
    (0x1EEF0, 0x1EEF1),
];

const HEBREW: &Ranges = &[
    (0x0591, 0x05C7),
    (0x05D0, 0x05EA),
    (0x05EF, 0x05F4),
    (0xFB1D, 0xFB36),
    (0xFB38, 0xFB3C),
    (0xFB3E, 0xFB3E),
    (0xFB40, 0xFB41),
    (0xFB43, 0xFB44),
    (0xFB46, 0xFB4F),
];

const THAI: &Ranges = &[(0x0E01, 0x0E3A), (0x0E40, 0x0E5B)];

const DEVANAGARI: &Ranges = &[
    (0x0900, 0x0950),
    (0x0955, 0x0963),
    (0x0966, 0x097F),
    (0xA8E0, 0xA8FF),
    (0x11B00, 0x11B09),
];

const HANGUL: &Ranges = &[
    (0x1100, 0x11FF),
    (0x302E, 0x302F),
    (0x3131, 0x318E),
    (0x3200, 0x321E),
    (0x3260, 0x327E),
    (0xA960, 0xA97C),
    (0xAC00, 0xD7A3),
    (0xD7B0, 0xD7C6),
    (0xD7CB, 0xD7FB),
    (0xFFA0, 0xFFBE),
    (0xFFC2, 0xFFC7),
    (0xFFCA, 0xFFCF),
    (0xFFD2, 0xFFD7),
    (0xFFDA, 0xFFDC),
];

const KANA: &Ranges = &[
    (0x3041, 0x3096),
    (0x309D, 0x309F),
    (0x30A1, 0x30FA),
    (0x30FD, 0x30FF),
    (0x31F0, 0x31FF),
    (0x32D0, 0x32FE),
    (0x3300, 0x3357),
    (0xFF66, 0xFF6F),
    (0xFF71, 0xFF9D),
    (0x1AFF0, 0x1AFF3),
    (0x1AFF5, 0x1AFFB),
    (0x1AFFD, 0x1AFFE),
    (0x1B000, 0x1B122),
    (0x1B132, 0x1B132),
    (0x1B150, 0x1B152),
    (0x1B155, 0x1B155),
    (0x1B164, 0x1B167),
    (0x1F200, 0x1F200),
];

const HAN: &Ranges = &[
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0x16FE2, 0x16FE3),
    (0x16FF0, 0x16FF6),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2B81D),
    (0x2B820, 0x2CEAD),
    (0x2CEB0, 0x2EBE0),
    (0x2EBF0, 0x2EE5D),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A),
    (0x31350, 0x33479),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_holds_its_letters_and_not_what_scripts_share() {
        for (is_script, inside, outside) in [
            (
                is_arabic as fn(char) -> bool,
                "\u{600}ب\u{10EC2}\u{1EE24}",
                "،؛؟ـ\u{64B}\u{892}\u{1EE04}",
            ),
            (is_hebrew, "את\u{FB1D}\u{FB4F}", "\u{590}\u{5FF}a"),
            (is_thai, "ก๛", "฿\u{E7F}"),
            (is_devanagari, "अॿ\u{A8E0}\u{11B00}", "।॥\u{951}\u{1CD0}"),
            (is_hangul, "가ㄱᄀ\u{FFA1}㈀", "\u{3130}\u{318F}一"),
            (is_kana, "あアｱ\u{1B000}", "・ー゛一"),
            (is_han, "一々〇\u{323B0}", "。「가あ"),
        ] {
            for character in inside.chars() {
                assert!(is_script(character), "{character:?} is in the script");
            }
            for character in outside.chars() {
                assert!(!is_script(character), "{character:?} is not");
            }
        }
    }
}
