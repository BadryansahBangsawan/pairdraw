//! Acorn 8.18.0's RegExp validator (`RegExpValidationState` and the `regexp_*` methods), with the
//! `u`/`v` modes and acorn's exact errors.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

use crate::regexp_tables;

const CHAR_SET_NONE: i32 = 0;
const CHAR_SET_OK: i32 = 1;
const CHAR_SET_STRING: i32 = 2;

#[derive(Clone)]
struct BranchId {
    parent: Option<Rc<BranchId>>,
    id: usize,
    base: usize,
}

impl BranchId {
    fn separated_from(&self, other: &BranchId) -> bool {
        for_each_chain(self, &mut |this| {
            for_each_chain(other, &mut |that| {
                this.base == that.base && this.id != that.id
            })
        })
    }
}

fn for_each_chain(branch: &BranchId, f: &mut impl FnMut(&BranchId) -> bool) -> bool {
    let mut current = Some(branch);
    while let Some(node) = current {
        if f(node) {
            return true;
        }
        current = node.parent.as_deref();
    }
    false
}

/// The RegExp validation state acorn keeps on its parser (`RegExpValidationState`).
pub struct ValidationState {
    pub start: usize,
    pub source: Vec<u16>,
    pub flags: Vec<u16>,
    pub switch_u: bool,
    pub switch_v: bool,
    pub switch_n: bool,
    pub pos: usize,
    last_int_value: i32,
    last_string_value: String,
    last_assertion_is_quantifiable: bool,
    num_capturing_parens: i32,
    max_back_reference: i32,
    group_names: HashMap<String, Vec<Rc<BranchId>>>,
    back_reference_names: Vec<String>,
    branch_id: Option<Rc<BranchId>>,
    next_branch_id: usize,
}

impl ValidationState {
    pub fn new() -> Self {
        ValidationState {
            start: 0,
            source: Vec::new(),
            flags: Vec::new(),
            switch_u: false,
            switch_v: false,
            switch_n: false,
            pos: 0,
            last_int_value: 0,
            last_string_value: String::new(),
            last_assertion_is_quantifiable: false,
            num_capturing_parens: 0,
            max_back_reference: 0,
            group_names: HashMap::new(),
            back_reference_names: Vec::new(),
            branch_id: None,
            next_branch_id: 0,
        }
    }

    pub fn reset(&mut self, start: usize, pattern: &[u16], flags: &[u16]) {
        let unicode_sets = flags.iter().any(|code| *code == u16::from(b'v'));
        let unicode = flags.iter().any(|code| *code == u16::from(b'u'));
        self.start = start;
        self.source = pattern.to_vec();
        self.flags = flags.to_vec();
        if unicode_sets {
            self.switch_u = true;
            self.switch_v = true;
            self.switch_n = true;
        } else {
            self.switch_u = unicode;
            self.switch_v = false;
            self.switch_n = unicode;
        }
    }

    fn error(&self, message: &str) -> String {
        format!(
            "Invalid regular expression: /{}/: {}",
            String::from_utf16_lossy(&self.source),
            message
        )
    }

    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(self.error(message))
    }

    // ---- source helpers -----------------------------------------------------------------

    fn at(&self, index: usize, force_u: bool) -> i32 {
        let source = &self.source;
        if index >= source.len() {
            return -1;
        }
        let code = i32::from(source[index]);
        if !(force_u || self.switch_u)
            || code <= 0xD7FF
            || code >= 0xE000
            || index + 1 >= source.len()
        {
            return code;
        }
        let next = i32::from(source[index + 1]);
        if (0xDC00..=0xDFFF).contains(&next) {
            (code << 10) + next - 0x35FDC00
        } else {
            code
        }
    }

    fn next_index(&self, index: usize, force_u: bool) -> usize {
        let source = &self.source;
        if index >= source.len() {
            return source.len();
        }
        let code = i32::from(source[index]);
        if !(force_u || self.switch_u)
            || code <= 0xD7FF
            || code >= 0xE000
            || index + 1 >= source.len()
        {
            return index + 1;
        }
        let next = i32::from(source[index + 1]);
        if (0xDC00..=0xDFFF).contains(&next) {
            index + 2
        } else {
            index + 1
        }
    }

    fn current(&self, force_u: bool) -> i32 {
        self.at(self.pos, force_u)
    }

    fn lookahead(&self, force_u: bool) -> i32 {
        self.at(self.next_index(self.pos, force_u), force_u)
    }

    fn advance(&mut self, force_u: bool) {
        self.pos = self.next_index(self.pos, force_u);
    }

    fn eat(&mut self, ch: i32, force_u: bool) -> bool {
        if self.current(force_u) == ch {
            self.advance(force_u);
            true
        } else {
            false
        }
    }

    fn eat_chars(&mut self, chars: &[i32], force_u: bool) -> bool {
        let mut pos = self.pos;
        for ch in chars {
            let current = self.at(pos, force_u);
            if current == -1 || current != *ch {
                return false;
            }
            pos = self.next_index(pos, force_u);
        }
        self.pos = pos;
        true
    }

    fn new_branch(&mut self, parent: Option<Rc<BranchId>>) -> Rc<BranchId> {
        let id = self.next_branch_id;
        self.next_branch_id += 1;
        Rc::new(BranchId {
            parent,
            id,
            base: id,
        })
    }

    fn sibling(&mut self, branch: &BranchId) -> Rc<BranchId> {
        let id = self.next_branch_id;
        self.next_branch_id += 1;
        Rc::new(BranchId {
            parent: branch.parent.clone(),
            id,
            base: branch.base,
        })
    }

    // ---- pattern ------------------------------------------------------------------------

    fn regexp_pattern(&mut self) -> Result<(), String> {
        self.pos = 0;
        self.last_int_value = 0;
        self.last_string_value.clear();
        self.last_assertion_is_quantifiable = false;
        self.num_capturing_parens = 0;
        self.max_back_reference = 0;
        self.group_names.clear();
        self.back_reference_names.clear();
        self.branch_id = None;

        self.regexp_disjunction()?;

        if self.pos != self.source.len() {
            if self.eat(0x29, false) {
                return self.fail("Unmatched ')'");
            }
            if self.eat(0x5D, false) || self.eat(0x7D, false) {
                return self.fail("Lone quantifier brackets");
            }
        }
        if self.max_back_reference > self.num_capturing_parens {
            return self.fail("Invalid escape");
        }
        for name in self.back_reference_names.clone() {
            if !self.group_names.contains_key(&name) {
                return self.fail("Invalid named capture referenced");
            }
        }
        Ok(())
    }

    fn regexp_disjunction(&mut self) -> Result<(), String> {
        let parent = self.branch_id.clone();
        self.branch_id = Some(self.new_branch(parent));
        self.regexp_alternative()?;
        while self.eat(0x7C, false) {
            let branch = self.branch_id.clone();
            if let Some(branch) = branch {
                self.branch_id = Some(self.sibling(&branch));
            }
            self.regexp_alternative()?;
        }
        self.branch_id = self
            .branch_id
            .as_ref()
            .and_then(|branch| branch.parent.clone());

        if self.regexp_eat_quantifier(true)? {
            return self.fail("Nothing to repeat");
        }
        if self.eat(0x7B, false) {
            return self.fail("Lone quantifier brackets");
        }
        Ok(())
    }

    fn regexp_alternative(&mut self) -> Result<(), String> {
        while self.pos < self.source.len() && self.regexp_eat_term()? {}
        Ok(())
    }

    fn regexp_eat_term(&mut self) -> Result<bool, String> {
        if self.regexp_eat_assertion()? {
            if self.last_assertion_is_quantifiable
                && self.regexp_eat_quantifier(false)?
                && self.switch_u
            {
                return self.fail("Invalid quantifier");
            }
            return Ok(true);
        }
        if if self.switch_u {
            self.regexp_eat_atom()?
        } else {
            self.regexp_eat_extended_atom()?
        } {
            self.regexp_eat_quantifier(false)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_assertion(&mut self) -> Result<bool, String> {
        let start = self.pos;
        self.last_assertion_is_quantifiable = false;

        if self.eat(0x5E, false) || self.eat(0x24, false) {
            return Ok(true);
        }

        if self.eat(0x5C, false) {
            if self.eat(0x42, false) || self.eat(0x62, false) {
                return Ok(true);
            }
            self.pos = start;
        }

        if self.eat(0x28, false) && self.eat(0x3F, false) {
            let lookbehind = self.eat(0x3C, false);
            if self.eat(0x3D, false) || self.eat(0x21, false) {
                self.regexp_disjunction()?;
                if !self.eat(0x29, false) {
                    return self.fail("Unterminated group");
                }
                self.last_assertion_is_quantifiable = !lookbehind;
                return Ok(true);
            }
        }

        self.pos = start;
        Ok(false)
    }

    fn regexp_eat_quantifier(&mut self, no_error: bool) -> Result<bool, String> {
        if self.regexp_eat_quantifier_prefix(no_error)? {
            self.eat(0x3F, false);
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_quantifier_prefix(&mut self, no_error: bool) -> Result<bool, String> {
        if self.eat(0x2A, false) || self.eat(0x2B, false) || self.eat(0x3F, false) {
            return Ok(true);
        }
        self.regexp_eat_braced_quantifier(no_error)
    }

    fn regexp_eat_braced_quantifier(&mut self, no_error: bool) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x7B, false) {
            let min;
            let mut max = -1;
            if self.regexp_eat_decimal_digits() {
                min = self.last_int_value;
                if self.eat(0x2C, false) && self.regexp_eat_decimal_digits() {
                    max = self.last_int_value;
                }
                if self.eat(0x7D, false) {
                    if max != -1 && max < min && !no_error {
                        return self.fail("numbers out of order in {} quantifier");
                    }
                    return Ok(true);
                }
            }
            if self.switch_u && !no_error {
                return self.fail("Incomplete quantifier");
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_atom(&mut self) -> Result<bool, String> {
        if self.regexp_eat_pattern_characters()
            || self.eat(0x2E, false)
            || self.regexp_eat_reverse_solidus_atom_escape()?
            || self.regexp_eat_character_class()?
            || self.regexp_eat_uncapturing_group()?
            || self.regexp_eat_capturing_group()?
        {
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_reverse_solidus_atom_escape(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x5C, false) {
            if self.regexp_eat_atom_escape()? {
                return Ok(true);
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_uncapturing_group(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x28, false) {
            if self.eat(0x3F, false) {
                let add_modifiers = self.regexp_eat_modifiers();
                let has_hyphen = self.eat(0x2D, false);
                if !add_modifiers.is_empty() || has_hyphen {
                    for (index, modifier) in add_modifiers.chars().enumerate() {
                        if add_modifiers[index + 1..].contains(modifier) {
                            return self.fail("Duplicate regular expression modifiers");
                        }
                    }
                    if has_hyphen {
                        let remove_modifiers = self.regexp_eat_modifiers();
                        if add_modifiers.is_empty()
                            && remove_modifiers.is_empty()
                            && self.current(false) == 0x3A
                        {
                            return self.fail("Invalid regular expression modifiers");
                        }
                        for (index, modifier) in remove_modifiers.chars().enumerate() {
                            if remove_modifiers[index + 1..].contains(modifier)
                                || add_modifiers.contains(modifier)
                            {
                                return self.fail("Duplicate regular expression modifiers");
                            }
                        }
                    }
                }
                if self.eat(0x3A, false) {
                    self.regexp_disjunction()?;
                    if self.eat(0x29, false) {
                        return Ok(true);
                    }
                    return self.fail("Unterminated group");
                }
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_capturing_group(&mut self) -> Result<bool, String> {
        if self.eat(0x28, false) {
            self.regexp_group_specifier()?;
            self.regexp_disjunction()?;
            if self.eat(0x29, false) {
                self.num_capturing_parens += 1;
                return Ok(true);
            }
            return self.fail("Unterminated group");
        }
        Ok(false)
    }

    fn regexp_eat_modifiers(&mut self) -> String {
        let mut modifiers = String::new();
        loop {
            let ch = self.current(false);
            if ch == -1 || !is_regular_expression_modifier(ch) {
                break;
            }
            modifiers.push_str(&code_point_to_string(ch));
            self.advance(false);
        }
        modifiers
    }

    fn regexp_eat_extended_atom(&mut self) -> Result<bool, String> {
        if self.eat(0x2E, false)
            || self.regexp_eat_reverse_solidus_atom_escape()?
            || self.regexp_eat_character_class()?
            || self.regexp_eat_uncapturing_group()?
            || self.regexp_eat_capturing_group()?
            || self.regexp_eat_invalid_braced_quantifier()?
            || self.regexp_eat_extended_pattern_character()
        {
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_invalid_braced_quantifier(&mut self) -> Result<bool, String> {
        if self.regexp_eat_braced_quantifier(true)? {
            return self.fail("Nothing to repeat");
        }
        Ok(false)
    }

    fn regexp_eat_syntax_character(&mut self) -> bool {
        let ch = self.current(false);
        if is_syntax_character(ch) {
            self.last_int_value = ch;
            self.advance(false);
            true
        } else {
            false
        }
    }

    fn regexp_eat_pattern_characters(&mut self) -> bool {
        let start = self.pos;
        loop {
            let ch = self.current(false);
            if ch == -1 || is_syntax_character(ch) {
                break;
            }
            self.advance(false);
        }
        self.pos != start
    }

    fn regexp_eat_extended_pattern_character(&mut self) -> bool {
        let ch = self.current(false);
        if ch != -1
            && ch != 0x24
            && !(0x28..=0x2B).contains(&ch)
            && ch != 0x2E
            && ch != 0x3F
            && ch != 0x5B
            && ch != 0x5E
            && ch != 0x7C
        {
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_group_specifier(&mut self) -> Result<(), String> {
        if self.eat(0x3F, false) {
            if !self.regexp_eat_group_name()? {
                return self.fail("Invalid group");
            }
            let name = self.last_string_value.clone();
            let known = self.group_names.get(&name).cloned();
            if let Some(known) = &known {
                for alt_id in known {
                    let separated = match &self.branch_id {
                        Some(branch) => alt_id.separated_from(branch),
                        None => false,
                    };
                    if !separated {
                        return self.fail("Duplicate capture group name");
                    }
                }
            }
            let branch = self.branch_id.clone();
            if let Some(branch) = branch {
                match self.group_names.get_mut(&name) {
                    Some(entries) => entries.push(branch),
                    None => {
                        self.group_names.insert(name, vec![branch]);
                    }
                }
            }
        }
        Ok(())
    }

    fn regexp_eat_group_name(&mut self) -> Result<bool, String> {
        self.last_string_value.clear();
        if self.eat(0x3C, false) {
            if self.regexp_eat_reg_exp_identifier_name()? && self.eat(0x3E, false) {
                return Ok(true);
            }
            return self.fail("Invalid capture group name");
        }
        Ok(false)
    }

    fn regexp_eat_reg_exp_identifier_name(&mut self) -> Result<bool, String> {
        self.last_string_value.clear();
        if self.regexp_eat_reg_exp_identifier_start()? {
            self.last_string_value
                .push_str(&code_point_to_string(self.last_int_value));
            while self.regexp_eat_reg_exp_identifier_part()? {
                self.last_string_value
                    .push_str(&code_point_to_string(self.last_int_value));
            }
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_reg_exp_identifier_start(&mut self) -> Result<bool, String> {
        let start = self.pos;
        let force_u = true;
        let mut ch = self.current(force_u);
        self.advance(force_u);
        if ch == 0x5C && self.regexp_eat_reg_exp_unicode_escape_sequence(force_u)? {
            ch = self.last_int_value;
        }
        if is_reg_exp_identifier_start(ch) {
            self.last_int_value = ch;
            return Ok(true);
        }
        self.pos = start;
        Ok(false)
    }

    fn regexp_eat_reg_exp_identifier_part(&mut self) -> Result<bool, String> {
        let start = self.pos;
        let force_u = true;
        let mut ch = self.current(force_u);
        self.advance(force_u);
        if ch == 0x5C && self.regexp_eat_reg_exp_unicode_escape_sequence(force_u)? {
            ch = self.last_int_value;
        }
        if is_reg_exp_identifier_part(ch) {
            self.last_int_value = ch;
            return Ok(true);
        }
        self.pos = start;
        Ok(false)
    }

    fn regexp_eat_atom_escape(&mut self) -> Result<bool, String> {
        if self.regexp_eat_back_reference()?
            || self.regexp_eat_character_class_escape()? != CHAR_SET_NONE
            || self.regexp_eat_character_escape()?
            || (self.switch_n && self.regexp_eat_k_group_name()?)
        {
            return Ok(true);
        }
        if self.switch_u {
            if self.current(false) == 0x63 {
                return self.fail("Invalid unicode escape");
            }
            return self.fail("Invalid escape");
        }
        Ok(false)
    }

    fn regexp_eat_back_reference(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.regexp_eat_decimal_escape() {
            let n = self.last_int_value;
            if self.switch_u {
                if n > self.max_back_reference {
                    self.max_back_reference = n;
                }
                return Ok(true);
            }
            if n <= self.num_capturing_parens {
                return Ok(true);
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_k_group_name(&mut self) -> Result<bool, String> {
        if self.eat(0x6B, false) {
            if self.regexp_eat_group_name()? {
                self.back_reference_names
                    .push(self.last_string_value.clone());
                return Ok(true);
            }
            return self.fail("Invalid named reference");
        }
        Ok(false)
    }

    fn regexp_eat_character_escape(&mut self) -> Result<bool, String> {
        if self.regexp_eat_control_escape()
            || self.regexp_eat_c_control_letter()?
            || self.regexp_eat_zero()
            || self.regexp_eat_hex_escape_sequence()?
            || self.regexp_eat_reg_exp_unicode_escape_sequence(false)?
            || (!self.switch_u && self.regexp_eat_legacy_octal_escape_sequence())
            || self.regexp_eat_identity_escape()
        {
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_c_control_letter(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x63, false) && self.regexp_eat_control_letter() {
            return Ok(true);
        }
        self.pos = start;
        Ok(false)
    }

    fn regexp_eat_zero(&mut self) -> bool {
        if self.current(false) == 0x30 && !is_decimal_digit(self.lookahead(false)) {
            self.last_int_value = 0;
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_eat_control_escape(&mut self) -> bool {
        let ch = self.current(false);
        let value = match ch {
            0x74 => 0x09,
            0x6E => 0x0A,
            0x76 => 0x0B,
            0x66 => 0x0C,
            0x72 => 0x0D,
            _ => return false,
        };
        self.last_int_value = value;
        self.advance(false);
        true
    }

    fn regexp_eat_control_letter(&mut self) -> bool {
        let ch = self.current(false);
        if is_control_letter(ch) {
            self.last_int_value = ch % 0x20;
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_eat_reg_exp_unicode_escape_sequence(
        &mut self,
        force_u: bool,
    ) -> Result<bool, String> {
        let start = self.pos;
        let switch_u = force_u || self.switch_u;
        if self.eat(0x75, false) {
            if self.regexp_eat_fixed_hex_digits(4) {
                let lead = self.last_int_value;
                if switch_u && (0xD800..=0xDBFF).contains(&lead) {
                    let lead_surrogate_end = self.pos;
                    if self.eat(0x5C, false)
                        && self.eat(0x75, false)
                        && self.regexp_eat_fixed_hex_digits(4)
                    {
                        let trail = self.last_int_value;
                        if (0xDC00..=0xDFFF).contains(&trail) {
                            self.last_int_value =
                                (lead - 0xD800) * 0x400 + (trail - 0xDC00) + 0x10000;
                            return Ok(true);
                        }
                    }
                    self.pos = lead_surrogate_end;
                    self.last_int_value = lead;
                }
                return Ok(true);
            }
            if switch_u
                && self.eat(0x7B, false)
                && self.regexp_eat_hex_digits()
                && self.eat(0x7D, false)
                && is_valid_unicode(self.last_int_value)
            {
                return Ok(true);
            }
            if switch_u {
                return self.fail("Invalid unicode escape");
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_identity_escape(&mut self) -> bool {
        if self.switch_u {
            if self.regexp_eat_syntax_character() {
                return true;
            }
            if self.eat(0x2F, false) {
                self.last_int_value = 0x2F;
                return true;
            }
            return false;
        }
        let ch = self.current(false);
        if ch != 0x63 && (!self.switch_n || ch != 0x6B) {
            self.last_int_value = ch;
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_eat_decimal_escape(&mut self) -> bool {
        self.last_int_value = 0;
        let mut ch = self.current(false);
        if (0x31..=0x39).contains(&ch) {
            loop {
                self.last_int_value = 10 * self.last_int_value + (ch - 0x30);
                self.advance(false);
                ch = self.current(false);
                if !(0x30..=0x39).contains(&ch) {
                    break;
                }
            }
            return true;
        }
        false
    }

    fn regexp_eat_character_class_escape(&mut self) -> Result<i32, String> {
        let ch = self.current(false);
        if is_character_class_escape(ch) {
            self.last_int_value = -1;
            self.advance(false);
            return Ok(CHAR_SET_OK);
        }
        let negate = ch == 0x50;
        if self.switch_u && (negate || ch == 0x70) {
            self.last_int_value = -1;
            self.advance(false);
            if self.eat(0x7B, false) {
                let result = self.regexp_eat_unicode_property_value_expression()?;
                if result != CHAR_SET_NONE && self.eat(0x7D, false) {
                    if negate && result == CHAR_SET_STRING {
                        return self.fail("Invalid property name");
                    }
                    return Ok(result);
                }
            }
            return self.fail("Invalid property name");
        }
        Ok(CHAR_SET_NONE)
    }

    fn regexp_eat_unicode_property_value_expression(&mut self) -> Result<i32, String> {
        let start = self.pos;
        if self.regexp_eat_unicode_property_name() && self.eat(0x3D, false) {
            let name = self.last_string_value.clone();
            if self.regexp_eat_unicode_property_value() {
                let value = self.last_string_value.clone();
                self.regexp_validate_unicode_property_name_and_value(&name, &value)?;
                return Ok(CHAR_SET_OK);
            }
        }
        self.pos = start;
        if self.regexp_eat_lone_unicode_property_name_or_value() {
            let name_or_value = self.last_string_value.clone();
            return self.regexp_validate_unicode_property_name_or_value(&name_or_value);
        }
        Ok(CHAR_SET_NONE)
    }

    fn regexp_validate_unicode_property_name_and_value(
        &self,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        let valid = match name {
            "General_Category" | "gc" => general_category().contains(value),
            "Script" | "sc" | "Script_Extensions" | "scx" => script().contains(value),
            _ => return self.fail("Invalid property name"),
        };
        if !valid {
            return self.fail("Invalid property value");
        }
        Ok(())
    }

    fn regexp_validate_unicode_property_name_or_value(
        &self,
        name_or_value: &str,
    ) -> Result<i32, String> {
        if binary_properties().contains(name_or_value) {
            return Ok(CHAR_SET_OK);
        }
        if self.switch_v && binary_properties_of_strings().contains(name_or_value) {
            return Ok(CHAR_SET_STRING);
        }
        self.fail("Invalid property name")
    }

    fn regexp_eat_unicode_property_name(&mut self) -> bool {
        self.last_string_value.clear();
        loop {
            let ch = self.current(false);
            if !is_unicode_property_name_character(ch) {
                break;
            }
            self.last_string_value.push_str(&code_point_to_string(ch));
            self.advance(false);
        }
        !self.last_string_value.is_empty()
    }

    fn regexp_eat_unicode_property_value(&mut self) -> bool {
        self.last_string_value.clear();
        loop {
            let ch = self.current(false);
            if !is_unicode_property_value_character(ch) {
                break;
            }
            self.last_string_value.push_str(&code_point_to_string(ch));
            self.advance(false);
        }
        !self.last_string_value.is_empty()
    }

    fn regexp_eat_lone_unicode_property_name_or_value(&mut self) -> bool {
        self.regexp_eat_unicode_property_value()
    }

    fn regexp_eat_character_class(&mut self) -> Result<bool, String> {
        if self.eat(0x5B, false) {
            let negate = self.eat(0x5E, false);
            let result = self.regexp_class_contents()?;
            if !self.eat(0x5D, false) {
                return self.fail("Unterminated character class");
            }
            if negate && result == CHAR_SET_STRING {
                return self.fail("Negated character class may contain strings");
            }
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_class_contents(&mut self) -> Result<i32, String> {
        if self.current(false) == 0x5D {
            return Ok(CHAR_SET_OK);
        }
        if self.switch_v {
            return self.regexp_class_set_expression();
        }
        self.regexp_non_empty_class_ranges()?;
        Ok(CHAR_SET_OK)
    }

    fn regexp_non_empty_class_ranges(&mut self) -> Result<(), String> {
        while self.regexp_eat_class_atom()? {
            let left = self.last_int_value;
            if self.eat(0x2D, false) && self.regexp_eat_class_atom()? {
                let right = self.last_int_value;
                if self.switch_u && (left == -1 || right == -1) {
                    return self.fail("Invalid character class");
                }
                if left != -1 && right != -1 && left > right {
                    return self.fail("Range out of order in character class");
                }
            }
        }
        Ok(())
    }

    fn regexp_eat_class_atom(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x5C, false) {
            if self.regexp_eat_class_escape()? {
                return Ok(true);
            }
            if self.switch_u {
                let ch = self.current(false);
                if ch == 0x63 || is_octal_digit(ch) {
                    return self.fail("Invalid class escape");
                }
                return self.fail("Invalid escape");
            }
            self.pos = start;
        }
        let ch = self.current(false);
        if ch != 0x5D {
            self.last_int_value = ch;
            self.advance(false);
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_eat_class_escape(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x62, false) {
            self.last_int_value = 0x08;
            return Ok(true);
        }
        if self.switch_u && self.eat(0x2D, false) {
            self.last_int_value = 0x2D;
            return Ok(true);
        }
        if !self.switch_u && self.eat(0x63, false) {
            if self.regexp_eat_class_control_letter() {
                return Ok(true);
            }
            self.pos = start;
        }
        if self.regexp_eat_character_class_escape()? != CHAR_SET_NONE
            || self.regexp_eat_character_escape()?
        {
            return Ok(true);
        }
        Ok(false)
    }

    fn regexp_class_set_expression(&mut self) -> Result<i32, String> {
        let mut result = CHAR_SET_OK;
        if !self.regexp_eat_class_set_range()? {
            let sub_result = self.regexp_eat_class_set_operand()?;
            match sub_result {
                Some(sub) => {
                    if sub == CHAR_SET_STRING {
                        result = CHAR_SET_STRING;
                    }
                    let start = self.pos;
                    while self.eat_chars(&[0x26, 0x26], false) {
                        if self.current(false) != 0x26 {
                            if let Some(sub) = self.regexp_eat_class_set_operand()? {
                                if sub != CHAR_SET_STRING {
                                    result = CHAR_SET_OK;
                                }
                                continue;
                            }
                        }
                        return self.fail("Invalid character in character class");
                    }
                    if start != self.pos {
                        return Ok(result);
                    }
                    while self.eat_chars(&[0x2D, 0x2D], false) {
                        if self.regexp_eat_class_set_operand()?.is_some() {
                            continue;
                        }
                        return self.fail("Invalid character in character class");
                    }
                    if start != self.pos {
                        return Ok(result);
                    }
                }
                None => return self.fail("Invalid character in character class"),
            }
        }
        loop {
            if self.regexp_eat_class_set_range()? {
                continue;
            }
            match self.regexp_eat_class_set_operand()? {
                None => return Ok(result),
                Some(sub) => {
                    if sub == CHAR_SET_STRING {
                        result = CHAR_SET_STRING;
                    }
                }
            }
        }
    }

    fn regexp_eat_class_set_range(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.regexp_eat_class_set_character()? {
            let left = self.last_int_value;
            if self.eat(0x2D, false) && self.regexp_eat_class_set_character()? {
                let right = self.last_int_value;
                if left != -1 && right != -1 && left > right {
                    return self.fail("Range out of order in character class");
                }
                return Ok(true);
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_class_set_operand(&mut self) -> Result<Option<i32>, String> {
        if self.regexp_eat_class_set_character()? {
            return Ok(Some(CHAR_SET_OK));
        }
        if let Some(result) = self.regexp_eat_class_string_disjunction()? {
            return Ok(Some(result));
        }
        self.regexp_eat_nested_class()
    }

    fn regexp_eat_nested_class(&mut self) -> Result<Option<i32>, String> {
        let start = self.pos;
        if self.eat(0x5B, false) {
            let negate = self.eat(0x5E, false);
            let result = self.regexp_class_contents()?;
            if self.eat(0x5D, false) {
                if negate && result == CHAR_SET_STRING {
                    return self.fail("Negated character class may contain strings");
                }
                return Ok(Some(result));
            }
            self.pos = start;
        }
        if self.eat(0x5C, false) {
            let result = self.regexp_eat_character_class_escape()?;
            if result != CHAR_SET_NONE {
                return Ok(Some(result));
            }
            self.pos = start;
        }
        Ok(None)
    }

    fn regexp_eat_class_string_disjunction(&mut self) -> Result<Option<i32>, String> {
        let start = self.pos;
        if self.eat_chars(&[0x5C, 0x71], false) {
            if self.eat(0x7B, false) {
                let result = self.regexp_class_string_disjunction_contents()?;
                if self.eat(0x7D, false) {
                    return Ok(Some(result));
                }
            } else {
                return self.fail("Invalid escape");
            }
            self.pos = start;
        }
        Ok(None)
    }

    fn regexp_class_string_disjunction_contents(&mut self) -> Result<i32, String> {
        let mut result = self.regexp_class_string()?;
        while self.eat(0x7C, false) {
            if self.regexp_class_string()? == CHAR_SET_STRING {
                result = CHAR_SET_STRING;
            }
        }
        Ok(result)
    }

    fn regexp_class_string(&mut self) -> Result<i32, String> {
        let mut count = 0;
        while self.regexp_eat_class_set_character()? {
            count += 1;
        }
        Ok(if count == 1 {
            CHAR_SET_OK
        } else {
            CHAR_SET_STRING
        })
    }

    fn regexp_eat_class_set_character(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x5C, false) {
            if self.regexp_eat_character_escape()?
                || self.regexp_eat_class_set_reserved_punctuator()
            {
                return Ok(true);
            }
            if self.eat(0x62, false) {
                self.last_int_value = 0x08;
                return Ok(true);
            }
            self.pos = start;
            return Ok(false);
        }
        let ch = self.current(false);
        if ch < 0
            || (ch == self.lookahead(false)
                && is_class_set_reserved_double_punctuator_character(ch))
        {
            return Ok(false);
        }
        if is_class_set_syntax_character(ch) {
            return Ok(false);
        }
        self.advance(false);
        self.last_int_value = ch;
        Ok(true)
    }

    fn regexp_eat_class_set_reserved_punctuator(&mut self) -> bool {
        let ch = self.current(false);
        if is_class_set_reserved_punctuator(ch) {
            self.last_int_value = ch;
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_eat_class_control_letter(&mut self) -> bool {
        let ch = self.current(false);
        if is_decimal_digit(ch) || ch == 0x5F {
            self.last_int_value = ch % 0x20;
            self.advance(false);
            return true;
        }
        false
    }

    fn regexp_eat_hex_escape_sequence(&mut self) -> Result<bool, String> {
        let start = self.pos;
        if self.eat(0x78, false) {
            if self.regexp_eat_fixed_hex_digits(2) {
                return Ok(true);
            }
            if self.switch_u {
                return self.fail("Invalid escape");
            }
            self.pos = start;
        }
        Ok(false)
    }

    fn regexp_eat_decimal_digits(&mut self) -> bool {
        let start = self.pos;
        self.last_int_value = 0;
        loop {
            let ch = self.current(false);
            if !is_decimal_digit(ch) {
                break;
            }
            self.last_int_value = 10 * self.last_int_value + (ch - 0x30);
            self.advance(false);
        }
        self.pos != start
    }

    fn regexp_eat_hex_digits(&mut self) -> bool {
        let start = self.pos;
        self.last_int_value = 0;
        loop {
            let ch = self.current(false);
            if !is_hex_digit(ch) {
                break;
            }
            self.last_int_value = 16 * self.last_int_value + hex_to_int(ch);
            self.advance(false);
        }
        self.pos != start
    }

    fn regexp_eat_legacy_octal_escape_sequence(&mut self) -> bool {
        if self.regexp_eat_octal_digit() {
            let n1 = self.last_int_value;
            if self.regexp_eat_octal_digit() {
                let n2 = self.last_int_value;
                if n1 <= 3 && self.regexp_eat_octal_digit() {
                    self.last_int_value += n1 * 64 + n2 * 8;
                } else {
                    self.last_int_value = n1 * 8 + n2;
                }
            } else {
                self.last_int_value = n1;
            }
            return true;
        }
        false
    }

    fn regexp_eat_octal_digit(&mut self) -> bool {
        let ch = self.current(false);
        if is_octal_digit(ch) {
            self.last_int_value = ch - 0x30;
            self.advance(false);
            return true;
        }
        self.last_int_value = 0;
        false
    }

    fn regexp_eat_fixed_hex_digits(&mut self, length: usize) -> bool {
        let start = self.pos;
        self.last_int_value = 0;
        for _ in 0..length {
            let ch = self.current(false);
            if !is_hex_digit(ch) {
                self.pos = start;
                return false;
            }
            self.last_int_value = 16 * self.last_int_value + hex_to_int(ch);
            self.advance(false);
        }
        true
    }
}

impl Default for ValidationState {
    fn default() -> Self {
        Self::new()
    }
}

fn code_point_to_string(ch: i32) -> String {
    char::from_u32(ch as u32)
        .map(String::from)
        .unwrap_or_default()
}

fn words(text: &'static str) -> HashSet<&'static str> {
    text.split(' ').filter(|word| !word.is_empty()).collect()
}

fn binary_properties() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(regexp_tables::BINARY_PROPERTIES))
}

fn binary_properties_of_strings() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(regexp_tables::BINARY_PROPERTIES_OF_STRINGS))
}

fn general_category() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(regexp_tables::GENERAL_CATEGORY))
}

fn script() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(regexp_tables::SCRIPT))
}

fn is_regular_expression_modifier(ch: i32) -> bool {
    ch == 0x69 || ch == 0x6D || ch == 0x73
}

fn is_syntax_character(ch: i32) -> bool {
    ch == 0x24
        || (0x28..=0x2B).contains(&ch)
        || ch == 0x2E
        || ch == 0x3F
        || (0x5B..=0x5E).contains(&ch)
        || (0x7B..=0x7D).contains(&ch)
}

fn is_reg_exp_identifier_start(ch: i32) -> bool {
    (ch >= 0 && crate::is_identifier_start(ch as u32, true)) || ch == 0x24 || ch == 0x5F
}

fn is_reg_exp_identifier_part(ch: i32) -> bool {
    (ch >= 0 && crate::is_identifier_char(ch as u32, true))
        || ch == 0x24
        || ch == 0x5F
        || ch == 0x200C
        || ch == 0x200D
}

fn is_control_letter(ch: i32) -> bool {
    (0x41..=0x5A).contains(&ch) || (0x61..=0x7A).contains(&ch)
}

fn is_valid_unicode(ch: i32) -> bool {
    (0..=0x10FFFF).contains(&ch)
}

fn is_character_class_escape(ch: i32) -> bool {
    matches!(ch, 0x64 | 0x44 | 0x73 | 0x53 | 0x77 | 0x57)
}

fn is_unicode_property_name_character(ch: i32) -> bool {
    is_control_letter(ch) || ch == 0x5F
}

fn is_unicode_property_value_character(ch: i32) -> bool {
    is_unicode_property_name_character(ch) || is_decimal_digit(ch)
}

fn is_class_set_reserved_double_punctuator_character(ch: i32) -> bool {
    ch == 0x21
        || (0x23..=0x26).contains(&ch)
        || (0x2A..=0x2C).contains(&ch)
        || ch == 0x2E
        || (0x3A..=0x40).contains(&ch)
        || ch == 0x5E
        || ch == 0x60
        || ch == 0x7E
}

fn is_class_set_syntax_character(ch: i32) -> bool {
    ch == 0x28
        || ch == 0x29
        || ch == 0x2D
        || ch == 0x2F
        || (0x5B..=0x5D).contains(&ch)
        || (0x7B..=0x7D).contains(&ch)
}

fn is_class_set_reserved_punctuator(ch: i32) -> bool {
    ch == 0x21
        || ch == 0x23
        || ch == 0x25
        || ch == 0x26
        || ch == 0x2C
        || ch == 0x2D
        || (0x3A..=0x3E).contains(&ch)
        || ch == 0x40
        || ch == 0x60
        || ch == 0x7E
}

fn is_decimal_digit(ch: i32) -> bool {
    (0x30..=0x39).contains(&ch)
}

fn is_hex_digit(ch: i32) -> bool {
    (0x30..=0x39).contains(&ch) || (0x41..=0x46).contains(&ch) || (0x61..=0x66).contains(&ch)
}

fn hex_to_int(ch: i32) -> i32 {
    if (0x41..=0x46).contains(&ch) {
        10 + (ch - 0x41)
    } else if (0x61..=0x66).contains(&ch) {
        10 + (ch - 0x61)
    } else {
        ch - 0x30
    }
}

fn is_octal_digit(ch: i32) -> bool {
    (0x30..=0x37).contains(&ch)
}

/// `validateRegExpFlags`: the acorn rules for ES2025.
pub fn validate_flags(state: &ValidationState) -> Result<(), String> {
    let valid = [
        u16::from(b'd'),
        u16::from(b'g'),
        u16::from(b'i'),
        u16::from(b'm'),
        u16::from(b's'),
        u16::from(b'u'),
        u16::from(b'v'),
        u16::from(b'y'),
    ];
    let mut has_u = false;
    let mut has_v = false;
    for (index, code) in state.flags.iter().enumerate() {
        if !valid.contains(code) {
            return Err("Invalid regular expression flag".to_string());
        }
        if state.flags[index + 1..].contains(code) {
            return Err("Duplicate regular expression flag".to_string());
        }
        if *code == u16::from(b'u') {
            has_u = true;
        }
        if *code == u16::from(b'v') {
            has_v = true;
        }
    }
    if has_u && has_v {
        return Err("Invalid regular expression flag".to_string());
    }
    Ok(())
}

/// `validateRegExpPattern`: parse with `N` off, then again with `N` on when named groups exist.
pub fn validate_pattern(state: &mut ValidationState) -> Result<(), String> {
    state.regexp_pattern()?;
    if !state.switch_n && !state.group_names.is_empty() {
        state.switch_n = true;
        state.regexp_pattern()?;
    }
    Ok(())
}

fn decimal_from_digits(digits: &[u8], radix: u32) -> String {
    let mut decimal: Vec<u8> = vec![0];
    for digit in digits {
        let value = u32::from(*digit);
        let mut carry = value;
        for slot in decimal.iter_mut() {
            let current = u32::from(*slot) * radix + carry;
            *slot = (current % 10) as u8;
            carry = current / 10;
        }
        while carry > 0 {
            decimal.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    while decimal.len() > 1 && *decimal.last().unwrap_or(&0) == 0 {
        decimal.pop();
    }
    let mut text = String::new();
    for digit in decimal.iter().rev() {
        text.push(char::from(b'0' + digit));
    }
    let text = text.trim_start_matches('0');
    if text.is_empty() {
        "0".into()
    } else {
        text.to_string()
    }
}

fn digit_value(code: u16) -> Option<u32> {
    match code {
        48..=57 => Some(u32::from(code) - 48),
        65..=90 => Some(u32::from(code) - 65 + 10),
        97..=122 => Some(u32::from(code) - 97 + 10),
        _ => None,
    }
}

/// `BigInt(digits)` for `0x`/`0o`/`0b` text, as decimal digits.
pub fn bigint_from_radix(text: &str) -> String {
    let (radix, rest) =
        if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            (16, rest)
        } else if let Some(rest) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
            (8, rest)
        } else if let Some(rest) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            (2, rest)
        } else {
            (10, text)
        };
    let digits: Vec<u8> = rest
        .encode_utf16()
        .filter_map(|code| digit_value(code).and_then(|value| u8::try_from(value).ok()))
        .collect();
    decimal_from_digits(&digits, radix)
}

/// `BigInt(decimalDigits)`: leading zeros dropped.
pub fn bigint_from_decimal(text: &str) -> String {
    let digits: Vec<u8> = text
        .encode_utf16()
        .filter_map(|code| digit_value(code).and_then(|value| u8::try_from(value).ok()))
        .collect();
    let trimmed: Vec<u8> = {
        let start = digits
            .iter()
            .position(|digit| *digit != 0)
            .unwrap_or(digits.len());
        digits[start..].to_vec()
    };
    if trimmed.is_empty() {
        "0".into()
    } else {
        trimmed
            .iter()
            .map(|digit| char::from(b'0' + digit))
            .collect()
    }
}

/// `parseFloat(text)`: the number the text's longest numeric prefix names.
pub fn parse_float(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let mut end = 0;
    let mut seen_digit = false;
    if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        seen_digit = true;
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            seen_digit = true;
            end += 1;
        }
    }
    if !seen_digit {
        return f64::NAN;
    }
    if end < bytes.len() && matches!(bytes[end], b'e' | b'E') {
        let mut exponent_end = end + 1;
        if exponent_end < bytes.len() && matches!(bytes[exponent_end], b'+' | b'-') {
            exponent_end += 1;
        }
        let mut has_exponent_digit = false;
        while exponent_end < bytes.len() && bytes[exponent_end].is_ascii_digit() {
            has_exponent_digit = true;
            exponent_end += 1;
        }
        if has_exponent_digit {
            end = exponent_end;
        }
    }
    trimmed[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt(text, radix)` for the octal escapes the tokenizer reads.
pub fn parse_int_radix(text: &str, radix: u32) -> f64 {
    let mut value = 0f64;
    for code in text.encode_utf16() {
        match digit_value(code) {
            Some(digit) if digit < radix => value = value * f64::from(radix) + f64::from(digit),
            _ => break,
        }
    }
    value
}
