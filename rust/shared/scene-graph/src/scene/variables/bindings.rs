//! Bound numbers and effect colors as a node's modes resolve them (`variables/bindings.ts`):
//! `resolvedNumericBindings` and `resolvedEffectColorBindings`, on the node readers of
//! `resolve.rs`.

use super::commands::{
    NUMERIC_FIELDS, effect_binding_target, effect_color_binding_target, effect_type, has_override,
    layout_grid_binding_target,
};
use super::resolve::Fallback;
use crate::scene::fields::{PatchExt, get};
use crate::scene::rules::normalize_effects;
use crate::scene::values::deep_eq;
use crate::scene::{Graph, kind_of};
use crate::types::{
    Color, Effect, Field, JsString, KeyOrder, LayoutGrid, NodeField, NodePatch, OrderedLength,
    SceneNode, Slot, TextLength, TextLengthUnit, Vector,
};

/// A numeric binding field holding `value`, as `boundNumberValue` gives it (bindings.ts:74): a
/// line height or letter spacing in pixels.
fn numeric_field(name: &str, value: f64) -> Option<NodeField> {
    let px = || TextLength {
        unit: TextLengthUnit::Pixels,
        value,
    };
    let v = Slot::Value(value);
    let o = Slot::Value(Some(value));
    Some(match name {
        "opacity" => NodeField::Opacity(v),
        "width" => NodeField::Width(v),
        "height" => NodeField::Height(v),
        "minWidth" => NodeField::Minwidth(o),
        "maxWidth" => NodeField::Maxwidth(o),
        "minHeight" => NodeField::Minheight(o),
        "maxHeight" => NodeField::Maxheight(o),
        "x" => NodeField::X(v),
        "y" => NodeField::Y(v),
        "rotation" => NodeField::Rotation(v),
        "cornerRadius" => NodeField::Cornerradius(v),
        "topLeftRadius" => NodeField::Topleftradius(v),
        "topRightRadius" => NodeField::Toprightradius(v),
        "bottomLeftRadius" => NodeField::Bottomleftradius(v),
        "bottomRightRadius" => NodeField::Bottomrightradius(v),
        "strokeWeight" => NodeField::Strokeweight(v),
        "borderTopWeight" => NodeField::Bordertopweight(v),
        "borderBottomWeight" => NodeField::Borderbottomweight(v),
        "borderLeftWeight" => NodeField::Borderleftweight(v),
        "borderRightWeight" => NodeField::Borderrightweight(v),
        "fontSize" => NodeField::Fontsize(v),
        "fontWeight" => NodeField::Fontweight(v),
        "letterSpacing" => NodeField::Letterspacing(Slot::Value(OrderedLength {
            length: px(),
            key_order: KeyOrder(vec!["value", "unit"]),
        })),
        "lineHeight" => NodeField::Lineheight(Slot::Value(Some(OrderedLength {
            length: px(),
            key_order: KeyOrder(vec!["value", "unit"]),
        }))),
        "paddingLeft" => NodeField::Paddingleft(v),
        "paddingRight" => NodeField::Paddingright(v),
        "paddingTop" => NodeField::Paddingtop(v),
        "paddingBottom" => NodeField::Paddingbottom(v),
        "itemSpacing" => NodeField::Itemspacing(v),
        "counterAxisSpacing" => NodeField::Counteraxisspacing(v),
        "gridRowGap" => NodeField::Gridrowgap(v),
        "gridColumnGap" => NodeField::Gridcolumngap(v),
        "paragraphSpacing" => NodeField::Paragraphspacing(v),
        "paragraphIndent" => NodeField::Paragraphindent(v),
        _ => return None,
    })
}

/// `list.at(index)` for an index the binding path spelled.
fn at<T>(list: &[T], index: f64) -> Option<&T> {
    if index.fract() != 0.0 || index < 0.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked whole and non-negative"
    )]
    list.get(index as usize)
}

fn set_at<T>(list: &mut [T], index: f64, value: T) {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`at` found it"
    )]
    if let Some(slot) = list.get_mut(index as usize) {
        *slot = value;
    }
}

/// es-toolkit `isEqual` of two colors.
fn same_color(a: &Color, b: &Color) -> bool {
    let eq = |x: f64, y: f64| x == y || (x.is_nan() && y.is_nan());
    eq(a.r, b.r) && eq(a.g, b.g) && eq(a.b, b.b) && eq(a.a, b.a)
}

fn effect_color(effect: &Effect) -> Option<&Color> {
    match effect {
        Effect::ShadowEffect(e) => Some(&e.color),
        Effect::NoiseEffect(e) => Some(&e.color),
        Effect::TextureEffect(e) => Some(&e.color),
        Effect::ShaderEffect(_) => None,
    }
}

fn with_color(effect: &Effect, color: Color) -> Effect {
    let mut next = effect.clone();
    match &mut next {
        Effect::ShadowEffect(e) => e.color = color,
        Effect::NoiseEffect(e) => e.color = color,
        Effect::TextureEffect(e) => e.color = color,
        Effect::ShaderEffect(_) => {}
    }
    next
}

/// `copyEffects(node.effects)` (copy.ts): each effect copied with a finite offset.
fn copy_effects(node: &SceneNode) -> Vec<Effect> {
    let mut effects = effects_of(node).to_vec();
    normalize_effects(&mut effects);
    effects
}

/// `copyLayoutGrids(grids)` (copy.ts:140): a grid without a color gets an undefined one.
fn copy_layout_grids(grids: &[LayoutGrid]) -> Vec<LayoutGrid> {
    grids
        .iter()
        .map(|grid| {
            let mut copy = grid.clone();
            if !matches!(copy.color, Field::Value(_)) {
                copy.color = Field::Undefined;
            }
            copy
        })
        .collect()
}

fn effects_of(node: &SceneNode) -> &[Effect] {
    node.effects.value().map_or(&[][..], Vec::as_slice)
}

fn bindings_of(node: &SceneNode) -> Vec<(JsString, JsString)> {
    node.bound_variables
        .value()
        .map(|record| record.0.clone())
        .unwrap_or_default()
}

impl Graph {
    /// `overriddenInInstance(graph, nodeId, field)` (bindings.ts:68).
    fn overridden_in_instance(&self, node_id: &JsString, field: &str) -> bool {
        let Some(instance) = self.closest_node(node_id, |n| kind_of(n) == "INSTANCE") else {
            return false;
        };
        let id = instance.id.value().cloned().unwrap_or_default();
        instance
            .instance_overrides
            .value()
            .is_some_and(|state| has_override(state, &id, node_id, field))
    }

    /// `resolvedNumericBindings(graph, node, fallback)` (bindings.ts:95): the numbers, shadow
    /// effects and layout grids `node`'s bindings resolve to in its modes, for the fields whose
    /// stored value differs. `node` may hold changes the graph does not have yet; its modes are
    /// the graph's.
    pub fn resolved_numeric_bindings(&self, node: &SceneNode, fallback: Fallback) -> NodePatch {
        let id = node.id.value().cloned().unwrap_or_default();
        let mut updates = NodePatch::default();
        for (field, variable_id) in bindings_of(node) {
            let name = field.to_string();
            if !NUMERIC_FIELDS.contains(&name.as_str()) {
                continue;
            }
            if (name == "width" || name == "height") && self.overridden_in_instance(&id, &name) {
                continue;
            }
            let Some(value) = self.node_number(&id, &variable_id, fallback) else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let scale = node
                .variable_binding_scales
                .value()
                .and_then(|scales| scales.get(&name))
                .and_then(|slot| match slot {
                    Slot::Value(n) => Some(*n),
                    Slot::Undefined => None,
                })
                .unwrap_or(1.0);
            let effective = value * scale;
            if !effective.is_finite() {
                continue;
            }
            let effective = if name == "opacity" {
                effective.clamp(0.0, 1.0)
            } else {
                effective
            };
            let Some(next) = numeric_field(&name, effective) else {
                continue;
            };
            if !deep_eq(get(node, &name).as_ref(), Some(&next)) {
                updates.put(next);
            }
        }
        if let Some(effects) = self.next_effects_from_bindings(node, &id, fallback) {
            updates.put(NodeField::Effects(Slot::Value(effects)));
        }
        if let Some(grids) = self.next_layout_grids_from_bindings(node, &id, fallback) {
            updates.put(NodeField::Layoutgrids(Slot::Value(grids)));
        }
        updates
    }

    /// `resolvedEffectColorBindings(graph, node)` (bindings.ts:132).
    pub fn resolved_effect_color_bindings(&self, node: &SceneNode) -> Option<Vec<Effect>> {
        let id = node.id.value().cloned().unwrap_or_default();
        let mut next: Option<Vec<Effect>> = None;
        for (field, variable_id) in bindings_of(node) {
            let Some(index) = effect_color_binding_target(&field.to_string()) else {
                continue;
            };
            let Some(color) = self.node_color(&id, &variable_id) else {
                continue;
            };
            let list = next.as_deref().unwrap_or(effects_of(node));
            let Some(effect) = at(list, index) else {
                continue;
            };
            let Some(current) = effect_color(effect) else {
                continue;
            };
            if same_color(current, &color) {
                continue;
            }
            let changed = with_color(effect, color);
            let list = next.get_or_insert_with(|| copy_effects(node));
            set_at(list, index, changed);
        }
        next
    }

    /// `nextEffectsFromBindings(node, reader)` (bindings.ts:151).
    fn next_effects_from_bindings(
        &self,
        node: &SceneNode,
        id: &JsString,
        fallback: Fallback,
    ) -> Option<Vec<Effect>> {
        let mut next: Option<Vec<Effect>> = None;
        for (field, variable_id) in bindings_of(node) {
            let text = field.to_string();
            let Some((index, target)) = effect_binding_target(&text) else {
                continue;
            };
            let list = next.as_deref().unwrap_or(effects_of(node));
            let Some(Effect::ShadowEffect(shadow)) = at(list, index) else {
                continue;
            };
            if !matches!(
                effect_type(&Effect::ShadowEffect(shadow.clone())),
                "DROP_SHADOW" | "INNER_SHADOW"
            ) {
                continue;
            }
            let Some(value) = self.node_number(id, &variable_id, fallback) else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let mut changed = shadow.clone();
            match target {
                "radius" => changed.radius = value.max(0.0),
                "spread" => changed.spread = value,
                "offsetX" => {
                    changed.offset = Vector {
                        x: value,
                        ..shadow.offset.clone()
                    }
                }
                _ => {
                    changed.offset = Vector {
                        y: value,
                        ..shadow.offset.clone()
                    }
                }
            }
            let same = deep_eq(
                Some(&NodeField::Effects(Slot::Value(vec![
                    Effect::ShadowEffect(shadow.clone()),
                ]))),
                Some(&NodeField::Effects(Slot::Value(vec![
                    Effect::ShadowEffect(changed.clone()),
                ]))),
            );
            if same {
                continue;
            }
            let list = next.get_or_insert_with(|| copy_effects(node));
            set_at(list, index, Effect::ShadowEffect(changed));
        }
        next
    }

    /// `nextLayoutGridsFromBindings(node, reader)` (bindings.ts:186).
    fn next_layout_grids_from_bindings(
        &self,
        node: &SceneNode,
        id: &JsString,
        fallback: Fallback,
    ) -> Option<Vec<LayoutGrid>> {
        let grids = node.layout_grids.value().map_or(&[][..], Vec::as_slice);
        let mut next: Option<Vec<LayoutGrid>> = None;
        for (field, variable_id) in bindings_of(node) {
            let text = field.to_string();
            let Some(index) = layout_grid_binding_target(&text) else {
                continue;
            };
            let Some(current) = at(next.as_deref().unwrap_or(grids), index).cloned() else {
                continue;
            };
            let Some(value) = self.node_number(id, &variable_id, fallback) else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let mut changed = current.clone();
            match text.rsplit('/').next().unwrap_or_default() {
                "count" => changed.count = Field::Value(Some(js_round(value).max(1.0))),
                "gutterSize" => changed.gutter_size = Field::Value(value.max(0.0)),
                "offset" => changed.offset = Field::Value(value.max(0.0)),
                _ => changed.section_size = Field::Value(value.max(0.0)),
            }
            let same = deep_eq(
                Some(&NodeField::Layoutgrids(Slot::Value(vec![current]))),
                Some(&NodeField::Layoutgrids(Slot::Value(vec![changed.clone()]))),
            );
            if same {
                continue;
            }
            let list = next.get_or_insert_with(|| copy_layout_grids(grids));
            set_at(list, index, changed);
        }
        next
    }
}

/// `Math.round(value)`.
fn js_round(value: f64) -> f64 {
    crate::scene::polygon::js_round(value)
}
