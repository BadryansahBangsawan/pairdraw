//! The value editor (`TokenValueEditor.vue`) and the CSS expression field (`TokenCSSExpression.vue`):
//! reading and writing their source, their pills, and what they offer to complete.

use app_design_extras::tokens::css_expression::css_expression_preview;
use app_design_extras::tokens::model::{
    css_reference_candidates, formula_candidates, parse_token_value_text, reference_pill_name,
    token_number_to_css, token_value_text,
};
use core_design_tokens_css::names::variable_unit;
use dom_css_tokens::expression::{css_expression_problem, unit_property};
use dom_css_tokens::{ValueTokenKind, token_property, value_tokens};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::formula::tokens::{TokenKind, tokens};
use scene_graph::scene::variables::{Literal, VarType, VarValue, Variable};
use scene_graph::types::JsString;
use slint::{Model as _, ModelRc, SharedString, VecModel};

use super::css_eval::{Viewport, computed, supported};
use super::model::color_hex;
use super::{Caret, Completion, Draft, Shell, VarsPiece, js_str, line_model, s_of, t, t_with};
use crate::{Vars, VarsLine};
use slint::ComponentHandle as _;

/// Characters, counting each pill by its name, a formula fits on one line before it breaks.
const FORMULA_LINE_WIDTH: f64 = 36.0;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// A value written as it is: not a variable and not a formula.
pub(super) fn is_literal(value: Option<&VarValue>) -> bool {
    value.is_some_and(|value| value.as_literal().is_some())
}

/// A value read from the field: what is stored, and what it gives in the mode.
pub(super) struct Edit {
    pub value: VarValue,
    pub resolved: Literal,
}

impl Edit {
    pub fn is_literal(&self) -> bool {
        is_literal(Some(&self.value))
    }
}

/// The value as the field shows it (`tokenEditorText`).
pub(super) fn editor_text(graph: &Graph, variable: &Variable, mode: &str) -> String {
    let value = variable.values_by_mode.get(mode);
    let plain = matches!(
        value,
        None | Some(VarValue::Undefined | VarValue::Num(_) | VarValue::Bool(_))
    );
    if plain && variable.type_ != VarType::String {
        return token_value_text(variable, value);
    }
    let display = |id: &JsString| {
        let name = graph
            .vars()
            .variables()
            .get(id)
            .map_or_else(|| s_of(id), |variable| s_of(&variable.name));
        units(&reference_pill_name(&name))
    };
    graph
        .format_variable_formula(
            value.unwrap_or(&VarValue::Undefined),
            Some(FORMULA_LINE_WIDTH),
            Some(&display),
        )
        .map(|source| text(&source))
        .unwrap_or_default()
}

/// Reads the field (`parseTokenEditorText`): a plain number is in the token's unit, anything else
/// is a formula.
pub(super) fn parse(
    graph: &Graph,
    variable: &Variable,
    mode: &str,
    source: &str,
) -> Result<Edit, String> {
    let source = source.trim();
    if variable.type_ == VarType::Float
        && let Some(value) = parse_token_value_text(variable, source)
    {
        return Ok(Edit {
            resolved: value.clone(),
            value,
        });
    }
    graph
        .parse_variable_formula(&variable.id, &js_str(mode), &units(source))
        .map(|(value, resolved)| Edit {
            value,
            resolved: VarValue::from_literal(resolved),
        })
        .map_err(|error| {
            error
                .strip_prefix("VariableFormulaError: ")
                .unwrap_or(&error)
                .to_owned()
        })
}

/// A resolved value as the list shows it.
pub(super) fn result_text(variable: &Variable, value: Option<&Literal>) -> String {
    match value {
        Some(VarValue::Num(number)) => token_number_to_css(*number, &variable_unit(variable)),
        Some(VarValue::Bool(on)) => on.to_string(),
        Some(VarValue::Str(text)) => {
            serde_json::to_string(&s_of(text)).unwrap_or_else(|_| s_of(text))
        }
        Some(VarValue::Color(color)) => color_hex(color),
        _ => "—".to_owned(),
    }
}

/// A variable's value in this mode, beside its name in the pickers.
pub(super) fn value_in_mode(
    graph: &Graph,
    variable: &Variable,
    mode: &str,
    candidate: &serde_json::Value,
) -> String {
    let id = js_str(candidate["id"].as_str().unwrap_or_default());
    let reference = graph.variable_formula_reference(&id);
    match graph.parse_variable_formula(&variable.id, &js_str(mode), &reference) {
        Ok((_, resolved)) => result_text(variable, Some(&VarValue::from_literal(resolved))),
        Err(_) => candidate["text"].as_str().unwrap_or("—").to_owned(),
    }
}

fn piece(text: &str, pill: bool, tooltip: String) -> VarsPiece {
    VarsPiece {
        text: text.into(),
        pill,
        tooltip: tooltip.into(),
        tone: SharedString::default(),
    }
}

/// A stretch of source text and how code colours it (`src/theme/code`).
type Tone = (usize, usize, &'static str);

/// Source text cut at its line breaks, with its references as pills.
fn lines(source: &[u16], pills: &[(usize, usize, VarsPiece)], tones: &[Tone]) -> Vec<VarsLine> {
    let mut lines: Vec<Vec<VarsPiece>> = vec![Vec::new()];
    let toned = |units: &[u16], tone: &str, lines: &mut Vec<Vec<VarsPiece>>| {
        for (index, run) in text(units).split('\n').enumerate() {
            if index > 0 {
                lines.push(Vec::new());
            }
            if !run.is_empty()
                && let Some(line) = lines.last_mut()
            {
                line.push(VarsPiece {
                    tone: tone.into(),
                    ..piece(run, false, String::new())
                });
            }
        }
    };
    let plain = |from: usize, to: usize, lines: &mut Vec<Vec<VarsPiece>>| {
        let mut at = from;
        for (start, end, tone) in tones {
            if *start < at || *end > to {
                continue;
            }
            toned(&source[at..*start], "", lines);
            toned(&source[*start..*end], tone, lines);
            at = *end;
        }
        toned(&source[at..to], "", lines);
    };
    let mut start = 0;
    for (from, to, pill) in pills {
        plain(start, *from, &mut lines);
        if let Some(line) = lines.last_mut() {
            line.push(pill.clone());
        }
        start = *to;
    }
    plain(start, source.len(), &mut lines);
    lines.into_iter().map(line_model).collect()
}

/// A formula with its variables as pills, each named as its group row names it.
pub(super) fn formula_pieces(
    graph: &Graph,
    variable: &Variable,
    mode: &str,
    source: &str,
) -> Vec<VarsLine> {
    let source = units(source);
    let mut pills = Vec::new();
    for token in tokens(&source) {
        if token.kind != TokenKind::Reference || token.text.last() != Some(&u16::from(b'}')) {
            continue;
        }
        let Ok((VarValue::Alias(id), resolved)) =
            graph.parse_variable_formula(&variable.id, &js_str(mode), &token.text)
        else {
            // Incomplete or invalid references stay editable source text.
            let Some(found) = graph
                .live_variables()
                .into_iter()
                .find(|id| graph.variable_formula_reference(id) == token.text)
            else {
                continue;
            };
            pills.push((token.from, token.to, pill_of(graph, &found, "—")));
            continue;
        };
        let value = result_text(variable, Some(&VarValue::from_literal(resolved)));
        pills.push((token.from, token.to, pill_of(graph, &id, &value)));
    }
    let tones: Vec<Tone> = tokens(&source)
        .iter()
        .filter_map(|token| {
            let tone = match token.kind {
                TokenKind::Number | TokenKind::Color | TokenKind::Bool => "number",
                TokenKind::String => "string",
                TokenKind::Keyword => "keyword",
                TokenKind::Function => "tag",
                TokenKind::Operator | TokenKind::Comma | TokenKind::Paren => "muted",
                _ => return None,
            };
            Some((token.from, token.to, tone))
        })
        .collect();
    lines(&source, &pills, &tones)
}

fn pill_of(graph: &Graph, id: &JsString, value: &str) -> VarsPiece {
    let Some(variable) = graph.vars().variables().get(id) else {
        return piece(&s_of(id), true, String::new());
    };
    let name = s_of(&variable.name);
    let collection = graph
        .vars()
        .collections()
        .get(&variable.collection_id)
        .map(|collection| s_of(&collection.name))
        .unwrap_or_default();
    piece(
        &reference_pill_name(&name),
        true,
        format!("{collection} · {name} · {value}"),
    )
}

/// A CSS value with the custom properties it names as pills; `var()` around them stays visible.
pub(super) fn css_pieces(candidates: &[serde_json::Value], source: &str) -> Vec<VarsLine> {
    let mut pills = Vec::new();
    for token in value_tokens(source) {
        if token.kind != ValueTokenKind::Reference {
            continue;
        }
        let Some(property) = token_property(&token) else {
            continue;
        };
        let Some(candidate) = candidates
            .iter()
            .find(|c| c["cssName"].as_str() == property.strip_prefix("--"))
        else {
            continue;
        };
        let Some(offset) = token.text.find(&property) else {
            continue;
        };
        let from = token.from + units(&token.text[..offset]).len();
        let tooltip = format!(
            "{} · {} · {}",
            candidate["collection"].as_str().unwrap_or_default(),
            candidate["name"].as_str().unwrap_or_default(),
            candidate["text"].as_str().unwrap_or_default()
        );
        pills.push((
            from,
            from + units(&property).len(),
            piece(&property, true, tooltip),
        ));
    }
    lines(&units(source), &pills, &css_tones(source, 0))
}

/// How the parts of a CSS value are coloured, `offset` units into the source.
fn css_tones(source: &str, offset: usize) -> Vec<Tone> {
    let mut tones = Vec::new();
    for token in value_tokens(source) {
        let (from, to) = (token.from + offset, token.to + offset);
        match token.kind {
            ValueTokenKind::Number => {
                // The unit reads as a keyword beside its number.
                let digits = token
                    .text
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%')
                    .len();
                tones.push((from, from + digits, "number"));
                tones.push((from + digits, to, "keyword"));
            }
            ValueTokenKind::Reference => {
                if token.text.starts_with("var") {
                    tones.push((from, from + 3, "keyword"));
                    tones.push((from + 3, from + 4, "muted"));
                    tones.push((to - 1, to, "muted"));
                }
            }
            ValueTokenKind::Function => tones.push((from, to, "keyword")),
            ValueTokenKind::String => tones.push((from, to, "string")),
            ValueTokenKind::Paren | ValueTokenKind::Operator | ValueTokenKind::Separator => {
                tones.push((from, to, "muted"));
            }
            _ => {}
        }
    }
    tones
}

/// The stylesheet as the code editor colours it, line by line.
pub(super) fn stylesheet_lines(css: &str) -> Vec<VarsLine> {
    let mut out = Vec::new();
    for line in css.lines() {
        let source = units(line);
        let mut tones: Vec<Tone> = Vec::new();
        let declaration = line
            .find(": ")
            .filter(|_| line.trim_start().starts_with("--") || line.ends_with(';'));
        if line.trim_start().starts_with("/*") {
            tones.push((0, source.len(), "comment"));
        } else if let Some(at) = declaration {
            let start = units(&line[..at]).len();
            tones.push((start, start + 1, "muted"));
            let value = line[at + 2..].trim_end_matches(';');
            tones.extend(css_tones(value, start + 2));
            if line.ends_with(';') {
                tones.push((source.len() - 1, source.len(), "muted"));
            }
        } else {
            // A selector or an at-rule: its words, strings and signs.
            let mut at = 0;
            while at < source.len() {
                let unit = source[at];
                let is_word = |unit: u16| {
                    char::from_u32(u32::from(unit))
                        .is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '@')
                };
                let start = at;
                at += 1;
                if unit == u16::from(b'"') {
                    while at < source.len() && source[at - 1] != unit || at == start + 1 {
                        at += 1;
                    }
                    tones.push((start, at.min(source.len()), "string"));
                } else if is_word(unit) {
                    while at < source.len() && is_word(source[at]) {
                        at += 1;
                    }
                    if unit == u16::from(b'@') {
                        tones.push((start, at, "keyword"));
                    } else if start > 0 && source[start - 1] != u16::from(b'[') {
                        tones.push((start, at, "tag"));
                    }
                } else if unit != u16::from(b' ') {
                    tones.push((start, at, "muted"));
                }
            }
        }
        out.extend(lines(&source, &[], &tones));
    }
    out
}

/// Where a shown line of the stylesheet comes from.
#[derive(Clone, Debug)]
pub(super) struct StylesheetPlace {
    pub line: usize,
    /// For a folded line: how many of its characters show before the box that stands for the
    /// rest, and the line and column that go on after it.
    pub joint: Option<(usize, usize, usize)>,
}

impl StylesheetPlace {
    /// The line and column of the stylesheet at a column of the shown line.
    pub(super) fn source(&self, column: i32) -> (i32, i32) {
        let line = |line: usize| i32::try_from(line).unwrap_or(i32::MAX);
        match self.joint {
            // The box takes two columns.
            Some((before, last, from)) if column > line(before) => {
                (line(last), line(from) + (column - line(before) - 2).max(0))
            }
            _ => (line(self.line), column),
        }
    }
}

/// The stylesheet's lines without the parts folded at the lines in `closed`.
pub(super) fn folded_stylesheet(
    css: &str,
    closed: &[usize],
) -> (Vec<VarsLine>, Vec<StylesheetPlace>) {
    let lines = stylesheet_lines(css);
    let folds = super::super::code::stylesheet_folds(css);
    let (mut shown, mut places) = (Vec::new(), Vec::new());
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let mut line = line.clone();
        let mut place = StylesheetPlace {
            line: at,
            joint: None,
        };
        let fold = folds.get(at).copied().flatten();
        line.fold = i32::from(fold.is_some());
        if let Some((last, column)) = fold.filter(|_| closed.contains(&at))
            && let Some(rest) = lines.get(last)
        {
            let mut pieces: Vec<VarsPiece> = line.pieces.iter().collect();
            let before = pieces.iter().map(|piece| piece.text.chars().count()).sum();
            pieces.push(VarsPiece {
                tone: "folded".into(),
                ..piece("…", false, String::new())
            });
            let mut skip = column;
            for mut piece in rest.pieces.iter() {
                let length = piece.text.chars().count();
                if skip < length {
                    piece.text = piece.text.chars().skip(skip).collect::<String>().into();
                    pieces.push(piece);
                }
                skip = skip.saturating_sub(length);
            }
            line.pieces = ModelRc::new(VecModel::from(pieces));
            line.fold = 2;
            place.joint = Some((before, last, column));
            at = last;
        }
        shown.push(line);
        places.push(place);
        at += 1;
    }
    (shown, places)
}

/// One row of the completion list, and the text it puts in place of `from..to`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CompletionOption {
    pub label: String,
    pub section: String,
    pub detail: String,
    insert: String,
    from: usize,
    to: usize,
}

struct Offer {
    label: String,
    section: String,
    detail: String,
    insert: String,
    function: bool,
}

/// How well `query` matches `label`; lower is better, `None` when a character is missing.
fn fuzzy_rank(label: &str, query: &str) -> Option<usize> {
    let (label, query) = (label.to_lowercase(), query.to_lowercase());
    if label.starts_with(&query) {
        return Some(0);
    }
    if let Some(at) = label.find(&query) {
        let word = label[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        return Some(if word { 1 } else { 2 });
    }
    let mut rest = label.chars();
    query
        .chars()
        .all(|wanted| rest.any(|c| c == wanted))
        .then_some(3)
}

/// The options the typed text matches: those without a section first, then by section.
fn matching(offers: Vec<Offer>, query: &str) -> Vec<Offer> {
    if query.is_empty() {
        return offers;
    }
    let mut ranked: Vec<(usize, Offer)> = offers
        .into_iter()
        .filter_map(|offer| fuzzy_rank(&offer.label, query).map(|rank| (rank, offer)))
        .collect();
    ranked.sort_by(|(a, left), (b, right)| {
        left.section
            .cmp(&right.section)
            .then(a.cmp(b))
            .then(left.label.cmp(&right.label))
    });
    ranked.into_iter().map(|(_, offer)| offer).collect()
}

/// What a formula can take at the caret: variables and functions wherever an operand goes, only
/// variables inside braces.
fn complete_formula(source: &[u16], at: usize, offers: Vec<Offer>) -> Vec<CompletionOption> {
    let all = tokens(source);
    let Some((from, braced)) = formula_range(source, &all, at) else {
        return Vec::new();
    };
    let query = text(&source[from..at]);
    let next = source.get(at).copied();
    let offers: Vec<Offer> = offers
        .into_iter()
        .filter(|offer| !(braced && offer.function))
        .collect();
    matching(offers, query.trim_start())
        .into_iter()
        .map(|offer| CompletionOption {
            // A call whose `(` is already there takes its name alone.
            insert: if offer.function && next == Some(u16::from(b'(')) {
                offer.label.clone()
            } else {
                offer.insert
            },
            label: offer.label,
            section: offer.section,
            detail: offer.detail,
            from: if braced { from - 1 } else { from },
            to: if braced && next == Some(u16::from(b'}')) {
                at + 1
            } else {
                at
            },
        })
        .collect()
}

fn formula_range(
    source: &[u16],
    all: &[scene_graph::scene::variables::formula::tokens::Token],
    at: usize,
) -> Option<(usize, bool)> {
    let index = all.iter().rposition(|token| token.from < at);
    let Some(index) = index else {
        return Some((at, false));
    };
    let last = &all[index];
    // An open reference runs to the line's end while it is typed.
    if last.kind == TokenKind::Reference && !source[last.from..at].contains(&u16::from(b'}')) {
        return Some((last.from + 1, true));
    }
    let slash = |token: &scene_graph::scene::variables::formula::tokens::Token| {
        token.kind == TokenKind::Operator && token.text == [u16::from(b'/')]
    };
    if last.to >= at {
        if last.kind == TokenKind::Function {
            return Some((last.from, false));
        }
        // A path such as `space/ba` reads as names joined by `/`.
        if last.kind == TokenKind::Name || slash(last) {
            let mut first = index;
            while first > 0
                && all[first - 1].to == all[first].from
                && (all[first - 1].kind == TokenKind::Name || slash(&all[first - 1]))
            {
                first -= 1;
            }
            if all[first].kind == TokenKind::Name {
                return Some((all[first].from, false));
            }
        }
    }
    let operand = match last.kind {
        TokenKind::Operator | TokenKind::Comma => true,
        TokenKind::Keyword => last.to < at,
        TokenKind::Paren => last.text == [u16::from(b'(')],
        _ => false,
    };
    operand.then_some((at, false))
}

/// Token names complete as `var(--name)` while a name or `var(` is typed and wherever a value
/// goes, alongside the math functions.
fn complete_css(source: &str, at: usize, offers: Vec<Offer>) -> Vec<CompletionOption> {
    let source_units = units(source);
    let all = value_tokens(source);
    let index = all.iter().rposition(|token| token.from < at);
    let (from, replace, only_variables) = match index.map(|index| (index, &all[index])) {
        None => (at, at, false),
        Some((index, token)) => {
            let ends = token.to >= at;
            let minus = ends && token.kind == ValueTokenKind::Operator && token.text == "-";
            let typed = ends
                && (minus
                    || matches!(
                        token.kind,
                        ValueTokenKind::Property | ValueTokenKind::Keyword
                    ));
            let paren = if token.kind == ValueTokenKind::Property && ends {
                index.checked_sub(1)
            } else {
                Some(index)
            };
            let open_var = paren.and_then(|at_paren| {
                let paren = all.get(at_paren)?;
                let name = all.get(at_paren.checked_sub(1)?)?;
                (paren.text == "("
                    && name.kind == ValueTokenKind::Function
                    && name.to == paren.from
                    && name.text == "var")
                    .then_some(name.from)
            });
            if let Some(start) = open_var {
                (if typed { token.from } else { at }, start, true)
            } else if typed {
                (token.from, token.from, false)
            } else if matches!(
                token.kind,
                ValueTokenKind::Separator | ValueTokenKind::Operator
            ) || token.text == "("
            {
                (at, at, false)
            } else {
                return Vec::new();
            }
        }
    };
    let query = text(&source_units[from..at]);
    let closes = only_variables && source_units.get(at) == Some(&u16::from(b')'));
    let offers: Vec<Offer> = offers
        .into_iter()
        .filter(|offer| !(only_variables && offer.function))
        .collect();
    matching(offers, &query)
        .into_iter()
        .map(|offer| CompletionOption {
            label: offer.label,
            section: offer.section,
            detail: offer.detail,
            insert: offer.insert,
            from: replace,
            to: if closes && !offer.function {
                at + 1
            } else {
                at
            },
        })
        .collect()
}

/// The UTF-16 offset of a byte offset in `text`.
fn unit_offset(text: &str, bytes: i32) -> usize {
    let bytes = usize::try_from(bytes).unwrap_or(0).min(text.len());
    let end = (0..=bytes)
        .rev()
        .find(|at| text.is_char_boundary(*at))
        .unwrap_or(0);
    units(&text[..end]).len()
}

/// The byte offset of a UTF-16 offset in `text`.
fn byte_offset(text: &str, unit: usize) -> usize {
    String::from_utf16_lossy(&units(text)[..unit.min(units(text).len())]).len()
}

impl Shell {
    fn viewport_for_css(&self) -> Viewport {
        let size = self.window().map_or((1280.0, 800.0), |window| {
            let window = window.window();
            let size = window.size().to_logical(window.scale_factor());
            (f64::from(size.width), f64::from(size.height))
        });
        Viewport {
            width: size.0,
            height: size.1,
        }
    }

    /// What an expression comes to, as the value field shows its result.
    pub(super) fn expression_preview(
        &self,
        variable: &Variable,
        candidates: &[serde_json::Value],
        css: &str,
    ) -> String {
        let css = css.trim();
        if css.is_empty() {
            return String::new();
        }
        let unit = variable_unit(variable);
        let viewport = self.viewport_for_css();
        let mut measure = |property: &str, css: &str, variables: &[(String, String)]| {
            computed(property, css, variables, viewport)
        };
        css_expression_preview(css, &unit, &declared(candidates), &mut measure)
            .map(|preview| {
                format!(
                    "{} {}",
                    if preview.approximate { "≈" } else { "=" },
                    token_number_to_css(preview.value, &unit)
                )
            })
            .unwrap_or_default()
    }

    /// Why an expression cannot be saved, once it is committed.
    pub(super) fn expression_problem(&self, id: &str, css: &str) -> Option<String> {
        if css.is_empty() {
            return None;
        }
        let variable = self.variable(id)?;
        let candidates = self
            .read_variables(|app| css_reference_candidates(app.document.graph(), &variable))
            .unwrap_or_default();
        let known: Vec<String> = declared(&candidates).into_iter().map(|(n, _)| n).collect();
        let unit = variable_unit(&variable);
        let judged = unit_property(&unit).map(|property| supported(property, css, &[]));
        let problem = css_expression_problem(css, &unit, &known, judged)?;
        let detail = problem.detail().unwrap_or_default().to_owned();
        Some(match problem.kind() {
            "unclosed" => t("cssExpressionUnclosed"),
            "syntax" => t("cssExpressionSyntax"),
            "negated-reference" => {
                t_with("variables", "cssExpressionNegated", &[("property", detail)])
            }
            "unknown-token" => t_with(
                "variables",
                "cssExpressionUnknownToken",
                &[("name", detail)],
            ),
            _ => t_with("variables", "cssExpressionInvalid", &[("property", detail)]),
        })
    }

    /// Commits a formula field; the reason when it does not read as a value.
    pub(super) fn commit_formula(&mut self, id: &str, mode: &str, source: &str) -> Option<String> {
        let variable = self.variable(id)?;
        let parsed = self.read_variables(|app| {
            let graph = app.document.graph();
            (editor_text(graph, &variable, mode) != source)
                .then(|| parse(graph, &variable, mode, source))
        })?;
        match parsed {
            None => {
                if is_literal(variable.values_by_mode.get(mode)) {
                    self.vars.borrow_mut().writing_formula.remove(mode);
                }
            }
            Some(Err(error)) => return Some(error),
            Some(Ok(edit)) => {
                if edit.is_literal() {
                    self.vars.borrow_mut().writing_formula.remove(mode);
                }
                self.set_variable_value(id, mode, edit.value);
            }
        }
        None
    }

    pub(super) fn formula_caret(&mut self, key: &str, text: &str, caret: i32) {
        let mut st = self.vars.borrow_mut();
        st.caret = (caret >= 0).then(|| Caret {
            key: key.to_owned(),
            at: unit_offset(text, caret),
        });
    }

    pub(super) fn formula_edited(&mut self, key: &str, text: &str, caret: i32) {
        self.variables_field_edited(key, text);
        self.formula_caret(key, text, caret);
        let options = self.completions_for(key, text, unit_offset(text, caret));
        self.vars.borrow_mut().completion = Completion {
            key: key.to_owned(),
            options,
            current: 0,
        };
        self.refresh_token_inspector();
    }

    fn completions_for(&self, key: &str, source: &str, at: usize) -> Vec<CompletionOption> {
        let Some((kind, mode)) = key.split_once(':') else {
            return Vec::new();
        };
        let Some(variable) = self.variable(&self.edited_id()) else {
            return Vec::new();
        };
        let of = |value: &serde_json::Value, key: &str| {
            value[key].as_str().unwrap_or_default().to_owned()
        };
        self.read_variables(|app| {
            let graph = app.document.graph();
            if kind == "expression" {
                let functions = [
                    ("calc", "expression"),
                    ("clamp", "min, preferred, max"),
                    ("min", "a, b, …"),
                    ("max", "a, b, …"),
                ];
                let offers = functions
                    .into_iter()
                    .map(|(label, detail)| Offer {
                        label: label.to_owned(),
                        section: String::new(),
                        detail: detail.to_owned(),
                        insert: format!("{label}("),
                        function: true,
                    })
                    .chain(
                        css_reference_candidates(graph, &variable)
                            .iter()
                            .map(|candidate| {
                                let name = of(candidate, "cssName");
                                Offer {
                                    label: format!("--{name}"),
                                    section: of(candidate, "collection"),
                                    detail: of(candidate, "text"),
                                    insert: format!("var(--{name})"),
                                    function: false,
                                }
                            }),
                    )
                    .collect();
                return complete_css(source, at, offers);
            }
            let functions = [
                ("if", "formulaIf"),
                ("text", "formulaText"),
                ("truthy", "formulaTruthy"),
            ];
            let offers = formula_candidates(graph, &variable)
                .iter()
                .map(|candidate| Offer {
                    label: of(candidate, "name"),
                    section: of(candidate, "collection"),
                    detail: value_in_mode(graph, &variable, mode, candidate),
                    insert: text(&graph.variable_formula_reference(&js_str(&of(candidate, "id")))),
                    function: false,
                })
                .chain(functions.into_iter().map(|(label, detail)| Offer {
                    label: label.to_owned(),
                    section: t("formulaFunctions"),
                    detail: t(detail),
                    insert: format!("{label}("),
                    function: true,
                }))
                .collect();
            complete_formula(&units(source), at, offers)
        })
        .unwrap_or_default()
    }

    /// The keys the completion list takes while it is open.
    pub(super) fn completion_key(&mut self, key: &str, what: &str) -> bool {
        let current = {
            let mut st = self.vars.borrow_mut();
            let list = &mut st.completion;
            if list.key != key || list.options.is_empty() {
                return false;
            }
            let last = list.options.len() - 1;
            match what {
                "up" => list.current = list.current.checked_sub(1).unwrap_or(last),
                "down" => {
                    list.current = if list.current == last {
                        0
                    } else {
                        list.current + 1
                    }
                }
                "close" => list.options.clear(),
                _ => {}
            }
            list.current
        };
        if what == "accept" {
            self.accept_completion(i32::try_from(current).unwrap_or(0));
        } else {
            self.show_completions();
        }
        true
    }

    pub(super) fn accept_completion(&mut self, index: i32) {
        let (key, option) = {
            let st = self.vars.borrow();
            let Some(option) = usize::try_from(index)
                .ok()
                .and_then(|index| st.completion.options.get(index).cloned())
            else {
                return;
            };
            (st.completion.key.clone(), option)
        };
        let source = self.field_source(&key);
        self.write_formula(&key, &source, option.from, option.to, &option.insert);
    }

    /// The text of a formula field: what is typed in it, or the value saved.
    fn field_source(&self, key: &str) -> String {
        if let Some(draft) = self.draft_text(key) {
            return draft;
        }
        let (kind, mode) = key.split_once(':').unwrap_or((key, ""));
        let Some(variable) = self.variable(&self.edited_id()) else {
            return String::new();
        };
        if kind == "expression" {
            return super::model::expression_of(&variable, mode).unwrap_or_default();
        }
        self.read_variables(|app| editor_text(app.document.graph(), &variable, mode))
            .unwrap_or_default()
    }

    /// Puts `insert` in place of `from..to` of a field and leaves the caret after it.
    fn write_formula(&mut self, key: &str, source: &str, from: usize, to: usize, insert: &str) {
        let mut next = units(source);
        let to = to.min(next.len());
        let from = from.min(to);
        next.splice(from..to, units(insert));
        let next = text(&next);
        let at = from + units(insert).len();
        let subject = self.edited_id();
        {
            let mut st = self.vars.borrow_mut();
            st.draft = Some(Draft {
                key: key.to_owned(),
                text: next.clone(),
                subject,
                error: None,
            });
            st.caret = Some(Caret {
                key: key.to_owned(),
                at,
            });
            st.completion = Completion::default();
        }
        self.refresh_token_inspector();
        if let Some(window) = self.window() {
            let vars = window.global::<Vars>();
            vars.set_formula_text(next.as_str().into());
            vars.set_caret(i32::try_from(byte_offset(&next, at)).unwrap_or(0));
            vars.set_caret_key(key.into());
            vars.set_caret_seq(vars.get_caret_seq() + 1);
        }
    }

    /// The dialog's variable picker chose `id` for a value or an expression. A literal is replaced
    /// by the variable; inside a formula, the variable goes at the caret.
    pub(super) fn insert_variable(&mut self, target: &str, id: &str) {
        let (kind, mode) = target.split_once(':').unwrap_or((target, ""));
        let subject = self.edited_id();
        let Some(variable) = self.variable(&subject) else {
            return;
        };
        if kind == "expression" {
            let key = format!("expression:{mode}");
            let Some(name) = self
                .read_variables(|app| {
                    css_reference_candidates(app.document.graph(), &variable)
                        .iter()
                        .find(|c| c["id"].as_str() == Some(id))
                        .and_then(|c| c["cssName"].as_str().map(str::to_owned))
                })
                .flatten()
            else {
                return;
            };
            let source = self.field_source(&key);
            let at = self.caret_of(&key).unwrap_or_else(|| units(&source).len());
            self.write_formula(&key, &source, at, at, &format!("var(--{name})"));
            return;
        }
        let key = format!("formula:{mode}");
        let shows_control = self.shows_control(&variable, mode);
        let source = self.field_source(&key);
        let Some((reference, value, literal)) = self.read_variables(|app| {
            let graph = app.document.graph();
            let reference = text(&graph.variable_formula_reference(&js_str(id)));
            let literal =
                parse(graph, &variable, mode, &source).is_ok_and(|edit| edit.is_literal());
            let value = parse(graph, &variable, mode, &reference);
            (reference, value, literal)
        }) else {
            return;
        };
        if !shows_control
            && self.uses_value_editor(&variable, mode)
            && !literal
            && let Some(at) = self.caret_of(&key)
        {
            self.write_formula(&key, &source, at, at, &reference);
            return;
        }
        match value {
            Ok(edit) => {
                self.vars.borrow_mut().draft = None;
                self.set_variable_value(&subject, mode, edit.value);
                self.reset_variable_fields();
            }
            Err(error) => self.variables_failed(&error),
        }
    }

    /// Detaching keeps what the value comes to in the mode, so nothing on the canvas changes.
    pub(super) fn detach_variable(&mut self, target: &str) {
        let (_, mode) = target.split_once(':').unwrap_or((target, ""));
        let subject = self.edited_id();
        let Some(variable) = self.variable(&subject) else {
            return;
        };
        let editor = self.uses_value_editor(&variable, mode);
        let resolved = self.read_variables(|app| {
            let graph = app.document.graph();
            if editor {
                let source = graph.format_variable_formula(
                    variable
                        .values_by_mode
                        .get(mode)
                        .unwrap_or(&VarValue::Undefined),
                    Some(FORMULA_LINE_WIDTH),
                    None,
                )?;
                parse(graph, &variable, mode, &text(&source)).map(|edit| Some(edit.resolved))
            } else {
                Ok(graph.resolve_variable(&variable.id, Some(&js_str(mode)), None))
            }
        });
        match resolved {
            Some(Ok(Some(value))) => {
                self.vars.borrow_mut().draft = None;
                self.set_variable_value(&subject, mode, value);
                self.reset_variable_fields();
            }
            Some(Err(error)) => {
                let key = format!("formula:{mode}");
                let text = self.field_source(&key);
                self.vars.borrow_mut().draft = Some(Draft {
                    key,
                    text,
                    subject,
                    error: Some(error),
                });
                self.refresh_u4();
            }
            _ => {}
        }
    }

    fn caret_of(&self, key: &str) -> Option<usize> {
        self.vars
            .borrow()
            .caret
            .as_ref()
            .filter(|caret| caret.key == key)
            .map(|caret| caret.at)
    }

    /// Numbers and true/false values always edit in the value editor; text and colors do when they
    /// are written as they are or as a formula.
    pub(super) fn uses_value_editor(&self, variable: &Variable, mode: &str) -> bool {
        match variable.type_ {
            VarType::Float | VarType::Boolean => true,
            _ => matches!(
                variable.values_by_mode.get(mode),
                Some(
                    VarValue::Num(_)
                        | VarValue::Str(_)
                        | VarValue::Bool(_)
                        | VarValue::Color(_)
                        | VarValue::Formula { .. }
                )
            ),
        }
    }

    /// A true/false, text or color value shows its own control until a formula is asked for.
    pub(super) fn shows_control(&self, variable: &Variable, mode: &str) -> bool {
        variable.type_ != VarType::Float
            && is_literal(variable.values_by_mode.get(mode))
            && !self.vars.borrow().writing_formula.contains(mode)
    }
}

/// The custom properties an expression can name, with their values.
fn declared(candidates: &[serde_json::Value]) -> Vec<(String, String)> {
    candidates
        .iter()
        .map(|candidate| {
            (
                format!("--{}", candidate["cssName"].as_str().unwrap_or_default()),
                candidate["text"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers() -> Vec<Offer> {
        [("space/md", false), ("space/lg", false), ("if", true)]
            .into_iter()
            .map(|(label, function)| Offer {
                label: label.to_owned(),
                section: if function { "Functions" } else { "Tokens" }.to_owned(),
                detail: String::new(),
                insert: if function {
                    format!("{label}(")
                } else {
                    format!("{{{label}}}")
                },
                function,
            })
            .collect()
    }

    fn formula(source: &str) -> Vec<(String, usize, usize)> {
        let source = units(source);
        complete_formula(&source, source.len(), offers())
            .into_iter()
            .map(|option| (option.insert, option.from, option.to))
            .collect()
    }

    #[test]
    fn formula_completes_where_an_operand_goes() {
        assert_eq!(formula("16"), []);
        assert_eq!(formula("16 + ").len(), 3);
        assert_eq!(formula("16 + space/m"), [("{space/md}".to_owned(), 5, 12)]);
        assert_eq!(formula("{sp").len(), 2);
        assert_eq!(formula("{space/l")[0], ("{space/lg}".to_owned(), 0, 8));
        assert_eq!(formula("i")[0].0, "if(");
        assert_eq!(formula("{space/md}"), []);
    }

    #[test]
    fn css_completes_inside_an_open_var() {
        let offers = || {
            vec![
                Offer {
                    label: "calc".to_owned(),
                    section: String::new(),
                    detail: String::new(),
                    insert: "calc(".to_owned(),
                    function: true,
                },
                Offer {
                    label: "--space-md".to_owned(),
                    section: "Tokens".to_owned(),
                    detail: String::new(),
                    insert: "var(--space-md)".to_owned(),
                    function: false,
                },
            ]
        };
        let inside = complete_css("calc(var(--sp", 13, offers());
        assert_eq!(inside.len(), 1);
        assert_eq!((inside[0].from, inside[0].to), (5, 13));
        assert_eq!(complete_css("ca", 2, offers())[0].insert, "calc(");
        assert_eq!(complete_css("16px", 4, offers()), []);
    }

    #[test]
    fn offsets_count_utf16_units() {
        assert_eq!(unit_offset("a—b", 4), 2);
        assert_eq!(byte_offset("a—b", 2), 4);
    }
}
