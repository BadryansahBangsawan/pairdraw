//! `entities@8`'s decoder (`dist/decode.js`, `dist/decode-codepoint.js`), the package parse5
//! 8.0.1 uses for named and numeric character references. The decode tree is
//! [`entities_data::HTML_DECODE_TREE`], dumped from `dist/generated/decode-data-html.js`.
//! The tokenizer applies emission effects itself, so the decoder records the emitted code
//! points (`take_code_points`) instead of calling back.

use super::entities_data::HTML_DECODE_TREE;

/// `BinTrieFlags` (`entities/dist/internal/bin-trie-flags.js`).
mod flags {
    pub const VALUE_LENGTH: u16 = 0b1100_0000_0000_0000;
    pub const FLAG13: u16 = 0b0010_0000_0000_0000;
    pub const BRANCH_LENGTH: u16 = 0b0001_1111_1000_0000;
    pub const JUMP_TABLE: u16 = 0b0000_0000_0111_1111;
    pub const VALUE_LENGTH_SHIFT: u16 = 14;
    pub const BRANCH_LENGTH_SHIFT: u16 = 7;
}

const TO_LOWER_BIT: u16 = 0b10_0000;

/// `DecodingMode` (`decode.js:52-62`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodingMode {
    Legacy,
    Strict,
    Attribute,
}

/// `EntityDecoderState` (`decode.js:33-44`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    EntityStart,
    NumericStart,
    NumericDecimal,
    NumericHex,
    NamedEntity,
}

/// `EntityDecoder` (`decode.js:66-455`).
pub struct EntityDecoder {
    state: State,
    consumed: usize,
    result: usize,
    tree_index: usize,
    excess: usize,
    decode_mode: DecodingMode,
    run_consumed: usize,
    /// The code points emitted by the current `write`/`end`, each with its `consumed` count.
    emitted: Vec<(u32, usize)>,
}

impl Default for EntityDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityDecoder {
    pub fn new() -> EntityDecoder {
        EntityDecoder {
            state: State::EntityStart,
            consumed: 1,
            result: 0,
            tree_index: 0,
            excess: 1,
            decode_mode: DecodingMode::Strict,
            run_consumed: 0,
            emitted: Vec::new(),
        }
    }

    /// `startEntity` (`decode.js:106-113`).
    pub fn start_entity(&mut self, decode_mode: DecodingMode) {
        self.decode_mode = decode_mode;
        self.state = State::EntityStart;
        self.result = 0;
        self.tree_index = 0;
        self.excess = 1;
        self.consumed = 1;
        self.run_consumed = 0;
    }

    /// The code points emitted since the last `take_code_points`, consumed counts included.
    pub fn take_code_points(&mut self) -> Vec<(u32, usize)> {
        std::mem::take(&mut self.emitted)
    }

    /// `write(input, offset)` (`decode.js:125-146`).
    pub fn write(&mut self, input: &[u16], offset: usize) -> i32 {
        match self.state {
            State::EntityStart => {
                if offset < input.len() && input[offset] == b'#' as u16 {
                    self.state = State::NumericStart;
                    self.consumed += 1;
                    return self.state_numeric_start(input, offset + 1);
                }
                self.state = State::NamedEntity;
                self.state_named_entity(input, offset)
            }
            State::NumericStart => self.state_numeric_start(input, offset),
            State::NumericDecimal => self.state_numeric_decimal(input, offset),
            State::NumericHex => self.state_numeric_hex(input, offset),
            State::NamedEntity => self.state_named_entity(input, offset),
        }
    }

    fn state_numeric_start(&mut self, input: &[u16], offset: usize) -> i32 {
        if offset >= input.len() {
            return -1;
        }
        if input[offset] | TO_LOWER_BIT == b'x' as u16 {
            self.state = State::NumericHex;
            self.consumed += 1;
            return self.state_numeric_hex(input, offset + 1);
        }
        self.state = State::NumericDecimal;
        self.state_numeric_decimal(input, offset)
    }

    fn state_numeric_hex(&mut self, input: &[u16], offset: usize) -> i32 {
        let mut at = offset;
        while at < input.len() {
            let ch = input[at];
            let lower = ch | TO_LOWER_BIT;
            if (b'0' as u16..=b'9' as u16).contains(&ch)
                || (b'a' as u16..=b'f' as u16).contains(&lower)
            {
                let digit = if ch <= b'9' as u16 {
                    ch - b'0' as u16
                } else {
                    (ch | TO_LOWER_BIT) - b'a' as u16 + 10
                } as usize;
                self.result = self.result * 16 + digit;
                self.consumed += 1;
                at += 1;
            } else {
                return self.emit_numeric_entity(ch, 3);
            }
        }
        -1
    }

    fn state_numeric_decimal(&mut self, input: &[u16], offset: usize) -> i32 {
        let mut at = offset;
        while at < input.len() {
            let ch = input[at];
            if (b'0' as u16..=b'9' as u16).contains(&ch) {
                self.result = self.result * 10 + (ch - b'0' as u16) as usize;
                self.consumed += 1;
                at += 1;
            } else {
                return self.emit_numeric_entity(ch, 2);
            }
        }
        -1
    }

    fn emit_numeric_entity(&mut self, last_cp: u16, expected_length: usize) -> i32 {
        if self.consumed <= expected_length {
            return 0;
        }
        if last_cp == b';' as u16 {
            self.consumed += 1;
        } else if self.decode_mode == DecodingMode::Strict {
            return 0;
        }
        let replaced = replace_code_point(self.result);
        self.emitted.push((replaced, self.consumed));
        self.consumed as i32
    }

    fn state_named_entity(&mut self, input: &[u16], offset: usize) -> i32 {
        let decode_tree = &HTML_DECODE_TREE;
        let mut current = decode_tree[self.tree_index];
        let mut value_length = (current & flags::VALUE_LENGTH) >> flags::VALUE_LENGTH_SHIFT;
        let mut at = offset;
        while at < input.len() {
            if value_length == 0 && (current & flags::FLAG13) != 0 {
                let run_length = (current & flags::BRANCH_LENGTH) >> flags::BRANCH_LENGTH_SHIFT;
                if self.run_consumed == 0 {
                    let first_char = current & flags::JUMP_TABLE;
                    if input[at] != first_char {
                        return if self.result == 0 {
                            0
                        } else {
                            self.emit_not_terminated_named_entity()
                        };
                    }
                    at += 1;
                    self.excess += 1;
                    self.run_consumed += 1;
                }
                while self.run_consumed < run_length as usize {
                    if at >= input.len() {
                        return -1;
                    }
                    let char_index_in_packed = self.run_consumed - 1;
                    let packed_word =
                        decode_tree[self.tree_index + 1 + (char_index_in_packed >> 1)];
                    let expected_char = if char_index_in_packed.is_multiple_of(2) {
                        packed_word & 0xff
                    } else {
                        (packed_word >> 8) & 0xff
                    };
                    if input[at] != expected_char {
                        self.run_consumed = 0;
                        return if self.result == 0 {
                            0
                        } else {
                            self.emit_not_terminated_named_entity()
                        };
                    }
                    at += 1;
                    self.excess += 1;
                    self.run_consumed += 1;
                }
                self.run_consumed = 0;
                self.tree_index += 1 + (run_length as usize >> 1);
                current = decode_tree[self.tree_index];
                value_length = (current & flags::VALUE_LENGTH) >> flags::VALUE_LENGTH_SHIFT;
            }
            if at >= input.len() {
                break;
            }
            let ch = input[at];
            if ch == b';' as u16 && value_length != 0 && (current & flags::FLAG13) != 0 {
                return self.emit_named_entity_data(
                    self.tree_index,
                    value_length,
                    self.consumed + self.excess,
                );
            }
            let next = determine_branch(
                decode_tree,
                current,
                self.tree_index + std::cmp::max(1, value_length as usize),
                ch,
            );
            if next < 0 {
                return if self.result == 0
                    || (self.decode_mode == DecodingMode::Attribute
                        && (value_length == 0 || is_entity_in_attribute_invalid_end(ch)))
                {
                    0
                } else {
                    self.emit_not_terminated_named_entity()
                };
            }
            self.tree_index = next as usize;
            current = decode_tree[self.tree_index];
            value_length = (current & flags::VALUE_LENGTH) >> flags::VALUE_LENGTH_SHIFT;
            if value_length != 0 {
                if ch == b';' as u16 {
                    return self.emit_named_entity_data(
                        self.tree_index,
                        value_length,
                        self.consumed + self.excess,
                    );
                }
                if self.decode_mode != DecodingMode::Strict && (current & flags::FLAG13) == 0 {
                    self.result = self.tree_index;
                    self.consumed += self.excess;
                    self.excess = 0;
                }
            }
            at += 1;
            self.excess += 1;
        }
        -1
    }

    fn emit_not_terminated_named_entity(&mut self) -> i32 {
        let value_length =
            (HTML_DECODE_TREE[self.result] & flags::VALUE_LENGTH) >> flags::VALUE_LENGTH_SHIFT;
        self.emit_named_entity_data(self.result, value_length, self.consumed);
        self.consumed as i32
    }

    fn emit_named_entity_data(&mut self, result: usize, value_length: u16, consumed: usize) -> i32 {
        let tree = &HTML_DECODE_TREE;
        let code_point = if value_length == 1 {
            (tree[result] & !(flags::VALUE_LENGTH | flags::FLAG13)) as u32
        } else {
            tree[result + 1] as u32
        };
        self.emitted.push((code_point, consumed));
        if value_length == 3 {
            self.emitted.push((tree[result + 2] as u32, consumed));
        }
        consumed as i32
    }

    /// `end()` (`decode.js:400-427`).
    pub fn end(&mut self) -> i32 {
        match self.state {
            State::NamedEntity => {
                if self.result != 0
                    && (self.decode_mode != DecodingMode::Attribute
                        || self.result == self.tree_index)
                {
                    self.emit_not_terminated_named_entity()
                } else {
                    0
                }
            }
            State::NumericDecimal => self.emit_numeric_entity(0, 2),
            State::NumericHex => self.emit_numeric_entity(0, 3),
            State::NumericStart => 0,
            State::EntityStart => 0,
        }
    }
}

/// `determineBranch` (`decode.js:475-525`).
fn determine_branch(decode_tree: &[u16], current: u16, node_index: usize, ch: u16) -> i32 {
    let branch_count = (current & flags::BRANCH_LENGTH) >> flags::BRANCH_LENGTH_SHIFT;
    let jump_offset = current & flags::JUMP_TABLE;
    if branch_count == 0 {
        return if jump_offset != 0 && ch == jump_offset {
            node_index as i32
        } else {
            -1
        };
    }
    if jump_offset != 0 {
        let value = ch as i32 - jump_offset as i32;
        return if value < 0 || value >= branch_count as i32 {
            -1
        } else {
            decode_tree[node_index + value as usize] as i32 - 1
        };
    }
    let packed_key_slots = (branch_count as usize + 1) >> 1;
    let mut lo = 0usize;
    let mut hi = branch_count as usize - 1;
    while lo <= hi {
        let mid = (lo + hi) >> 1;
        let slot = mid >> 1;
        let packed = decode_tree[node_index + slot];
        let mid_key = (packed >> ((mid & 1) * 8)) & 0xff;
        if mid_key < ch {
            lo = mid + 1;
        } else if mid_key > ch {
            hi = mid.wrapping_sub(1);
            if mid == 0 {
                break;
            }
        } else {
            return decode_tree[node_index + packed_key_slots + mid] as i32;
        }
    }
    -1
}

fn is_entity_in_attribute_invalid_end(ch: u16) -> bool {
    let value = ch as u32;
    ch == b'=' as u16
        || (0x30..=0x39).contains(&value)
        || (0x41..=0x5a).contains(&value)
        || (0x61..=0x7a).contains(&value)
}

/// `replaceCodePoint` (`decode-codepoint.js:36-42`).
pub fn replace_code_point(code_point: usize) -> u32 {
    const DECODE_MAP: &[(usize, u32)] = &[
        (0, 65_533),
        (128, 8364),
        (130, 8218),
        (131, 402),
        (132, 8222),
        (133, 8230),
        (134, 8224),
        (135, 8225),
        (136, 710),
        (137, 8240),
        (138, 352),
        (139, 8249),
        (140, 338),
        (142, 381),
        (145, 8216),
        (146, 8217),
        (147, 8220),
        (148, 8221),
        (149, 8226),
        (150, 8211),
        (151, 8212),
        (152, 732),
        (153, 8482),
        (154, 353),
        (155, 8250),
        (156, 339),
        (158, 382),
        (159, 376),
    ];
    if (0xd800..=0xdfff).contains(&code_point) || code_point > 0x10ffff {
        return 0xfffd;
    }
    DECODE_MAP
        .iter()
        .find(|(from, _)| *from == code_point)
        .map_or(code_point as u32, |(_, to)| *to)
}
