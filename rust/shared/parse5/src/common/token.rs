//! `dist/common/token.js` and the token shape parse5's tokenizer builds.

use super::html_data::TagId;

/// `TokenType` (`token.js:1-12`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    Character,
    NullCharacter,
    WhitespaceCharacter,
    StartTag,
    EndTag,
    Comment,
    Doctype,
    Eof,
    Hibernation,
}

/// One attribute of a start or end tag, as the tokenizer accumulates it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attr {
    pub name: String,
    pub value: String,
    pub prefix: Option<String>,
    pub namespace: Option<String>,
}

/// parse5's token object (`tokenizer/index.js` `_create*Token`); a field is meaningful per
/// `token_type`, as in the original.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub token_type: TokenType,
    /// Character tokens (including whitespace and null): the characters, UTF-16 code units.
    pub chars: Vec<u16>,
    pub tag_name: String,
    pub tag_id: TagId,
    pub self_closing: bool,
    pub ack_self_closing: bool,
    pub attrs: Vec<Attr>,
    /// Comment data (`TokenType::Comment`).
    pub data: String,
    pub name: String,
    pub public_id: Option<String>,
    pub system_id: Option<String>,
    pub force_quirks: bool,
}

impl Token {
    pub fn new(token_type: TokenType) -> Token {
        Token {
            token_type,
            chars: Vec::new(),
            tag_name: String::new(),
            tag_id: TagId::Unknown,
            self_closing: false,
            ack_self_closing: false,
            attrs: Vec::new(),
            data: String::new(),
            name: String::new(),
            public_id: None,
            system_id: None,
            force_quirks: false,
        }
    }

    pub fn character(chars: Vec<u16>) -> Token {
        let mut token = Token::new(TokenType::Character);
        token.chars = chars;
        token
    }
}

/// `getTokenAttr` (`token.js:14-22`): the last attribute with the name, or `None`.
pub fn get_token_attr<'a>(token: &'a Token, attr_name: &str) -> Option<&'a str> {
    token
        .attrs
        .iter()
        .rev()
        .find(|attr| attr.name == attr_name)
        .map(|attr| attr.value.as_str())
}
