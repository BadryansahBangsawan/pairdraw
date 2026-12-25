//! The number field's arithmetic (`packages/vue/src/primitives/NumberField/NumberFieldRoot.vue`,
//! `controls/number-expression/evaluate.ts`): limits, scrubbing, keyboard steps, typed drafts and
//! what a commit sends. The Slint field reports events, `shell/num.rs` applies the results.

use core_editor::panel::{clamp_number_value, evaluate_number_expression, normalize_number_value};

/// `min`, `max`, `step`, `sensitivity` and `units` of one field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub sensitivity: f64,
    pub units: &'static [&'static str],
}

const FREE: Limits = Limits {
    min: f64::NEG_INFINITY,
    max: f64::INFINITY,
    step: 1.0,
    sensitivity: 1.0,
    units: &[],
};

/// `TEXT_LENGTH_UNITS` (`useTextLength.ts`).
const TEXT_LENGTH_UNITS: &[&str] = &["%", "px"];

/// `MIN_RESCALE` (`scene-graph/src/scene/tree.ts`).
const MIN_RESCALE: f64 = scene_graph::scene::scaling::MIN_RESCALE;

const fn from(min: f64) -> Limits {
    Limits { min, ..FREE }
}

const fn between(min: f64, max: f64) -> Limits {
    Limits { min, max, ..FREE }
}

/// The limits the Vue panels give each field, by the native field id. `multi` is a selection of
/// several layers, whose size fields start at one pixel (`SelectionLayoutSection.vue`).
pub fn limits(id: &str, multi: bool) -> Limits {
    let (kind, rest) = id.split_once(':').unwrap_or((id, ""));
    match kind {
        "rotation" => between(-360.0, 360.0),
        "width" | "height" => from(if multi { 1.0 } else { 0.0 }),
        "opacity"
        | "corner-smoothing"
        | "fill-opacity"
        | "stroke-opacity"
        | "page-opacity"
        | "eff-opacity"
        | "eff-opacity2"
        | "eff-size"
        | "eff-density"
        | "eff-noise-opacity"
        | "sel-color-opacity"
        | "grid-opacity"
        | "paint-stop-position"
        | "paint-stop-opacity" => between(0.0, 100.0),
        "min-w"
        | "max-w"
        | "min-h"
        | "max-h"
        | "gap"
        | "cross-gap"
        | "grid-col-gap"
        | "grid-row-gap"
        | "pad-h"
        | "pad-v"
        | "pad-t"
        | "pad-r"
        | "pad-b"
        | "pad-l"
        | "radius"
        | "radius-tl"
        | "radius-tr"
        | "radius-bl"
        | "radius-br"
        | "text-list-spacing"
        | "text-paragraph-spacing"
        | "text-paragraph-indent"
        | "stroke-weight"
        | "stroke-top"
        | "stroke-right"
        | "stroke-bottom"
        | "stroke-left"
        | "eff-radius"
        | "grid-gutter"
        | "grid-col-start"
        | "grid-row-start" => from(0.0),
        "grid-col-span" | "grid-row-span" | "text-max-lines" | "stroke-dash" | "stroke-gap"
        | "stroke-miter" | "grid-size" | "grid-count" | "paint-tile-scale" => from(1.0),
        "point-count" => between(3.0, 60.0),
        "star-ratio" => Limits {
            step: 0.1,
            ..between(0.0, 100.0)
        },
        "arc-start" => Limits {
            step: 0.1,
            ..between(-360.0, 360.0)
        },
        "arc-sweep" => Limits {
            step: 0.1,
            ..between(-100.0, 100.0)
        },
        "arc-ratio" => Limits {
            step: 0.1,
            ..between(0.0, 100.0)
        },
        "font-size" => between(1.0, 1000.0),
        "line-height" => Limits {
            units: TEXT_LENGTH_UNITS,
            ..from(0.0)
        },
        "letter-spacing" => Limits {
            units: TEXT_LENGTH_UNITS,
            ..FREE
        },
        "scale-width" | "scale-height" => from(MIN_RESCALE),
        "scale-factor" => Limits {
            step: 0.1,
            sensitivity: 0.01,
            units: &["x"],
            ..from(MIN_RESCALE)
        },
        // Seconds in steps of 0.1 there, milliseconds here.
        "proto-ms" => Limits {
            step: 10.0,
            ..from(0.0)
        },
        "proto-delay" | "proto-duration" => Limits {
            step: 100.0,
            ..from(0.0)
        },
        "export-quality" => between(1.0, 100.0),
        "paint-mesh-columns" | "paint-mesh-rows" => between(1.0, 4.0),
        // The colour panel's sliders; OkHCL's chroma shows as a percentage of one.
        "paint-slider" => match rest {
            "hue" | "okhcl-h" => between(0.0, 360.0),
            "okhcl-c" => between(0.0, 40.0),
            _ => between(0.0, 100.0),
        },
        _ => FREE,
    }
}

/// `String(value)` for the values a field shows.
pub fn text_of(value: f64) -> String {
    format!("{}", value + 0.0)
}

/// `stepNumberValue(value, direction, step, { shiftKey, altKey }, min, max)` (evaluate.ts).
pub fn step_number_value(
    value: f64,
    direction: f64,
    step: f64,
    shift: bool,
    alt: bool,
    min: f64,
    max: f64,
) -> f64 {
    let multiplier = (if shift { 10.0 } else { 1.0 }) * (if alt { 0.1 } else { 1.0 });
    clamp_number_value(
        normalize_number_value(value + direction * step * multiplier),
        min,
        max,
    )
}

/// `Math.round`: halves go up.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Whether a draft is a plain number, which shows live while it is typed.
fn is_absolute_number(draft: &str) -> bool {
    let draft = draft.trim();
    let (mantissa, exponent) = match draft.find(['e', 'E']) {
        Some(at) => (&draft[..at], Some(&draft[at + 1..])),
        None => (draft, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = match mantissa.split_once('.') {
        Some(("", fraction)) => digits(fraction),
        Some((whole, fraction)) => digits(whole) && (fraction.is_empty() || digits(fraction)),
        None => digits(mantissa),
    };
    mantissa_ok && exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)))
}

/// `splitUnit(expression)`: the expression without the unit it ends with, and that unit.
fn split_unit<'a>(draft: &'a str, units: &[&'static str]) -> (&'a str, Option<&'static str>) {
    let source = draft.trim();
    let mut longest = units.to_vec();
    longest.sort_by_key(|unit| std::cmp::Reverse(unit.len()));
    for unit in longest {
        let Some(at) = source.len().checked_sub(unit.len()) else {
            continue;
        };
        if source.is_char_boundary(at) && source[at..].eq_ignore_ascii_case(unit) {
            return (&source[..at], Some(unit));
        }
    }
    (source, None)
}

/// A value to show live or to commit, with the unit typed after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub value: f64,
    pub unit: Option<&'static str>,
}

/// What a finished edit does.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Commit(Change),
    /// Nothing changed, or the draft is no number: the field goes back to its start.
    Restore,
}

/// One interaction with a field, from `beginInteraction` to its commit or cancel.
#[derive(Clone, Debug)]
pub struct Interaction {
    pub start: f64,
    pub mixed: bool,
    pub limits: Limits,
    working: f64,
    /// Whether the interaction may have changed the value (`mutationRequested`).
    mutated: bool,
    /// The draft the field itself last wrote (`absoluteDraft`), which is a value, not an
    /// expression.
    absolute: Option<String>,
    accumulated: f64,
}

impl Interaction {
    /// `start` is `None` for a mixed field.
    pub fn begin(start: Option<f64>, limits: Limits) -> Self {
        let value = start.unwrap_or(0.0);
        Self {
            start: value,
            mixed: start.is_none(),
            limits,
            working: value,
            mutated: false,
            absolute: None,
            accumulated: value,
        }
    }

    fn update(&mut self, value: f64) -> f64 {
        self.working =
            normalize_number_value(clamp_number_value(value, self.limits.min, self.limits.max));
        self.working
    }

    /// `startEdit`: the draft the input opens with.
    pub fn edit(&mut self) -> String {
        if self.mixed {
            self.absolute = None;
            return String::new();
        }
        let draft = text_of(self.start);
        self.absolute = Some(draft.clone());
        draft
    }

    /// The pointer moved by `dx` while scrubbing: the value to show.
    pub fn scrub(&mut self, dx: f64) -> f64 {
        self.mutated = true;
        self.accumulated += dx * self.limits.step * self.limits.sensitivity;
        let steps = js_round((self.accumulated - self.start) / self.limits.step);
        self.update(self.start + steps * self.limits.step)
    }

    pub fn working(&self) -> f64 {
        self.working
    }

    /// `setDraft`: the value a typed plain number shows live.
    pub fn typed(&mut self, draft: &str) -> Option<f64> {
        self.mutated = true;
        if !is_absolute_number(draft) {
            return None;
        }
        let value = draft.trim().parse().ok()?;
        Some(self.update(value))
    }

    fn evaluate(&self, expression: &str) -> Option<f64> {
        evaluate_number_expression(expression, self.start, self.limits.max, self.mixed)
            .ok()
            .map(|(value, _)| value)
    }

    /// `ArrowUp` and `ArrowDown`: the new draft, and the value to show.
    pub fn step(&mut self, draft: &str, up: bool, shift: bool, alt: bool) -> (String, Change) {
        self.mutated = true;
        let (expression, unit) = split_unit(draft, self.limits.units);
        let typed = if self.absolute.as_deref() == Some(draft) {
            None
        } else {
            self.evaluate(expression)
        };
        let next = step_number_value(
            typed.unwrap_or(self.working),
            if up { 1.0 } else { -1.0 },
            self.limits.step,
            shift,
            alt,
            self.limits.min,
            self.limits.max,
        );
        let value = self.update(next);
        let text = format!("{}{}", text_of(next), unit.unwrap_or_default());
        self.absolute = Some(text.clone());
        (text, Change { value, unit })
    }

    /// `commitEdit`.
    pub fn commit(&mut self, draft: &str) -> Outcome {
        let (expression, unit) = split_unit(draft, self.limits.units);
        let value = if self.absolute.as_deref() == Some(draft) {
            self.working
        } else {
            match self.evaluate(expression) {
                Some(value) => value,
                None => return Outcome::Restore,
            }
        };
        let value = self.update(value);
        if self.mixed || unit.is_some() || (self.mutated && value != self.start) {
            Outcome::Commit(Change { value, unit })
        } else {
            Outcome::Restore
        }
    }
}

#[cfg(test)]
mod tests;
