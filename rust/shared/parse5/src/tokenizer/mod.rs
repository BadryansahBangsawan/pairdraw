//! `dist/tokenizer/index.js` and `preprocessor.js`: parse5 8.0.1's tokenizer, state for state.
//! Diagnostics (parse errors, source locations) do not affect the tree and are not reported.

pub mod entities;
pub mod entities_data;
pub mod preprocessor;

use crate::common::html::get_tag_id;
use crate::common::html_data::TagId;
use crate::common::token::{Attr, Token, TokenType, get_token_attr};
use crate::common::unicode::{EOF, REPLACEMENT_CHARACTER, code_points as points};
use preprocessor::Preprocessor;

/// `State` (`index.js:10-74`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    TagOpen,
    EndTagOpen,
    TagName,
    RcdataLessThanSign,
    RcdataEndTagOpen,
    RcdataEndTagName,
    RawtextLessThanSign,
    RawtextEndTagOpen,
    RawtextEndTagName,
    ScriptDataLessThanSign,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
    ScriptDataEscapeStart,
    ScriptDataEscapeStartDash,
    ScriptDataEscaped,
    ScriptDataEscapedDash,
    ScriptDataEscapedDashDash,
    ScriptDataEscapedLessThanSign,
    ScriptDataEscapedEndTagOpen,
    ScriptDataEscapedEndTagName,
    ScriptDataDoubleEscapeStart,
    ScriptDataDoubleEscaped,
    ScriptDataDoubleEscapedDash,
    ScriptDataDoubleEscapedDashDash,
    ScriptDataDoubleEscapedLessThanSign,
    ScriptDataDoubleEscapeEnd,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentLessThanSign,
    CommentLessThanSignBang,
    CommentLessThanSignBangDash,
    CommentLessThanSignBangDashDash,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemIdentifier,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    BogusDoctype,
    CdataSection,
    CdataSectionBracket,
    CdataSectionEnd,
    CharacterReference,
    AmbiguousAmpersand,
}

/// The tokenizer state the tree builder may change (`parser/index.js:196-253`).
#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub state: State,
    pub in_foreign_node: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

impl Control {
    pub fn new() -> Control {
        Control {
            state: State::Data,
            in_foreign_node: false,
        }
    }
}

/// The tokenizer's handler: parse5's `Parser` implements the same callbacks.
pub trait TokenHandler {
    fn on_character(&mut self, chars: &[u16], control: &mut Control);
    fn on_null_character(&mut self, chars: &[u16], control: &mut Control);
    fn on_whitespace_character(&mut self, chars: &[u16], control: &mut Control);
    fn on_comment(&mut self, data: &str, control: &mut Control);
    fn on_doctype(&mut self, token: &Token, control: &mut Control);
    fn on_start_tag(&mut self, token: &Token, control: &mut Control);
    fn on_end_tag(&mut self, token: &Token, control: &mut Control);
    fn on_eof(&mut self, control: &mut Control);
}

// Utils (`index.js:95-120`)
fn is_ascii_upper(cp: i32) -> bool {
    (points::LATIN_CAPITAL_A as i32..=points::LATIN_CAPITAL_Z as i32).contains(&cp)
}
fn is_ascii_lower(cp: i32) -> bool {
    (points::LATIN_SMALL_A as i32..=points::LATIN_SMALL_Z as i32).contains(&cp)
}
fn is_ascii_letter(cp: i32) -> bool {
    is_ascii_lower(cp) || is_ascii_upper(cp)
}
fn is_ascii_alpha_numeric(cp: i32) -> bool {
    is_ascii_letter(cp) || (points::DIGIT_0 as i32..=points::DIGIT_9 as i32).contains(&cp)
}
fn to_ascii_lower(cp: i32) -> i32 {
    cp + 32
}
fn is_whitespace(cp: i32) -> bool {
    cp == points::SPACE as i32
        || cp == points::LINE_FEED as i32
        || cp == points::TABULATION as i32
        || cp == points::FORM_FEED as i32
}
fn is_script_data_double_escape_sequence_end(cp: i32) -> bool {
    is_whitespace(cp) || cp == points::SOLIDUS as i32 || cp == points::GREATER_THAN_SIGN as i32
}

fn push_code_point(target: &mut String, cp: i32) {
    if let Some(ch) = char::from_u32(cp as u32) {
        target.push(ch);
    } else {
        target.push(REPLACEMENT_CHARACTER);
    }
}

fn push_lower(target: &mut String, cp: i32) {
    push_code_point(
        target,
        if is_ascii_upper(cp) {
            to_ascii_lower(cp)
        } else {
            cp
        },
    );
}

/// `Tokenizer` (`index.js:140-2712`).
pub struct Tokenizer {
    pub preprocessor: Preprocessor,
    entity_decoder: entities::EntityDecoder,
    pub last_start_tag_name: String,
    return_state: State,
    entity_start_pos: isize,
    consumed_after_snapshot: usize,
    current_character_token: Option<(TokenType, Vec<u16>)>,
    current_token: Option<Token>,
    current_attr: Attr,
    /// Index of `current_attr` in `current_token.attrs` once its name is complete (parse5 pushes
    /// the same object into the token, so later value writes are visible there).
    current_attr_index: Option<usize>,
    pub active: bool,
}

impl Default for Tokenizer {
    fn default() -> Self {
        Tokenizer::new()
    }
}

impl Tokenizer {
    pub fn new() -> Tokenizer {
        Tokenizer {
            preprocessor: Preprocessor::new(),
            entity_decoder: entities::EntityDecoder::new(),
            last_start_tag_name: String::new(),
            return_state: State::Data,
            entity_start_pos: 0,
            consumed_after_snapshot: 0,
            current_character_token: None,
            current_token: None,
            current_attr: Attr::default(),
            current_attr_index: None,
            active: false,
        }
    }

    /// `write(chunk, isLastChunk, writeCallback)` (`index.js:235-242`) over the whole input.
    pub fn write(&mut self, chunk: &str, handler: &mut impl TokenHandler) {
        let mut control = Control::new();
        self.write_with(chunk, &mut control, handler);
    }

    pub fn write_with(
        &mut self,
        chunk: &str,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        self.active = true;
        self.preprocessor.write(chunk, true);
        while self.active {
            self.consumed_after_snapshot = 0;
            let cp = self.consume();
            self.call_state(cp, control, handler);
        }
    }

    fn consume(&mut self) -> i32 {
        self.consumed_after_snapshot += 1;
        self.preprocessor.advance()
    }

    fn advance_by(&mut self, count: usize) {
        self.consumed_after_snapshot += count;
        for _ in 0..count {
            self.preprocessor.advance();
        }
    }

    fn consume_sequence_if_match(&mut self, pattern: &str, case_sensitive: bool) -> bool {
        if self.preprocessor.starts_with(pattern, case_sensitive) {
            self.advance_by(pattern.encode_utf16().count() - 1);
            true
        } else {
            false
        }
    }

    fn create_start_tag_token(&mut self) {
        let mut token = Token::new(TokenType::StartTag);
        token.tag_id = TagId::Unknown;
        self.current_token = Some(token);
    }

    fn create_end_tag_token(&mut self) {
        let mut token = Token::new(TokenType::EndTag);
        token.tag_id = TagId::Unknown;
        self.current_token = Some(token);
    }

    fn create_comment_token(&mut self) {
        self.current_token = Some(Token::new(TokenType::Comment));
    }

    fn create_doctype_token(&mut self, initial_name: Option<&str>) {
        let mut token = Token::new(TokenType::Doctype);
        token.name = initial_name.unwrap_or("").to_owned();
        self.current_token = Some(token);
    }

    fn create_attr(&mut self, first_char: &str) {
        self.current_attr_index = None;
        self.current_attr = Attr {
            name: first_char.to_owned(),
            value: String::new(),
            prefix: None,
            namespace: None,
        };
    }

    fn leave_attr_name(&mut self) {
        let Some(token) = self.current_token.as_mut() else {
            return;
        };
        if get_token_attr(token, &self.current_attr.name).is_none() {
            token.attrs.push(self.current_attr.clone());
            self.current_attr_index = Some(token.attrs.len() - 1);
        } else {
            self.current_attr_index = None;
        }
    }

    fn sync_attr(&mut self) {
        let Some(index) = self.current_attr_index else {
            return;
        };
        if let Some(token) = self.current_token.as_mut()
            && index < token.attrs.len()
        {
            token.attrs[index] = self.current_attr.clone();
        }
    }

    fn append_attr_value_char(&mut self, ch: char) {
        self.current_attr.value.push(ch);
        self.sync_attr();
    }

    fn append_attr_value_code_point(&mut self, cp: i32) {
        push_code_point(&mut self.current_attr.value, cp);
        self.sync_attr();
    }

    fn prepare_token(&mut self, handler: &mut impl TokenHandler, control: &mut Control) {
        self.emit_current_character_token(handler, control);
    }

    fn emit_current_tag_token(&mut self, handler: &mut impl TokenHandler, control: &mut Control) {
        let Some(mut token) = self.current_token.take() else {
            return;
        };
        self.prepare_token(handler, control);
        token.tag_id = get_tag_id(&token.tag_name);
        if token.token_type == TokenType::StartTag {
            self.last_start_tag_name = token.tag_name.clone();
            handler.on_start_tag(&token, control);
        } else {
            handler.on_end_tag(&token, control);
        }
    }

    fn emit_current_comment(&mut self, handler: &mut impl TokenHandler, control: &mut Control) {
        let Some(token) = self.current_token.take() else {
            return;
        };
        self.prepare_token(handler, control);
        handler.on_comment(&token.data, control);
    }

    fn emit_current_doctype(&mut self, handler: &mut impl TokenHandler, control: &mut Control) {
        let Some(token) = self.current_token.take() else {
            return;
        };
        self.prepare_token(handler, control);
        handler.on_doctype(&token, control);
    }

    fn emit_current_character_token(
        &mut self,
        handler: &mut impl TokenHandler,
        control: &mut Control,
    ) {
        if let Some((token_type, chars)) = self.current_character_token.take() {
            match token_type {
                TokenType::Character => handler.on_character(&chars, control),
                TokenType::NullCharacter => handler.on_null_character(&chars, control),
                TokenType::WhitespaceCharacter => handler.on_whitespace_character(&chars, control),
                _ => {}
            }
        }
    }

    fn emit_eof_token(&mut self, handler: &mut impl TokenHandler, control: &mut Control) {
        self.emit_current_character_token(handler, control);
        handler.on_eof(control);
        self.active = false;
    }

    fn append_char_to_current_character_token(
        &mut self,
        token_type: TokenType,
        ch: &str,
        handler: &mut impl TokenHandler,
        control: &mut Control,
    ) {
        if let Some((current_type, chars)) = &mut self.current_character_token {
            if *current_type == token_type {
                chars.extend(ch.encode_utf16());
                return;
            }
            self.emit_current_character_token(handler, control);
        }
        self.current_character_token = Some((token_type, ch.encode_utf16().collect()));
    }

    fn emit_code_point(&mut self, cp: i32, handler: &mut impl TokenHandler, control: &mut Control) {
        let token_type = if is_whitespace(cp) {
            TokenType::WhitespaceCharacter
        } else if cp == points::NULL as i32 {
            TokenType::NullCharacter
        } else {
            TokenType::Character
        };
        let ch = char::from_u32(cp as u32)
            .unwrap_or(REPLACEMENT_CHARACTER)
            .to_string();
        self.append_char_to_current_character_token(token_type, &ch, handler, control);
    }

    fn emit_chars(&mut self, ch: &str, handler: &mut impl TokenHandler, control: &mut Control) {
        self.append_char_to_current_character_token(TokenType::Character, ch, handler, control);
    }

    fn start_character_reference(&mut self, control: &mut Control) {
        self.return_state = control.state;
        control.state = State::CharacterReference;
        self.entity_start_pos = self.preprocessor.pos;
        let mode = if self.is_character_reference_in_attribute() {
            entities::DecodingMode::Attribute
        } else {
            entities::DecodingMode::Legacy
        };
        self.entity_decoder.start_entity(mode);
    }

    fn is_character_reference_in_attribute(&self) -> bool {
        self.return_state == State::AttributeValueDoubleQuoted
            || self.return_state == State::AttributeValueSingleQuoted
            || self.return_state == State::AttributeValueUnquoted
    }

    fn flush_code_point_consumed_as_character_reference(
        &mut self,
        cp: i32,
        handler: &mut impl TokenHandler,
        control: &mut Control,
    ) {
        if self.is_character_reference_in_attribute() {
            self.append_attr_value_code_point(cp);
        } else {
            self.emit_code_point(cp, handler, control);
        }
    }

    fn call_state(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match control.state {
            State::Data => self.state_data(cp, control, handler),
            State::Rcdata => self.state_rcdata(cp, control, handler),
            State::Rawtext => self.state_rawtext(cp, control, handler),
            State::ScriptData => self.state_script_data(cp, control, handler),
            State::Plaintext => self.state_plaintext(cp, control, handler),
            State::TagOpen => self.state_tag_open(cp, control, handler),
            State::EndTagOpen => self.state_end_tag_open(cp, control, handler),
            State::TagName => self.state_tag_name(cp, control, handler),
            State::RcdataLessThanSign => self.state_rcdata_less_than_sign(cp, control, handler),
            State::RcdataEndTagOpen => self.state_rcdata_end_tag_open(cp, control, handler),
            State::RcdataEndTagName => self.state_rcdata_end_tag_name(cp, control, handler),
            State::RawtextLessThanSign => self.state_rawtext_less_than_sign(cp, control, handler),
            State::RawtextEndTagOpen => self.state_rawtext_end_tag_open(cp, control, handler),
            State::RawtextEndTagName => self.state_rawtext_end_tag_name(cp, control, handler),
            State::ScriptDataLessThanSign => {
                self.state_script_data_less_than_sign(cp, control, handler)
            }
            State::ScriptDataEndTagOpen => {
                self.state_script_data_end_tag_open(cp, control, handler)
            }
            State::ScriptDataEndTagName => {
                self.state_script_data_end_tag_name(cp, control, handler)
            }
            State::ScriptDataEscapeStart => {
                self.state_script_data_escape_start(cp, control, handler)
            }
            State::ScriptDataEscapeStartDash => {
                self.state_script_data_escape_start_dash(cp, control, handler)
            }
            State::ScriptDataEscaped => self.state_script_data_escaped(cp, control, handler),
            State::ScriptDataEscapedDash => {
                self.state_script_data_escaped_dash(cp, control, handler)
            }
            State::ScriptDataEscapedDashDash => {
                self.state_script_data_escaped_dash_dash(cp, control, handler)
            }
            State::ScriptDataEscapedLessThanSign => {
                self.state_script_data_escaped_less_than_sign(cp, control, handler)
            }
            State::ScriptDataEscapedEndTagOpen => {
                self.state_script_data_escaped_end_tag_open(cp, control, handler)
            }
            State::ScriptDataEscapedEndTagName => {
                self.state_script_data_escaped_end_tag_name(cp, control, handler)
            }
            State::ScriptDataDoubleEscapeStart => {
                self.state_script_data_double_escape_start(cp, control, handler)
            }
            State::ScriptDataDoubleEscaped => {
                self.state_script_data_double_escaped(cp, control, handler)
            }
            State::ScriptDataDoubleEscapedDash => {
                self.state_script_data_double_escaped_dash(cp, control, handler)
            }
            State::ScriptDataDoubleEscapedDashDash => {
                self.state_script_data_double_escaped_dash_dash(cp, control, handler)
            }
            State::ScriptDataDoubleEscapedLessThanSign => {
                self.state_script_data_double_escaped_less_than_sign(cp, control, handler)
            }
            State::ScriptDataDoubleEscapeEnd => {
                self.state_script_data_double_escape_end(cp, control, handler)
            }
            State::BeforeAttributeName => self.state_before_attribute_name(cp, control, handler),
            State::AttributeName => self.state_attribute_name(cp, control, handler),
            State::AfterAttributeName => self.state_after_attribute_name(cp, control, handler),
            State::BeforeAttributeValue => self.state_before_attribute_value(cp, control, handler),
            State::AttributeValueDoubleQuoted => {
                self.state_attribute_value_double_quoted(cp, control, handler)
            }
            State::AttributeValueSingleQuoted => {
                self.state_attribute_value_single_quoted(cp, control, handler)
            }
            State::AttributeValueUnquoted => {
                self.state_attribute_value_unquoted(cp, control, handler)
            }
            State::AfterAttributeValueQuoted => {
                self.state_after_attribute_value_quoted(cp, control, handler)
            }
            State::SelfClosingStartTag => self.state_self_closing_start_tag(cp, control, handler),
            State::BogusComment => self.state_bogus_comment(cp, control, handler),
            State::MarkupDeclarationOpen => {
                self.state_markup_declaration_open(cp, control, handler)
            }
            State::CommentStart => self.state_comment_start(cp, control, handler),
            State::CommentStartDash => self.state_comment_start_dash(cp, control, handler),
            State::Comment => self.state_comment(cp, control, handler),
            State::CommentLessThanSign => self.state_comment_less_than_sign(cp, control, handler),
            State::CommentLessThanSignBang => {
                self.state_comment_less_than_sign_bang(cp, control, handler)
            }
            State::CommentLessThanSignBangDash => {
                self.state_comment_less_than_sign_bang_dash(cp, control, handler)
            }
            State::CommentLessThanSignBangDashDash => {
                self.state_comment_less_than_sign_bang_dash_dash(cp, control, handler)
            }
            State::CommentEndDash => self.state_comment_end_dash(cp, control, handler),
            State::CommentEnd => self.state_comment_end(cp, control, handler),
            State::CommentEndBang => self.state_comment_end_bang(cp, control, handler),
            State::Doctype => self.state_doctype(cp, control, handler),
            State::BeforeDoctypeName => self.state_before_doctype_name(cp, control, handler),
            State::DoctypeName => self.state_doctype_name(cp, control, handler),
            State::AfterDoctypeName => self.state_after_doctype_name(cp, control, handler),
            State::AfterDoctypePublicKeyword => {
                self.state_after_doctype_public_keyword(cp, control, handler)
            }
            State::BeforeDoctypePublicIdentifier => {
                self.state_before_doctype_public_identifier(cp, control, handler)
            }
            State::DoctypePublicIdentifierDoubleQuoted => {
                self.state_doctype_public_identifier_double_quoted(cp, control, handler)
            }
            State::DoctypePublicIdentifierSingleQuoted => {
                self.state_doctype_public_identifier_single_quoted(cp, control, handler)
            }
            State::AfterDoctypePublicIdentifier => {
                self.state_after_doctype_public_identifier(cp, control, handler)
            }
            State::BetweenDoctypePublicAndSystemIdentifiers => {
                self.state_between_doctype_public_and_system_identifiers(cp, control, handler)
            }
            State::AfterDoctypeSystemKeyword => {
                self.state_after_doctype_system_keyword(cp, control, handler)
            }
            State::BeforeDoctypeSystemIdentifier => {
                self.state_before_doctype_system_identifier(cp, control, handler)
            }
            State::DoctypeSystemIdentifierDoubleQuoted => {
                self.state_doctype_system_identifier_double_quoted(cp, control, handler)
            }
            State::DoctypeSystemIdentifierSingleQuoted => {
                self.state_doctype_system_identifier_single_quoted(cp, control, handler)
            }
            State::AfterDoctypeSystemIdentifier => {
                self.state_after_doctype_system_identifier(cp, control, handler)
            }
            State::BogusDoctype => self.state_bogus_doctype(cp, control, handler),
            State::CdataSection => self.state_cdata_section(cp, control, handler),
            State::CdataSectionBracket => self.state_cdata_section_bracket(cp, control, handler),
            State::CdataSectionEnd => self.state_cdata_section_end(cp, control, handler),
            State::CharacterReference => self.state_character_reference(control, handler),
            State::AmbiguousAmpersand => self.state_ambiguous_ampersand(cp, control, handler),
        }
    }
}

// § State machine (`index.js:794-2712`)
impl Tokenizer {
    // Data state
    fn state_data(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if c == points::LESS_THAN_SIGN as i32 => control.state = State::TagOpen,
            c if c == points::AMPERSAND as i32 => self.start_character_reference(control),
            c if c == points::NULL as i32 => self.emit_code_point(cp, handler, control),
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_rcdata(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if c == points::AMPERSAND as i32 => self.start_character_reference(control),
            c if c == points::LESS_THAN_SIGN as i32 => control.state = State::RcdataLessThanSign,
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_rawtext(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if c == points::LESS_THAN_SIGN as i32 => control.state = State::RawtextLessThanSign,
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_script_data(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataLessThanSign
            }
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_plaintext(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_tag_open(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        if is_ascii_letter(cp) {
            self.create_start_tag_token();
            control.state = State::TagName;
            self.state_tag_name(cp, control, handler);
        } else {
            match cp {
                c if c == points::EXCLAMATION_MARK as i32 => {
                    control.state = State::MarkupDeclarationOpen
                }
                c if c == points::SOLIDUS as i32 => control.state = State::EndTagOpen,
                c if c == points::QUESTION_MARK as i32 => {
                    self.create_comment_token();
                    control.state = State::BogusComment;
                    self.state_bogus_comment(cp, control, handler);
                }
                EOF => {
                    self.emit_chars("<", handler, control);
                    self.emit_eof_token(handler, control);
                }
                _ => {
                    self.emit_chars("<", handler, control);
                    control.state = State::Data;
                    self.state_data(cp, control, handler);
                }
            }
        }
    }

    fn state_end_tag_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_letter(cp) {
            self.create_end_tag_token();
            control.state = State::TagName;
            self.state_tag_name(cp, control, handler);
        } else {
            match cp {
                c if c == points::GREATER_THAN_SIGN as i32 => control.state = State::Data,
                EOF => {
                    self.emit_chars("</", handler, control);
                    self.emit_eof_token(handler, control);
                }
                _ => {
                    self.create_comment_token();
                    control.state = State::BogusComment;
                    self.state_bogus_comment(cp, control, handler);
                }
            }
        }
    }

    fn state_tag_name(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeAttributeName,
            c if c == points::SOLIDUS as i32 => control.state = State::SelfClosingStartTag,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.tag_name.push(REPLACEMENT_CHARACTER);
                }
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_lower(&mut token.tag_name, cp);
                }
            }
        }
    }

    fn state_rcdata_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::SOLIDUS as i32 {
            control.state = State::RcdataEndTagOpen;
        } else {
            self.emit_chars("<", handler, control);
            control.state = State::Rcdata;
            self.state_rcdata(cp, control, handler);
        }
    }

    fn state_rcdata_end_tag_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_letter(cp) {
            control.state = State::RcdataEndTagName;
            self.state_rcdata_end_tag_name(cp, control, handler);
        } else {
            self.emit_chars("</", handler, control);
            control.state = State::Rcdata;
            self.state_rcdata(cp, control, handler);
        }
    }

    fn handle_special_end_tag(
        &mut self,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) -> bool {
        if !self
            .preprocessor
            .starts_with(&self.last_start_tag_name.clone(), false)
        {
            return true;
        }
        let name = self.last_start_tag_name.clone();
        self.create_end_tag_token();
        if let Some(token) = self.current_token.as_mut() {
            token.tag_name = name.clone();
        }
        let cp = self.preprocessor.peek(name.encode_utf16().count() as isize);
        match cp {
            c if is_whitespace(c) => {
                self.advance_by(name.encode_utf16().count());
                control.state = State::BeforeAttributeName;
                false
            }
            c if c == points::SOLIDUS as i32 => {
                self.advance_by(name.encode_utf16().count());
                control.state = State::SelfClosingStartTag;
                false
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                self.advance_by(name.encode_utf16().count());
                self.emit_current_tag_token(handler, control);
                control.state = State::Data;
                false
            }
            _ => true,
        }
    }

    fn state_rcdata_end_tag_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.handle_special_end_tag(control, handler) {
            self.emit_chars("</", handler, control);
            control.state = State::Rcdata;
            self.state_rcdata(cp, control, handler);
        }
    }

    fn state_rawtext_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::SOLIDUS as i32 {
            control.state = State::RawtextEndTagOpen;
        } else {
            self.emit_chars("<", handler, control);
            control.state = State::Rawtext;
            self.state_rawtext(cp, control, handler);
        }
    }

    fn state_rawtext_end_tag_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_letter(cp) {
            control.state = State::RawtextEndTagName;
            self.state_rawtext_end_tag_name(cp, control, handler);
        } else {
            self.emit_chars("</", handler, control);
            control.state = State::Rawtext;
            self.state_rawtext(cp, control, handler);
        }
    }

    fn state_rawtext_end_tag_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.handle_special_end_tag(control, handler) {
            self.emit_chars("</", handler, control);
            control.state = State::Rawtext;
            self.state_rawtext(cp, control, handler);
        }
    }

    fn state_script_data_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::SOLIDUS as i32 => control.state = State::ScriptDataEndTagOpen,
            c if c == points::EXCLAMATION_MARK as i32 => {
                control.state = State::ScriptDataEscapeStart;
                self.emit_chars("<!", handler, control);
            }
            _ => {
                self.emit_chars("<", handler, control);
                control.state = State::ScriptData;
                self.state_script_data(cp, control, handler);
            }
        }
    }

    fn state_script_data_end_tag_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_letter(cp) {
            control.state = State::ScriptDataEndTagName;
            self.state_script_data_end_tag_name(cp, control, handler);
        } else {
            self.emit_chars("</", handler, control);
            control.state = State::ScriptData;
            self.state_script_data(cp, control, handler);
        }
    }

    fn state_script_data_end_tag_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.handle_special_end_tag(control, handler) {
            self.emit_chars("</", handler, control);
            control.state = State::ScriptData;
            self.state_script_data(cp, control, handler);
        }
    }

    fn state_script_data_escape_start(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::HYPHEN_MINUS as i32 {
            control.state = State::ScriptDataEscapeStartDash;
            self.emit_chars("-", handler, control);
        } else {
            control.state = State::ScriptData;
            self.state_script_data(cp, control, handler);
        }
    }

    fn state_script_data_escape_start_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::HYPHEN_MINUS as i32 {
            control.state = State::ScriptDataEscapedDashDash;
            self.emit_chars("-", handler, control);
        } else {
            control.state = State::ScriptData;
            self.state_script_data(cp, control, handler);
        }
    }

    fn state_script_data_escaped(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => {
                control.state = State::ScriptDataEscapedDash;
                self.emit_chars("-", handler, control);
            }
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataEscapedLessThanSign
            }
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_script_data_escaped_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => {
                control.state = State::ScriptDataEscapedDashDash;
                self.emit_chars("-", handler, control);
            }
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataEscapedLessThanSign
            }
            c if c == points::NULL as i32 => {
                control.state = State::ScriptDataEscaped;
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::ScriptDataEscaped;
                self.emit_code_point(cp, handler, control);
            }
        }
    }

    fn state_script_data_escaped_dash_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => self.emit_chars("-", handler, control),
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataEscapedLessThanSign
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::ScriptData;
                self.emit_chars(">", handler, control);
            }
            c if c == points::NULL as i32 => {
                control.state = State::ScriptDataEscaped;
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::ScriptDataEscaped;
                self.emit_code_point(cp, handler, control);
            }
        }
    }

    fn state_script_data_escaped_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::SOLIDUS as i32 {
            control.state = State::ScriptDataEscapedEndTagOpen;
        } else if is_ascii_letter(cp) {
            self.emit_chars("<", handler, control);
            control.state = State::ScriptDataDoubleEscapeStart;
            self.state_script_data_double_escape_start(cp, control, handler);
        } else {
            self.emit_chars("<", handler, control);
            control.state = State::ScriptDataEscaped;
            self.state_script_data_escaped(cp, control, handler);
        }
    }

    fn state_script_data_escaped_end_tag_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_letter(cp) {
            control.state = State::ScriptDataEscapedEndTagName;
            self.state_script_data_escaped_end_tag_name(cp, control, handler);
        } else {
            self.emit_chars("</", handler, control);
            control.state = State::ScriptDataEscaped;
            self.state_script_data_escaped(cp, control, handler);
        }
    }

    fn state_script_data_escaped_end_tag_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.handle_special_end_tag(control, handler) {
            self.emit_chars("</", handler, control);
            control.state = State::ScriptDataEscaped;
            self.state_script_data_escaped(cp, control, handler);
        }
    }

    fn state_script_data_double_escape_start(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.preprocessor.starts_with("script", false)
            && is_script_data_double_escape_sequence_end(self.preprocessor.peek(6))
        {
            self.emit_code_point(cp, handler, control);
            for _ in 0..6 {
                let next = self.consume();
                self.emit_code_point(next, handler, control);
            }
            control.state = State::ScriptDataDoubleEscaped;
        } else {
            control.state = State::ScriptDataEscaped;
            self.state_script_data_escaped(cp, control, handler);
        }
    }

    fn state_script_data_double_escaped(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => {
                control.state = State::ScriptDataDoubleEscapedDash;
                self.emit_chars("-", handler, control);
            }
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataDoubleEscapedLessThanSign;
                self.emit_chars("<", handler, control);
            }
            c if c == points::NULL as i32 => {
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control)
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_script_data_double_escaped_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => {
                control.state = State::ScriptDataDoubleEscapedDashDash;
                self.emit_chars("-", handler, control);
            }
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataDoubleEscapedLessThanSign;
                self.emit_chars("<", handler, control);
            }
            c if c == points::NULL as i32 => {
                control.state = State::ScriptDataDoubleEscaped;
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::ScriptDataDoubleEscaped;
                self.emit_code_point(cp, handler, control);
            }
        }
    }

    fn state_script_data_double_escaped_dash_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => self.emit_chars("-", handler, control),
            c if c == points::LESS_THAN_SIGN as i32 => {
                control.state = State::ScriptDataDoubleEscapedLessThanSign;
                self.emit_chars("<", handler, control);
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::ScriptData;
                self.emit_chars(">", handler, control);
            }
            c if c == points::NULL as i32 => {
                control.state = State::ScriptDataDoubleEscaped;
                self.emit_chars(&REPLACEMENT_CHARACTER.to_string(), handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::ScriptDataDoubleEscaped;
                self.emit_code_point(cp, handler, control);
            }
        }
    }

    fn state_script_data_double_escaped_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::SOLIDUS as i32 {
            control.state = State::ScriptDataDoubleEscapeEnd;
            self.emit_chars("/", handler, control);
        } else {
            control.state = State::ScriptDataDoubleEscaped;
            self.state_script_data_double_escaped(cp, control, handler);
        }
    }

    fn state_script_data_double_escape_end(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.preprocessor.starts_with("script", false)
            && is_script_data_double_escape_sequence_end(self.preprocessor.peek(6))
        {
            self.emit_code_point(cp, handler, control);
            for _ in 0..6 {
                let next = self.consume();
                self.emit_code_point(next, handler, control);
            }
            control.state = State::ScriptDataEscaped;
        } else {
            control.state = State::ScriptDataDoubleEscaped;
            self.state_script_data_double_escaped(cp, control, handler);
        }
    }

    fn state_before_attribute_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::SOLIDUS as i32
                || c == points::GREATER_THAN_SIGN as i32
                || c == EOF =>
            {
                control.state = State::AfterAttributeName;
                self.state_after_attribute_name(cp, control, handler);
            }
            c if c == points::EQUALS_SIGN as i32 => {
                self.create_attr("=");
                control.state = State::AttributeName;
            }
            _ => {
                self.create_attr("");
                control.state = State::AttributeName;
                self.state_attribute_name(cp, control, handler);
            }
        }
    }

    fn state_attribute_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c)
                || c == points::SOLIDUS as i32
                || c == points::GREATER_THAN_SIGN as i32
                || c == EOF =>
            {
                self.leave_attr_name();
                control.state = State::AfterAttributeName;
                self.state_after_attribute_name(cp, control, handler);
            }
            c if c == points::EQUALS_SIGN as i32 => {
                self.leave_attr_name();
                control.state = State::BeforeAttributeValue;
            }
            c if c == points::QUOTATION_MARK as i32
                || c == points::APOSTROPHE as i32
                || c == points::LESS_THAN_SIGN as i32 =>
            {
                push_code_point(&mut self.current_attr.name, cp);
            }
            c if c == points::NULL as i32 => {
                self.current_attr.name.push(REPLACEMENT_CHARACTER);
            }
            _ => push_lower(&mut self.current_attr.name, cp),
        }
    }

    fn state_after_attribute_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::SOLIDUS as i32 => control.state = State::SelfClosingStartTag,
            c if c == points::EQUALS_SIGN as i32 => control.state = State::BeforeAttributeValue,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                self.create_attr("");
                control.state = State::AttributeName;
                self.state_attribute_name(cp, control, handler);
            }
        }
    }

    fn state_before_attribute_value(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::QUOTATION_MARK as i32 => {
                control.state = State::AttributeValueDoubleQuoted
            }
            c if c == points::APOSTROPHE as i32 => {
                control.state = State::AttributeValueSingleQuoted
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            _ => {
                control.state = State::AttributeValueUnquoted;
                self.state_attribute_value_unquoted(cp, control, handler);
            }
        }
    }

    fn state_attribute_value_double_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::QUOTATION_MARK as i32 => {
                control.state = State::AfterAttributeValueQuoted
            }
            c if c == points::AMPERSAND as i32 => self.start_character_reference(control),
            c if c == points::NULL as i32 => self.append_attr_value_char(REPLACEMENT_CHARACTER),
            EOF => self.emit_eof_token(handler, control),
            _ => self.append_attr_value_code_point(cp),
        }
    }

    fn state_attribute_value_single_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::APOSTROPHE as i32 => control.state = State::AfterAttributeValueQuoted,
            c if c == points::AMPERSAND as i32 => self.start_character_reference(control),
            c if c == points::NULL as i32 => self.append_attr_value_char(REPLACEMENT_CHARACTER),
            EOF => self.emit_eof_token(handler, control),
            _ => self.append_attr_value_code_point(cp),
        }
    }

    fn state_attribute_value_unquoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeAttributeName,
            c if c == points::AMPERSAND as i32 => self.start_character_reference(control),
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            c if c == points::NULL as i32 => self.append_attr_value_char(REPLACEMENT_CHARACTER),
            c if c == points::QUOTATION_MARK as i32
                || c == points::APOSTROPHE as i32
                || c == points::LESS_THAN_SIGN as i32
                || c == points::EQUALS_SIGN as i32
                || c == points::GRAVE_ACCENT as i32 =>
            {
                self.append_attr_value_code_point(cp);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.append_attr_value_code_point(cp),
        }
    }

    fn state_after_attribute_value_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeAttributeName,
            c if c == points::SOLIDUS as i32 => control.state = State::SelfClosingStartTag,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::BeforeAttributeName;
                self.state_before_attribute_name(cp, control, handler);
            }
        }
    }

    fn state_self_closing_start_tag(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.self_closing = true;
                }
                control.state = State::Data;
                self.emit_current_tag_token(handler, control);
            }
            EOF => self.emit_eof_token(handler, control),
            _ => {
                control.state = State::BeforeAttributeName;
                self.state_before_attribute_name(cp, control, handler);
            }
        }
    }

    fn state_bogus_comment(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_comment(handler, control);
            }
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push(REPLACEMENT_CHARACTER);
                }
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(&mut token.data, cp);
                }
            }
        }
    }

    fn state_markup_declaration_open(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if self.consume_sequence_if_match("--", true) {
            self.create_comment_token();
            control.state = State::CommentStart;
        } else if self.consume_sequence_if_match("doctype", false) {
            control.state = State::Doctype;
        } else if self.consume_sequence_if_match("[CDATA[", true) {
            if control.in_foreign_node {
                control.state = State::CdataSection;
            } else {
                self.create_comment_token();
                if let Some(token) = self.current_token.as_mut() {
                    token.data = "[CDATA[".to_owned();
                }
                control.state = State::BogusComment;
            }
        } else {
            self.create_comment_token();
            control.state = State::BogusComment;
            self.state_bogus_comment(cp, control, handler);
        }
    }

    fn state_comment_start(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => control.state = State::CommentStartDash,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_comment(handler, control);
            }
            _ => {
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_comment_start_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => control.state = State::CommentEnd,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_comment(handler, control);
            }
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('-');
                }
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_comment(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => control.state = State::CommentEndDash,
            c if c == points::LESS_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('<');
                }
                control.state = State::CommentLessThanSign;
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push(REPLACEMENT_CHARACTER);
                }
            }
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(&mut token.data, cp);
                }
            }
        }
    }

    fn state_comment_less_than_sign(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::EXCLAMATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('!');
                }
                control.state = State::CommentLessThanSignBang;
            }
            c if c == points::LESS_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('<');
                }
            }
            _ => {
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_comment_less_than_sign_bang(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::HYPHEN_MINUS as i32 {
            control.state = State::CommentLessThanSignBangDash;
        } else {
            control.state = State::Comment;
            self.state_comment(cp, control, handler);
        }
    }

    fn state_comment_less_than_sign_bang_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::HYPHEN_MINUS as i32 {
            control.state = State::CommentLessThanSignBangDashDash;
        } else {
            control.state = State::CommentEndDash;
            self.state_comment_end_dash(cp, control, handler);
        }
    }

    fn state_comment_less_than_sign_bang_dash_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        control.state = State::CommentEnd;
        self.state_comment_end(cp, control, handler);
    }

    fn state_comment_end_dash(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => control.state = State::CommentEnd,
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('-');
                }
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_comment_end(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_comment(handler, control);
            }
            c if c == points::EXCLAMATION_MARK as i32 => control.state = State::CommentEndBang,
            c if c == points::HYPHEN_MINUS as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push('-');
                }
            }
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push_str("--");
                }
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_comment_end_bang(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::HYPHEN_MINUS as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push_str("--!");
                }
                control.state = State::CommentEndDash;
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_comment(handler, control);
            }
            EOF => {
                self.emit_current_comment(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.data.push_str("--!");
                }
                control.state = State::Comment;
                self.state_comment(cp, control, handler);
            }
        }
    }

    fn state_doctype(&mut self, cp: i32, control: &mut Control, handler: &mut impl TokenHandler) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeDoctypeName,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::BeforeDoctypeName;
                self.state_before_doctype_name(cp, control, handler);
            }
            EOF => {
                self.create_doctype_token(None);
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                control.state = State::BeforeDoctypeName;
                self.state_before_doctype_name(cp, control, handler);
            }
        }
    }

    fn state_before_doctype_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_upper(cp) {
            let lowered = char::from_u32(to_ascii_lower(cp) as u32)
                .unwrap_or(REPLACEMENT_CHARACTER)
                .to_string();
            self.create_doctype_token(Some(&lowered));
            control.state = State::DoctypeName;
        } else {
            match cp {
                c if is_whitespace(c) => {}
                c if c == points::NULL as i32 => {
                    self.create_doctype_token(Some(&REPLACEMENT_CHARACTER.to_string()));
                    control.state = State::DoctypeName;
                }
                c if c == points::GREATER_THAN_SIGN as i32 => {
                    self.create_doctype_token(None);
                    if let Some(token) = self.current_token.as_mut() {
                        token.force_quirks = true;
                    }
                    self.emit_current_doctype(handler, control);
                    control.state = State::Data;
                }
                EOF => {
                    self.create_doctype_token(None);
                    if let Some(token) = self.current_token.as_mut() {
                        token.force_quirks = true;
                    }
                    self.emit_current_doctype(handler, control);
                    self.emit_eof_token(handler, control);
                }
                _ => {
                    let mut name = String::new();
                    push_code_point(&mut name, cp);
                    self.create_doctype_token(Some(&name));
                    control.state = State::DoctypeName;
                }
            }
        }
    }

    fn state_doctype_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => control.state = State::AfterDoctypeName,
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.name.push(REPLACEMENT_CHARACTER);
                }
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_lower(&mut token.name, cp);
                }
            }
        }
    }

    fn state_after_doctype_name(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if self.consume_sequence_if_match("public", false) {
                    control.state = State::AfterDoctypePublicKeyword;
                } else if self.consume_sequence_if_match("system", false) {
                    control.state = State::AfterDoctypeSystemKeyword;
                } else {
                    if let Some(token) = self.current_token.as_mut() {
                        token.force_quirks = true;
                    }
                    control.state = State::BogusDoctype;
                    self.state_bogus_doctype(cp, control, handler);
                }
            }
        }
    }

    fn state_after_doctype_public_keyword(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeDoctypePublicIdentifier,
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.public_id = Some(String::new());
                }
                control.state = State::DoctypePublicIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.public_id = Some(String::new());
                }
                control.state = State::DoctypePublicIdentifierSingleQuoted;
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_before_doctype_public_identifier(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.public_id = Some(String::new());
                }
                control.state = State::DoctypePublicIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.public_id = Some(String::new());
                }
                control.state = State::DoctypePublicIdentifierSingleQuoted;
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_doctype_public_identifier_double_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::QUOTATION_MARK as i32 => {
                control.state = State::AfterDoctypePublicIdentifier
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token
                        .public_id
                        .get_or_insert_with(String::new)
                        .push(REPLACEMENT_CHARACTER);
                }
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(token.public_id.get_or_insert_with(String::new), cp);
                }
            }
        }
    }

    fn state_doctype_public_identifier_single_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::APOSTROPHE as i32 => {
                control.state = State::AfterDoctypePublicIdentifier
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token
                        .public_id
                        .get_or_insert_with(String::new)
                        .push(REPLACEMENT_CHARACTER);
                }
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(token.public_id.get_or_insert_with(String::new), cp);
                }
            }
        }
    }

    fn state_after_doctype_public_identifier(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {
                control.state = State::BetweenDoctypePublicAndSystemIdentifiers
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierSingleQuoted;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_between_doctype_public_and_system_identifiers(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::GREATER_THAN_SIGN as i32 => {
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierSingleQuoted;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_after_doctype_system_keyword(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => control.state = State::BeforeDoctypeSystemIdentifier,
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierSingleQuoted;
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_before_doctype_system_identifier(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::QUOTATION_MARK as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierDoubleQuoted;
            }
            c if c == points::APOSTROPHE as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.system_id = Some(String::new());
                }
                control.state = State::DoctypeSystemIdentifierSingleQuoted;
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::Data;
                self.emit_current_doctype(handler, control);
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_doctype_system_identifier_double_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::QUOTATION_MARK as i32 => {
                control.state = State::AfterDoctypeSystemIdentifier
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token
                        .system_id
                        .get_or_insert_with(String::new)
                        .push(REPLACEMENT_CHARACTER);
                }
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(token.system_id.get_or_insert_with(String::new), cp);
                }
            }
        }
    }

    fn state_doctype_system_identifier_single_quoted(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::APOSTROPHE as i32 => {
                control.state = State::AfterDoctypeSystemIdentifier
            }
            c if c == points::NULL as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token
                        .system_id
                        .get_or_insert_with(String::new)
                        .push(REPLACEMENT_CHARACTER);
                }
            }
            c if c == points::GREATER_THAN_SIGN as i32 => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                if let Some(token) = self.current_token.as_mut() {
                    push_code_point(token.system_id.get_or_insert_with(String::new), cp);
                }
            }
        }
    }

    fn state_after_doctype_system_identifier(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if is_whitespace(c) => {}
            c if c == points::GREATER_THAN_SIGN as i32 => {
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            EOF => {
                if let Some(token) = self.current_token.as_mut() {
                    token.force_quirks = true;
                }
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {
                control.state = State::BogusDoctype;
                self.state_bogus_doctype(cp, control, handler);
            }
        }
    }

    fn state_bogus_doctype(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::GREATER_THAN_SIGN as i32 => {
                self.emit_current_doctype(handler, control);
                control.state = State::Data;
            }
            c if c == points::NULL as i32 => {}
            EOF => {
                self.emit_current_doctype(handler, control);
                self.emit_eof_token(handler, control);
            }
            _ => {}
        }
    }

    fn state_cdata_section(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::RIGHT_SQUARE_BRACKET as i32 => {
                control.state = State::CdataSectionBracket
            }
            EOF => self.emit_eof_token(handler, control),
            _ => self.emit_code_point(cp, handler, control),
        }
    }

    fn state_cdata_section_bracket(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if cp == points::RIGHT_SQUARE_BRACKET as i32 {
            control.state = State::CdataSectionEnd;
        } else {
            self.emit_chars("]", handler, control);
            control.state = State::CdataSection;
            self.state_cdata_section(cp, control, handler);
        }
    }

    fn state_cdata_section_end(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        match cp {
            c if c == points::GREATER_THAN_SIGN as i32 => control.state = State::Data,
            c if c == points::RIGHT_SQUARE_BRACKET as i32 => self.emit_chars("]", handler, control),
            _ => {
                self.emit_chars("]]", handler, control);
                control.state = State::CdataSection;
                self.state_cdata_section(cp, control, handler);
            }
        }
    }

    fn state_character_reference(
        &mut self,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        let offset = self.preprocessor.pos.max(0) as usize;
        let mut length = self.entity_decoder.write(&self.preprocessor.html, offset);
        if length < 0 {
            length = self.entity_decoder.end();
        }
        for (cp, consumed) in self.entity_decoder.take_code_points() {
            self.preprocessor.pos = self.entity_start_pos + consumed as isize - 1;
            self.flush_code_point_consumed_as_character_reference(cp as i32, handler, control);
        }
        if length == 0 {
            self.preprocessor.pos = self.entity_start_pos;
            let ampersand = points::AMPERSAND as i32;
            self.flush_code_point_consumed_as_character_reference(ampersand, handler, control);
            control.state = if !self.is_character_reference_in_attribute()
                && is_ascii_alpha_numeric(self.preprocessor.peek(1))
            {
                State::AmbiguousAmpersand
            } else {
                self.return_state
            };
        } else {
            control.state = self.return_state;
        }
    }

    fn state_ambiguous_ampersand(
        &mut self,
        cp: i32,
        control: &mut Control,
        handler: &mut impl TokenHandler,
    ) {
        if is_ascii_alpha_numeric(cp) {
            self.flush_code_point_consumed_as_character_reference(cp, handler, control);
        } else {
            control.state = self.return_state;
            self.call_state(cp, control, handler);
        }
    }
}
