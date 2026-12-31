//! `text/graphemes.ts`: user-perceived characters over JavaScript string indices. TS segments
//! with `Intl.Segmenter`; `unicode-segmentation` implements the same extended grapheme clusters,
//! so an emoji sequence, a flag, a keycap or a surrogate pair is never split.

use std::cell::OnceCell;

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

/// Where each character of a text ends, for a caller that asks `next_grapheme_boundary` over and
/// over: the text is read once, at the first question.
pub struct GraphemeEnds<'a> {
    text: &'a str,
    ends: OnceCell<Vec<usize>>,
}

impl<'a> GraphemeEnds<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            ends: OnceCell::new(),
        }
    }

    /// `next_grapheme_boundary(text, index)`.
    pub fn after(&self, index: usize) -> usize {
        let ends = self.ends.get_or_init(|| {
            let mut offset = 0;
            self.text
                .graphemes(true)
                .map(|grapheme| {
                    offset += utf16_len(grapheme);
                    offset
                })
                .collect()
        });
        ends.get(ends.partition_point(|end| *end <= index))
            .or(ends.last())
            .copied()
            .unwrap_or(0)
    }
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
    use super::{GraphemeEnds, next_grapheme_boundary, previous_grapheme_boundary};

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

    #[test]
    fn the_ends_of_a_text_are_its_next_boundaries() {
        for text in ["", "abc", "a👍🏽b", "🇯🇵🇯🇵x", "1️⃣ 👨‍👩‍👧‍👦", "e\u{301}\r\n"]
        {
            let ends = GraphemeEnds::new(text);
            for index in 0..super::utf16_len(text) + 3 {
                assert_eq!(
                    ends.after(index),
                    next_grapheme_boundary(text, index),
                    "{text:?} at {index}"
                );
            }
        }
    }
}
