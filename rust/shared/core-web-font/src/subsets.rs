//! `webFontSubsetsForText` (`resolver.ts`): the subsets a request asks for, the seven text ones
//! plus the script subsets the characters name.

use unicode_script::{Script, UnicodeScript};

/// The script subsets a text's characters add to the request.
pub fn script_subsets(text: &str, subsets: &mut Vec<String>) {
    let mut arabic = false;
    let mut hebrew = false;
    let mut thai = false;
    let mut devanagari = false;
    let mut hangul = false;
    let mut kana = false;
    let mut han = false;
    for character in text.chars() {
        match character.script() {
            Script::Arabic => arabic = true,
            Script::Hebrew => hebrew = true,
            Script::Thai => thai = true,
            Script::Devanagari => devanagari = true,
            Script::Hangul => hangul = true,
            Script::Hiragana | Script::Katakana => kana = true,
            Script::Han => han = true,
            _ => {}
        }
    }
    let mut add = |name: &str| {
        if !subsets.iter().any(|held| held == name) {
            subsets.push(name.to_owned());
        }
    };
    if arabic {
        add("arabic");
    }
    if hebrew {
        add("hebrew");
    }
    if thai {
        add("thai");
    }
    if devanagari {
        add("devanagari");
    }
    if hangul {
        add("korean");
    }
    if kana {
        add("japanese");
    }
    if han {
        add("chinese-simplified");
        add("chinese-traditional");
        add("japanese");
    }
}
