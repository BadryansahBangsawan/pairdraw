//! `/\p{Emoji_Presentation}/u` (`canvas/text/shape.ts`): the code points that show as emoji
//! without a variation selector, over the Unicode data the oracle's runtime carries.

use crate::emoji_data;

/// Whether the character shows as an emoji without a variation selector: the table generated
/// from Unicode 17.0.0's `emoji-data.txt`, the version Bun 1.4.2's JavaScriptCore matches
/// (U+1FAEA, added in Emoji 17.0, tests true there).
pub fn is_emoji_presentation(character: char) -> bool {
    let code = character as u32;
    emoji_data::EMOJI_PRESENTATION
        .binary_search_by(|(start, end)| {
            if code < *start {
                std::cmp::Ordering::Greater
            } else if code > *end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::is_emoji_presentation;

    #[test]
    fn emoji_presentation_follows_the_oracles_unicode_version() {
        assert!(is_emoji_presentation('😀'));
        assert!(is_emoji_presentation('⌚'));
        // Emoji, but not Emoji_Presentation: it needs U+FE0F to show as an emoji.
        assert!(!is_emoji_presentation('\u{a9}'));
        assert!(!is_emoji_presentation('\u{2122}'));
        // Added in Unicode 15.0 and 17.0, which the oracle's runtime and this table both cover.
        assert!(is_emoji_presentation('\u{1fae8}'));
        assert!(is_emoji_presentation('\u{1faea}'));
    }
}
