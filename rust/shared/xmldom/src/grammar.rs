//! `lib/grammar.js`: the XML productions xmldom matches with regular expressions, built the same
//! way (`reg`/`regg` concatenation) with the `u` flag's code point semantics. JavaScript's `\d`
//! is spelled `[0-9]`; a `-` that JavaScript reads as a literal class member is escaped.

use std::sync::LazyLock;

use regex::Regex;

/// `Char` without the surrogate range, which a Rust string cannot hold.
const CHAR: &str = r"\-\t\n\r\x20-\x2C\x2E-\x{D7FF}\x{E000}-\x{FFFD}\x{10000}-\x{10FFFF}";
const CHAR_NO_DASH: &str = r"\t\n\r\x20-\x2C\x2E-\x{D7FF}\x{E000}-\x{FFFD}\x{10000}-\x{10FFFF}";
const S: &str = r"[\x20\t\r\n]+";
const S_OPT: &str = r"[\x20\t\r\n]*";
const NAME_START: &str = r":_a-zA-Z\xC0-\xD6\xD8-\xF6\xF8-\x{2FF}\x{370}-\x{1FFF}\x{200C}-\x{200D}\x{2070}-\x{218F}\x{2C00}-\x{2FEF}\x{3001}-\x{D7FF}\x{F900}-\x{FDCF}\x{FDF0}-\x{FFFD}\x{10000}-\x{10FFFF}";
const NAME_EXTRA: &str = r"\-.0-9\xB7\x{300}-\x{36F}\x{203F}-\x{2040}";
const PUBID: &str = r"\x20\x0D\x0Aa-zA-Z0-9\-'()+,./:=?;!*#@$_%";

fn name() -> String {
    format!("[{NAME_START}][{NAME_START}{NAME_EXTRA}]*")
}
fn nmtoken() -> String {
    format!("[{NAME_START}{NAME_EXTRA}]+")
}
fn ncname() -> String {
    let start = NAME_START.replacen(':', "", 1);
    format!("[{start}][{start}{NAME_EXTRA}]*")
}
fn qname() -> String {
    let nc = ncname();
    format!("{nc}(?::{nc})?")
}
fn reference() -> String {
    format!("(?:&{};|(?:&#[0-9]+;|&#x[0-9a-fA-F]+;))", name())
}
fn pe_reference() -> String {
    format!("%{};", name())
}
fn system_literal() -> String {
    r#"(?:"[^"]*"|'[^']*')"#.to_string()
}
fn pubid_literal() -> String {
    let single = PUBID.replacen('\'', "", 1);
    format!(r#"(?:"[{PUBID}]*"|'[{single}]*')"#)
}
fn att_value() -> String {
    let r = reference();
    format!(r#"(?:"(?:[^<&"]|{r})*"|'(?:[^<&']|{r})*')"#)
}
fn entity_value() -> String {
    let (r, pe) = (reference(), pe_reference());
    format!(r#"(?:"(?:[^%&"]|{pe}|{r})*"|'(?:[^%&']|{pe}|{r})*')"#)
}
fn external_id() -> String {
    format!(
        "(?:(?:SYSTEM{S}{})|(?:PUBLIC{S}{}{S}{}))",
        system_literal(),
        pubid_literal(),
        system_literal()
    )
}

/// `new RegExp(source, 'u')` for a source built here.
fn compile(source: &str) -> Regex {
    Regex::new(source).unwrap_or_else(|e| unreachable!("grammar regex {source}: {e}"))
}

/// `^QName$`.
pub static QNAME_EXACT: LazyLock<Regex> = LazyLock::new(|| compile(&format!("^{}$", qname())));
/// The strict end tag name: `^(QName)S?$`.
pub static END_TAG_NAME: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!("^({}){S_OPT}$", qname())));
/// The end tag name a line break may follow: `^(QName)` ...
pub static END_TAG_LEADING: LazyLock<Regex> = LazyLock::new(|| compile(&format!("^({})", qname())));
/// ... when the strict pattern matches with the `m` flag (any line).
pub static END_TAG_NAME_LINES: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!("(?m)^({}){S_OPT}$", qname())));
/// `^Name`.
pub static NAME: LazyLock<Regex> = LazyLock::new(|| compile(&format!("^{}", name())));
/// `PI`, with `S(?!S)` read as a greedy `S`, which matches the same inputs and target.
pub static PI: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!(r"^<\?({})(?:{S}([{CHAR}]*?))?\?>", name())));
/// `^XMLDecl`.
pub static XML_DECL: LazyLock<Regex> = LazyLock::new(|| {
    let eq = format!("{S_OPT}={S_OPT}");
    let version = "1[.][0-9]+";
    let enc = r"[A-Za-z][\-A-Za-z0-9._]*";
    compile(&format!(
        r#"^<\?xml{S}version{eq}(?:'{version}'|"{version}")(?:{S}encoding{eq}(?:"{enc}"|'{enc}'))?(?:{S}standalone{eq}(?:'(?:yes|no)'|"(?:yes|no)"))?{S_OPT}\?>"#
    ))
});
/// `^Comment`.
pub static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!("^<!--(?:[{CHAR_NO_DASH}]|-[{CHAR_NO_DASH}])*-->")));
/// `^CDSect`.
pub static CDSECT: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!(r"^<!\[CDATA\[[{CHAR}]*?\]\]>")));
/// `^PEReference`.
pub static PE_REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!("^{}", pe_reference())));
/// `^ExternalID_match`, without its group names, which nothing here reads.
pub static EXTERNAL_ID: LazyLock<Regex> = LazyLock::new(|| compile(&format!("^{}", external_id())));
/// `Reference` anchored at both ends: the entity replacer requires a whole match.
pub static REFERENCE_EXACT: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!("^{}$", reference())));
/// `^elementdecl`.
pub static ELEMENT_DECL: LazyLock<Regex> = LazyLock::new(|| {
    let (q, pe) = (qname(), pe_reference());
    let mixed = format!(
        r"(?:\({S_OPT}#PCDATA(?:{S_OPT}\|{S_OPT}{q})*{S_OPT}\)\*|\({S_OPT}#PCDATA{S_OPT}\))"
    );
    let content = format!(r"(?:EMPTY|ANY|{mixed}|\([^>]+\)[?*+]?)");
    compile(&format!(
        "^<!ELEMENT{S}(?:{q}|{pe}){S}(?:{content}|{pe}){S_OPT}>"
    ))
});
/// `^AttlistDecl`.
pub static ATTLIST_DECL: LazyLock<Regex> = LazyLock::new(|| {
    let (n, tok) = (name(), nmtoken());
    let notation = format!(r"NOTATION{S}\({S_OPT}{n}(?:{S_OPT}\|{S_OPT}{n})*{S_OPT}\)");
    let enumeration = format!(r"\({S_OPT}{tok}(?:{S_OPT}\|{S_OPT}{tok})*{S_OPT}\)");
    let att_type = format!(
        "(?:CDATA|ID|IDREF|IDREFS|ENTITY|ENTITIES|NMTOKEN|NMTOKENS|(?:{notation}|{enumeration}))"
    );
    let default = format!("(?:#REQUIRED|#IMPLIED|(?:(?:#FIXED{S})?{}))", att_value());
    compile(&format!(
        "^<!ATTLIST{S}{n}(?:{S}{n}{S}{att_type}{S}{default})*{S_OPT}>"
    ))
});
/// `^EntityDecl`.
pub static ENTITY_DECL: LazyLock<Regex> = LazyLock::new(|| {
    let (n, value, ext) = (name(), entity_value(), external_id());
    let ge = format!("<!ENTITY{S}{n}{S}(?:{value}|(?:{ext}(?:{S}NDATA{S}{n})?)){S_OPT}>");
    let pe = format!("<!ENTITY{S}%{S}{n}{S}(?:{value}|{ext}){S_OPT}>");
    compile(&format!("^(?:{ge}|{pe})"))
});
/// `^NotationDecl`.
pub static NOTATION_DECL: LazyLock<Regex> = LazyLock::new(|| {
    let public = format!("PUBLIC{S}{}", pubid_literal());
    compile(&format!(
        "^<!NOTATION{S}{}{S}(?:{}|{public}){S_OPT}>",
        name(),
        external_id()
    ))
});
