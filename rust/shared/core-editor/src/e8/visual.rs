//! More layer proxy accessors: `accessors/visual.ts` (blend, clip, corners, overflow, style ids),
//! `accessors/shape.ts` (point count, inner radius, arc), the rest of `accessors/basic.ts`
//! (rotation, transforms, bounds, annotations) and the mask members of `proxy.ts`.

use ferrigura_jsmath::node::atan2;
use scene_graph::matrix::{Mat3, multiply, rotated};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use super::node::{container_transform, finite_number, fit_groups_around, js_string};
use super::value::{self, OtherKind, V, obj, s, units};
use super::{error, unported};
use crate::{Editor, R, kind, truthy_parent};

const OVERFLOW_DIRECTIONS: [&str; 4] = ["NONE", "HORIZONTAL", "VERTICAL", "BOTH"];
const SCROLL_BEHAVIORS: [&str; 3] = ["SCROLLS", "FIXED", "STICKY_SCROLLS"];
const CORNERS: [&str; 4] = [
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
];
const TRANSFORM_FIELDS: [&str; 5] = ["x", "y", "rotation", "flipX", "flipY"];
const MAX_POINT_COUNT: f64 = 60.0;

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `figmaRotation(matrix)` (geometry/figma.ts).
pub(super) fn figma_rotation(m: &Mat3) -> f64 {
    let degrees = (atan2(-m[3], m[0]) * 180.0) / std::f64::consts::PI;
    let rounded = js_round(degrees * 1e6) / 1e6;
    if (degrees - rounded).abs() < 1e-9 {
        rounded + 0.0
    } else {
        degrees
    }
}

/// `withFigmaRotation(matrix, degrees)` (transform.ts).
fn with_figma_rotation(m: &Mat3, degrees: f64) -> Mat3 {
    let turn = rotated(
        ((figma_rotation(m) - degrees) * std::f64::consts::PI) / 180.0,
        0.0,
        0.0,
    );
    let linear = multiply(&turn, &[m[0], m[1], 0.0, m[3], m[4], 0.0, 0.0, 0.0, 1.0]);
    [
        linear[0], linear[1], m[2], linear[3], linear[4], m[5], 0.0, 0.0, 1.0,
    ]
}

/// `cleanTransformValue(value)` (basic.ts).
fn clean(v: f64) -> f64 {
    if v.abs() < 1e-12 {
        return 0.0;
    }
    let nearest = js_round(v);
    if (v - nearest).abs() < 1e-12 {
        nearest
    } else {
        v
    }
}

/// `figmaTransform(matrix)` (basic.ts).
fn figma_transform(m: &[f64]) -> V {
    let row = |a: usize| V::Arr((a..a + 3).map(|i| V::Num(clean(m[i]))).collect());
    V::Arr(vec![row(0), row(3)])
}

/// `node.source.fig.rawTransform` as its six numbers, when set.
fn raw_transform(node: &SceneNode) -> Option<[f64; 6]> {
    let source = value::node_field(node, "source");
    let t = source.get("fig").get("rawTransform");
    if !matches!(t, V::Obj(_)) {
        return None;
    }
    let n = |k: &str| match t.get(k) {
        V::Num(n) => n,
        _ => f64::NAN,
    };
    Some([n("m00"), n("m01"), n("m02"), n("m10"), n("m11"), n("m12")])
}

/// `preservesRawTransform(node)` (basic.ts).
fn preserves_raw_transform(node: &SceneNode) -> bool {
    let V::Arr(edited) = value::node_field(node, "source").get("editedFields") else {
        return true;
    };
    !edited
        .iter()
        .any(|f| TRANSFORM_FIELDS.iter().any(|t| f.same(&s(t))))
}

/// `received(value)` (messages.ts).
fn received(v: &V) -> &'static str {
    match v {
        V::Num(n) if n.is_nan() => "nan",
        V::Arr(_) => "array",
        V::Null => "null",
        other => other.type_name(),
    }
}

/// `numberProblem(value, at)` (messages.ts).
fn number_problem(v: &V, at: &str) -> Option<String> {
    match v {
        V::Num(n) if !n.is_nan() => None,
        V::Undef => Some(format!("Required value missing{at}")),
        V::Num(_) => Some(format!("Expected number, received NaN{at}")),
        other => Some(format!("Expected number, received {}{at}", received(other))),
    }
}

/// `ratioProblem(value, at)` (shape.ts).
fn ratio_problem(n: f64, at: &str) -> Option<String> {
    if n < 0.0 {
        return Some(format!("Too small: expected number to be >=0{at}"));
    }
    if n > 1.0 {
        return Some(format!("Too big: expected number to be <=1{at}"));
    }
    None
}

/// `invalid(method, problem, property)` (messages.ts).
fn invalid_value(method: &str, problem: &str, property: &str) -> String {
    error(format!(
        "in {method}: Property \"{property}\" failed validation: {problem}"
    ))
}

fn num_of(v: &V) -> f64 {
    match v {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

/// Which instance accessors `installShapeNodeProxyAccessors` gave a proxy made for `kind`.
fn has_shape_accessor(kind: Option<&str>, prop: &str) -> bool {
    match prop {
        "pointCount" => matches!(kind, Some("POLYGON" | "STAR")),
        "innerRadius" => kind == Some("STAR"),
        "arcData" => kind == Some("ELLIPSE"),
        _ => false,
    }
}

impl Editor {
    fn wrapped_kind(&mut self, id: &JsString) -> R<Option<String>> {
        Ok(self.api()?.cache.get(id).cloned().flatten())
    }

    pub(super) fn visual_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        if matches!(prop, "pointCount" | "innerRadius" | "arcData") {
            let made_for = self.wrapped_kind(id)?;
            if !has_shape_accessor(made_for.as_deref(), prop) {
                return self.plain_get(id, prop);
            }
            let node = self.raw(g, id)?;
            return Ok(match prop {
                "pointCount" => value::node_field(&node, "pointCount"),
                "innerRadius" => value::node_field(&node, "starInnerRadius"),
                _ => match value::node_field(&node, "arcData") {
                    V::Null | V::Undef => obj(vec![
                        ("startingAngle", V::Num(0.0)),
                        ("endingAngle", V::Num(2.0 * std::f64::consts::PI)),
                        ("innerRadius", V::Num(0.0)),
                    ]),
                    arc => arc,
                },
            });
        }
        match prop {
            "blendMode" | "clipsContent" | "overflowDirection" | "scrollBehavior"
            | "topLeftRadius" | "topRightRadius" | "bottomLeftRadius" | "bottomRightRadius"
            | "cornerSmoothing" | "booleanOperation" => {
                let node = self.raw(g, id)?;
                Ok(value::node_field(&node, prop))
            }
            "strokeWeight" | "strokeAlign" | "dashPattern" | "strokeJoin" => {
                let node = self.stroke_owner(g, id)?;
                Ok(match prop {
                    "strokeWeight" | "strokeAlign" => {
                        let first = match value::node_field(&node, "strokes") {
                            V::Arr(items) => items.first().cloned(),
                            _ => None,
                        };
                        let key = if prop == "strokeWeight" {
                            "weight"
                        } else {
                            "align"
                        };
                        match first.map(|f| f.get(key)) {
                            Some(v) if !matches!(v, V::Undef | V::Null) => v,
                            _ => value::node_field(&node, prop),
                        }
                    }
                    _ => value::node_field(&node, prop),
                })
            }
            "strokeCap" | "strokeMiterLimit" => {
                let node = self.raw(g, id)?;
                Ok(value::node_field(&node, prop))
            }
            "strokeTopWeight" | "strokeBottomWeight" | "strokeLeftWeight" | "strokeRightWeight" => {
                let node = self.raw(g, id)?;
                Ok(value::node_field(&node, &border_field(prop)))
            }
            "boundVariables" => {
                let node = self.raw(g, id)?;
                Ok(figma_bound_variables(&node))
            }
            "effects" => {
                let node = self.raw(g, id)?;
                let V::Arr(effects) = value::node_field(&node, "effects") else {
                    return Ok(V::Arr(Vec::new()));
                };
                Ok(V::Arr(
                    effects
                        .iter()
                        .filter(|e| !e.get("type").same(&s("SHADER")))
                        .map(to_figma_effect)
                        .collect(),
                ))
            }
            "fills" | "strokes" => {
                let node = if prop == "strokes" {
                    self.stroke_owner(g, id)?
                } else {
                    self.raw(g, id)?
                };
                if prop == "fills" && kind(&node) == "TEXT" {
                    // `getTextStyle(node, 'fills')`: every character's fills, or `mixed`.
                    return text_fills(&node);
                }
                figma_paints(&node, prop)
            }
            "fillStyleId" => {
                let node = self.raw(g, id)?;
                // Text reads `getTextStyle(node, 'fillStyleId')`: every character's, or `mixed`.
                if kind(&node) == "TEXT" {
                    let fonts_rc = self.e10.font_manager.clone();
                    let fonts = fonts_rc.borrow();
                    return super::text::get_text_style(&fonts, &node, "fillStyleId");
                }
                Ok(match value::node_field(&node, "fillStyleId") {
                    V::Null | V::Undef => s(""),
                    other => other,
                })
            }
            "cornerRadius" => {
                let node = self.raw(g, id)?;
                let read = |k: &str| value::node_field(&node, k);
                if !read("independentCorners").truthy() {
                    return Ok(read("cornerRadius"));
                }
                let top_left = read("topLeftRadius");
                let agree = ["topRightRadius", "bottomLeftRadius", "bottomRightRadius"]
                    .iter()
                    .all(|k| matches!((read(k), &top_left), (V::Num(a), V::Num(b)) if a == *b));
                Ok(if agree { top_left } else { V::Mixed })
            }
            "rotation" => {
                let node = self.raw(g, id)?;
                if let Some(t) = raw_transform(&node)
                    && preserves_raw_transform(&node)
                {
                    return Ok(V::Num(atan2(-t[3], t[0]) * (180.0 / std::f64::consts::PI)));
                }
                Ok(V::Num(figma_rotation(&container_transform(g, &node))))
            }
            "relativeTransform" => {
                self.flush_pending_layout(g)?;
                let node = self.raw(g, id)?;
                let in_group = truthy_parent(&node)
                    .and_then(|p| g.node(p))
                    .is_some_and(|p| matches!(kind(p), "GROUP" | "BOOLEAN_OPERATION"));
                if !in_group
                    && let Some(t) = raw_transform(&node)
                    && preserves_raw_transform(&node)
                {
                    return Ok(figma_transform(&t));
                }
                Ok(figma_transform(&container_transform(g, &node)))
            }
            "absoluteTransform" => {
                self.flush_pending_layout(g)?;
                let node = self.raw(g, id)?;
                Ok(figma_transform(&g.world_matrix_of(&node)))
            }
            "absoluteBoundingBox" => {
                self.flush_pending_layout(g)?;
                let node = self.raw(g, id)?;
                let b = g.axis_aligned_world_bounds(&node);
                Ok(obj(vec![
                    ("x", V::Num(b.x)),
                    ("y", V::Num(b.y)),
                    ("width", V::Num(b.width)),
                    ("height", V::Num(b.height)),
                ]))
            }
            "annotations" => {
                let node = self.raw(g, id)?;
                let V::Arr(list) = value::node_field(&node, "annotations") else {
                    return Ok(V::Arr(Vec::new()));
                };
                Ok(V::Arr(
                    list.iter()
                        .map(|a| {
                            let properties = match a.get("properties") {
                                V::Arr(items) => {
                                    items.into_iter().map(|t| obj(vec![("type", t)])).collect()
                                }
                                _ => Vec::new(),
                            };
                            let mut fields = vec![("properties", V::Arr(properties))];
                            for key in ["label", "labelMarkdown", "categoryId"] {
                                let v = a.get(key);
                                if v.truthy() {
                                    fields.push((key, v));
                                }
                            }
                            obj(fields)
                        })
                        .collect(),
                ))
            }
            _ => self.layout_get(g, id, prop),
        }
    }

    pub(super) fn visual_set(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        prop: &str,
        value: V,
    ) -> R<()> {
        if matches!(prop, "fills" | "strokes") {
            return self.paint_set(g, id, prop, value);
        }
        if prop == "effects" {
            return self.effects_set(g, id, value);
        }
        if matches!(prop, "pointCount" | "innerRadius" | "arcData") {
            let made_for = self.wrapped_kind(id)?;
            if !has_shape_accessor(made_for.as_deref(), prop) {
                return self.plain_set(id, prop, value);
            }
            let change = match prop {
                "pointCount" => {
                    let problem = number_problem(&value, "").or_else(|| {
                        let n = num_of(&value);
                        if n.fract() != 0.0 || !n.is_finite() {
                            Some("Expected int, received number".to_owned())
                        } else if n < 3.0 {
                            Some("Too small: expected number to be >=3".to_owned())
                        } else {
                            None
                        }
                    });
                    if let Some(problem) = problem {
                        return Err(invalid_value("set_pointCount", &problem, "pointCount"));
                    }
                    ("pointCount", V::Num(num_of(&value).min(MAX_POINT_COUNT)))
                }
                "innerRadius" => {
                    if let Some(problem) =
                        number_problem(&value, "").or_else(|| ratio_problem(num_of(&value), ""))
                    {
                        return Err(invalid_value("set_innerRadius", &problem, "innerRadius"));
                    }
                    ("starInnerRadius", value)
                }
                _ => ("arcData", parse_arc_data(&value)?),
            };
            return self.edit_node(g, id, vec![(units(change.0), change.1)]);
        }
        match prop {
            "blendMode" | "clipsContent" => self.edit_node(g, id, vec![(units(prop), value)]),
            "annotations" => {
                let items = match &value {
                    V::Arr(items) => items.clone(),
                    V::Undef | V::Null => {
                        return Err(super::type_error(format!(
                            "Cannot read properties of {} (reading 'map')",
                            value.js_string()
                        )));
                    }
                    V::Obj(_) | V::Str(_) | V::Num(_) | V::Bool(_) => {
                        return Err(super::type_error("value.map is not a function"));
                    }
                    V::Other(_) | V::Func | V::Bytes(_) | V::Node(_) | V::Mixed => {
                        return Err(super::type_error("value.map is not a function"));
                    }
                };
                let plain = self.api()?.plain.clone();
                // `item[key]`; a proxy has only the plain properties a script assigned it.
                let member = |item: &V, key: &str| -> R<V> {
                    match item {
                        V::Node(proxy) => Ok(plain
                            .get(&(proxy.clone(), key.to_owned()))
                            .cloned()
                            .unwrap_or(V::Undef)),
                        V::Undef | V::Null | V::Obj(_) => super::layout::read_member(item, key),
                        V::Str(_) | V::Num(_) | V::Bool(_) | V::Arr(_) => Ok(V::Undef),
                        _ => Ok(V::Undef),
                    }
                };
                let mut out = Vec::new();
                for annotation in items {
                    let label = member(&annotation, "label")?;
                    let markdown = member(&annotation, "labelMarkdown")?;
                    let properties = match member(&annotation, "properties")? {
                        V::Undef | V::Null => Vec::new(),
                        V::Arr(list) => list
                            .iter()
                            .map(|p| member(p, "type"))
                            .collect::<R<Vec<V>>>()?,
                        V::Obj(_) | V::Str(_) | V::Num(_) | V::Bool(_) | V::Node(_) => {
                            return Err(super::type_error(
                                "(annotation.properties ?? []).map is not a function",
                            ));
                        }
                        V::Other(_) | V::Func | V::Bytes(_) | V::Mixed => {
                            return Err(super::type_error(
                                "(annotation.properties ?? []).map is not a function",
                            ));
                        }
                    };
                    let or = |v: V, fallback: V| match v {
                        V::Undef | V::Null => fallback,
                        other => other,
                    };
                    out.push(obj(vec![
                        ("label", or(label.clone(), s(""))),
                        ("labelMarkdown", or(markdown, or(label, s("")))),
                        ("properties", V::Arr(properties)),
                        (
                            "categoryId",
                            or(member(&annotation, "categoryId")?, V::Null),
                        ),
                    ]));
                }
                super::layout::typed_edit(self, g, id, vec![("annotations", V::Arr(out))])
            }
            "strokeWeight" => {
                let owner = crate::node_id(&self.stroke_owner(g, id)?);
                let weight = finite_number(g, &value, prop, "set_strokeWeight")?;
                graph_update(g, &owner, vec![("strokeWeight", V::Num(weight))])
            }
            "strokeAlign" => {
                let owner = crate::node_id(&self.stroke_owner(g, id)?);
                graph_update(g, &owner, vec![("strokeAlign", value)])
            }
            "dashPattern" => {
                let owner = crate::node_id(&self.stroke_owner(g, id)?);
                let dashes = dash_pattern_values(g, &value)?;
                self.edit_node(g, &owner, vec![(units("dashPattern"), dashes)])
            }
            "strokeCap" | "strokeJoin" => {
                let node = if prop == "strokeCap" {
                    self.raw(g, id)?
                } else {
                    self.stroke_owner(g, id)?
                };
                let key = if prop == "strokeCap" { "cap" } else { "join" };
                let strokes = match value::node_field(&node, "strokes") {
                    V::Arr(items) => V::Arr(
                        items
                            .into_iter()
                            .map(|stroke| {
                                let mut fields = match stroke {
                                    V::Obj(fields) => fields,
                                    _ => Vec::new(),
                                };
                                value::assign(&mut fields, &obj(vec![(key, value.clone())]));
                                V::Obj(fields)
                            })
                            .collect(),
                    ),
                    _ => V::Arr(Vec::new()),
                };
                let target = if prop == "strokeCap" {
                    id.clone()
                } else {
                    crate::node_id(&node)
                };
                self.edit_node(
                    g,
                    &target,
                    vec![(units(prop), value), (units("strokes"), strokes)],
                )
            }
            "strokeMiterLimit" => {
                let n = finite_number(g, &value, prop, "set_strokeMiterLimit")?;
                self.edit_node(g, id, vec![(units(prop), V::Num(n))])
            }
            "strokeTopWeight" | "strokeBottomWeight" | "strokeLeftWeight" | "strokeRightWeight" => {
                let n = finite_number(g, &value, prop, &format!("set_{prop}"))?;
                let field = border_field(prop);
                graph_update(
                    g,
                    id,
                    vec![
                        (field.as_str(), V::Num(n)),
                        ("independentStrokeWeights", V::Bool(true)),
                    ],
                )
            }
            "cornerSmoothing" => {
                let n = finite_number(g, &value, prop, "set_cornerSmoothing")?;
                self.edit_node(g, id, vec![(units(prop), V::Num(n))])
            }
            "cornerRadius" => {
                if matches!(value, V::Mixed) {
                    return Ok(());
                }
                let n = finite_number(g, &value, prop, "set_cornerRadius")?;
                let mut fields = vec![(units("cornerRadius"), V::Num(n))];
                for corner in [
                    "topLeftRadius",
                    "topRightRadius",
                    "bottomRightRadius",
                    "bottomLeftRadius",
                ] {
                    fields.push((units(corner), V::Num(n)));
                }
                fields.push((units("independentCorners"), V::Bool(false)));
                self.edit_node(g, id, fields)
            }
            "topLeftRadius" | "topRightRadius" | "bottomLeftRadius" | "bottomRightRadius" => {
                let node = self.raw(g, id)?;
                let mut fields = independent_corner_changes(&node)?;
                let n = finite_number(g, &value, prop, &format!("set_{prop}"))?;
                value::assign(&mut fields, &obj(vec![(prop, V::Num(n))]));
                self.edit_node(g, id, fields)
            }
            "overflowDirection" => {
                let node = self.raw(g, id)?;
                if !matches!(kind(&node), "FRAME" | "COMPONENT" | "INSTANCE") {
                    let name = js_string(g, &value::node_field(&node, "name"))?;
                    return Err(error(format!(
                        "in set_overflowDirection: Only a frame, component or instance scrolls; {} \"{name}\" cannot",
                        kind(&node)
                    )));
                }
                let checked = checked_enum(g, &value, &OVERFLOW_DIRECTIONS, "overflowDirection")?;
                self.edit_node(g, id, vec![(units(prop), checked)])
            }
            "scrollBehavior" => {
                let checked = checked_enum(g, &value, &SCROLL_BEHAVIORS, "scrollBehavior")?;
                self.edit_node(g, id, vec![(units(prop), checked)])
            }
            "fillStyleId" => {
                let node = self.raw(g, id)?;
                let stored = if value.truthy() { value } else { V::Null };
                if kind(&node) == "TEXT" {
                    // `textStyleChanges(node, { fillStyleId })`: every range leaves its own.
                    let change = V::Obj(vec![(units("fillStyleId"), stored)]);
                    let patch = value::to_patch(&change)?;
                    let changes = crate::e6::text_style_changes(&node, &patch);
                    let V::Obj(fields) = value::from_patch(&changes) else {
                        return Ok(());
                    };
                    return self.edit_node(g, id, fields);
                }
                self.edit_node(g, id, vec![(units("fillStyleId"), stored)])
            }
            "isMask" => {
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, "isMask", "is-mask")?;
                Self::proxy_update(g, id, obj(vec![("isMask", value)]))?;
                let parent = truthy_parent(&self.raw(g, id)?).cloned();
                fit_groups_around(g, parent.as_ref())
            }
            "maskType" => {
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, "maskType", "mask-type")?;
                Self::proxy_update(g, id, obj(vec![("maskType", value)]))
            }
            "booleanOperation" => {
                if kind(&self.raw(g, id)?) != "BOOLEAN_OPERATION" {
                    return Ok(());
                }
                Self::proxy_update(g, id, obj(vec![("booleanOperation", value)]))
            }
            "rotation" => {
                let n = finite_number(g, &value, "rotation", "set_rotation")?;
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, "rotation", "relative-transform")?;
                self.set_transform(g, id, |m| with_figma_rotation(&m, n))
            }
            "relativeTransform" => {
                let (first, second) = finite_transform(g, &value)?;
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(
                    g,
                    &node,
                    "relativeTransform",
                    "relative-transform",
                )?;
                let complete = first.iter().chain(second.iter()).all(Option::is_some);
                let cell = |value: Option<f64>| value.unwrap_or(0.0);
                if complete {
                    self.set_transform(g, id, |_| {
                        [
                            cell(first[0]),
                            cell(first[1]),
                            cell(first[2]),
                            cell(second[0]),
                            cell(second[1]),
                            cell(second[2]),
                            0.0,
                            0.0,
                            1.0,
                        ]
                    })
                } else {
                    // A row shorter than three cells leaves a translation undefined: Figma's
                    // `updateNode` drops it, and only the rotation and flips are written.
                    self.set_orientation(
                        g,
                        id,
                        [
                            cell(first[0]),
                            cell(first[1]),
                            0.0,
                            cell(second[0]),
                            cell(second[1]),
                            0.0,
                            0.0,
                            0.0,
                            1.0,
                        ],
                    )
                }
            }
            _ => self.layout_set(g, id, prop, value),
        }
    }

    /// `raw(strokeOwner(this))` (accessor-utils.ts): a connector strokes its line sublayer.
    pub(super) fn stroke_owner(&mut self, g: &mut Graph, id: &JsString) -> R<SceneNode> {
        let node = self.raw(g, id)?;
        if kind(&node) == "CONNECTOR"
            && let Some(parts) = g.connector_sublayers(&node)
        {
            return self.raw(g, &parts.line);
        }
        Ok(node)
    }

    /// A plain own property a script assigned to a proxy without that accessor.
    pub(super) fn plain_get(&mut self, id: &JsString, prop: &str) -> R<V> {
        Ok(self
            .api()?
            .plain
            .get(&(id.clone(), prop.to_owned()))
            .cloned()
            .unwrap_or(V::Undef))
    }

    pub(super) fn plain_set(&mut self, id: &JsString, prop: &str, value: V) -> R<()> {
        self.api()?
            .plain
            .insert((id.clone(), prop.to_owned()), value);
        Ok(())
    }
}

/// `borderTopWeight` for `strokeTopWeight` (strokes.ts `WEIGHT_PROPERTIES`).
fn border_field(prop: &str) -> String {
    format!("border{}", &prop["stroke".len()..])
}

/// `graph.updateNode(id, changes)` then `recordInstanceOverride` of its keys (strokes.ts).
fn graph_update(g: &mut Graph, id: &JsString, changes: Vec<(&str, V)>) -> R<()> {
    let keys: Vec<JsString> = changes.iter().map(|(k, _)| JsString(units(k))).collect();
    g.update_node(id, value::to_patch(&obj(changes))?)?;
    g.record_instance_override(id, &keys)?;
    Ok(())
}

/// `dashPatternValues(value)` (finite.ts).
fn dash_pattern_values(g: &Graph, value: &V) -> R<V> {
    let bad = |problem: String| {
        error(format!(
            "in set_dashPattern: Property \"dashPattern\" failed validation: {problem}"
        ))
    };
    let V::Arr(items) = value else {
        let kind = match value {
            V::Null => "null",
            other => other.type_name(),
        };
        return Err(bad(format!("Expected array, received {kind}")));
    };
    for (index, dash) in items.iter().enumerate() {
        if !matches!(dash, V::Num(n) if n.is_finite()) {
            return Err(bad(format!(
                "Expected number, received {} at index {index}",
                js_string(g, dash)?
            )));
        }
    }
    Ok(value.clone())
}

/// `NODE_FIELDS` of bindings.ts, document field to Figma name, without `cornerRadius`.
const BINDABLE_FIELDS: [(&str, &str); 26] = [
    ("height", "height"),
    ("width", "width"),
    ("text", "characters"),
    ("itemSpacing", "itemSpacing"),
    ("paddingLeft", "paddingLeft"),
    ("paddingRight", "paddingRight"),
    ("paddingTop", "paddingTop"),
    ("paddingBottom", "paddingBottom"),
    ("visible", "visible"),
    ("topLeftRadius", "topLeftRadius"),
    ("topRightRadius", "topRightRadius"),
    ("bottomLeftRadius", "bottomLeftRadius"),
    ("bottomRightRadius", "bottomRightRadius"),
    ("strokeWeight", "strokeWeight"),
    ("borderTopWeight", "strokeTopWeight"),
    ("borderBottomWeight", "strokeBottomWeight"),
    ("borderLeftWeight", "strokeLeftWeight"),
    ("borderRightWeight", "strokeRightWeight"),
    ("minWidth", "minWidth"),
    ("maxWidth", "maxWidth"),
    ("minHeight", "minHeight"),
    ("maxHeight", "maxHeight"),
    ("counterAxisSpacing", "counterAxisSpacing"),
    ("opacity", "opacity"),
    ("gridRowGap", "gridRowGap"),
    ("gridColumnGap", "gridColumnGap"),
];

/// `variableAlias(id)` (variables/values.ts).
fn alias(id: V) -> V {
    obj(vec![("type", s("VARIABLE_ALIAS")), ("id", id)])
}

/// `figmaBoundVariables(node)` (variables/bindings.ts) for a layer that is not text.
fn figma_bound_variables(node: &SceneNode) -> V {
    let bound = value::node_field(node, "boundVariables");
    let mut result: Vec<(Vec<u16>, V)> = Vec::new();
    let put = |result: &mut Vec<(Vec<u16>, V)>, name: &str, v: V, keep: bool| match result
        .iter_mut()
        .find(|(k, _)| *k == units(name))
    {
        Some(slot) if !keep => slot.1 = v,
        Some(_) => {}
        None => result.push((units(name), v)),
    };
    let mut paints: [Vec<(f64, V)>; 2] = [Vec::new(), Vec::new()];
    if let V::Obj(fields) = &bound {
        for (field, variable) in fields {
            let field = String::from_utf16_lossy(field);
            if let Some((_, name)) = BINDABLE_FIELDS.iter().find(|(f, _)| *f == field) {
                put(&mut result, name, alias(variable.clone()), false);
            }
            if let Some((list, index)) = scene_graph::scene::variables::paint_binding_target(&field)
            {
                let slot = &mut paints[usize::from(list.as_str() == "strokes")];
                match slot.iter_mut().find(|(at, _)| *at == index) {
                    Some(entry) => entry.1 = variable.clone(),
                    None => slot.push((index, variable.clone())),
                }
            }
        }
    }
    let radius = bound.get("cornerRadius");
    if radius.truthy() {
        for corner in CORNERS {
            put(&mut result, corner, alias(radius.clone()), true);
        }
    }
    if kind(node) == "TEXT" {
        // A text field's bindings, the text's own first and then its style runs', each id once.
        let runs = node.style_runs.value().cloned().unwrap_or_default();
        for field in [
            "fontFamily",
            "fontSize",
            "fontStyle",
            "fontWeight",
            "letterSpacing",
            "lineHeight",
            "paragraphSpacing",
            "paragraphIndent",
        ] {
            let mut ids: Vec<V> = Vec::new();
            let layer = bound.get(field);
            if layer.truthy() {
                ids.push(layer);
            }
            for run in &runs {
                if let Some(id) = run_bound_id(&run.style, field)
                    && !ids.iter().any(|existing| existing.same(&id))
                {
                    ids.push(id);
                }
            }
            if !ids.is_empty() {
                put(
                    &mut result,
                    field,
                    V::Arr(ids.into_iter().map(alias).collect()),
                    false,
                );
            }
        }
    }
    for (key, mut list) in ["fills", "strokes"].into_iter().zip(paints) {
        if list.is_empty() {
            continue;
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        put(
            &mut result,
            key,
            V::Arr(list.into_iter().map(|(_, v)| alias(v)).collect()),
            false,
        );
    }
    V::Obj(result)
}

/// One text field's bound variable on a style run's style.
fn run_bound_id(style: &scene_graph::types::CharacterStyleOverride, field: &str) -> Option<V> {
    let bindings = style.bound_variables.value()?;
    for entry in &bindings.0 {
        let (key, slot) = match entry {
            scene_graph::types::TextBoundVariablesEntry::Fontfamily(slot) => ("fontFamily", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontsize(slot) => ("fontSize", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontstyle(slot) => ("fontStyle", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontweight(slot) => ("fontWeight", slot),
            scene_graph::types::TextBoundVariablesEntry::Letterspacing(slot) => {
                ("letterSpacing", slot)
            }
            scene_graph::types::TextBoundVariablesEntry::Lineheight(slot) => ("lineHeight", slot),
            scene_graph::types::TextBoundVariablesEntry::Paragraphindent(slot) => {
                ("paragraphIndent", slot)
            }
            scene_graph::types::TextBoundVariablesEntry::Paragraphspacing(slot) => {
                ("paragraphSpacing", slot)
            }
        };
        if key == field
            && let scene_graph::types::Slot::Value(id) = slot
            && !id.0.is_empty()
        {
            return Some(V::Str(id.0.clone()));
        }
    }
    None
}

/// `toFigmaEffect(effect)` (effects.ts).
fn to_figma_effect(effect: &V) -> V {
    let kind = effect.get("type");
    let read = |k: &str| effect.get(k);
    let empty = || V::Obj(Vec::new());
    let size_of = |params: &V| {
        let size = params.get("noiseSize");
        (size.get("x"), size)
    };
    if kind.same(&s("NOISE")) {
        let noise = read("noise");
        let (size_x, size) = size_of(&noise);
        let mut fields = vec![
            ("type", s("NOISE")),
            ("visible", read("visible")),
            ("boundVariables", empty()),
            ("noiseSize", size_x),
            ("noiseSizeVector", size),
            ("color", read("color")),
            ("density", noise.get("density")),
        ];
        let noise_type = noise.get("noiseType");
        if noise_type.same(&s("DUOTONE")) {
            let secondary = match noise.get("secondaryColor") {
                V::Undef | V::Null => read("color"),
                c => c,
            };
            fields.push(("noiseType", s("DUOTONE")));
            fields.push(("secondaryColor", secondary));
        } else if noise_type.same(&s("MULTITONE")) {
            let opacity = match noise.get("opacity") {
                V::Undef | V::Null => V::Num(1.0),
                o => o,
            };
            fields.push(("noiseType", s("MULTITONE")));
            fields.push(("opacity", opacity));
        } else {
            fields.push(("noiseType", s("MONOTONE")));
        }
        return obj(fields);
    }
    if kind.same(&s("TEXTURE")) {
        let texture = read("texture");
        let (size_x, size) = size_of(&texture);
        return obj(vec![
            ("type", s("TEXTURE")),
            ("visible", read("visible")),
            ("radius", read("radius")),
            ("boundVariables", empty()),
            ("noiseSize", size_x),
            ("noiseSizeVector", size),
            ("clipToShape", texture.get("clipToShape")),
        ]);
    }
    if ["LAYER_BLUR", "FOREGROUND_BLUR", "BACKGROUND_BLUR"]
        .iter()
        .any(|k| kind.same(&s(k)))
    {
        let blur = if kind.same(&s("BACKGROUND_BLUR")) {
            "BACKGROUND_BLUR"
        } else {
            "LAYER_BLUR"
        };
        return obj(vec![
            ("type", s(blur)),
            ("visible", read("visible")),
            ("radius", read("radius")),
            ("boundVariables", empty()),
            ("blurType", s("NORMAL")),
        ]);
    }
    let blend = match read("blendMode") {
        V::Undef | V::Null => s("NORMAL"),
        b => b,
    };
    let mut fields = vec![
        ("visible", read("visible")),
        ("radius", read("radius")),
        ("boundVariables", empty()),
        ("color", read("color")),
        ("offset", read("offset")),
        ("spread", read("spread")),
        ("blendMode", blend),
    ];
    if kind.same(&s("DROP_SHADOW")) {
        let behind = match read("showShadowBehindNode") {
            V::Undef | V::Null => V::Bool(true),
            b => b,
        };
        fields.insert(0, ("type", s("DROP_SHADOW")));
        fields.push(("showShadowBehindNode", behind));
    } else {
        fields.insert(0, ("type", s("INNER_SHADOW")));
    }
    obj(fields)
}

/// `figmaFills(node)` / `figmaStrokes(node)` (visual.ts): each paint through `toFigmaPaint`.
pub(crate) fn figma_paints(node: &SceneNode, list: &str) -> R<V> {
    let mut bound: Vec<(f64, V)> = Vec::new();
    if let V::Obj(fields) = value::node_field(node, "boundVariables") {
        for (field, variable) in fields {
            let field = String::from_utf16_lossy(&field);
            if let Some((target, index)) =
                scene_graph::scene::variables::paint_binding_target(&field)
                && target.as_str() == list
            {
                match bound.iter_mut().find(|(at, _)| *at == index) {
                    Some(slot) => slot.1 = variable,
                    None => bound.push((index, variable)),
                }
            }
        }
    }
    let V::Arr(paints) = value::node_field(node, list) else {
        return Ok(V::Arr(Vec::new()));
    };
    let mut out = Vec::new();
    for (index, paint) in paints.iter().enumerate() {
        let variable = bound
            .iter()
            .find(|(at, _)| *at == index as f64)
            .map(|(_, v)| v.clone());
        out.push(to_figma_paint(paint, variable)?);
    }
    Ok(V::Arr(out))
}

/// `getTextStyle(node, 'fills')` (text/style.ts:151) for a text: `rangeFills` per character.
fn text_fills(node: &SceneNode) -> R<V> {
    let length = node.text.value().map_or(0, |text| text.0.len());
    let styles = if length == 0 {
        vec![crate::e6::node_style(node)]
    } else {
        crate::e6::character_styles(node, 0.0, length as f64)
    };
    let mut first: Option<V> = None;
    for style in &styles {
        let value = range_fills(node, style)?;
        match &first {
            None => first = Some(value),
            Some(found) if !found.same(&value) => return Ok(V::Mixed),
            _ => {}
        }
    }
    Ok(first.unwrap_or(V::Arr(Vec::new())))
}

/// Sets each `(key, value)` of `fields` on an object value, as `{...value, key: value}` does.
fn merge_fields(value: &mut V, fields: Vec<(&str, V)>) {
    let V::Obj(entries) = value else {
        return;
    };
    for (key, value) in fields {
        let key = units(key);
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => entries.push((key, value)),
        }
    }
}

/// `rangeFills(node, style)` (text/style.ts:44): fills a range sets draw at the colour's alpha
/// times the paint's opacity, so a solid reads that product as its opacity.
fn range_fills(node: &SceneNode, style: &scene_graph::types::CharacterStyleOverride) -> R<V> {
    let mut fake = SceneNode::default();
    scene_graph::scene::fields::assign(&mut fake, &crate::e6::style_fields(style));
    let fills = value::node_field(&fake, "fills");
    let same = fills.same(&value::node_field(node, "fills"));
    let V::Arr(paints) = fills else {
        return Ok(fills);
    };
    let mut out = Vec::new();
    for paint in paints {
        let adjusted = if same || !paint.get("type").same(&s("SOLID")) {
            paint
        } else {
            let color = paint.get("color");
            let alpha = match color.get("a") {
                V::Num(n) => n,
                _ => 1.0,
            };
            let opacity = match paint.get("opacity") {
                V::Num(n) => n,
                _ => 1.0,
            };
            let mut next = paint.clone();
            merge_fields(&mut next, vec![("opacity", V::Num(opacity * alpha))]);
            let mut inner = color.clone();
            merge_fields(&mut inner, vec![("a", V::Num(1.0))]);
            merge_fields(&mut next, vec![("color", inner)]);
            next
        };
        out.push(to_figma_paint(&adjusted, None)?);
    }
    Ok(V::Arr(out))
}

/// `toFigmaPaint(paint, variableId)` (paints.ts) for solid and gradient paints.
pub(crate) fn to_figma_paint(paint: &V, variable: Option<V>) -> R<V> {
    let kind = paint.get("type");
    let blend = match paint.get("blendMode") {
        V::Undef | V::Null => s("NORMAL"),
        other => other,
    };
    let base = |kind: V| {
        vec![
            ("type", kind),
            ("visible", paint.get("visible")),
            ("opacity", paint.get("opacity")),
            ("blendMode", blend.clone()),
        ]
    };
    let name = kind
        .as_str()
        .map(|k| String::from_utf16_lossy(&k.0))
        .unwrap_or_default();
    match name.as_str() {
        "SOLID" => {
            let color = paint.get("color");
            let mut fields = base(kind);
            fields.push((
                "color",
                obj(vec![
                    ("r", color.get("r")),
                    ("g", color.get("g")),
                    ("b", color.get("b")),
                ]),
            ));
            let bound = match variable.filter(V::truthy) {
                Some(id) => obj(vec![(
                    "color",
                    obj(vec![("type", s("VARIABLE_ALIAS")), ("id", id)]),
                )]),
                None => V::Obj(Vec::new()),
            };
            fields.push(("boundVariables", bound));
            Ok(obj(fields))
        }
        "GRADIENT_LINEAR" | "GRADIENT_RADIAL" | "GRADIENT_ANGULAR" | "GRADIENT_DIAMOND" => {
            let stops = match paint.get("gradientStops") {
                V::Arr(stops) => stops
                    .iter()
                    .map(|stop| {
                        let color = stop.get("color");
                        obj(vec![
                            ("position", stop.get("position")),
                            (
                                "color",
                                obj(vec![
                                    ("r", color.get("r")),
                                    ("g", color.get("g")),
                                    ("b", color.get("b")),
                                    ("a", color.get("a")),
                                ]),
                            ),
                        ])
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let t = match paint.get("gradientTransform") {
                V::Undef => obj(vec![
                    ("m00", V::Num(1.0)),
                    ("m01", V::Num(0.0)),
                    ("m02", V::Num(0.0)),
                    ("m10", V::Num(0.0)),
                    ("m11", V::Num(1.0)),
                    ("m12", V::Num(0.0)),
                ]),
                other => other,
            };
            let row = |keys: [&str; 3]| V::Arr(keys.iter().map(|k| t.get(k)).collect());
            let mut fields = base(kind);
            fields.push(("gradientStops", V::Arr(stops)));
            fields.push((
                "gradientTransform",
                V::Arr(vec![row(["m00", "m01", "m02"]), row(["m10", "m11", "m12"])]),
            ));
            Ok(obj(fields))
        }
        "IMAGE" | "VIDEO" => {
            // `figmaMediaPaint(paint, type, base)`.
            let mode = match paint.get("imageScaleMode") {
                V::Undef | V::Null => s("FILL"),
                other => other,
            };
            let crop = mode.same(&s("CROP"));
            let nullish = |v: V, otherwise: V| match v {
                V::Undef | V::Null => otherwise,
                other => other,
            };
            let scaling = if mode.same(&s("TILE")) {
                nullish(paint.get("scale"), V::Num(1.0))
            } else {
                V::Num(1.0)
            };
            let video = kind.same(&s("VIDEO"));
            let mut fields = base(kind);
            fields.push(("scaleMode", mode));
            fields.push(("scalingFactor", scaling));
            if !crop {
                fields.push(("rotation", nullish(paint.get("imageRotation"), V::Num(0.0))));
            }
            let filters = paint.get("filters");
            let slider = |key: &str| {
                nullish(
                    match &filters {
                        V::Undef | V::Null => V::Undef,
                        other => other.get(key),
                    },
                    V::Num(0.0),
                )
            };
            fields.push((
                "filters",
                obj(vec![
                    ("exposure", slider("exposure")),
                    ("contrast", slider("contrast")),
                    ("saturation", slider("saturation")),
                    ("temperature", slider("temperature")),
                    ("tint", slider("tint")),
                    ("highlights", slider("highlights")),
                    ("shadows", slider("shadows")),
                ]),
            ));
            let t = match (crop, paint.get("imageTransform")) {
                (true, other) if !matches!(other, V::Undef) => other,
                _ => obj(vec![
                    ("m00", V::Num(1.0)),
                    ("m01", V::Num(0.0)),
                    ("m02", V::Num(0.0)),
                    ("m10", V::Num(0.0)),
                    ("m11", V::Num(1.0)),
                    ("m12", V::Num(0.0)),
                ]),
            };
            let row = |keys: [&str; 3]| V::Arr(keys.iter().map(|k| t.get(k)).collect());
            fields.push((
                if video {
                    "videoTransform"
                } else {
                    "imageTransform"
                },
                V::Arr(vec![row(["m00", "m01", "m02"]), row(["m10", "m11", "m12"])]),
            ));
            fields.push((
                if video { "videoHash" } else { "imageHash" },
                nullish(paint.get("imageHash"), V::Null),
            ));
            Ok(obj(fields))
        }
        "PATTERN" => {
            // `figmaPatternPaint(paint, base)`.
            let nullish = |value: V, otherwise: V| match value {
                V::Undef | V::Null => otherwise,
                other => other,
            };
            let mut fields = base(kind);
            fields.push(("sourceNodeId", nullish(paint.get("sourceNodeId"), s(""))));
            fields.push((
                "tileType",
                nullish(paint.get("patternTileType"), s("RECTANGULAR")),
            ));
            fields.push(("scalingFactor", nullish(paint.get("scale"), V::Num(1.0))));
            let spacing = match paint.get("patternSpacing") {
                V::Obj(fields) => V::Obj(fields),
                _ => obj(vec![("x", V::Num(0.0)), ("y", V::Num(0.0))]),
            };
            fields.push(("spacing", spacing));
            fields.push((
                "horizontalAlignment",
                nullish(paint.get("horizontalAlignment"), s("START")),
            ));
            Ok(obj(fields))
        }
        "NOISE" | "CUSTOM" | "MESH" => {
            // `pairdrawPaint(paint, type)`: the paint itself, with its transforms as rows.
            let V::Obj(fields) = paint else {
                return Err(error("a stored paint that is not an object"));
            };
            let mut out: Vec<(Vec<u16>, V)> = Vec::new();
            let column = |key: &str| {
                fields
                    .iter()
                    .find(|(k, _)| *k == units(key))
                    .map(|(_, v)| v.clone())
            };
            let gradient = column("gradientTransform");
            let image = column("imageTransform");
            for (key, value) in fields {
                if *key != units("gradientTransform") && *key != units("imageTransform") {
                    out.push((key.clone(), value.clone()));
                }
            }
            let rows = |t: &V| {
                let row = |keys: [&str; 3]| V::Arr(keys.iter().map(|k| t.get(k)).collect());
                V::Arr(vec![row(["m00", "m01", "m02"]), row(["m10", "m11", "m12"])])
            };
            if let Some(t) = gradient.filter(V::truthy) {
                out.push((units("gradientTransform"), rows(&t)));
            }
            if let Some(t) = image.filter(V::truthy) {
                out.push((units("imageTransform"), rows(&t)));
            }
            Ok(V::Obj(out))
        }
        _ => Err(unported(&format!("reading a {name} paint"))),
    }
}

/// `checkedOverflowDirection` / `checkedScrollBehavior` (visual.ts).
fn checked_enum(g: &Graph, value: &V, allowed: &[&str], property: &str) -> R<V> {
    if let V::Str(u) = value
        && allowed.iter().any(|a| units(a) == *u)
    {
        return Ok(value.clone());
    }
    let expected = allowed
        .iter()
        .map(|a| format!("'{a}'"))
        .collect::<Vec<_>>()
        .join(" | ");
    Err(error(format!(
        "in set_{property}: Property \"{property}\" failed validation: Invalid enum value. Expected {expected}, received '{}'",
        js_string(g, value)?
    )))
}

/// `independentCornerChanges(node)` (scene-graph variables/corners.ts), for a layer whose
/// `cornerRadius` is not bound.
pub(super) fn independent_corner_changes(node: &SceneNode) -> R<Vec<(Vec<u16>, V)>> {
    let bound = value::node_field(node, "boundVariables");
    let mut changes = Vec::new();
    if !value::node_field(node, "independentCorners").truthy() {
        changes.push((units("independentCorners"), V::Bool(true)));
        for corner in CORNERS {
            if !bound.get(corner).truthy() {
                changes.push((units(corner), value::node_field(node, "cornerRadius")));
            }
        }
    }
    let variable = bound.get("cornerRadius");
    if variable.truthy() {
        let unbound: Vec<&str> = CORNERS
            .iter()
            .copied()
            .filter(|corner| !bound.get(corner).truthy())
            .collect();
        let mut bound_changes: Vec<(Vec<u16>, V)> = match &bound {
            V::Obj(fields) => fields
                .iter()
                .filter(|(key, _)| key != &units("cornerRadius"))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        for corner in &unbound {
            bound_changes.push((units(corner), variable.clone()));
        }
        changes.push((units("boundVariables"), V::Obj(bound_changes)));
        let scales = value::node_field(node, "variableBindingScales");
        if let V::Obj(fields) = &scales {
            let mut scale_changes: Vec<(Vec<u16>, V)> = fields
                .iter()
                .filter(|(key, _)| key != &units("cornerRadius"))
                .cloned()
                .collect();
            let scale = scales.get("cornerRadius");
            if !matches!(scale, V::Undef) {
                for corner in &unbound {
                    scale_changes.push((units(corner), scale.clone()));
                }
            }
            changes.push((units("variableBindingScales"), V::Obj(scale_changes)));
        }
    }
    Ok(changes)
}

/// `parseArcData(value)` (shape.ts).
fn parse_arc_data(value: &V) -> R<V> {
    match value {
        // `typeof value === 'object' && value !== null && !Array.isArray(value)`: a host object
        // reads its members as `undefined`, which the field checks then report.
        V::Obj(_)
        | V::Node(_)
        | V::Bytes(_)
        | V::Other(OtherKind::Set(_) | OtherKind::Map(_) | OtherKind::Date(_) | OtherKind::Other) =>
            {}
        other => {
            return Err(invalid_value(
                "set_arcData",
                &format!("Expected object, received {}", received(other)),
                "arcData",
            ));
        }
    }
    let fields = ["startingAngle", "endingAngle", "innerRadius"];
    let values: Vec<V> = fields.iter().map(|f| value.get(f)).collect();
    let mut problems: Vec<Option<String>> = values
        .iter()
        .zip(fields)
        .map(|(v, f)| number_problem(v, &format!(" at .{f}")))
        .collect();
    if problems[2].is_none() {
        problems[2] = ratio_problem(num_of(&values[2]), " at .innerRadius");
    }
    let listed: Vec<String> = problems.into_iter().flatten().collect();
    if !listed.is_empty() {
        return Err(invalid_value("set_arcData", &listed.join("\n"), "arcData"));
    }
    Ok(obj(vec![
        ("startingAngle", values[0].clone()),
        ("endingAngle", values[1].clone()),
        ("innerRadius", values[2].clone()),
    ]))
}

/// `isIndexedObject(value)` (finite.ts): `typeof value === 'object' && value !== null`.
fn is_indexed_object(value: &V) -> bool {
    matches!(
        value,
        V::Obj(_) | V::Arr(_) | V::Node(_) | V::Bytes(_) | V::Other(_)
    ) && !matches!(value, V::Other(OtherKind::BigInt(_)))
}

/// `indexedValues(value, length)` (finite.ts): a list, or an object read at `"0"`, `"1"`, ...
fn indexed_values(value: &V, length: usize) -> Option<Vec<V>> {
    if let V::Arr(items) = value {
        return Some(items.clone());
    }
    is_indexed_object(value).then(|| (0..length).map(|i| value.get(&i.to_string())).collect())
}

/// The cells `finiteTransform` reads, `None` where TS's array is too short.
type TransformCells = ([Option<f64>; 3], [Option<f64>; 3]);

/// `finiteTransform(value)` (finite.ts). A row shorter than three cells keeps its missing cells
/// as `None`: TS passes them to `setTransform` as `undefined`.
fn finite_transform(g: &Graph, value: &V) -> R<TransformCells> {
    let method = "set_relativeTransform";
    let bad = |problem: String| {
        error(format!(
            "in {method}: Property \"relativeTransform\" failed validation: {problem}"
        ))
    };
    let rows = indexed_values(value, 2).ok_or_else(|| bad("Expected an array of 2 rows".into()))?;
    let mut out = [[Some(0.0); 3]; 2];
    for (index, slot) in out.iter_mut().enumerate() {
        let row = rows.get(index).cloned().unwrap_or(V::Undef);
        let cells = indexed_values(&row, 3)
            .ok_or_else(|| bad(format!("Expected an array of 3 at [{index}]")))?;
        // `cells.map`: every present cell is validated before the first three are kept.
        let mut numbers: Vec<f64> = Vec::with_capacity(cells.len().min(3));
        for (cell_index, cell) in cells.iter().enumerate() {
            match cell {
                V::Num(n) if n.is_finite() => numbers.push(*n),
                other => {
                    return Err(bad(format!(
                        "Expected number, received {} at [{index}][{cell_index}]",
                        js_string(g, other)?
                    )));
                }
            }
        }
        for (cell_index, place) in slot.iter_mut().enumerate() {
            *place = numbers.get(cell_index).copied();
        }
    }
    Ok((out[0], out[1]))
}
