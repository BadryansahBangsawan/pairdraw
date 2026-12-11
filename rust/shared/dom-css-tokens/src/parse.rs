//! The css-tree 3.2.1 parser subset `readCustomProperties` reads: stylesheets, rules, at-rules,
//! blocks, declarations and selector lists, with css-tree's fallbacks (a failed construct becomes
//! a `Raw` node or a whole-block raw span) and its node boundaries.

#![forbid(unsafe_code)]

use crate::css::{Kind, Token, consume_number, decode_string, text, tokenize};

/// One `[start, end)` slice of the source, in UTF-16 units.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub start: usize,
    pub end: usize,
}

/// A parsed selector list.
pub(crate) struct SelectorList {
    pub selectors: Vec<Selector>,
}

impl SelectorList {
    /// The list's own span, as css-tree's `getLocationFromList` gives it.
    pub(crate) fn span(&self) -> Option<Span> {
        let first = self.selectors.first()?;
        let last = self.selectors.last()?;
        Some(Span {
            start: first.start,
            end: last.end,
        })
    }
}

/// A selector: its parts, left to right.
pub(crate) struct Selector {
    pub start: usize,
    pub end: usize,
    pub parts: Vec<Part>,
}

/// One part of a selector. Only the parts the readers inspect carry names; combinators carry
/// nothing, and `Place` stands for a class, id, nesting or percentage selector, which the readers
/// only ever slice by span.
pub(crate) enum Part {
    Type {
        span: Span,
        name: String,
    },
    PseudoClass {
        span: Span,
        name: String,
        functional: bool,
    },
    PseudoElement {
        span: Span,
    },
    Attribute {
        span: Span,
        name: String,
        matcher: Option<String>,
        value: AttributeValue,
    },
    Place(Span),
    /// A combinator: `None` for the descendant combinator whitespace writes.
    Combinator(Option<Span>),
}

pub(crate) enum AttributeValue {
    None,
    String(String),
    Identifier(String),
}

impl Part {
    pub(crate) fn span(&self) -> Option<Span> {
        match self {
            Part::Type { span, .. }
            | Part::PseudoClass { span, .. }
            | Part::PseudoElement { span, .. }
            | Part::Attribute { span, .. }
            | Part::Place(span) => Some(*span),
            Part::Combinator(span) => *span,
        }
    }

    pub(crate) fn is_combinator(&self) -> bool {
        matches!(self, Part::Combinator(_))
    }
}

/// A rule prelude: the selector list when it parsed, the raw text otherwise.
pub(crate) enum Prelude {
    Selectors(SelectorList),
    Raw(Span),
}

impl Prelude {
    pub(crate) fn span(&self) -> Option<Span> {
        match self {
            Prelude::Selectors(list) => list.span(),
            Prelude::Raw(span) => Some(*span),
        }
    }
}

/// A declaration: its whole span, its property as written, and its value's span.
pub(crate) struct Declaration {
    pub start: usize,
    pub end: usize,
    pub property: String,
    pub value: Span,
}

pub(crate) struct Block {
    pub start: usize,
    pub end: usize,
    pub children: Vec<Child>,
}

pub(crate) enum Child {
    Declaration(Declaration),
    Rule(Rule),
    AtRule(AtRule),
    Raw,
}

pub(crate) struct Rule {
    pub start: usize,
    pub end: usize,
    pub prelude: Prelude,
    pub block: Block,
}

pub(crate) struct AtRule {
    pub start: usize,
    pub end: usize,
    pub name: String,
    pub prelude: Option<Span>,
    pub block: Option<Block>,
}

/// A parsed source: its code units, tokens and block-pair table.
pub(crate) struct Parser<'a> {
    pub at: &'a [u16],
    pub tokens: Vec<Token>,
    /// For an opener: its closer (or the token count when unterminated). For a closer: its
    /// opener, or `usize::MAX` when it closes nothing.
    pub pair: Vec<usize>,
}

fn is_opener(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Function | Kind::LParen | Kind::LBracket | Kind::LBrace
    )
}

fn is_closer(kind: Kind) -> bool {
    matches!(kind, Kind::RParen | Kind::RBracket | Kind::RBrace)
}

fn expected(kind: Kind) -> Option<Kind> {
    match kind {
        Kind::Function | Kind::LParen => Some(Kind::RParen),
        Kind::LBracket => Some(Kind::RBracket),
        Kind::LBrace => Some(Kind::RBrace),
        _ => None,
    }
}

impl<'a> Parser<'a> {
    pub(crate) fn new(at: &'a [u16]) -> Self {
        let tokens = tokenize(at);
        let mut pair = vec![usize::MAX; tokens.len()];
        let mut stack: Vec<(usize, Kind)> = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if let Some(close) = expected(token.kind) {
                stack.push((index, close));
            } else if is_closer(token.kind)
                && let Some(&(open, close)) = stack.last()
                && close == token.kind
            {
                pair[open] = index;
                pair[index] = open;
                stack.pop();
            }
        }
        for (open, _) in stack {
            pair[open] = tokens.len();
        }
        Parser { at, tokens, pair }
    }

    pub(crate) fn len(&self) -> usize {
        self.tokens.len()
    }

    pub(crate) fn kind(&self, index: usize) -> Option<Kind> {
        self.tokens.get(index).map(|token| token.kind)
    }

    pub(crate) fn start(&self, index: usize) -> usize {
        self.tokens
            .get(index)
            .map_or(self.at.len(), |token| token.start)
    }

    pub(crate) fn end(&self, index: usize) -> usize {
        self.tokens
            .get(index)
            .map_or(self.at.len(), |token| token.end)
    }

    pub(crate) fn text(&self, span: Span) -> String {
        text(&self.at[span.start.min(self.at.len())..span.end.min(self.at.len())])
    }

    pub(crate) fn slice(&self, start: usize, end: usize) -> String {
        text(&self.at[start.min(self.at.len())..end.min(self.at.len())])
    }

    /// The next token index at or after `index` that is neither whitespace nor a comment.
    pub(crate) fn skip_sc(&self, mut index: usize) -> usize {
        while matches!(self.kind(index), Some(Kind::Whitespace | Kind::Comment)) {
            index += 1;
        }
        index
    }

    /// `lookupTypeNonSC(offset)`: the kind of the `offset`-th non-whitespace, non-comment token.
    pub(crate) fn lookup_non_sc(&self, index: usize, offset: usize) -> Option<Kind> {
        let mut seen = 0;
        let mut index = index;
        while let Some(kind) = self.kind(index) {
            if !matches!(kind, Kind::Whitespace | Kind::Comment) {
                if seen == offset {
                    return Some(kind);
                }
                seen += 1;
            }
            index += 1;
        }
        None
    }

    /// `skipUntilBalanced`: a raw span from `start` to the first stop code unit at balance zero
    /// (or the balance edge of the block `start` sits in), with css-tree's trailing-whitespace
    /// rule.
    pub(crate) fn raw_until(
        &self,
        start: usize,
        stops: &[u16],
        include: bool,
        exclude_ws: bool,
    ) -> (Span, usize) {
        let mut index = start;
        let mut stop = None;
        while index < self.tokens.len() {
            let token = self.tokens[index];
            if is_closer(token.kind) && self.pair[index] != usize::MAX && self.pair[index] < start {
                break;
            }
            let first = self.at[token.start];
            if stops.contains(&first) {
                stop = Some(index);
                break;
            }
            if is_opener(token.kind) {
                let close = self.pair[index];
                index = if close >= self.tokens.len() {
                    self.tokens.len()
                } else {
                    close + 1
                };
                continue;
            }
            index += 1;
        }
        let (end_index, next) = match stop {
            Some(found) if include => (found + 1, found + 1),
            Some(found) => (found, found),
            None => (index, index),
        };
        let mut end = self.start(end_index);
        if exclude_ws
            && end_index > start
            && matches!(self.kind(end_index - 1), Some(Kind::Whitespace))
        {
            end = self.start(end_index - 1);
        }
        (
            Span {
                start: self.start(start),
                end,
            },
            next,
        )
    }

    /// `StyleSheet.parse`.
    pub(crate) fn style_sheet(&self) -> Vec<Child> {
        let mut children = Vec::new();
        let mut index = 0;
        while index < self.tokens.len() {
            index = self.skip_sc(index);
            if index >= self.tokens.len() {
                break;
            }
            if self.kind(index) == Some(Kind::AtKeyword) {
                match self.at_rule(index, false) {
                    Ok((rule, next)) => {
                        children.push(Child::AtRule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[], false, false);
                        children.push(Child::Raw);
                        index = next;
                    }
                }
            } else {
                match self.rule(index) {
                    Ok((rule, next)) => {
                        children.push(Child::Rule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[], false, false);
                        children.push(Child::Raw);
                        index = next;
                    }
                }
            }
        }
        children
    }

    /// `Rule.parse`: the prelude all the way to `{`, or Raw to `{` when it does not parse.
    fn rule(&self, start: usize) -> Result<(Rule, usize), ()> {
        let (prelude, next) = match self.selector_list(start) {
            Ok((list, next)) if self.kind(next) == Some(Kind::LBrace) => {
                (Prelude::Selectors(list), next)
            }
            _ => {
                let (span, next) = self.raw_until(start, &[0x007b], false, true);
                (Prelude::Raw(span), next)
            }
        };
        let (block, after) = self.block(next, true)?;
        Ok((
            Rule {
                start: self.start(start),
                end: self.start(after),
                prelude,
                block,
            },
            after,
        ))
    }

    /// `Atrule.parse`.
    fn at_rule(&self, start: usize, nested: bool) -> Result<(AtRule, usize), ()> {
        if self.kind(start) != Some(Kind::AtKeyword) {
            return Err(());
        }
        let name = self.slice(self.start(start) + 1, self.end(start));
        let lower = name.to_lowercase();
        let mut index = self.skip_sc(start + 1);
        let mut prelude = None;
        if index < self.tokens.len()
            && !matches!(self.kind(index), Some(Kind::LBrace | Kind::Semicolon))
        {
            let (span, next) = self.raw_until(index, &[0x007b, 0x003b], false, true);
            prelude = Some(span);
            index = self.skip_sc(next);
        }
        let mut block = None;
        match self.kind(index) {
            Some(Kind::Semicolon) => index += 1,
            Some(Kind::LBrace) => {
                let declarative = match lower.as_str() {
                    "media" | "supports" | "container" => nested,
                    "scope" | "starting-style" => nested,
                    "layer" => false,
                    "font-face" | "page" | "nest" => true,
                    _ => self.is_declaration_block_at_rule(index),
                };
                let (parsed, next) = self.block(index, declarative)?;
                block = Some(parsed);
                index = next;
            }
            _ => {}
        }
        Ok((
            AtRule {
                start: self.start(start),
                end: self.start(index),
                name,
                prelude,
                block,
            },
            index,
        ))
    }

    /// `isDeclarationBlockAtrule`: a block whose first structural token is `}` (or the block
    /// runs out) holds declarations; one that starts with `{` or an at-keyword holds rules.
    fn is_declaration_block_at_rule(&self, open: usize) -> bool {
        let mut index = self.skip_sc(open + 1);
        while let Some(kind) = self.kind(index) {
            match kind {
                Kind::RBrace => return true,
                Kind::LBrace | Kind::AtKeyword => return false,
                _ => index += 1,
            }
        }
        false
    }

    /// `Block.parse` with css-tree's two consumers.
    fn block(&self, open: usize, declaration_block: bool) -> Result<(Block, usize), ()> {
        if self.kind(open) != Some(Kind::LBrace) {
            return Err(());
        }
        let mut index = open + 1;
        let mut children = Vec::new();
        loop {
            if index >= self.tokens.len() {
                break;
            }
            match self.kind(index) {
                Some(Kind::RBrace) => {
                    index += 1;
                    break;
                }
                Some(Kind::Whitespace | Kind::Comment) => index += 1,
                Some(Kind::AtKeyword) => match self.at_rule(index, declaration_block) {
                    Ok((rule, next)) => {
                        children.push(Child::AtRule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[], false, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
                Some(Kind::Delim(0x0026)) if !declaration_block => match self.rule(index) {
                    Ok((rule, next)) => {
                        children.push(Child::Rule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[], false, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
                _ if declaration_block => {
                    if self.kind(index) == Some(Kind::Semicolon) {
                        let (_, next) = self.raw_until(index, &[0x003b], true, true);
                        children.push(Child::Raw);
                        index = next;
                        continue;
                    }
                    match self.declaration(index) {
                        Ok((declaration, next)) => {
                            children.push(Child::Declaration(declaration));
                            index = if self.kind(next) == Some(Kind::Semicolon) {
                                next + 1
                            } else {
                                next
                            };
                        }
                        Err(()) => {
                            let (_, next) = self.raw_until(index, &[0x003b], true, true);
                            children.push(Child::Raw);
                            index = next;
                        }
                    }
                }
                _ => match self.rule(index) {
                    Ok((rule, next)) => {
                        children.push(Child::Rule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[], false, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
            }
        }
        Ok((
            Block {
                start: self.start(open),
                end: self.start(index),
                children,
            },
            index,
        ))
    }

    /// `Declaration.parse`; only custom properties need its value read exactly.
    fn declaration(&self, start: usize) -> Result<(Declaration, usize), ()> {
        let mut index = start;
        match self.kind(index) {
            Some(Kind::Delim(0x002a | 0x0024 | 0x002b | 0x0023 | 0x0026)) => {
                index += 1;
            }
            Some(Kind::Delim(0x002f)) => {
                index += 1;
                if self.kind(index) == Some(Kind::Delim(0x002f)) {
                    index += 1;
                }
            }
            _ => {}
        }
        match self.kind(index) {
            Some(Kind::Hash | Kind::Ident) => index += 1,
            _ => return Err(()),
        }
        let property = self.slice(self.start(start), self.end(index - 1));
        let custom = property.starts_with("--");
        index = self.skip_sc(index);
        if self.kind(index) != Some(Kind::Colon) {
            return Err(());
        }
        index += 1;
        if !custom {
            index = self.skip_sc(index);
        }
        let (value, next) = self.raw_until(index, &[0x0021, 0x003b], false, !custom);
        index = next;
        if self.kind(index) == Some(Kind::Delim(0x0021)) {
            index = self.important(index)?;
            index = self.skip_sc(index);
        }
        match self.kind(index) {
            Some(Kind::Semicolon) | None => {}
            Some(Kind::RBrace | Kind::RBracket | Kind::RParen)
                if self.pair[index] != usize::MAX && self.pair[index] < start => {}
            Some(_) => return Err(()),
        }
        Ok((
            Declaration {
                start: self.start(start),
                end: self.start(index),
                property,
                value,
            },
            index,
        ))
    }

    /// `!` `ws*` `important`.
    fn important(&self, bang: usize) -> Result<usize, ()> {
        let mut index = self.skip_sc(bang + 1);
        if self.kind(index) != Some(Kind::Ident) {
            return Err(());
        }
        index += 1;
        Ok(index)
    }

    /// A declaration list read the way `parse(..., { context: 'declarationList' })` reads it.
    pub(crate) fn declaration_list(&self, from: usize, to: usize) -> Vec<Child> {
        self.declaration_range(from, to)
    }

    fn declaration_range(&self, from: usize, to: usize) -> Vec<Child> {
        let mut children = Vec::new();
        let mut index = from;
        while index < to {
            match self.kind(index) {
                Some(Kind::Whitespace | Kind::Comment | Kind::Semicolon) => index += 1,
                Some(Kind::AtKeyword) => match self.at_rule(index, true) {
                    Ok((rule, next)) => {
                        children.push(Child::AtRule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[0x003b], true, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
                Some(Kind::Delim(0x0026)) => match self.rule(index) {
                    Ok((rule, next)) => {
                        children.push(Child::Rule(rule));
                        index = next;
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[0x003b], true, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
                _ => match self.declaration(index) {
                    Ok((declaration, next)) => {
                        children.push(Child::Declaration(declaration));
                        index = if self.kind(next) == Some(Kind::Semicolon) {
                            next + 1
                        } else {
                            next
                        };
                    }
                    Err(()) => {
                        let (_, next) = self.raw_until(index, &[0x003b], true, true);
                        children.push(Child::Raw);
                        index = next;
                    }
                },
            }
        }
        children
    }

    // --- selectors ---------------------------------------------------------------------------

    fn selector_list(&self, start: usize) -> Result<(SelectorList, usize), ()> {
        let mut index = start;
        let mut selectors = Vec::new();
        loop {
            let (selector, next) = self.selector(index)?;
            selectors.push(selector);
            index = next;
            if self.kind(index) == Some(Kind::Comma) {
                index += 1;
                continue;
            }
            break;
        }
        Ok((SelectorList { selectors }, index))
    }

    fn selector(&self, start: usize) -> Result<(Selector, usize), ()> {
        let mut parts = Vec::new();
        let mut index = start;
        let mut space = false;
        loop {
            match self.kind(index) {
                Some(Kind::Comment) => {
                    index += 1;
                    continue;
                }
                Some(Kind::Whitespace) => {
                    space = true;
                    index += 1;
                    continue;
                }
                _ => {}
            }
            let Some((part, next)) = self.simple_selector(index)? else {
                break;
            };
            if space
                && !parts.is_empty()
                && !part.is_combinator()
                && !parts.last().is_some_and(Part::is_combinator)
            {
                parts.push(Part::Combinator(None));
            }
            space = false;
            parts.push(part);
            index = next;
        }
        let start = parts.iter().find_map(Part::span).ok_or(())?.start;
        let end = parts.iter().rev().find_map(Part::span).ok_or(())?.end;
        Ok((Selector { start, end, parts }, index))
    }

    fn simple_selector(&self, index: usize) -> Result<Option<(Part, usize)>, ()> {
        let kind = self.kind(index).ok_or(())?;
        let span = Span {
            start: self.start(index),
            end: self.end(index),
        };
        match kind {
            Kind::LBracket => self.attribute_selector(index).map(Some),
            Kind::Hash => Ok(Some((Part::Place(span), index + 1))),
            Kind::Colon => {
                let double = self.kind(index + 1) == Some(Kind::Colon);
                let name_index = if double { index + 2 } else { index + 1 };
                match self.kind(name_index) {
                    Some(Kind::Ident) => {
                        let name = self.slice(self.start(name_index), self.end(name_index));
                        let span = Span {
                            start: self.start(index),
                            end: self.end(name_index),
                        };
                        let part = if double {
                            Part::PseudoElement { span }
                        } else {
                            Part::PseudoClass {
                                span,
                                name,
                                functional: false,
                            }
                        };
                        Ok(Some((part, name_index + 1)))
                    }
                    Some(Kind::Function) => {
                        let name = self.slice(self.start(name_index), self.end(name_index) - 1);
                        let close = self.function_close(name_index)?;
                        let span = Span {
                            start: self.start(index),
                            end: self.end(close),
                        };
                        let part = if double {
                            Part::PseudoElement { span }
                        } else {
                            Part::PseudoClass {
                                span,
                                name,
                                functional: true,
                            }
                        };
                        Ok(Some((part, close + 1)))
                    }
                    _ => Err(()),
                }
            }
            Kind::Ident => self.type_selector(index).map(Some),
            Kind::Number | Kind::Percentage => Ok(Some((Part::Place(span), index + 1))),
            Kind::Delim(unit) => match unit {
                0x002b | 0x003e | 0x007e => Ok(Some((
                    Part::Combinator(Some(Span {
                        start: self.start(index),
                        end: self.end(index),
                    })),
                    index + 1,
                ))),
                0x002f => {
                    // css-tree's Combinator: `/deep/` only; a lone `/` is a parse error, which
                    // makes the whole rule prelude Raw and the rule find no mode.
                    match self.kind(index + 1) {
                        Some(Kind::Ident)
                            if self
                                .slice(self.start(index + 1), self.end(index + 1))
                                .eq_ignore_ascii_case("deep") => {}
                        _ => return Err(()),
                    }
                    if self.kind(index + 2) != Some(Kind::Delim(0x002f)) {
                        return Err(());
                    }
                    Ok(Some((
                        Part::Combinator(Some(Span {
                            start: self.start(index),
                            end: self.end(index + 2),
                        })),
                        index + 3,
                    )))
                }
                0x002e => {
                    if self.kind(index + 1) != Some(Kind::Ident) {
                        return Err(());
                    }
                    Ok(Some((
                        Part::Place(Span {
                            start: self.start(index),
                            end: self.end(index + 1),
                        }),
                        index + 2,
                    )))
                }
                0x002a | 0x007c => self.type_selector(index).map(Some),
                0x0026 => Ok(Some((Part::Place(span), index + 1))),
                _ => Ok(None),
            },
            Kind::Dimension => Ok(None),
            _ => Ok(None),
        }
    }

    /// The index of the `)` closing the function token at `open`, or an error.
    fn function_close(&self, open: usize) -> Result<usize, ()> {
        let close = self.pair.get(open).copied().unwrap_or(usize::MAX);
        if close == usize::MAX
            || close >= self.tokens.len()
            || self.kind(close) != Some(Kind::RParen)
        {
            return Err(());
        }
        Ok(close)
    }

    fn eat_identifier_or_asterisk(&self, index: usize) -> Result<(), ()> {
        match self.kind(index) {
            Some(Kind::Ident) | Some(Kind::Delim(0x002a)) => Ok(()),
            Some(_) => Err(()),
            None => Err(()),
        }
    }

    fn type_selector(&self, start: usize) -> Result<(Part, usize), ()> {
        let mut index = start;
        if self.kind(index) == Some(Kind::Delim(0x007c)) {
            self.eat_identifier_or_asterisk(index + 1)?;
            index += 2;
        } else {
            self.eat_identifier_or_asterisk(index)?;
            index += 1;
            if self.kind(index) == Some(Kind::Delim(0x007c)) {
                self.eat_identifier_or_asterisk(index + 1)?;
                index += 2;
            }
        }
        let span = Span {
            start: self.start(start),
            end: self.end(index - 1),
        };
        Ok((
            Part::Type {
                span,
                name: self.text(span),
            },
            index,
        ))
    }

    fn attribute_selector(&self, start: usize) -> Result<(Part, usize), ()> {
        let mut index = start + 1;
        index = self.skip_sc(index);
        let name_start = self.start(index);
        let mut name_end = name_start;
        let mut expects_ident = false;
        if self.kind(index) == Some(Kind::Delim(0x002a)) {
            expects_ident = true;
            index += 1;
        } else if self.kind(index) != Some(Kind::Delim(0x007c)) {
            if self.kind(index) != Some(Kind::Ident) {
                return Err(());
            }
            name_end = self.end(index);
            index += 1;
        }
        if self.kind(index) == Some(Kind::Delim(0x007c)) {
            let equals = self.kind(index + 1) == Some(Kind::Delim(0x003d));
            if !equals {
                index += 1;
                if self.kind(index) != Some(Kind::Ident) {
                    return Err(());
                }
                name_end = self.end(index);
                index += 1;
            } else if expects_ident {
                return Err(());
            }
        } else if expects_ident {
            return Err(());
        }
        let name = self.slice(name_start, name_end);
        index = self.skip_sc(index);
        let mut matcher = None;
        let mut value = AttributeValue::None;
        if self.kind(index) != Some(Kind::RBracket) {
            if self.kind(index) != Some(Kind::Ident) {
                let (operator, next) = self.attribute_operator(index)?;
                matcher = Some(operator);
                index = self.skip_sc(next);
                value = match self.kind(index) {
                    Some(Kind::Str) => {
                        let decoded = decode_string(&self.at[self.start(index)..self.end(index)]);
                        index += 1;
                        AttributeValue::String(decoded)
                    }
                    Some(Kind::Ident) => {
                        let name = self.slice(self.start(index), self.end(index));
                        index += 1;
                        AttributeValue::Identifier(name)
                    }
                    _ => return Err(()),
                };
                index = self.skip_sc(index);
            }
            if self.kind(index) == Some(Kind::Ident) {
                index += 1;
                index = self.skip_sc(index);
            }
        }
        if self.kind(index) != Some(Kind::RBracket) {
            return Err(());
        }
        let span = Span {
            start: self.start(start),
            end: self.end(index),
        };
        Ok((
            Part::Attribute {
                span,
                name,
                matcher,
                value,
            },
            index + 1,
        ))
    }

    fn attribute_operator(&self, index: usize) -> Result<(String, usize), ()> {
        let unit = match self.kind(index) {
            Some(Kind::Delim(unit)) => unit,
            _ => return Err(()),
        };
        if !matches!(unit, 0x003d | 0x007e | 0x005e | 0x0024 | 0x002a | 0x007c) {
            return Err(());
        }
        let start = self.start(index);
        if unit == 0x003d {
            return Ok(("=".into(), index + 1));
        }
        if self.kind(index + 1) != Some(Kind::Delim(0x003d)) {
            return Err(());
        }
        Ok((self.slice(start, self.end(index + 1)), index + 2))
    }
}

/// css-tree's `Dimension` split: the number part ends where `consumeNumber` stops.
pub(crate) fn dimension_parts(token: &[u16]) -> (&[u16], &[u16]) {
    let split = consume_number(token, 0);
    token.split_at(split.min(token.len()))
}
