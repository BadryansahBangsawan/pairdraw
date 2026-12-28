//! `scale/*.ts`, `resize.ts` and `derived-symbol-data.ts` of `instance-overrides`: an instance's
//! uniform scale, its freeform resize, and the saved derived records.

use std::sync::Arc;

use serde_json::Value;

use super::occ::{Arena, Late, vec2};
use super::props::{Props, derived};
use super::val::{
    Obj, add_number, as_num, get, is_undef, num, opt, set, spread, str_of, to_number, truthy, undef,
};

const LAYOUT_DISTANCES: [&str; 7] = [
    "stackPadding",
    "stackSpacing",
    "stackCounterSpacing",
    "stackHorizontalPadding",
    "stackVerticalPadding",
    "stackPaddingRight",
    "stackPaddingBottom",
];
const VISUAL_LENGTHS: [&str; 6] = [
    "strokeWeight",
    "cornerRadius",
    "rectangleTopLeftCornerRadius",
    "rectangleTopRightCornerRadius",
    "rectangleBottomLeftCornerRadius",
    "rectangleBottomRightCornerRadius",
];
const TEXT_LENGTHS: [&str; 5] = [
    "fontSize",
    "lineHeight",
    "letterSpacing",
    "textData",
    "derivedTextData",
];

fn scaled_fields() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    all.extend(LAYOUT_DISTANCES);
    all.extend(VISUAL_LENGTHS);
    all.extend(TEXT_LENGTHS);
    all.extend(["dashPattern", "effects", "size", "transform"]);
    all
}

/// The fields of an occurrence, or of one of a text's styles.
trait Fields {
    fn get(&self, key: &str) -> Option<&Value>;
    fn set(&mut self, key: &str, value: Value);
}

impl Fields for Props {
    fn get(&self, key: &str) -> Option<&Value> {
        Props::get(self, key)
    }
    fn set(&mut self, key: &str, value: Value) {
        Props::set(self, key, value);
    }
}

impl Fields for Obj {
    fn get(&self, key: &str) -> Option<&Value> {
        Obj::get(self, key)
    }
    fn set(&mut self, key: &str, value: Value) {
        set(self, key, value);
    }
}

/// `uniformScaleOf(record)`: `symbolData?.uniformScaleFactor ?? 1`.
pub fn uniform_scale_of(record: &Props) -> f64 {
    match opt(record.at("symbolData"), "uniformScaleFactor").filter(|v| !v.is_null()) {
        None => 1.0,
        Some(v) => to_number(Some(v)),
    }
}

fn scaled_vector(value: Option<&Value>, factor: f64) -> Value {
    let x = to_number(value.and_then(|v| get(v, "x")));
    let y = to_number(value.and_then(|v| get(v, "y")));
    vec2(x * factor, y * factor)
}

fn mul_in(o: &mut impl Fields, key: &str, factor: f64) {
    let v = to_number(o.get(key).filter(|v| !is_undef(v)));
    o.set(key, num(v * factor));
}

/// `scaleTextLayout(props, factor)`.
fn scale_text_layout(props: &mut impl Fields, factor: f64) {
    if props.get("fontSize").is_some_and(|v| !is_undef(v)) {
        mul_in(props, "fontSize", factor);
    }
    for field in ["lineHeight", "letterSpacing"] {
        let Some(value) = props.get(field).filter(|v| !is_undef(v)) else {
            continue;
        };
        if str_of(get(value, "units")) == Some("PIXELS") {
            let scaled = to_number(get(value, "value")) * factor;
            let mut next = spread(Some(value));
            set(&mut next, "value", num(scaled));
            props.set(field, Value::Object(next));
        }
    }
    let has_table = props
        .get("textData")
        .filter(|v| !is_undef(v))
        .and_then(|t| get(t, "styleOverrideTable"))
        .is_some_and(|t| truthy(Some(t)));
    if has_table {
        let mut data = spread(props.get("textData"));
        if let Some(Value::Array(styles)) = data.get_mut("styleOverrideTable") {
            for style in styles.iter_mut() {
                if let Value::Object(s) = style {
                    scale_text_layout(s, factor);
                }
            }
        }
        props.set("textData", Value::Object(data));
    }
    let Some(derived) = props
        .get("derivedTextData")
        .filter(|v| !is_undef(v) && truthy(Some(v)))
    else {
        return;
    };
    let mut derived = spread(Some(derived));
    if derived
        .get("layoutSize")
        .is_some_and(|v| !is_undef(v) && truthy(Some(v)))
    {
        let scaled = scaled_vector(derived.get("layoutSize"), factor);
        set(&mut derived, "layoutSize", scaled);
    }
    if derived.get("truncatedHeight").is_some_and(|v| !is_undef(v)) {
        mul_in(&mut derived, "truncatedHeight", factor);
    }
    if let Some(Value::Array(glyphs)) = derived.get_mut("glyphs") {
        for glyph in glyphs.iter_mut() {
            if let Value::Object(g) = glyph {
                let p = scaled_vector(g.get("position"), factor);
                set(g, "position", p);
                mul_in(g, "fontSize", factor);
            }
        }
    }
    if let Some(Value::Array(baselines)) = derived.get_mut("baselines") {
        for baseline in baselines.iter_mut() {
            if let Value::Object(b) = baseline {
                let p = scaled_vector(b.get("position"), factor);
                set(b, "position", p);
                for key in ["width", "lineHeight", "lineAscent"] {
                    mul_in(b, key, factor);
                }
                if b.get("lineY").is_some_and(|v| !is_undef(v)) {
                    mul_in(b, "lineY", factor);
                }
            }
        }
    }
    props.set("derivedTextData", Value::Object(derived));
}

/// `scaleRawVisualProps(props, factor)`.
fn scale_raw_visual_props(props: &mut Props, factor: f64) {
    for field in VISUAL_LENGTHS {
        if let Some(n) = as_num(props.get(field)) {
            props.set(field, num(n * factor));
        }
    }
    if props
        .get("dashPattern")
        .is_some_and(|v| !is_undef(v) && truthy(Some(v)))
        && let Some(Value::Array(items)) = props.get("dashPattern")
    {
        let scaled: Vec<Value> = items
            .iter()
            .map(|v| num(to_number(Some(v)) * factor))
            .collect();
        props.set("dashPattern", Value::Array(scaled));
    }
    if let Some(Value::Array(effects)) = props.get("effects").cloned() {
        let mapped: Vec<Value> = effects
            .iter()
            .map(|effect| {
                let mut e = spread(Some(effect));
                let offset = match effect_get(effect, "offset") {
                    Some(o) if truthy(Some(o)) => scaled_vector(Some(o), factor),
                    other => other.cloned().unwrap_or_else(undef),
                };
                set(&mut e, "offset", offset);
                for key in ["radius", "spread"] {
                    let value = match as_num(effect_get(effect, key)) {
                        Some(n) => num(n * factor),
                        None => effect_get(effect, key).cloned().unwrap_or_else(undef),
                    };
                    set(&mut e, key, value);
                }
                Value::Object(e)
            })
            .collect();
        props.set("effects", Value::Array(mapped));
    }
}

fn effect_get<'a>(effect: &'a Value, key: &str) -> Option<&'a Value> {
    get(effect, key)
}

impl Arena {
    /// `growInheritedOutlineScale(occurrence, x, y)`.
    pub fn grow_outline(&mut self, at: usize, x: f64, y: f64) {
        if x == 1.0 && y == 1.0 {
            return;
        }
        let n = &mut self.nodes[at];
        let ((fx, fy), (sx, sy)) = n
            .inherited_outline_scale
            .unwrap_or(((1.0, 1.0), (1.0, 1.0)));
        n.inherited_outline_scale = Some(((fx * x, fy * y), (sx * x, sy * y)));
        n.mark(Late::InheritedOutlineScale);
    }

    /// `applyInstanceLayoutScale(root, source)`.
    pub fn apply_instance_layout_scale(
        &mut self,
        root: usize,
        source: &Props,
    ) -> Result<(), String> {
        let factor = uniform_scale_of(source);
        if !factor.is_finite() || factor <= 0.0 {
            return Err("Error: Invalid instance uniform scale".into());
        }
        if factor == 1.0 {
            return Ok(());
        }
        for at in self.walk(root) {
            {
                let node = &mut self.nodes[at];
                node.layout_scale = Some(node.layout_scale.unwrap_or(1.0) * factor);
                node.mark(Late::LayoutScale);
                for (field, scale) in &mut node.variable_binding_scales {
                    if field != "opacity" && field != "rotation" {
                        *scale *= factor;
                    }
                }
                let props = &mut node.properties;
                scale_text_layout(props, factor);
                scale_raw_visual_props(props, factor);
                for field in LAYOUT_DISTANCES {
                    if let Some(n) = as_num(props.get(field)) {
                        props.set(field, num(n * factor));
                    }
                }
            }
            let is_vector = str_of(self.nodes[at].properties.get("type")) == Some("VECTOR");
            if is_vector {
                self.grow_outline(at, factor, factor);
            }
            let node = &mut self.nodes[at];
            let props = &mut node.properties;
            if props
                .get("size")
                .is_some_and(|v| !is_undef(v) && truthy(Some(v)))
            {
                let size = scaled_vector(props.get("size"), factor);
                props.set("size", size);
            }
            if let Some(t) = props
                .get("transform")
                .filter(|v| !is_undef(v) && truthy(Some(v)))
            {
                let mut next = spread(Some(t));
                let m02 = to_number(get(t, "m02")) * factor;
                let m12 = to_number(get(t, "m12")) * factor;
                set(&mut next, "m02", num(m02));
                set(&mut next, "m12", num(m12));
                props.set("transform", Value::Object(next));
            }
            if let Some(d) = node.derived_size.take() {
                node.derived_size = Some(scaled_vector(Some(&d), factor));
            }
        }
        for field in scaled_fields() {
            if let Some(value) = source.at(field) {
                self.nodes[root].properties.set(field, value.clone());
            }
        }
        Ok(())
    }

    /// `applyPlacedConstraints(root, base, source)`.
    pub fn apply_placed_constraints(&mut self, root: usize, base: Option<usize>, source: &Props) {
        let Some(base) = base else { return };
        let base_size = self.nodes[base]
            .properties
            .get("size")
            .filter(|v| !is_undef(v) && truthy(Some(v)));
        let Some(base_size) = base_size else { return };
        let Some(after) = source.at("size").filter(|v| truthy(Some(v))) else {
            return;
        };
        let scale = uniform_scale_of(source);
        let before = (
            num(to_number(get(base_size, "x")) * scale),
            num(to_number(get(base_size, "y")) * scale),
        );
        let after = (
            get(after, "x").cloned().unwrap_or_else(undef),
            get(after, "y").cloned().unwrap_or_else(undef),
        );
        self.resize_freeform(root, before, after, (false, false));
    }

    fn resize_freeform(
        &mut self,
        root: usize,
        before: (Value, Value),
        after: (Value, Value),
        kept: (bool, bool),
    ) {
        // JS `before.x === after.x`: a MAX, CENTER or default branch returns the size object
        // itself, which is identical to `before.x`; the other branches compare numbers.
        if (kept.0 || strict_eq(&before.0, &after.0)) && (kept.1 || strict_eq(&before.1, &after.1))
        {
            return;
        }
        let stack_mode = self.nodes[root]
            .properties
            .get("stackMode")
            .filter(|v| !is_undef(v));
        let auto_layout =
            stack_mode.is_some_and(|m| truthy(Some(m)) && str_of(Some(m)) != Some("NONE"));
        for child in self.nodes[root].children.clone() {
            let props = &self.nodes[child].properties;
            if auto_layout && str_of(props.get("stackPositioning")) != Some("ABSOLUTE") {
                continue;
            }
            let Some(size) = props
                .get("size")
                .filter(|v| !is_undef(v) && truthy(Some(v)))
                .cloned()
            else {
                continue;
            };
            let transform = props
                .get("transform")
                .filter(|v| !is_undef(v) && !v.is_null())
                .cloned()
                .unwrap_or_else(|| {
                    let mut o = Obj::new();
                    for (k, v) in [
                        ("m00", 1),
                        ("m01", 0),
                        ("m02", 0),
                        ("m10", 0),
                        ("m11", 1),
                        ("m12", 0),
                    ] {
                        o.insert(k.into(), Value::from(v));
                    }
                    Value::Object(o)
                });
            let h = str_of(props.get("horizontalConstraint")).map(str::to_owned);
            let v = str_of(props.get("verticalConstraint")).map(str::to_owned);
            let is_vector = str_of(props.get("type")) == Some("VECTOR");
            let sx = get(&size, "x").cloned().unwrap_or_else(undef);
            let sy = get(&size, "y").cloned().unwrap_or_else(undef);
            let x = constrained_axis(
                get(&transform, "m02"),
                get(&size, "x"),
                &before.0,
                &after.0,
                h.as_deref(),
            );
            let y = constrained_axis(
                get(&transform, "m12"),
                get(&size, "y"),
                &before.1,
                &after.1,
                v.as_deref(),
            );
            self.resize_freeform(
                child,
                (sx.clone(), sy.clone()),
                (x.1.clone(), y.1.clone()),
                (x.2, y.2),
            );
            let sx_number = to_number(Some(&sx));
            let sy_number = to_number(Some(&sy));
            if is_vector && sx_number > 0.0 && sy_number > 0.0 {
                self.grow_outline(
                    child,
                    to_number(Some(&x.1)) / sx_number,
                    to_number(Some(&y.1)) / sy_number,
                );
            }
            let props = &mut self.nodes[child].properties;
            let mut next_size = Obj::new();
            next_size.insert("x".into(), x.1);
            next_size.insert("y".into(), y.1);
            props.set("size", Value::Object(next_size));
            let mut next = spread(Some(&transform));
            set(&mut next, "m02", x.0);
            set(&mut next, "m12", y.0);
            props.set("transform", Value::Object(next));
        }
    }

    /// `applyDerivedEntry(target, record.derivedSymbolData[at])`.
    pub fn apply_derived_entry(&mut self, target: usize, record: &Arc<Value>, at: usize) {
        let node = &mut self.nodes[target];
        let entry = &derived(record)[at];
        let holds = |key: &str| get(entry, key).filter(|v| truthy(Some(v)));
        let mut take = |key: &str| node.properties.set_derived(key, record, at);
        if holds("derivedTextData").is_some() {
            take("derivedTextData");
        }
        for key in ["fontSize", "lineHeight", "letterSpacing"] {
            if get(entry, key).is_some() {
                take(key);
            }
        }
        let size = holds("size");
        for key in [
            "size",
            "transform",
            "fillGeometry",
            "strokeGeometry",
            "vectorData",
        ] {
            if holds(key).is_some() {
                take(key);
            }
        }
        if let Some(v) = size {
            node.derived_size = Some(v.clone());
            node.mark(Late::DerivedSize);
        }
        if let Some((fill, stroke)) = node.inherited_outline_scale {
            let own = |key: &str, scale| {
                if holds(key).is_some() {
                    (1.0, 1.0)
                } else {
                    scale
                }
            };
            node.inherited_outline_scale =
                Some((own("fillGeometry", fill), own("strokeGeometry", stroke)));
        }
    }
}

/// JS `a === b` for the primitive axis values records hold.
fn strict_eq(a: &Value, b: &Value) -> bool {
    if is_undef(a) || is_undef(b) {
        return is_undef(a) && is_undef(b);
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        _ => match (fig_import::rec::num(a), fig_import::rec::num(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
    }
}

/// `constrainedAxis`: the new position and size on one axis. The size a branch leaves alone
/// keeps its raw value (`null` stays `null`, a missing axis stays `undefined`), as it does in
/// JavaScript; only the branches that do arithmetic convert it.
/// The third value is true when the size is the raw input object again (JS `===` identity).
fn constrained_axis(
    position: Option<&Value>,
    size: Option<&Value>,
    before: &Value,
    after: &Value,
    constraint: Option<&str>,
) -> (Value, Value, bool) {
    let before_number = to_number(Some(before));
    let after_number = to_number(Some(after));
    let delta = after_number - before_number;
    let unchanged = || position.cloned().unwrap_or_else(undef);
    let raw_size = || size.cloned().unwrap_or_else(undef);
    match constraint {
        Some("SCALE") if before_number > 0.0 => {
            let factor = after_number / before_number;
            (
                num(to_number(position) * factor),
                num(to_number(size) * factor),
                false,
            )
        }
        Some("MAX") => (add_number(position, delta), raw_size(), true),
        Some("CENTER") => (add_number(position, delta / 2.0), raw_size(), true),
        Some("STRETCH") => {
            let sum = add_number(size, delta);
            (
                unchanged(),
                num(fig_import::rec::js_max(0.0, to_number(Some(&sum)))),
                false,
            )
        }
        _ => (unchanged(), raw_size(), true),
    }
}
