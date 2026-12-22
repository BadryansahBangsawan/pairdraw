//! What a CSS value written on a token comes to: the hidden probe element the Vue panel measures
//! with (`getComputedStyle`) has no counterpart here, so this reads the math functions itself.

/// The font size `rem` and `em` follow, as in a browser.
const ROOT_FONT_SIZE: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dimension {
    Number,
    Length,
    Time,
    Angle,
}

#[derive(Clone, Copy, Debug)]
struct Quantity {
    /// Pixels, seconds, degrees, or a plain number.
    value: f64,
    of: Dimension,
}

/// The window the viewport units are shares of.
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    viewport: Viewport,
}

/// Functions this reader works out; a value with another one is left to the browser that draws it.
const FUNCTIONS: [&str; 9] = [
    "calc", "clamp", "min", "max", "abs", "sign", "mod", "rem", "round",
];

impl Reader<'_> {
    fn space(&mut self) -> bool {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.at > start
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.text.get(self.at) == Some(&byte);
        if found {
            self.at += 1;
        }
        found
    }

    fn word(&mut self) -> String {
        let start = self.at;
        while self
            .text
            .get(self.at)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'-')
        {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.at]).to_ascii_lowercase()
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.at;
        if matches!(self.text.get(self.at), Some(b'+' | b'-')) {
            self.at += 1;
        }
        let digits = |reader: &mut Self| {
            let from = reader.at;
            while reader.text.get(reader.at).is_some_and(u8::is_ascii_digit) {
                reader.at += 1;
            }
            reader.at > from
        };
        let whole = digits(self);
        let mut fraction = false;
        if self.text.get(self.at) == Some(&b'.')
            && self.text.get(self.at + 1).is_some_and(u8::is_ascii_digit)
        {
            self.at += 1;
            fraction = digits(self);
        }
        if !whole && !fraction {
            self.at = start;
            return None;
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(self.text.get(self.at + 1), Some(b'+' | b'-')));
            if self
                .text
                .get(self.at + 1 + sign)
                .is_some_and(u8::is_ascii_digit)
            {
                self.at += 1 + sign;
                digits(self);
            }
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()?
            .parse()
            .ok()
    }

    fn arguments(&mut self) -> Option<Vec<Quantity>> {
        let mut out = Vec::new();
        loop {
            out.push(self.sum()?);
            self.space();
            if self.eat(b')') {
                return Some(out);
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }

    fn call(&mut self, name: &str) -> Option<Quantity> {
        let list = self.arguments()?;
        let first = *list.first()?;
        if name != "sign" && list.iter().any(|item| item.of != first.of) {
            return None;
        }
        let of = first.of;
        let value = match (name, list.as_slice()) {
            ("calc", [only]) => only.value,
            ("min", _) => list.iter().map(|q| q.value).fold(f64::INFINITY, f64::min),
            ("max", _) => list
                .iter()
                .map(|q| q.value)
                .fold(f64::NEG_INFINITY, f64::max),
            ("clamp", [low, preferred, high]) => preferred.value.min(high.value).max(low.value),
            ("abs", [only]) => only.value.abs(),
            ("sign", [only]) => {
                return Some(Quantity {
                    value: if only.value == 0.0 {
                        0.0
                    } else {
                        only.value.signum()
                    },
                    of: Dimension::Number,
                });
            }
            ("rem", [a, b]) => a.value % b.value,
            ("mod", [a, b]) => a.value - b.value * (a.value / b.value).floor(),
            ("round", [a, b]) => (a.value / b.value).round() * b.value,
            _ => return None,
        };
        Some(Quantity { value, of })
    }

    fn operand(&mut self) -> Option<Quantity> {
        self.space();
        if self.eat(b'(') {
            let inner = self.sum()?;
            self.space();
            return self.eat(b')').then_some(inner);
        }
        if let Some(number) = self.number() {
            let unit = self.word();
            let (scale, of) = match unit.as_str() {
                "" => (1.0, Dimension::Number),
                "px" => (1.0, Dimension::Length),
                "rem" | "em" => (ROOT_FONT_SIZE, Dimension::Length),
                "pt" => (96.0 / 72.0, Dimension::Length),
                "pc" => (16.0, Dimension::Length),
                "in" => (96.0, Dimension::Length),
                "cm" => (96.0 / 2.54, Dimension::Length),
                "mm" => (96.0 / 25.4, Dimension::Length),
                "vw" | "svw" | "lvw" | "dvw" | "vi" => {
                    (self.viewport.width / 100.0, Dimension::Length)
                }
                "vh" | "svh" | "lvh" | "dvh" | "vb" => {
                    (self.viewport.height / 100.0, Dimension::Length)
                }
                "vmin" => (
                    self.viewport.width.min(self.viewport.height) / 100.0,
                    Dimension::Length,
                ),
                "vmax" => (
                    self.viewport.width.max(self.viewport.height) / 100.0,
                    Dimension::Length,
                ),
                "s" => (1.0, Dimension::Time),
                "ms" => (0.001, Dimension::Time),
                "deg" => (1.0, Dimension::Angle),
                "rad" => (180.0 / std::f64::consts::PI, Dimension::Angle),
                "grad" => (0.9, Dimension::Angle),
                "turn" => (360.0, Dimension::Angle),
                _ => return None,
            };
            return Some(Quantity {
                value: number * scale,
                of,
            });
        }
        let name = self.word();
        if self.eat(b'(') {
            return self.call(&name);
        }
        let value = match name.as_str() {
            "pi" => std::f64::consts::PI,
            "e" => std::f64::consts::E,
            _ => return None,
        };
        Some(Quantity {
            value,
            of: Dimension::Number,
        })
    }

    fn product(&mut self) -> Option<Quantity> {
        let mut left = self.operand()?;
        loop {
            let before = self.at;
            self.space();
            if self.eat(b'*') {
                let right = self.operand()?;
                left = match (left.of, right.of) {
                    (_, Dimension::Number) => Quantity {
                        value: left.value * right.value,
                        of: left.of,
                    },
                    (Dimension::Number, _) => Quantity {
                        value: left.value * right.value,
                        of: right.of,
                    },
                    _ => return None,
                };
            } else if self.eat(b'/') {
                let right = self.operand()?;
                if right.of != Dimension::Number {
                    return None;
                }
                left.value /= right.value;
            } else {
                self.at = before;
                return Some(left);
            }
        }
    }

    /// `+` and `-` need a space on both sides, as CSS asks.
    fn sum(&mut self) -> Option<Quantity> {
        let mut left = self.product()?;
        loop {
            let before = self.at;
            let spaced = self.space();
            let sign = match self.text.get(self.at) {
                Some(b'+') if spaced => 1.0,
                Some(b'-') if spaced => -1.0,
                _ => {
                    self.at = before;
                    return Some(left);
                }
            };
            self.at += 1;
            if !self.space() {
                return None;
            }
            let right = self.product()?;
            if right.of != left.of {
                return None;
            }
            left.value += sign * right.value;
        }
    }
}

/// `var(--name)` written out; a fallback counts where the name is unknown.
fn substitute(css: &str, variables: &[(String, String)]) -> Option<String> {
    let mut text = css.to_owned();
    // Tokens may name each other; more rounds than tokens means they go in a circle.
    for _ in 0..=variables.len() + 1 {
        let Some(at) = text.find("var(") else {
            return Some(text);
        };
        let mut depth = 0usize;
        let end = text[at..].char_indices().find_map(|(offset, c)| {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at + offset);
                    }
                }
                _ => {}
            }
            None
        })?;
        let inner = &text[at + 4..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((name, fallback)) => (name.trim(), Some(fallback.trim())),
            None => (inner.trim(), None),
        };
        let value = variables
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .or(fallback)?;
        // A token's own value keeps its place in the arithmetic around it.
        let grouped = if value.contains(char::is_whitespace) && !value.ends_with(')') {
            format!("({value})")
        } else {
            value.to_owned()
        };
        text.replace_range(at..=end, &grouped);
    }
    None
}

fn evaluate(css: &str, variables: &[(String, String)], viewport: Viewport) -> Option<Quantity> {
    let text = substitute(css, variables)?;
    let mut reader = Reader {
        text: text.trim().as_bytes(),
        at: 0,
        viewport,
    };
    let result = reader.operand()?;
    reader.space();
    (reader.at == reader.text.len() && result.value.is_finite()).then_some(result)
}

fn dimension_of(property: &str) -> Dimension {
    match property {
        "width" => Dimension::Length,
        "transition-duration" => Dimension::Time,
        "rotate" => Dimension::Angle,
        _ => Dimension::Number,
    }
}

/// The computed value of `property` set to `css`, as `getComputedStyle` writes it; empty when it
/// has none.
pub fn computed(
    property: &str,
    css: &str,
    variables: &[(String, String)],
    viewport: Viewport,
) -> String {
    let Some(result) = evaluate(css, variables, viewport) else {
        return String::new();
    };
    let wanted = dimension_of(property);
    if result.of != wanted && !(result.of == Dimension::Number && result.value == 0.0) {
        return String::new();
    }
    let unit = match wanted {
        Dimension::Number => "",
        Dimension::Length => "px",
        Dimension::Time => "s",
        Dimension::Angle => "deg",
    };
    format!("{}{unit}", result.value)
}

/// `CSS.supports(property, css)`, as far as this reader knows CSS: a function it does not know is
/// the browser's to judge, so it counts as supported.
pub fn supported(property: &str, css: &str, variables: &[(String, String)]) -> bool {
    if css.contains("var(") {
        // A browser accepts any value holding `var()`; it is checked where it is used.
        return true;
    }
    let unknown = dom_css_tokens::value_tokens(css).iter().any(|token| {
        token.kind == dom_css_tokens::ValueTokenKind::Function
            && !FUNCTIONS.contains(&token.text.trim_start_matches('-'))
    });
    if unknown || css.contains('%') {
        return true;
    }
    let viewport = Viewport {
        width: 1.0,
        height: 1.0,
    };
    !computed(property, css, variables, viewport).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Viewport = Viewport {
        width: 1200.0,
        height: 800.0,
    };

    fn width(css: &str) -> String {
        computed("width", css, &[("--space".into(), "8px".into())], WINDOW)
    }

    #[test]
    fn works_out_math_functions() {
        assert_eq!(width("clamp(1rem, 4vw, 1.5rem)"), "24px");
        assert_eq!(width("calc(var(--space) * 2 + 4px)"), "20px");
        assert_eq!(width("max(10px, min(3vw, 30px))"), "30px");
        assert_eq!(width("calc((1rem - 4px) / 2)"), "6px");
        assert_eq!(
            computed("transition-duration", "calc(200ms * 2)", &[], WINDOW),
            "0.4s"
        );
    }

    #[test]
    fn has_no_value_where_css_has_none() {
        assert_eq!(width("calc(1px+2px)"), "");
        assert_eq!(width("calc(1px + 2)"), "");
        assert_eq!(width("var(--missing)"), "");
        assert_eq!(width("red"), "");
        assert!(!supported("width", "red", &[]));
        assert!(supported("width", "anchor-size(width)", &[]));
        assert!(supported("width", "var(--x)", &[]));
    }
}
