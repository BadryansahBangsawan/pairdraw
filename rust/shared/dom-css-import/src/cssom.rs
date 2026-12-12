//! The part of `@acemir/cssom` 0.9.31 (`parse`, `CSSStyleDeclaration`) the headless runtime reads
//! (`runtime/headless/styles.ts`, `import/style-attribute.ts`): a stylesheet as its style rules, in
//! source order with grouping rules (`@media`, `@supports`, `@layer`, ...) flattened, each rule's
//! declarations as `setProperty` leaves them. Comments are skipped, a declaration whose value has a
//! colon outside parentheses and quotes is dropped, `!important` is the exact lowercase spelling,
//! rules nested in a rule and the declarations after them are not part of it. Not reproduced:
//! selector validation (cssom drops rules with selectors it finds invalid) and the way a stray `}`
//! or `;` between rules swallows what follows.

use crate::js::trim;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub value: String,
    pub important: bool,
}

/// `CSSStyleDeclaration`: properties in the order `setProperty` keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Style {
    pub declarations: Vec<Declaration>,
}

impl Style {
    /// `setProperty(name, value, priority)`.
    fn set_property(&mut self, name: &str, value: &str, important: bool) {
        if has_stray_colon(value) {
            return;
        }
        if let Some(index) = self.declarations.iter().position(|d| d.name == name) {
            // An important declaration is only replaced by another important one.
            if important || !self.declarations[index].important {
                self.declarations.remove(index);
                self.declarations.push(Declaration {
                    name: name.to_owned(),
                    value: value.to_owned(),
                    important,
                });
            }
        } else {
            self.declarations.push(Declaration {
                name: name.to_owned(),
                value: value.to_owned(),
                important,
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleRule {
    pub selector_text: String,
    pub style: Style,
}

/// One top-level or grouped rule: only style rules matter, but the first rule of a style
/// attribute's sheet must be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Style(StyleRule),
    Other,
    Group(Vec<Rule>),
}

/// `/:(?![^(]*\))(?=(?:[^'"]|'[^']*'|"[^"]*")*$)/`: a colon outside parentheses and quotes.
fn has_stray_colon(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    (0..chars.len()).any(|at| {
        if chars[at] != ':' {
            return false;
        }
        // Not followed by `)` before any `(`.
        let closes = chars[at + 1..]
            .iter()
            .find(|c| matches!(c, '(' | ')'))
            .is_some_and(|c| *c == ')');
        if closes {
            return false;
        }
        // What follows holds only whole quoted strings and other characters.
        let mut i = at + 1;
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' || c == '"' {
                match chars[i + 1..].iter().position(|x| *x == c) {
                    Some(end) => i += end + 2,
                    None => return false,
                }
            } else {
                i += 1;
            }
        }
        true
    })
}

/// The sheet without its comments; a string is kept whole and an unclosed comment ends the sheet.
fn strip_comments(css: &str) -> Vec<char> {
    let chars: Vec<char> = css.chars().collect();
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() => {
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
            }
            '"' | '\'' => {
                // An unmatched quote is dropped.
                let end = string_end(&chars, i);
                if let Some(end) = end {
                    out.extend_from_slice(&chars[i..=end]);
                }
                i = end.map_or(i + 1, |end| end + 1);
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                match (i + 2..chars.len().saturating_sub(1))
                    .find(|&k| chars[k] == '*' && chars[k + 1] == '/')
                {
                    Some(end) => i = end + 2,
                    None => break,
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The index of the quote closing the string opened at `start`; a quote after a backslash does
/// not close it.
fn string_end(chars: &[char], start: usize) -> Option<usize> {
    let quote = chars[start];
    let mut from = start + 1;
    loop {
        let found = chars[from..].iter().position(|c| *c == quote)? + from;
        if found >= 1 && chars[found - 1] == '\\' {
            from = found + 1;
            continue;
        }
        return Some(found);
    }
}

struct Scanner {
    chars: Vec<char>,
    at: usize,
    /// The sheet ended inside a parenthesis of a value, so its rule never closed.
    unclosed: bool,
}

const GROUPING_AT_RULES: [&str; 8] = [
    "media",
    "supports",
    "layer",
    "container",
    "scope",
    "starting-style",
    "document",
    "-moz-document",
];

impl Scanner {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Reads up to (not including) the first of `stops` outside strings, parentheses and
    /// brackets, returning the text and leaving `at` on the stop.
    fn until(&mut self, stops: &[char]) -> String {
        let mut text = String::new();
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '\\' if self.at + 1 < self.chars.len() => {
                    text.push(c);
                    text.push(self.chars[self.at + 1]);
                    self.at += 2;
                    continue;
                }
                '"' | '\'' => {
                    if let Some(end) = string_end(&self.chars, self.at) {
                        text.extend(&self.chars[self.at..=end]);
                        self.at = end + 1;
                    } else {
                        self.at += 1;
                    }
                    continue;
                }
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 && stops.contains(&c) {
                break;
            }
            text.push(c);
            self.at += 1;
        }
        text
    }

    /// Skips a `{ ... }` block opened at `at`, nested blocks and strings included.
    fn skip_block(&mut self) {
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '\\' => self.at += 1,
                '"' | '\'' => {
                    if let Some(end) = string_end(&self.chars, self.at) {
                        self.at = end;
                    }
                }
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.at += 1;
                        return;
                    }
                }
                _ => {}
            }
            self.at += 1;
        }
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(crate::js::is_space) {
            self.at += 1;
        }
    }

    /// Rules until the end of the sheet or, in a group, its closing brace. `false` when the sheet
    /// ended early (`@charset`, an unknown at-rule statement).
    fn rules(&mut self, group: bool, out: &mut Vec<Rule>) -> bool {
        loop {
            self.skip_space();
            let Some(c) = self.peek() else {
                return true;
            };
            match c {
                '}' => {
                    self.at += 1;
                    if group {
                        return true;
                    }
                }
                '@' => {
                    if !self.at_rule(out) {
                        return false;
                    }
                }
                _ => self.style_rule(out),
            }
        }
    }

    fn at_rule(&mut self, out: &mut Vec<Rule>) -> bool {
        self.at += 1;
        let name_start = self.at;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            self.at += 1;
        }
        // cssom matches its known at-rules case-sensitively: `@imporT` is an unknown statement
        // rule, and the parse ends there instead of reading the rules after it.
        let raw_name: String = self.chars[name_start..self.at].iter().collect();
        let name = raw_name.to_ascii_lowercase();
        let _prelude = self.until(&['{', ';']);
        match self.peek() {
            Some('{') => {
                if GROUPING_AT_RULES.contains(&name.as_str()) {
                    self.at += 1;
                    let mut inner = Vec::new();
                    self.rules(true, &mut inner);
                    out.push(Rule::Group(inner));
                } else {
                    self.skip_block();
                    out.push(Rule::Other);
                }
                true
            }
            Some(_) => {
                self.at += 1;
                // `@import` and `@namespace` are single rules; `@charset` and unknown statements
                // end the parse.
                if matches!(raw_name.as_str(), "import" | "namespace" | "layer") {
                    out.push(Rule::Other);
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    fn style_rule(&mut self, out: &mut Vec<Rule>) {
        let selector = self.until(&['{']);
        if self.peek() != Some('{') {
            self.at = self.chars.len();
            return;
        }
        self.at += 1;
        let style = self.declarations();
        let selector_text = trim(&selector).to_owned();
        if self.unclosed || selector_text.is_empty() || selector_text.contains([';', '}']) {
            return;
        }
        out.push(Rule::Style(StyleRule {
            selector_text,
            style,
        }));
    }

    /// The declarations of a block opened at `at`, through its closing brace.
    fn declarations(&mut self) -> Style {
        let mut style = Style::default();
        // After a nested rule the block's declarations belong to a nested-declarations rule.
        let mut nested = false;
        loop {
            self.skip_space();
            match self.peek() {
                None => return style,
                Some('}') => {
                    self.at += 1;
                    return style;
                }
                Some(';') => {
                    self.at += 1;
                    continue;
                }
                _ => {}
            }
            let name = self.until(&[':', '{', '}']);
            match self.peek() {
                Some(':') if !self.nested_ahead() => {
                    self.at += 1;
                    let (value, important) = self.value();
                    let name = trim(&name);
                    let value = trim(&value);
                    if !nested && !name.is_empty() && !value.is_empty() {
                        style.set_property(name, value, important);
                    }
                }
                Some(':') => {
                    // `a:hover{...}`: the colon is part of a nested rule's selector.
                    self.until(&['{', '}']);
                    if self.peek() == Some('{') {
                        self.skip_block();
                    }
                    nested = true;
                }
                Some('{') => {
                    self.skip_block();
                    nested = true;
                }
                // The name ran into the closing brace, or the sheet ended.
                _ => {}
            }
        }
    }

    /// Whether a `{` comes before the next `;` or `}`: the colon then belongs to a selector.
    fn nested_ahead(&self) -> bool {
        self.chars[self.at..]
            .iter()
            .find(|c| matches!(c, '{' | ';' | '}'))
            .is_some_and(|c| *c == '{')
    }

    /// A value up to `;` or the block's `}` (left unread); `{` starts a nested rule instead.
    fn value(&mut self) -> (String, bool) {
        let mut text = String::new();
        let mut important = false;
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '\\' if self.at + 1 < self.chars.len() => {
                    text.push(c);
                    text.push(self.chars[self.at + 1]);
                    self.at += 2;
                    continue;
                }
                '"' | '\'' => {
                    if let Some(end) = string_end(&self.chars, self.at) {
                        text.extend(&self.chars[self.at..=end]);
                        self.at = end + 1;
                    } else {
                        self.at += 1;
                    }
                    continue;
                }
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                '!' if depth == 0 && starts_with(&self.chars, self.at, "!important") => {
                    important = true;
                    self.at += "!important".len();
                    continue;
                }
                ';' if depth == 0 => {
                    self.at += 1;
                    return (text, important);
                }
                // A brace inside a function's parentheses is dropped.
                '}' if depth > 0 => {
                    self.at += 1;
                    continue;
                }
                '}' => return (text, important),
                '{' if depth == 0 => {
                    // `a{b:{c:1}}`: the declaration was a nested rule's selector.
                    self.skip_block();
                    return (String::new(), important);
                }
                _ => {}
            }
            text.push(c);
            self.at += 1;
        }
        self.unclosed = depth > 0;
        (text, important)
    }
}

fn starts_with(chars: &[char], at: usize, word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(n, c)| chars.get(at + n) == Some(&c))
}

/// `parse(css).cssRules`, as the rules the importer reads.
pub fn parse(css: &str) -> Vec<Rule> {
    let mut scanner = Scanner {
        chars: strip_comments(css),
        at: 0,
        unclosed: false,
    };
    let mut rules = Vec::new();
    scanner.rules(false, &mut rules);
    rules
}

/// `collectStyleRules(sheet.cssRules)`: the style rules in order, grouping rules opened up.
pub fn style_rules(rules: &[Rule]) -> Vec<&StyleRule> {
    let mut out = Vec::new();
    for rule in rules {
        match rule {
            Rule::Style(rule) => out.push(rule),
            Rule::Group(inner) => out.extend(style_rules(inner)),
            Rule::Other => {}
        }
    }
    out
}

/// `parseStyleAttribute`'s sheet: the declarations of the first rule of `*{value}`, if it is a
/// style rule.
pub fn style_attribute_declarations(value: &str) -> Option<Style> {
    let rules = parse(&format!("*{{{value}}}"));
    match rules.into_iter().next() {
        Some(Rule::Style(rule)) => Some(rule.style),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Flat = Vec<(String, Vec<(String, String, bool)>)>;

    fn flat(css: &str) -> Flat {
        style_rules(&parse(css))
            .into_iter()
            .map(|rule| {
                (
                    rule.selector_text.clone(),
                    rule.style
                        .declarations
                        .iter()
                        .map(|d| (d.name.clone(), d.value.clone(), d.important))
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn important_wins_and_later_wins() {
        let rules = flat("a{color:red !important;color:blue;b:1;b:2}");
        assert_eq!(
            rules[0].1,
            vec![
                ("color".into(), "red".into(), true),
                ("b".into(), "2".into(), false)
            ]
        );
    }

    #[test]
    fn a_stray_colon_drops_the_declaration() {
        let rules = flat("a{b:c:d;e:url(data:x);f:\"g:h\"}");
        let names: Vec<_> = rules[0].1.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(names, ["e", "f"]);
    }

    #[test]
    fn grouping_rules_open_up_and_nested_rules_do_not() {
        let rules = flat("@media x{a{b:1}} c{d:2;e{f:3}g:4}");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[1].1, vec![("d".into(), "2".into(), false)]);
    }
}
