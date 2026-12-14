//! `text/graphemes.ts`: user-perceived characters over JavaScript string indices. TS segments
//! with `Intl.Segmenter`; `unicode-segmentation` implements the same extended grapheme clusters,
//! so an emoji sequence, a flag, a keycap or a surrogate pair is never split.

use unicode_segmentation::UnicodeSegmentation;

/// `nextGraphemeBoundary(text, index)`: the boundary after the character at UTF-16 `index`, or
/// the text's end.
pub fn next_grapheme_boundary(text: &str, index: usize) -> usize {
    let length = utf16_len(text);
    if index >= length {
        return length;
    }
    let mut offset = 0;
    for grapheme in text.graphemes(true) {
        offset += utf16_len(grapheme);
        if index < offset {
            return offset;
        }
    }
    length
}

/// `previousGraphemeBoundary(text, index)`: the boundary before the character that ends at
/// UTF-16 `index`, or the text's start.
pub fn previous_grapheme_boundary(text: &str, index: usize) -> usize {
    let length = utf16_len(text);
    if index == 0 || length == 0 {
        return 0;
    }
    let at = index.min(length) - 1;
    let mut start = 0;
    let mut end = 0;
    for grapheme in text.graphemes(true) {
        end += utf16_len(grapheme);
        if at < end {
            return start;
        }
        start = end;
    }
    0
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::{next_grapheme_boundary, previous_grapheme_boundary};

    #[test]
    fn emoji_sequences_are_one_grapheme() {
        // The modifier U+1F3FD and the tag characters after U+1F3F4 are surrogate pairs, which
        // a table over single UTF-16 units (the hand-written helper's) can never match.
        assert_eq!(next_grapheme_boundary("👍🏽x", 0), 4);
        assert_eq!(previous_grapheme_boundary("x👍🏽", 5), 1);
        // A zero-width-joiner family is one cluster.
        assert_eq!(next_grapheme_boundary("👨‍👩‍👧‍👦x", 0), 11);
        // A regional-indicator pair is one flag.
        assert_eq!(next_grapheme_boundary("🇯🇵x", 0), 4);
        // A keycap is its base, the emoji selector and the enclosing keycap.
        assert_eq!(next_grapheme_boundary("1️⃣x", 0), 3);
        // A tag sequence is a black flag and its tag characters.
        let scotland = "🏴󠁧󠁢󠁳󠁣󠁴󠁿x";
        assert_eq!(next_grapheme_boundary(scotland, 0), 14);
        assert_eq!(previous_grapheme_boundary(scotland, 14), 0);
    }

    #[test]
    fn boundaries_follow_the_index() {
        assert_eq!(next_grapheme_boundary("a👍🏽b", 1), 5);
        assert_eq!(next_grapheme_boundary("a👍🏽b", 5), 6);
        assert_eq!(next_grapheme_boundary("a👍🏽b", 6), 6);
        assert_eq!(next_grapheme_boundary("a👍🏽b", 99), 6);
        assert_eq!(previous_grapheme_boundary("a👍🏽b", 5), 1);
        assert_eq!(previous_grapheme_boundary("a👍🏽b", 1), 0);
        assert_eq!(previous_grapheme_boundary("a👍🏽b", 0), 0);
        assert_eq!(previous_grapheme_boundary("", 3), 0);
    }
}
