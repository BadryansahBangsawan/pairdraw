//! `fuzzySearch` (`packages/vue/src/shared/search/fuzzy.ts`): Fuse.js 7.5.0 with `threshold: 0.2`,
//! `ignoreLocation: true` and equally weighted keys, ported for the command palette. The Bitap
//! search, the field-length norm and the score product follow `fuse.mjs` (`BitapSearch`,
//! `search`, `computeScore`, `norm`, `computeScoreSingle`).

const THRESHOLD: f64 = 0.2;
const MAX_BITS: usize = 32;

/// One searchable record: each key holds one or more strings (`keywords` is an array).
pub struct Record<'a> {
    pub fields: Vec<Vec<&'a str>>,
}

/// `computeScore` with `ignoreLocation`: the error ratio.
fn compute_score(errors: usize, pattern_len: usize) -> f64 {
    errors as f64 / pattern_len as f64
}

fn alphabet(pattern: &[char]) -> Vec<(char, u32)> {
    let len = pattern.len();
    let mut mask: Vec<(char, u32)> = Vec::new();
    for (i, ch) in pattern.iter().enumerate() {
        let bit = 1u32 << (len - i - 1);
        match mask.iter_mut().find(|(c, _)| c == ch) {
            Some((_, value)) => *value |= bit,
            None => mask.push((*ch, bit)),
        }
    }
    mask
}

fn find(haystack: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (from..=haystack.len() - needle.len()).find(|&i| haystack[i..i + needle.len()] == *needle)
}

/// `search(text, pattern, patternAlphabet, options)`: `(isMatch, score)`.
fn bitap(text: &[char], pattern: &[char], alphabet: &[(char, u32)]) -> (bool, f64) {
    let pattern_len = pattern.len();
    let text_len = text.len();
    let mut current_threshold = THRESHOLD;
    let mut best_location = 0usize;
    // Exact matches lower the threshold first.
    while let Some(index) = find(text, pattern, best_location) {
        current_threshold = current_threshold.min(compute_score(0, pattern_len));
        best_location = index + pattern_len;
    }
    let mut best: Option<usize> = None;
    let mut last_bits: Vec<u32> = Vec::new();
    let mut final_score = 1.0;
    let mut bin_max = pattern_len + text_len;
    let mask = 1u32 << (pattern_len - 1);
    let char_mask = |ch: char| {
        alphabet
            .iter()
            .find(|(c, _)| *c == ch)
            .map_or(0, |(_, value)| *value)
    };
    for i in 0..pattern_len {
        let mut bin_min = 0usize;
        let mut bin_mid = bin_max;
        while bin_min < bin_mid {
            if compute_score(i, pattern_len) <= current_threshold {
                bin_min = bin_mid;
            } else {
                bin_max = bin_mid;
            }
            bin_mid = (bin_max - bin_min) / 2 + bin_min;
        }
        bin_max = bin_mid;
        // `max(1, expectedLocation - binMid + 1)` with `expectedLocation` 0.
        let start = 1usize;
        let finish = bin_mid.min(text_len) + pattern_len;
        let mut bits = vec![0u32; finish + 2];
        bits[finish + 1] = (1u32 << i).wrapping_sub(1);
        let mut j = finish;
        while j >= start {
            let location = j - 1;
            let char_match = text.get(location).map_or(0, |ch| char_mask(*ch));
            bits[j] = ((bits[j + 1] << 1) | 1) & char_match;
            if i > 0 {
                let next = last_bits.get(j + 1).copied().unwrap_or(0);
                let here = last_bits.get(j).copied().unwrap_or(0);
                bits[j] |= ((next | here) << 1) | 1 | next;
            }
            if bits[j] & mask != 0 {
                final_score = compute_score(i, pattern_len);
                if final_score <= current_threshold {
                    current_threshold = final_score;
                    best = Some(location);
                    // `bestLocation <= expectedLocation` (0): the leftmost match wins.
                    // (`start` stays `max(1, 2 * expectedLocation - bestLocation)`, 1.)
                    if location == 0 {
                        break;
                    }
                }
            }
            j -= 1;
        }
        if compute_score(i + 1, pattern_len) > current_threshold {
            break;
        }
        last_bits = bits;
    }
    (best.is_some(), final_score.max(0.001))
}

/// `BitapSearch.searchIn(text)` for a lowercased pattern.
fn search_in(text: &str, pattern: &str) -> (bool, f64) {
    let text_lower = text.to_lowercase();
    if text_lower == pattern {
        return (true, 0.0);
    }
    let text: Vec<char> = text_lower.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    let len = pattern.len();
    let mut chunks: Vec<&[char]> = Vec::new();
    if len > MAX_BITS {
        let remainder = len % MAX_BITS;
        let end = len - remainder;
        let mut i = 0;
        while i < end {
            chunks.push(&pattern[i..i + MAX_BITS]);
            i += MAX_BITS;
        }
        if remainder > 0 {
            chunks.push(&pattern[len - MAX_BITS..]);
        }
    } else {
        chunks.push(&pattern);
    }
    let mut total = 0.0;
    let mut any = false;
    for chunk in &chunks {
        let (is_match, score) = bitap(&text, chunk, &alphabet(chunk));
        any |= is_match;
        total += score;
    }
    if any {
        (true, total / chunks.len() as f64)
    } else {
        (false, 1.0)
    }
}

/// `norm(weight = 1).get(value)`: `1 / sqrt(tokens)`, rounded to three places.
fn field_norm(value: &str) -> f64 {
    let is_space = |ch: char| matches!(ch as u32, 9..=13 | 32 | 160);
    let tokens = value
        .split(is_space)
        .filter(|token| !token.is_empty())
        .count()
        .max(1);
    (1000.0 / (tokens as f64).sqrt()).round() / 1000.0
}

/// The indices of the records that match `query`, best first (`Fuse.search`).
pub fn fuzzy_search(records: &[Record<'_>], query: &str) -> Vec<usize> {
    let pattern = query.to_lowercase();
    if pattern.is_empty() {
        return Vec::new();
    }
    let mut results: Vec<(f64, usize)> = Vec::new();
    for (index, record) in records.iter().enumerate() {
        let key_weight = 1.0 / record.fields.len().max(1) as f64;
        let mut matched = false;
        let mut total = 1.0f64;
        for values in &record.fields {
            for value in values {
                if value.trim().is_empty() {
                    continue;
                }
                let (is_match, score) = search_in(value, &pattern);
                if !is_match {
                    continue;
                }
                matched = true;
                let score = if score == 0.0 { f64::EPSILON } else { score };
                total *= score.powf(key_weight * field_norm(value));
            }
        }
        if matched {
            results.push((total, index));
        }
    }
    results.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    results.into_iter().map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record<'a>(label: &'a str) -> Record<'a> {
        Record {
            fields: vec![vec![label], vec![], vec![]],
        }
    }

    #[test]
    fn substring_matches_and_misses() {
        let records = [
            record("Zoom in"),
            record("Save"),
            record("Zoom to fit"),
            record("Undo"),
        ];
        assert_eq!(fuzzy_search(&records, "zoom"), vec![0, 2]);
        assert_eq!(fuzzy_search(&records, "qqqq"), Vec::<usize>::new());
        assert_eq!(fuzzy_search(&records, "save"), vec![1]);
    }

    #[test]
    fn one_typo_in_five_letters_stays_under_the_threshold() {
        let records = [record("Redo"), record("Rulers")];
        // One error in "rulrs" (5 letters) is 0.2, the threshold.
        assert_eq!(fuzzy_search(&records, "rulrs"), vec![1]);
    }
}
