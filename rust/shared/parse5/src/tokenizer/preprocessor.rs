//! `dist/tokenizer/preprocessor.js`: HTML input preprocessing over UTF-16 code units, as
//! parse5 does. Parse errors (`_err`) are diagnostics only and are not reported here.

use crate::common::unicode::{EOF, get_surrogate_pair_code_point, is_surrogate, is_surrogate_pair};

/// `Preprocessor` (`preprocessor.js:9-…`). The whole input is written once (`last_chunk_written =
/// true`), as parse5's `parse`/`parseFragment` do.
pub struct Preprocessor {
    pub html: Vec<u16>,
    pub pos: isize,
    last_gap_pos: isize,
    gap_stack: Vec<isize>,
    skip_next_new_line: bool,
    last_chunk_written: bool,
    is_eol: bool,
}

impl Default for Preprocessor {
    fn default() -> Self {
        Self::new()
    }
}

impl Preprocessor {
    pub fn new() -> Preprocessor {
        Preprocessor {
            html: Vec::new(),
            pos: -1,
            last_gap_pos: -2,
            gap_stack: Vec::new(),
            skip_next_new_line: false,
            last_chunk_written: false,
            is_eol: false,
        }
    }

    fn add_gap(&mut self) {
        self.gap_stack.push(self.last_gap_pos);
        self.last_gap_pos = self.pos;
    }

    fn process_surrogate(&mut self, cp: i32) -> i32 {
        if self.pos != self.html.len() as isize - 1 {
            let next_cp = self.html[(self.pos + 1) as usize] as i32;
            if is_surrogate_pair(next_cp) {
                self.pos += 1;
                self.add_gap();
                return get_surrogate_pair_code_point(cp, next_cp);
            }
        } else if !self.last_chunk_written {
            return EOF;
        }
        cp
    }

    pub fn write(&mut self, chunk: &str, is_last_chunk: bool) {
        let units: Vec<u16> = chunk.encode_utf16().collect();
        self.html.extend_from_slice(&units);
        self.last_chunk_written = is_last_chunk;
    }

    pub fn insert_html_at_current_pos(&mut self, chunk: &str) {
        let at = (self.pos + 1) as usize;
        let units: Vec<u16> = chunk.encode_utf16().collect();
        self.html.splice(at..at, units);
    }

    /// `startsWith(pattern, caseSensitive)` (`preprocessor.js:146-160`).
    pub fn starts_with(&mut self, pattern: &str, case_sensitive: bool) -> bool {
        let pattern: Vec<u16> = pattern.encode_utf16().collect();
        if self.pos + pattern.len() as isize > self.html.len() as isize {
            return false;
        }
        // JS `startsWith(pattern, position)` clamps a negative position to 0.
        let base = self.pos.max(0);
        let at = base as usize;
        if case_sensitive {
            return self.html.len() >= at + pattern.len()
                && self.html[at..at + pattern.len()] == pattern[..];
        }
        for (i, expected) in pattern.iter().enumerate() {
            let index = at + i;
            if index >= self.html.len() {
                return false;
            }
            let cp = self.html[index] | 0x20;
            if cp != *expected {
                return false;
            }
        }
        true
    }

    /// `peek(offset)` (`preprocessor.js:161-170`).
    pub fn peek(&self, offset: isize) -> i32 {
        let pos = self.pos + offset;
        if pos >= self.html.len() as isize {
            return EOF;
        }
        if pos < 0 {
            return EOF;
        }
        let code = self.html[pos as usize] as i32;
        if code == crate::common::unicode::code_points::CARRIAGE_RETURN as i32 {
            crate::common::unicode::code_points::LINE_FEED as i32
        } else {
            code
        }
    }

    /// `advance()` (`preprocessor.js:171-226`).
    pub fn advance(&mut self) -> i32 {
        self.pos += 1;
        if self.is_eol {
            self.is_eol = false;
            // line bookkeeping is only for error locations
        }
        if self.pos >= self.html.len() as isize {
            return EOF;
        }
        let mut cp = self.html[self.pos as usize] as i32;
        if cp == crate::common::unicode::code_points::CARRIAGE_RETURN as i32 {
            self.is_eol = true;
            self.skip_next_new_line = true;
            return crate::common::unicode::code_points::LINE_FEED as i32;
        }
        if cp == crate::common::unicode::code_points::LINE_FEED as i32 {
            self.is_eol = true;
            if self.skip_next_new_line {
                self.skip_next_new_line = false;
                self.add_gap();
                return self.advance();
            }
        }
        self.skip_next_new_line = false;
        if is_surrogate(cp) {
            cp = self.process_surrogate(cp);
        }
        cp
    }

    /// `retreat(count)` (`preprocessor.js:239-246`).
    pub fn retreat(&mut self, count: usize) {
        self.pos -= count as isize;
        while self.pos < self.last_gap_pos {
            self.last_gap_pos = self.gap_stack.pop().unwrap_or(-2);
            self.pos -= 1;
        }
        self.is_eol = false;
    }
}
