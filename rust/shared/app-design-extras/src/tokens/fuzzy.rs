//! The part of Fuse.js 7.5.0 (`packages/vue/src/shared/search/fuzzy.ts`: `fuzzyFilter` with
//! `threshold: 0.2, ignoreLocation: true`) that decides whether a query matches an item: the
//! Bitap search, bit for bit as `fuse.mjs`'s `search` and `BitapSearch` run it, over UTF-16 code
//! units as JavaScript indexes strings.

/// `createPatternAlphabet(pattern)`: the 32-bit mask of each character in a chunk.
fn pattern_alphabet(pattern: &[u16]) -> std::collections::HashMap<u16, u32> {
    let mut mask: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
    let len = pattern.len() as u32;
    for (index, unit) in pattern.iter().enumerate() {
        let bit = 1u32.wrapping_shl(len - index as u32 - 1);
        *mask.entry(*unit).or_insert(0) |= bit;
    }
    mask
}

fn calc_score(errors: f64, pattern_len: f64) -> f64 {
    // `ignoreLocation` is set: accuracy only.
    errors / pattern_len
}

/// `search(text, pattern, patternAlphabet, { threshold: 0.2, ignoreLocation: true })`.
fn bitap_search(
    text: &[u16],
    pattern: &[u16],
    alphabet: &std::collections::HashMap<u16, u32>,
    threshold: f64,
) -> (bool, f64) {
    let pattern_len = pattern.len();
    let text_len = text.len();
    let expected_location = 0usize;
    let mut current_threshold = threshold;
    let mut best_location: i64 = -1;
    let mut final_score = 1.0f64;
    let mut best_errors = 0usize;

    let calc = |errors: f64| calc_score(errors, pattern_len as f64);

    // Exact occurrences tighten the threshold before the fuzzy pass.
    let mut position = 0usize;
    while position + pattern_len <= text_len {
        if text[position..position + pattern_len] == *pattern {
            let score = calc(0.0);
            current_threshold = current_threshold.min(score);
            position += pattern_len;
        } else {
            position += 1;
        }
    }

    let mut last_bit_arr: Vec<u32> = Vec::new();
    let mut bin_max = pattern_len + text_len;
    let mask = 1u32.wrapping_shl((pattern_len - 1) as u32);
    for i in 0..pattern_len {
        let mut bin_min = 0usize;
        let mut bin_mid = bin_max;
        while bin_min < bin_mid {
            if calc(i as f64) <= current_threshold {
                let _ = expected_location;
                bin_min = bin_mid;
            } else {
                bin_max = bin_mid;
            }
            bin_mid = (bin_max - bin_min) / 2 + bin_min;
        }
        bin_max = bin_mid;
        let mut start = 1usize;
        let finish = bin_mid.min(text_len) + pattern_len;
        let mut bit_arr = vec![0u32; finish + 2];
        bit_arr[finish + 1] = 1u32.wrapping_shl(i as u32).wrapping_sub(1);
        let mut j = finish;
        while j >= start {
            let current_location = j - 1;
            let char_match = if current_location < text_len {
                alphabet.get(&text[current_location]).copied().unwrap_or(0)
            } else {
                0
            };
            let shifted = bit_arr[j + 1].wrapping_shl(1) | 1;
            bit_arr[j] = shifted & char_match;
            if i > 0 {
                let previous_right = last_bit_arr.get(j + 1).copied().unwrap_or(0);
                let previous_here = last_bit_arr.get(j).copied().unwrap_or(0);
                bit_arr[j] |= (previous_right | previous_here).wrapping_shl(1) | 1 | previous_right;
            }
            if bit_arr[j] & mask != 0 {
                final_score = calc(i as f64);
                if final_score <= current_threshold {
                    current_threshold = final_score;
                    best_location = current_location as i64;
                    best_errors = i;
                    if best_location <= expected_location as i64 {
                        break;
                    }
                    start = 1usize.max(2 * expected_location - best_location as usize);
                }
            }
            if j == 1 {
                break;
            }
            j -= 1;
        }
        if calc((i + 1) as f64) > current_threshold {
            break;
        }
        last_bit_arr = bit_arr;
    }
    let _ = best_errors;
    (best_location >= 0, final_score.max(0.001))
}

/// `BitapSearch.searchIn(text)` for one pattern with the fixed options.
fn search_in(pattern: &[u16], text: &[u16]) -> bool {
    if pattern == text {
        return !text.is_empty();
    }
    let chunks: Vec<&[u16]> = if pattern.len() > 32 {
        let mut chunks = Vec::new();
        let mut i = 0usize;
        let len = pattern.len();
        let remainder = len % 32;
        let end = len - remainder;
        while i < end {
            chunks.push(&pattern[i..i + 32]);
            i += 32;
        }
        if remainder > 0 {
            chunks.push(&pattern[len - 32..]);
        }
        chunks
    } else {
        vec![pattern]
    };
    let mut has_match = false;
    for chunk in chunks {
        let alphabet = pattern_alphabet(chunk);
        let (matched, _) = bitap_search(text, chunk, &alphabet, 0.2);
        if matched {
            has_match = true;
        }
    }
    has_match
}

fn lower_units(text: &str) -> Vec<u16> {
    // JavaScript's `toLowerCase` on the common path; non-ASCII case mapping differs in a few
    // scripts, as it does for every Rust port of a JS string helper.
    text.to_lowercase().encode_utf16().collect()
}

/// `new Fuse(items, { threshold: 0.2, ignoreLocation: true, keys }).search(term)` membership: does
/// any of `texts` match `term`? `term` is already trimmed.
pub fn fuse_matches(term: &str, texts: &[Vec<u16>]) -> bool {
    let pattern = lower_units(term);
    if pattern.is_empty() {
        return true;
    }
    texts
        .iter()
        .any(|text| search_in(&pattern, &lower_text(text)))
}

fn lower_text(text: &[u16]) -> Vec<u16> {
    // Fuse lowercases the indexed string when the search runs.
    String::from_utf16_lossy(text)
        .to_lowercase()
        .encode_utf16()
        .collect()
}
