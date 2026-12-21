//! Character styles (`text/character-style.ts`) and links on text (`text/hyperlink.ts`): a
//! character's style as the text's own with its run's overrides over it, restyling a range, the
//! style a layer shows, which styles are mixed, and the stretches that link somewhere.
//!
//! A `CharacterStyle` is a [`CharacterStyleOverride`] with every key the TS type has set. Values
//! are compared as es-toolkit's `isEqual` compares them, through their canonical text: key order
//! does not count and a key holding `undefined` differs from a missing one.

use scene_graph::scene::fields::{self, PatchExt};
use scene_graph::scene::shared_styles::{range_font_style, style_detachment_changes};
use scene_graph::types::{
    CharacterStyleOverride, Field, HyperlinkTarget, JsString, KeyOrder, NodeField, NodePatch,
    OrderedLength, SceneNode, Slot, StyleRun, TextBoundVariables, TextBoundVariablesEntry,
    TextDecoration, TextLength, encode_node_patch,
};

use crate::kind;

/// A key of a character style: its name, whether it names a node field too, and whether `null`
/// is one of its values (`??` passes over it).
trait StyleNodeField<T: Clone> {
    fn style_node_field(
        field: &Field<T>,
        style: &CharacterStyleOverride,
        key: &str,
    ) -> Option<Slot<Self>>
    where
        Self: Sized;
}

impl<T: Clone> StyleNodeField<T> for T {
    fn style_node_field(
        field: &Field<T>,
        _style: &CharacterStyleOverride,
        _key: &str,
    ) -> Option<Slot<Self>> {
        slot(field)
    }
}

impl StyleNodeField<TextLength> for OrderedLength {
    fn style_node_field(
        field: &Field<TextLength>,
        style: &CharacterStyleOverride,
        key: &str,
    ) -> Option<Slot<Self>> {
        let key_order = if key == "letterSpacing" {
            style.text_length_orders.letter_spacing.clone()
        } else {
            style.text_length_orders.line_height.clone()
        };
        Some(match field {
            Field::Absent => return None,
            Field::Undefined => Slot::Undefined,
            Field::Value(length) => Slot::Value(OrderedLength {
                length: length.clone(),
                key_order,
            }),
        })
    }
}

impl StyleNodeField<Option<TextLength>> for Option<OrderedLength> {
    fn style_node_field(
        field: &Field<Option<TextLength>>,
        style: &CharacterStyleOverride,
        key: &str,
    ) -> Option<Slot<Self>> {
        let key_order = if key == "letterSpacing" {
            style.text_length_orders.letter_spacing.clone()
        } else {
            style.text_length_orders.line_height.clone()
        };
        Some(match field {
            Field::Absent => return None,
            Field::Undefined => Slot::Undefined,
            Field::Value(value) => Slot::Value(
                value
                    .clone()
                    .map(|length| OrderedLength { length, key_order }),
            ),
        })
    }
}

trait StyleFieldSlot<T> {
    fn into_style_field(self, style: &mut CharacterStyleOverride, key: &str) -> Field<T>;
}

impl<T> StyleFieldSlot<T> for Slot<T> {
    fn into_style_field(self, _style: &mut CharacterStyleOverride, _key: &str) -> Field<T> {
        from_slot(self)
    }
}

impl StyleFieldSlot<TextLength> for Slot<OrderedLength> {
    fn into_style_field(self, style: &mut CharacterStyleOverride, _key: &str) -> Field<TextLength> {
        match self {
            Slot::Undefined => Field::Undefined,
            Slot::Value(value) => {
                style.text_length_orders.letter_spacing = value.key_order;
                Field::Value(value.length)
            }
        }
    }
}

impl StyleFieldSlot<Option<TextLength>> for Slot<Option<OrderedLength>> {
    fn into_style_field(
        self,
        style: &mut CharacterStyleOverride,
        _key: &str,
    ) -> Field<Option<TextLength>> {
        match self {
            Slot::Undefined => Field::Undefined,
            Slot::Value(value) => Field::Value(value.map(|value| {
                style.text_length_orders.line_height = value.key_order;
                value.length
            })),
        }
    }
}

macro_rules! style_keys {
    ($($field:ident $key:literal $variant:ident $nullable:literal),* $(,)?) => {
        /// The field `key` of `style` as a node field, for the keys a node has too.
        fn to_node_field(style: &CharacterStyleOverride, key: &str) -> Option<NodeField> {
            match key {
                $($key => StyleNodeField::style_node_field(&style.$field, style, $key).map(NodeField::$variant),)*
                _ => None,
            }
        }

        /// Sets `key` of `style` from a node field of the same name.
        fn set_from_node_field(style: &mut CharacterStyleOverride, field: NodeField) {
            match field {
                $(NodeField::$variant(value) => {
                    style.$field = StyleFieldSlot::into_style_field(value, style, $key);
                    if own(style, $key) {
                        note_key(style, $key);
                    } else {
                        drop_key_name(style, $key);
                    }
                })*
                _ => {}
            }
        }
    };
}

style_keys! {
    font_family "fontFamily" Fontfamily false,
    font_weight "fontWeight" Fontweight false,
    italic "italic" Italic false,
    font_style "fontStyle" Fontstyle true,
    font_size "fontSize" Fontsize false,
    letter_spacing "letterSpacing" Letterspacing false,
    line_height "lineHeight" Lineheight true,
    fills "fills" Fills false,
    text_decoration "textDecoration" Textdecoration false,
    text_decoration_style "textDecorationStyle" Textdecorationstyle false,
    text_decoration_thickness "textDecorationThickness" Textdecorationthickness true,
    text_decoration_fills "textDecorationFills" Textdecorationfills false,
    text_decoration_skip_ink "textDecorationSkipInk" Textdecorationskipink false,
    text_underline_offset "textUnderlineOffset" Textunderlineoffset true,
    font_features "fontFeatures" Fontfeatures false,
    font_variations "fontVariations" Fontvariations false,
    optical_size_from_font_size "opticalSizeFromFontSize" Opticalsizefromfontsize false,
    text_case "textCase" Textcase false,
    text_style_id "textStyleId" Textstyleid true,
    fill_style_id "fillStyleId" Fillstyleid true,
}

/// Applies `f` to the field `key` of every style given, as a `Field` of any type.
macro_rules! each_key {
    ($key:expr, $f:ident ( $($arg:expr),* )) => {
        match $key {
            "fontFamily" => $f($(&mut $arg.font_family),*),
            "fontWeight" => $f($(&mut $arg.font_weight),*),
            "italic" => $f($(&mut $arg.italic),*),
            "fontStyle" => $f($(&mut $arg.font_style),*),
            "fontSize" => $f($(&mut $arg.font_size),*),
            "letterSpacing" => $f($(&mut $arg.letter_spacing),*),
            "lineHeight" => $f($(&mut $arg.line_height),*),
            "fills" => $f($(&mut $arg.fills),*),
            "textDecoration" => $f($(&mut $arg.text_decoration),*),
            "textDecorationStyle" => $f($(&mut $arg.text_decoration_style),*),
            "textDecorationThickness" => $f($(&mut $arg.text_decoration_thickness),*),
            "textDecorationFills" => $f($(&mut $arg.text_decoration_fills),*),
            "textDecorationSkipInk" => $f($(&mut $arg.text_decoration_skip_ink),*),
            "textUnderlineOffset" => $f($(&mut $arg.text_underline_offset),*),
            "fontFeatures" => $f($(&mut $arg.font_features),*),
            "fontVariations" => $f($(&mut $arg.font_variations),*),
            "opticalSizeFromFontSize" => $f($(&mut $arg.optical_size_from_font_size),*),
            "textCase" => $f($(&mut $arg.text_case),*),
            "hyperlink" => $f($(&mut $arg.hyperlink),*),
            "textStyleId" => $f($(&mut $arg.text_style_id),*),
            "fillStyleId" => $f($(&mut $arg.fill_style_id),*),
            "boundVariables" => $f($(&mut $arg.bound_variables),*),
            "textLanguage" => $f($(&mut $arg.text_language),*),
            "variableBindingScales" => $f($(&mut $arg.variable_binding_scales),*),
            _ => Default::default(),
        }
    };
}

/// `TEXT_STYLE_KEYS` (character-style.ts:54).
pub(crate) const TEXT_STYLE_KEYS: [&str; 18] = [
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "fills",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
    "textCase",
];

/// `RANGE_STYLE_KEYS` (character-style.ts:79).
const RANGE_STYLE_KEYS: [&str; 4] = ["hyperlink", "textStyleId", "fillStyleId", "boundVariables"];

/// Every key `CharacterStyleOverride` has, in its own order, for spreads.
pub(crate) const ALL_KEYS: [&str; 24] = [
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "fills",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
    "textCase",
    "hyperlink",
    "textStyleId",
    "fillStyleId",
    "boundVariables",
    "textLanguage",
    "variableBindingScales",
];

/// `SHARED_TEXT_STYLE_FIELDS` (scene-graph shared-styles.ts:34).
const SHARED_TEXT_STYLE_FIELDS: [&str; 10] = [
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "fontSize",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textCase",
    "fontFeatures",
];

/// `FACE_KEYS` (shared-styles.ts:67).
const FACE_KEYS: [&str; 3] = ["fontFamily", "fontWeight", "italic"];

/// `TEXT_BINDABLE_FIELDS` (scene-graph types.ts:467).
const TEXT_BINDABLE_FIELDS: [&str; 8] = [
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "paragraphSpacing",
    "paragraphIndent",
];

fn slot<T: Clone>(field: &Field<T>) -> Option<Slot<T>> {
    match field {
        Field::Absent => None,
        Field::Undefined => Some(Slot::Undefined),
        Field::Value(v) => Some(Slot::Value(v.clone())),
    }
}

fn from_slot<T>(slot: Slot<T>) -> Field<T> {
    match slot {
        Slot::Undefined => Field::Undefined,
        Slot::Value(v) => Field::Value(v),
    }
}

/// Whether the style has `key` as an own property (`Object.hasOwn`).
pub(crate) fn own(style: &CharacterStyleOverride, key: &str) -> bool {
    fn present<T>(f: &mut Field<T>) -> bool {
        !matches!(f, Field::Absent)
    }
    let mut s = style.clone();
    each_key!(key, present(s))
}

/// Whether `style[key] !== undefined`.
fn defined(style: &CharacterStyleOverride, key: &str) -> bool {
    fn value<T>(f: &mut Field<T>) -> bool {
        matches!(f, Field::Value(_))
    }
    let mut s = style.clone();
    each_key!(key, value(s))
}

/// The static name of a `CharacterStyleOverride` key, for the stored key order.
fn static_key(key: &str) -> Option<&'static str> {
    ALL_KEYS.iter().copied().find(|name| *name == key)
}

/// Records `key` as an own key in the style's insertion order when it is not there yet.
fn note_key(style: &mut CharacterStyleOverride, key: &str) {
    if let Some(name) = static_key(key)
        && own(style, key)
        && !style.key_order.0.contains(&name)
    {
        style.key_order.0.push(name);
    }
}

/// Removes `key` from the style's insertion order.
fn drop_key_name(style: &mut CharacterStyleOverride, key: &str) {
    style.key_order.0.retain(|name| !(*name == key));
}

/// Adds any own key the insertion order does not name yet, in the type's field order.
pub(crate) fn sync_order(style: &mut CharacterStyleOverride) {
    let present = style.key_order.0.clone();
    let kept: Vec<&'static str> = present.into_iter().filter(|key| own(style, key)).collect();
    style.key_order.0 = kept;
    for key in ALL_KEYS {
        if own(style, key) && !style.key_order.0.contains(&key) {
            style.key_order.0.push(key);
        }
    }
}

/// Gives `style` the insertion order of the TS object literal it stands for.
pub(crate) fn with_order(
    mut style: CharacterStyleOverride,
    keys: &[&'static str],
) -> CharacterStyleOverride {
    style.key_order = KeyOrder(
        keys.iter()
            .copied()
            .filter(|key| own(&style, key))
            .collect(),
    );
    style
}

/// `rangeSharedStylePatch(graph, kind, styleId)` for a style the document holds
/// (`text/bindings.ts:28`): the style's reference and the fields it gives characters.
pub(crate) fn shared_style_patch(
    style_node: &SceneNode,
    kind: &str,
    style_id: &JsString,
) -> CharacterStyleOverride {
    let mut style = CharacterStyleOverride::default();
    if kind == "fill" {
        style.fill_style_id = Field::Value(Some(style_id.clone()));
        style.fills = style_node.fills.clone();
        return with_order(style, &["fillStyleId", "fills"]);
    }
    style.text_style_id = Field::Value(Some(style_id.clone()));
    let base = node_style(style_node);
    let mut keys: Vec<&'static str> = vec!["textStyleId"];
    for key in SHARED_TEXT_STYLE_FIELDS {
        if own(&base, key) {
            copy_key(&mut style, &base, key);
            keys.push(key);
        }
    }
    with_order(style, &keys)
}

/// `to[key] = from[key]` (an absent key stays absent).
fn copy_key(to: &mut CharacterStyleOverride, from: &CharacterStyleOverride, key: &str) {
    fn copy<T: Clone>(to: &mut Field<T>, from: &mut Field<T>) {
        *to = from.clone();
    }
    let mut from = from.clone();
    each_key!(key, copy(to, from));
    if key == "letterSpacing" {
        to.text_length_orders.letter_spacing = from.text_length_orders.letter_spacing.clone();
    } else if key == "lineHeight" {
        to.text_length_orders.line_height = from.text_length_orders.line_height.clone();
    }
    if own(to, key) {
        note_key(to, key);
    } else {
        drop_key_name(to, key);
    }
}

/// `delete style[key]`.
pub(crate) fn remove_key(style: &mut CharacterStyleOverride, key: &str) {
    fn clear<T>(f: &mut Field<T>) {
        *f = Field::Absent;
    }
    each_key!(key, clear(style));
    if key == "letterSpacing" {
        style.text_length_orders.letter_spacing = KeyOrder::default();
    } else if key == "lineHeight" {
        style.text_length_orders.line_height = KeyOrder::default();
    }
    drop_key_name(style, key);
}

/// Only `key` of `style`.
fn only(style: &CharacterStyleOverride, key: &str) -> CharacterStyleOverride {
    let mut out = CharacterStyleOverride::default();
    copy_key(&mut out, style, key);
    out
}

/// `{...a, ...b}`: `a`'s keys keep their place, `b`'s new keys follow in `b`'s order.
pub(crate) fn overlay(a: &mut CharacterStyleOverride, b: &CharacterStyleOverride) {
    sync_order(a);
    let mut order = b.key_order.0.clone();
    order.retain(|key| own(b, key));
    for key in ALL_KEYS {
        if own(b, key) && !order.contains(&key) {
            order.push(key);
        }
    }
    for key in order {
        if own(b, key) {
            copy_key(a, b, key);
        }
    }
}

/// `Object.keys(style).length === 0`.
fn is_empty(style: &CharacterStyleOverride) -> bool {
    *style == CharacterStyleOverride::default()
}

/// The canonical text of a style, which `isEqual` compares.
fn canon(style: &CharacterStyleOverride) -> String {
    let run = StyleRun {
        start: 0.0,
        length: 0.0,
        style: style.clone(),
    };
    encode_node_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(vec![
        run,
    ]))]))
}

/// `isEqual(a, b)` of two styles.
pub(crate) fn style_eq(a: &CharacterStyleOverride, b: &CharacterStyleOverride) -> bool {
    a == b || canon(a) == canon(b)
}

/// `isEqual(a[key], b[key])`, both read (`undefined` when missing).
fn key_eq(a: &CharacterStyleOverride, b: &CharacterStyleOverride, key: &str) -> bool {
    let (mut a, mut b) = (only(a, key), only(b, key));
    // A missing key reads as `undefined`, as one holding it does.
    for s in [&mut a, &mut b] {
        if !own(s, key) {
            let mut undefined = CharacterStyleOverride::default();
            fn set_undefined<T>(f: &mut Field<T>) {
                *f = Field::Undefined;
            }
            each_key!(key, set_undefined(undefined));
            *s = undefined;
        }
    }
    style_eq(&a, &b)
}

/// `style[key] ?? fallback[key]`, as a style holding only that key.
fn nullish_or(
    style: &CharacterStyleOverride,
    fallback: &CharacterStyleOverride,
    key: &str,
) -> CharacterStyleOverride {
    let nullish = !defined(style, key)
        || match to_node_field(style, key) {
            Some(field) => matches!(
                field,
                NodeField::Fontstyle(Slot::Value(None))
                    | NodeField::Lineheight(Slot::Value(None))
                    | NodeField::Textdecorationthickness(Slot::Value(None))
                    | NodeField::Textunderlineoffset(Slot::Value(None))
                    | NodeField::Textstyleid(Slot::Value(None))
                    | NodeField::Fillstyleid(Slot::Value(None))
            ),
            None => false,
        };
    if nullish {
        only(fallback, key)
    } else {
        only(style, key)
    }
}

/// `pick(node.boundVariables, TEXT_BINDABLE_FIELDS)`.
fn text_bindings(node: &SceneNode) -> TextBoundVariables {
    let mut list = Vec::new();
    if let Some(record) = node.bound_variables.value() {
        for key in TEXT_BINDABLE_FIELDS {
            let Some(id) = record.get(key) else { continue };
            let value = Slot::Value(id.clone());
            list.push(match key {
                "fontFamily" => TextBoundVariablesEntry::Fontfamily(value),
                "fontSize" => TextBoundVariablesEntry::Fontsize(value),
                "fontStyle" => TextBoundVariablesEntry::Fontstyle(value),
                "fontWeight" => TextBoundVariablesEntry::Fontweight(value),
                "letterSpacing" => TextBoundVariablesEntry::Letterspacing(value),
                "lineHeight" => TextBoundVariablesEntry::Lineheight(value),
                "paragraphSpacing" => TextBoundVariablesEntry::Paragraphspacing(value),
                _ => TextBoundVariablesEntry::Paragraphindent(value),
            });
        }
    }
    TextBoundVariables(list)
}

/// `nodeStyle(node)` (character-style.ts:86).
pub(crate) fn node_style(node: &SceneNode) -> CharacterStyleOverride {
    let mut style = CharacterStyleOverride::default();
    for key in TEXT_STYLE_KEYS
        .iter()
        .chain(&["textStyleId", "fillStyleId"])
    {
        match fields::get(node, key) {
            Some(field) if !fields::holds_undefined(&field) => {
                set_from_node_field(&mut style, field)
            }
            // `node.<key>` of a node without it is `undefined`.
            _ => {
                fn set_undefined<T>(f: &mut Field<T>) {
                    *f = Field::Undefined;
                }
                each_key!(*key, set_undefined(style));
            }
        }
    }
    style.hyperlink = Field::Value(None);
    style.bound_variables = Field::Value(text_bindings(node));
    style.key_order = KeyOrder(
        ALL_KEYS
            .iter()
            .copied()
            .filter(|key| own(&style, key))
            .collect(),
    );
    style
}

fn text_units(node: &SceneNode) -> &[u16] {
    node.text.value().map_or(&[][..], |t| &t.0[..])
}

fn runs(node: &SceneNode) -> &[StyleRun] {
    node.style_runs.value().map_or(&[][..], Vec::as_slice)
}

/// `characterStyles(node, start, end)` (character-style.ts:113): `Array.from({ length: end -
/// start })` truncates fractions and a run assignment past the length extends the array, with
/// the element at such an index starting from the run's overrides alone (spread of `undefined`).
pub(crate) fn character_styles(
    node: &SceneNode,
    start: f64,
    end: f64,
) -> Vec<CharacterStyleOverride> {
    let length = end - start;
    let count = if length.is_finite() && length > 0.0 {
        length.trunc() as usize
    } else {
        0
    };
    let mut styles: Vec<Option<CharacterStyleOverride>> = vec![Some(node_style(node)); count];
    for run in runs(node) {
        let from = js_max(start, run.start);
        let to = js_min(end, run.start + run.length);
        let mut defined_style = CharacterStyleOverride::default();
        for key in TEXT_STYLE_KEYS.iter().chain(&RANGE_STYLE_KEYS) {
            if defined(&run.style, key) {
                copy_key(&mut defined_style, &run.style, key);
            }
        }
        for at in element_indexes(from - start, to - start, usize::MAX) {
            if at >= styles.len() {
                styles.resize(at + 1, None);
            }
            let mut next = styles[at].take().unwrap_or_default();
            overlay(&mut next, &defined_style);
            next.font_style = range_font_style(node, &run.style);
            note_key(&mut next, "fontStyle");
            styles[at] = Some(next);
        }
    }
    styles.into_iter().map(Option::unwrap_or_default).collect()
}

/// `pick(style, TEXT_STYLE_KEYS)` as node fields.
pub(crate) fn picked(style: &CharacterStyleOverride) -> NodePatch {
    NodePatch(
        TEXT_STYLE_KEYS
            .iter()
            .filter_map(|key| to_node_field(style, key))
            .collect(),
    )
}

/// `shownTextStyle(node)` (character-style.ts:330).
pub(crate) fn shown_text_style(node: &SceneNode) -> Option<NodePatch> {
    if kind(node) != "TEXT" || runs(node).is_empty() || text_units(node).is_empty() {
        return None;
    }
    character_styles(node, 0.0, 1.0).first().map(picked)
}

/// `Math.max(a, b)` for two numbers.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && b.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)` for two numbers.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `withBoundBindingScales(style)` (scene-graph variables/units.ts:33).
fn with_bound_binding_scales(style: &mut CharacterStyleOverride) {
    let Field::Value(scales) = &style.variable_binding_scales else {
        return;
    };
    let bound = |key: &str| {
        style.bound_variables.value().is_some_and(|b| {
            b.0.iter()
                .any(|entry| entry.key() == key && !matches!(entry_slot(entry), Slot::Undefined))
        })
    };
    let kept: Vec<_> = scales
        .0
        .iter()
        .filter(|entry| bound(entry.key()))
        .cloned()
        .collect();
    if kept.is_empty() {
        style.variable_binding_scales = Field::Absent;
        drop_key_name(style, "variableBindingScales");
    } else {
        let mut next = scales.clone();
        next.0 = kept;
        style.variable_binding_scales = Field::Value(next);
    }
}

fn entry_slot(entry: &TextBoundVariablesEntry) -> &Slot<JsString> {
    match entry {
        TextBoundVariablesEntry::Fontfamily(s)
        | TextBoundVariablesEntry::Fontsize(s)
        | TextBoundVariablesEntry::Fontstyle(s)
        | TextBoundVariablesEntry::Fontweight(s)
        | TextBoundVariablesEntry::Letterspacing(s)
        | TextBoundVariablesEntry::Lineheight(s)
        | TextBoundVariablesEntry::Paragraphindent(s)
        | TextBoundVariablesEntry::Paragraphspacing(s) => s,
    }
}

/// `withoutRedundantOverrides(node, runs)` (character-style.ts:136).
fn without_redundant_overrides(node: &SceneNode, list: Vec<StyleRun>) -> Vec<StyleRun> {
    let base = node_style(node);
    let mut result: Vec<StyleRun> = Vec::new();
    for run in list {
        let mut style = run.style.clone();
        for key in TEXT_STYLE_KEYS.iter().chain(&RANGE_STYLE_KEYS) {
            if defined(&run.style, key) && key_eq(&run.style, &base, key) {
                remove_key(&mut style, key);
            }
        }
        for key in ALL_KEYS {
            if own(&style, key) && !defined(&style, key) {
                remove_key(&mut style, key);
            }
        }
        with_bound_binding_scales(&mut style);
        if is_empty(&style) {
            continue;
        }
        if let Some(previous) = result.last_mut()
            && previous.start + previous.length == run.start
            && style_eq(&previous.style, &style)
        {
            previous.length += run.length;
        } else {
            result.push(StyleRun {
                start: run.start,
                length: run.length,
                style,
            });
        }
    }
    result
}

/// `{...node, ...current}` with the node fields a character style sets.
fn styled_node(node: &SceneNode, current: &CharacterStyleOverride) -> SceneNode {
    let mut styled = node.clone();
    for key in ALL_KEYS {
        if own(current, key)
            && let Some(field) = to_node_field(current, key)
        {
            fields::set(&mut styled, field);
        }
    }
    styled
}

/// `detachedStyles(node, current, style)` (character-style.ts:176).
fn detached_styles(
    node: &SceneNode,
    current: &CharacterStyleOverride,
    style: &CharacterStyleOverride,
) -> CharacterStyleOverride {
    let styled = styled_node(node, current);
    let mut changes = NodePatch::default();
    for key in TEXT_STYLE_KEYS
        .iter()
        .chain(&["fills", "textStyleId", "fillStyleId"])
    {
        if own(style, key)
            && !changes.has(key)
            && let Some(field) = to_node_field(style, key)
        {
            changes.0.push(field);
        }
    }
    let detached = style_detachment_changes(&styled, &changes);
    let mut out = CharacterStyleOverride::default();
    for key in ["textStyleId", "fillStyleId", "fontStyle"] {
        if !changes.has(key)
            && let Some(field) = detached.field(key)
        {
            set_from_node_field(&mut out, field.clone());
        }
    }
    out
}

/// Integer indexes `i` with `from <= i < to` and `0 <= i < length`, as a loop
/// `for (i = from; i < to; i++)` reaches array elements: other numbers name no element.
pub(super) fn element_indexes(from: f64, to: f64, length: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        if at >= 0.0 && at.fract() == 0.0 && at < length as f64 {
            out.push(at as usize);
        }
        at += 1.0;
    }
    out
}

/// `styleRunsWithPatch(node, start, end, patch)` (character-style.ts:196) with a fixed patch.
pub(crate) fn style_runs_with_patch(
    node: &SceneNode,
    start: f64,
    end: f64,
    patch: &CharacterStyleOverride,
) -> Vec<StyleRun> {
    style_runs_with_sized_patch(node, start, end, |_| patch.clone())
}

/// `styleRunsWithPatch` with a patch per font size, for a length given in percent.
pub(crate) fn style_runs_with_sized_patch(
    node: &SceneNode,
    start: f64,
    end: f64,
    mut patch_for: impl FnMut(f64) -> CharacterStyleOverride,
) -> Vec<StyleRun> {
    let text = text_units(node);
    let length = text.len();
    let mut chars = vec![CharacterStyleOverride::default(); length];
    for run in runs(node) {
        let to = js_min(run.start + run.length, length as f64);
        for index in element_indexes(run.start, to, length) {
            overlay(&mut chars[index], &run.style);
        }
    }
    for index in element_indexes(start, end, length) {
        let font_size = chars[index]
            .font_size
            .value()
            .or_else(|| node.font_size.value())
            .copied()
            .unwrap_or(f64::NAN);
        let patch = patch_for(font_size);
        let detached = detached_styles(node, &chars[index], &patch);
        overlay(&mut chars[index], &patch);
        overlay(&mut chars[index], &detached);
    }
    for index in 1..length {
        if text[index] == u16::from(b'\n') {
            chars[index] = chars[index - 1].clone();
        }
    }
    let mut list: Vec<StyleRun> = Vec::new();
    for (index, style) in chars.into_iter().enumerate() {
        if let Some(previous) = list.last_mut()
            && style_eq(&previous.style, &style)
        {
            previous.length += 1.0;
        } else {
            list.push(StyleRun {
                start: index as f64,
                length: 1.0,
                style,
            });
        }
    }
    list.retain(|run| !is_empty(&run.style));
    without_redundant_overrides(node, list)
}

/// `textStyleChanges(node, changes)` (character-style.ts:243) without a size-dependent patch:
/// `changes` with the runs that no longer keep their own value of what it sets.
pub(crate) fn text_style_changes(node: &SceneNode, changes: &NodePatch) -> NodePatch {
    let changed: Vec<&str> = changes.keys();
    let mut keys: Vec<&str> = changed.clone();
    if changed.iter().any(|k| SHARED_TEXT_STYLE_FIELDS.contains(k)) {
        keys.push("textStyleId");
    }
    if changed.contains(&"fills") {
        keys.push("fillStyleId");
    }
    if changed.iter().any(|k| FACE_KEYS.contains(k)) {
        keys.push("fontStyle");
    }
    let list: Vec<StyleRun> = runs(node)
        .iter()
        .map(|run| {
            let mut run = run.clone();
            for key in &keys {
                remove_key(&mut run.style, key);
            }
            run
        })
        .collect();
    let mut updated = node.clone();
    fields::assign(&mut updated, changes);
    let style_runs = without_redundant_overrides(&updated, list);
    let mut out = changes.clone();
    out.put(NodeField::Styleruns(Slot::Value(style_runs)));
    out
}

/// `layerTextStyleChanges(node, changes)` (character-style.ts:270).
pub(crate) fn layer_text_style_changes(node: &SceneNode, changes: &NodePatch) -> NodePatch {
    let style = NodePatch(
        TEXT_STYLE_KEYS
            .iter()
            .filter_map(|key| changes.field(key).cloned())
            .collect(),
    );
    if kind(node) != "TEXT" || runs(node).is_empty() || style.0.is_empty() {
        return changes.clone();
    }
    changes.spread(&text_style_changes(node, &style))
}

/// `mixedTextStyleKeys(node, start, end)` (character-style.ts:283).
pub(crate) fn mixed_text_style_keys(node: &SceneNode, start: f64, end: f64) -> Vec<&'static str> {
    if kind(node) != "TEXT" || runs(node).is_empty() || end <= start {
        return Vec::new();
    }
    let base = node_style(node);
    let covering: Vec<(f64, f64, &CharacterStyleOverride)> = runs(node)
        .iter()
        .map(|run| {
            (
                js_max(start, run.start),
                js_min(end, run.start + run.length),
                &run.style,
            )
        })
        .filter(|(from, to, _)| to > from)
        .collect();
    let mut mixed = Vec::new();
    for key in TEXT_STYLE_KEYS {
        let mut first: Option<CharacterStyleOverride> = None;
        let mut differs = false;
        let mut consider = |value: CharacterStyleOverride| match &first {
            None => first = Some(value),
            Some(seen) => {
                if !key_eq(&value, seen, key) {
                    differs = true;
                }
            }
        };
        let mut cursor = start;
        for (from, to, style) in &covering {
            if *from > cursor {
                consider(only(&base, key));
            }
            consider(nullish_or(style, &base, key));
            cursor = js_max(cursor, *to);
        }
        if cursor < end {
            consider(only(&base, key));
        }
        if differs {
            mixed.push(key);
        }
    }
    mixed
}

// --- links (text/hyperlink.ts) -----------------------------------------------------------------

/// `HyperlinkSpan`: `text[start, end)` links to `link`.
#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub start: f64,
    pub end: f64,
    pub link: HyperlinkTarget,
}

/// `hyperlinkSpans(node)` (hyperlink.ts:55).
pub(crate) fn hyperlink_spans(node: &SceneNode) -> Vec<Span> {
    let length = text_units(node).len() as f64;
    let mut spans: Vec<Span> = Vec::new();
    for run in runs(node) {
        let Field::Value(Some(link)) = &run.style.hyperlink else {
            continue;
        };
        let start = js_min(run.start, length);
        let end = js_min(run.start + run.length, length);
        if end <= start {
            continue;
        }
        if let Some(previous) = spans.last_mut()
            && previous.end == start
            && previous.link == *link
        {
            previous.end = end;
        } else {
            spans.push(Span {
                start,
                end,
                link: link.clone(),
            });
        }
    }
    spans
}

/// What `hyperlinkInRange` returns.
pub(crate) enum RangeLink {
    None,
    Mixed,
    Link(HyperlinkTarget),
}

/// `hyperlinkInRange(node, start, end)` (hyperlink.ts:87).
pub(crate) fn hyperlink_in_range(node: &SceneNode, start: f64, end: f64) -> RangeLink {
    if end <= start {
        return RangeLink::None;
    }
    let covering: Vec<Span> = hyperlink_spans(node)
        .into_iter()
        .filter(|span| span.start < end && span.end > start)
        .collect();
    let Some(first) = covering.first() else {
        return RangeLink::None;
    };
    if covering.len() == 1 && first.start <= start && first.end >= end {
        RangeLink::Link(first.link.clone())
    } else {
        RangeLink::Mixed
    }
}

/// `hyperlinkSpanAt(node, index)` (hyperlink.ts:73).
pub(crate) fn hyperlink_span_at(node: &SceneNode, index: f64) -> Option<Span> {
    let spans = hyperlink_spans(node);
    spans
        .iter()
        .find(|span| span.start <= index && index < span.end)
        .or_else(|| spans.iter().find(|span| span.end == index))
        .cloned()
}

/// `unlinkedStretches(node, start, end)` (hyperlink.ts:136).
fn unlinked_stretches(node: &SceneNode, start: f64, end: f64) -> Vec<(f64, f64)> {
    let mut stretches = Vec::new();
    let mut cursor = start;
    for span in hyperlink_spans(node) {
        if span.end <= cursor || span.start >= end {
            continue;
        }
        if span.start > cursor {
            stretches.push((cursor, span.start));
        }
        cursor = js_max(cursor, span.end);
    }
    if cursor < end {
        stretches.push((cursor, end));
    }
    stretches
}

/// `styleRunsWithHyperlink(node, start, end, link, { underline })` (hyperlink.ts:112).
pub(crate) fn style_runs_with_hyperlink(
    node: &SceneNode,
    start: f64,
    end: f64,
    link: Option<HyperlinkTarget>,
    underline: bool,
) -> Vec<StyleRun> {
    let length = text_units(node).len() as f64;
    let from = js_max(0.0, js_min(start, length));
    let to = js_max(from, js_min(end, length));
    let patch = with_order(
        CharacterStyleOverride {
            hyperlink: Field::Value(link.clone()),
            ..Default::default()
        },
        &["hyperlink"],
    );
    let mut list = style_runs_with_patch(node, from, to, &patch);
    if link.is_none() || !underline {
        return list;
    }
    let underline = with_order(
        CharacterStyleOverride {
            text_decoration: Field::Value(TextDecoration::Underline),
            ..Default::default()
        },
        &["textDecoration"],
    );
    for (left, right) in unlinked_stretches(node, from, to) {
        let mut with_runs = node.clone();
        with_runs.style_runs = Field::Value(list);
        list = style_runs_with_patch(&with_runs, left, right, &underline);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_min_max_keep_nan_and_signed_zero() {
        assert!(js_max(f64::NAN, 1.0).is_nan());
        assert!(js_min(0.0, -0.0).is_sign_negative());
        assert!(!js_max(-0.0, 0.0).is_sign_negative());
        assert_eq!(js_max(2.0, 3.0), 3.0);
    }

    #[test]
    fn element_indexes_skip_fractions_and_negatives() {
        assert_eq!(element_indexes(-1.0, 3.0, 2), vec![0, 1]);
        assert!(element_indexes(1.5, 3.5, 9).is_empty());
        assert!(element_indexes(f64::NAN, 3.0, 9).is_empty());
    }

    #[test]
    fn style_equality_ignores_text_length_key_order() {
        use scene_graph::types::{KeyOrder, TextLength, TextLengthOrders, TextLengthUnit};
        let a = CharacterStyleOverride {
            letter_spacing: Field::Value(TextLength {
                unit: TextLengthUnit::Pixels,
                value: 4.0,
            }),
            text_length_orders: TextLengthOrders {
                letter_spacing: KeyOrder(vec!["unit", "value"]),
                ..Default::default()
            },
            ..Default::default()
        };
        let b = CharacterStyleOverride {
            letter_spacing: Field::Value(TextLength {
                unit: TextLengthUnit::Pixels,
                value: 4.0,
            }),
            text_length_orders: TextLengthOrders {
                letter_spacing: KeyOrder(vec!["value", "unit"]),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(style_eq(&a, &b));
    }

    #[test]
    fn overlay_copies_undefined_members() {
        let mut a = CharacterStyleOverride {
            font_size: Field::Value(3.0),
            ..Default::default()
        };
        let b = CharacterStyleOverride {
            font_size: Field::Undefined,
            italic: Field::Value(true),
            ..Default::default()
        };
        overlay(&mut a, &b);
        assert_eq!(a.font_size, Field::Undefined);
        assert_eq!(a.italic, Field::Value(true));
        assert!(!is_empty(&a));
    }
}
