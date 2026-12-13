//! Layout proxy accessors: `accessors/layout.ts` (auto layout, sizing, constraints, size limits,
//! aspect ratio, layout grids).

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::node::{finite_number, js_string};
use super::value::{self, V, obj, s, units};
use super::{error, type_error, unported};
use crate::{Editor, R};

/// `AUTO_LAYOUT_GRID_COUNT` (scene-graph layout/guides.ts).
const AUTO_LAYOUT_GRID_COUNT: f64 = 2_147_483_647.0;

/// Accessors that read a node field as it is, by property name.
fn plain_field(prop: &str) -> Option<&'static str> {
    Some(match prop {
        "layoutMode" => "layoutMode",
        "primaryAxisAlignItems" => "primaryAxisAlign",
        "counterAxisAlignItems" => "counterAxisAlign",
        "itemSpacing" => "itemSpacing",
        "counterAxisSpacing" => "counterAxisSpacing",
        "paddingTop" => "paddingTop",
        "paddingRight" => "paddingRight",
        "paddingBottom" => "paddingBottom",
        "paddingLeft" => "paddingLeft",
        "layoutWrap" => "layoutWrap",
        "counterAxisAlignContent" => "counterAxisAlignContent",
        "itemReverseZIndex" => "itemReverseZIndex",
        "strokesIncludedInLayout" => "strokesIncludedInLayout",
        "layoutPositioning" => "layoutPositioning",
        "layoutGrow" => "layoutGrow",
        "minWidth" => "minWidth",
        "maxWidth" => "maxWidth",
        "minHeight" => "minHeight",
        "maxHeight" => "maxHeight",
        _ => return None,
    })
}

/// `value[member]` of a setter's argument: `TypeError` on `undefined` and `null`.
pub(super) fn read_member(value: &V, member: &str) -> R<V> {
    match value {
        V::Undef | V::Null => Err(type_error(format!(
            "Cannot read properties of {} (reading '{member}')",
            value.js_string()
        ))),
        V::Obj(_) => Ok(value.get(member)),
        V::Node(_) | V::Bytes(_) | V::Other(_) | V::Func => {
            Err(unported("a host object's members"))
        }
        _ => Ok(V::Undef),
    }
}

/// `updateNode` with fields TS stores as given: the patch check refuses a value the TS driver's
/// own check refuses (`InvalidField`), and a `layoutGrids` value the TS type forbids is kept in
/// the raw grid slots the scene graph stores it in.
pub(super) fn typed_edit(g: &mut Graph, id: &JsString, fields: Vec<(&str, V)>) -> R<()> {
    let kept: Vec<(&str, V)> = fields
        .into_iter()
        .filter(|(_, v)| !matches!(v, V::Undef))
        .collect();
    value::to_patch(&obj(kept.clone()))?;
    Editor::edit_node(
        g,
        id,
        kept.into_iter().map(|(k, v)| (units(k), v)).collect(),
    )
}

/// `isAutoGridCount(count)` (layout/guides.ts).
fn is_auto_grid_count(count: &V) -> bool {
    match count {
        V::Null => true,
        V::Num(n) => *n >= AUTO_LAYOUT_GRID_COUNT,
        _ => false,
    }
}

/// `figmaLayoutGrid(grid)` (layout.ts): reading a member of `null` or `undefined` throws.
fn figma_layout_grid(grid: &V) -> R<V> {
    if matches!(grid, V::Undef | V::Null) {
        return Err(type_error(format!(
            "Cannot read properties of {} (reading 'visible')",
            grid.js_string()
        )));
    }
    let or = |key: &str, fallback: V| match grid.get(key) {
        V::Undef | V::Null => fallback,
        v => v,
    };
    let visible = or("visible", V::Bool(true));
    let color = match grid.get("color") {
        V::Undef | V::Null => obj(vec![
            ("r", V::Num(1.0)),
            ("g", V::Num(0.0)),
            ("b", V::Num(0.0)),
            ("a", V::Num(0.1)),
        ]),
        c => c,
    };
    let pattern = grid.get("pattern");
    if pattern.same(&s("GRID")) {
        return Ok(obj(vec![
            ("pattern", s("GRID")),
            ("sectionSize", or("sectionSize", V::Num(10.0))),
            ("visible", visible),
            ("color", color),
        ]));
    }
    let rows = pattern.same(&s("ROWS"))
        || (!pattern.same(&s("COLUMNS")) && grid.get("axis").same(&s("Y")));
    let alignment = match grid.get("alignment") {
        V::Undef | V::Null => or("type", s("STRETCH")),
        a => a,
    };
    let raw_count = match grid.get("count") {
        V::Undef => grid.get("numSections"),
        c => c,
    };
    let count = if is_auto_grid_count(&raw_count) {
        V::Null
    } else {
        match raw_count {
            V::Undef | V::Null => V::Num(1.0),
            c => c,
        }
    };
    let mut fields = vec![
        ("pattern", s(if rows { "ROWS" } else { "COLUMNS" })),
        ("alignment", alignment.clone()),
        ("gutterSize", or("gutterSize", V::Num(0.0))),
        ("count", count),
    ];
    if !alignment.same(&s("STRETCH")) {
        fields.push(("sectionSize", or("sectionSize", V::Num(0.0))));
    }
    fields.push(("offset", or("offset", V::Num(0.0))));
    fields.push(("visible", visible));
    fields.push(("color", color));
    Ok(obj(fields))
}

impl Editor {
    pub(super) fn layout_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        if let Some(field) = plain_field(prop) {
            let node = self.raw(g, id)?;
            return Ok(value::node_field(&node, field));
        }
        let node = self.raw(g, id)?;
        let read = |k: &str| value::node_field(&node, k);
        Ok(match prop {
            "primaryAxisSizingMode" | "counterAxisSizingMode" => {
                let v = read(&prop[..prop.len() - "Mode".len()]);
                if v.same(&s("HUG")) { s("AUTO") } else { v }
            }
            "layoutAlign" => {
                let v = read("layoutAlignSelf");
                if v.same(&s("AUTO")) { s("INHERIT") } else { v }
            }
            "layoutSizingHorizontal" => s(g.layout_sizing(&node, "HORIZONTAL")),
            "layoutSizingVertical" => s(g.layout_sizing(&node, "VERTICAL")),
            "constraints" => obj(vec![
                ("horizontal", read("horizontalConstraint")),
                ("vertical", read("verticalConstraint")),
            ]),
            "targetAspectRatio" => match read("targetAspectRatio") {
                V::Undef | V::Null => V::Null,
                target => target,
            },
            "constrainProportions" => V::Bool(!matches!(read("targetAspectRatio"), V::Null)),
            "layoutGrids" => match read("layoutGrids") {
                V::Arr(grids) => {
                    V::Arr(grids.iter().map(figma_layout_grid).collect::<R<Vec<V>>>()?)
                }
                _ => V::Arr(Vec::new()),
            },
            "explicitVariableModes" => match read("variableModes") {
                V::Obj(modes) => V::Obj(modes),
                _ => V::Obj(Vec::new()),
            },
            "mainComponent" => {
                let component = read("componentId");
                let found = component
                    .as_str()
                    .filter(|_| component.truthy())
                    .filter(|id| g.node(id).is_some());
                return match found {
                    Some(id) => self.wrap_node(g, &id),
                    None => Ok(V::Null),
                };
            }
            _ => return self.text_get(g, id, prop),
        })
    }

    pub(super) fn layout_set(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        prop: &str,
        value: V,
    ) -> R<()> {
        match prop {
            "layoutMode" => {
                let mut changes = vec![(units("layoutMode"), value.clone())];
                if value.same(&s("GRID")) {
                    changes.push((units("primaryAxisSizing"), s("FIXED")));
                    changes.push((units("counterAxisSizing"), s("FIXED")));
                }
                Self::edit_node(g, id, changes)
            }
            "itemSpacing" | "counterAxisSpacing" => {
                let n = finite_number(g, &value, prop, &format!("set_{prop}"))?;
                Self::edit_node(g, id, vec![(units(prop), V::Num(n))])
            }
            "minWidth" | "maxWidth" | "minHeight" | "maxHeight" => {
                let limit = match value {
                    V::Null => V::Null,
                    other => V::Num(finite_number(g, &other, prop, &format!("set_{prop}"))?),
                };
                Self::edit_node(g, id, vec![(units(prop), limit)])
            }
            "layoutGrow" => {
                if !matches!(value, V::Num(n) if n == 0.0 || n == 1.0) {
                    return Err(error(
                        "in set_layoutGrow: Property \"layoutGrow\" failed validation: Expected one of the following, but none matched:\n  Invalid input: expected 0\n  Invalid input: expected 1",
                    ));
                }
                Self::edit_node(g, id, vec![(units(prop), value)])
            }
            "counterAxisAlignContent" => {
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, prop, "stack-counter-align-content")?;
                Self::edit_node(g, id, vec![(units(prop), value)])
            }
            "primaryAxisSizingMode" | "counterAxisSizingMode" => {
                let field = &prop[..prop.len() - "Mode".len()];
                let mode = if value.same(&s("AUTO")) {
                    "HUG"
                } else if value.same(&s("FIXED")) {
                    "FIXED"
                } else {
                    return Err(type_error(format!(
                        "Invalid {field}Mode: {}",
                        js_string(g, &value)?
                    )));
                };
                Self::edit_node(g, id, vec![(units(field), s(mode))])
            }
            "layoutSizingHorizontal" | "layoutSizingVertical" => {
                let sizing = ["FIXED", "HUG", "FILL"]
                    .into_iter()
                    .find(|v| value.same(&s(v)));
                let Some(sizing) = sizing else {
                    return Err(type_error(format!(
                        "Invalid {prop}: {}",
                        js_string(g, &value)?
                    )));
                };
                let node = self.raw(g, id)?;
                if let Some(problem) = g.layout_sizing_error(&node, sizing) {
                    return Err(error(format!("in set_{prop}: {problem}")));
                }
                let axis = if prop == "layoutSizingHorizontal" {
                    "HORIZONTAL"
                } else {
                    "VERTICAL"
                };
                let updates = value::from_patch(&g.layout_sizing_updates(&node, axis, sizing));
                let V::Obj(fields) = updates else {
                    return Ok(());
                };
                Self::edit_node(g, id, fields)
            }
            "constrainProportions" => self.set_aspect_ratio_lock(g, id, value.truthy()),
            "layoutAlign" => {
                let mapped = if value.same(&s("INHERIT")) {
                    s("AUTO")
                } else {
                    value
                };
                typed_edit(g, id, vec![("layoutAlignSelf", mapped)])
            }
            "constraints" => {
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, prop, "vertical-constraint")?;
                // A proxy has neither member, unless a script assigned it as a plain property.
                let (horizontal, vertical) = match &value {
                    V::Node(proxy) => {
                        let plain = &self.api()?.plain;
                        let read = |key: &str| {
                            plain
                                .get(&(proxy.clone(), key.to_owned()))
                                .cloned()
                                .unwrap_or(V::Undef)
                        };
                        (read("horizontal"), read("vertical"))
                    }
                    _ => (read_member(&value, "horizontal")?, value.get("vertical")),
                };
                typed_edit(
                    g,
                    id,
                    vec![
                        ("horizontalConstraint", horizontal),
                        ("verticalConstraint", vertical),
                    ],
                )
            }
            "layoutGrids" => {
                let V::Arr(grids) = value else {
                    return Err(type_error("layoutGrids must be an array"));
                };
                let mut out = Vec::new();
                for grid in grids {
                    let V::Obj(mut fields) = grid else {
                        out.push(grid.clone());
                        continue;
                    };
                    let count = fields
                        .iter()
                        .find(|(k, _)| *k == units("count"))
                        .map(|(_, v)| v.clone());
                    let auto = match &count {
                        Some(V::Null) => true,
                        Some(V::Num(n)) => *n >= AUTO_LAYOUT_GRID_COUNT,
                        _ => false,
                    };
                    if auto {
                        value::assign(
                            &mut fields,
                            &obj(vec![("count", V::Num(AUTO_LAYOUT_GRID_COUNT))]),
                        );
                    }
                    out.push(V::Obj(fields));
                }
                // A grid the TS type forbids is kept as given, as the TS graph keeps it; the
                // marker is the one the scene graph's raw grid slot decodes.
                let out: Vec<V> = out
                    .into_iter()
                    .map(|grid| match grid {
                        V::Obj(_) => grid,
                        other => obj(vec![("$rawGrid", other)]),
                    })
                    .collect();
                typed_edit(g, id, vec![("layoutGrids", V::Arr(out))])
            }
            _ => {
                if let Some(field) = plain_field(prop) {
                    return Self::edit_node(g, id, vec![(units(field), value)]);
                }
                self.text_set(g, id, prop, value)
            }
        }
    }

    /// `setAspectRatioLock(target, internals, locked)` (layout.ts).
    pub(super) fn set_aspect_ratio_lock(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        locked: bool,
    ) -> R<()> {
        crate::assert_node_editable(g, id)?;
        let node = self.raw(g, id)?;
        if !g.aspect_ratio_lock_editable(&node) {
            return Ok(());
        }
        let target = if locked {
            obj(vec![
                ("x", value::node_field(&node, "width")),
                ("y", value::node_field(&node, "height")),
            ])
        } else {
            V::Null
        };
        Self::edit_node(g, id, vec![(units("targetAspectRatio"), target)])
    }
}
