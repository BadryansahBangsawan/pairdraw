//! `InstanceOccurrence` (`occurrence/types.ts`) as an arena node, with the path search of
//! `occurrence/path.ts`. TS tells occurrences apart by object identity; here each is an index.

use serde_json::Value;

use super::index::find_within_boundary;
use super::val::{Obj, guid_string, num, opt, same_guid, undef};

/// Keys an occurrence gains after its literal is built, in the order they are first set.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Late {
    DefaultInstanceName,
    SlotContentId,
    LayoutScale,
    DerivedSize,
    InheritedOutlineScale,
}

#[derive(Clone, Debug)]
pub struct PClaim {
    pub declared_by: String,
    pub path: Vec<Value>,
    pub properties: Obj,
}

#[derive(Clone, Debug)]
pub struct BClaim {
    pub definition_id: Value,
    pub field: &'static str,
    pub origin: &'static str,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub source_id: String,
    pub source_component_id: Option<Value>,
    pub source_component_override_key: Option<Value>,
    pub main_component_id: Option<String>,
    pub main_component_override_key: Option<Value>,
    pub property_claims: Vec<PClaim>,
    pub variable_binding_scales: Vec<(String, f64)>,
    pub has_own_name: bool,
    pub binding_claims: Vec<BClaim>,
    pub override_key: Option<Value>,
    pub properties: Obj,
    pub children: Vec<usize>,
    pub default_instance_name: Value,
    pub slot_content_id: Option<String>,
    pub layout_scale: Option<f64>,
    pub derived_size: Option<Value>,
    /// `{fill: {x, y}, stroke: {x, y}}`.
    pub inherited_outline_scale: Option<((f64, f64), (f64, f64))>,
    pub late: Vec<Late>,
}

impl Node {
    pub fn mark(&mut self, key: Late) {
        if !self.late.contains(&key) {
            self.late.push(key);
        }
    }
}

#[derive(Default)]
pub struct Arena {
    pub nodes: Vec<Node>,
}

pub fn vec2(x: f64, y: f64) -> Value {
    let mut o = Obj::new();
    o.insert("x".into(), num(x));
    o.insert("y".into(), num(y));
    Value::Object(o)
}

impl Arena {
    /// `occurrences(root)`: parents before children.
    pub fn walk(&self, root: usize) -> Vec<usize> {
        let mut out = Vec::new();
        self.walk_into(root, &mut out);
        out
    }

    fn walk_into(&self, at: usize, out: &mut Vec<usize>) {
        out.push(at);
        for &child in &self.nodes[at].children {
            self.walk_into(child, out);
        }
    }

    /// `isRootGuid(owner, guid)`.
    pub fn is_root_guid(&self, owner: usize, guid: &Value) -> bool {
        let n = &self.nodes[owner];
        same_guid(
            opt(
                n.properties
                    .get("symbolData")
                    .filter(|v| !super::val::is_undef(v)),
                "symbolID",
            ),
            guid,
        ) || same_guid(n.main_component_override_key.as_ref(), guid)
            || same_guid(n.source_component_override_key.as_ref(), guid)
            || same_guid(n.source_component_id.as_ref(), guid)
    }

    /// `findSegment(root, guid)`: the count of matches and the single one.
    pub fn find_segment(&self, root: usize, guid: &Value) -> (usize, Option<usize>) {
        let id = guid_string(guid);
        let (count, found) = find_within_boundary(
            self.nodes[root].children.clone(),
            &|n: &usize| self.nodes[*n].children.clone(),
            &|n: &usize| self.nodes[*n].main_component_id.is_some(),
            &|n: &usize| {
                let node = &self.nodes[*n];
                same_guid(node.override_key.as_ref(), guid) || node.source_id == id
            },
        );
        (count, found.map(|(m, _)| m))
    }

    /// `resolveOccurrencePath(owner, path)`: `Err((count, guid))` is a `SegmentError`.
    pub fn resolve_path(&self, owner: usize, path: &[Value]) -> Result<usize, (usize, Value)> {
        let mut target = owner;
        for (index, guid) in path.iter().enumerate() {
            if index == 0 && self.is_root_guid(owner, guid) {
                continue;
            }
            match self.find_segment(target, guid) {
                (_, Some(found)) => target = found,
                (count, None) => return Err((count, guid.clone())),
            }
        }
        Ok(target)
    }

    /// The occurrence as `encode(occurrence)` writes it, keys in the order TS built them.
    pub fn to_json(&self, at: usize) -> Value {
        let n = &self.nodes[at];
        let mut o = Obj::new();
        let guid = |v: &Option<Value>| v.clone().unwrap_or_else(undef);
        o.insert("sourceId".into(), Value::String(n.source_id.clone()));
        o.insert("sourceComponentId".into(), guid(&n.source_component_id));
        o.insert(
            "sourceComponentOverrideKey".into(),
            guid(&n.source_component_override_key),
        );
        o.insert(
            "mainComponentId".into(),
            n.main_component_id
                .clone()
                .map_or(Value::Null, Value::String),
        );
        o.insert(
            "mainComponentOverrideKey".into(),
            guid(&n.main_component_override_key),
        );
        o.insert(
            "propertyClaims".into(),
            Value::Array(
                n.property_claims
                    .iter()
                    .map(|c| {
                        let mut m = Obj::new();
                        m.insert("declaredBy".into(), Value::String(c.declared_by.clone()));
                        m.insert("path".into(), Value::Array(c.path.clone()));
                        m.insert("properties".into(), Value::Object(c.properties.clone()));
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        o.insert(
            "variableBindingScales".into(),
            scales_json(&n.variable_binding_scales),
        );
        o.insert("hasOwnName".into(), Value::Bool(n.has_own_name));
        o.insert(
            "bindingClaims".into(),
            Value::Array(
                n.binding_claims
                    .iter()
                    .map(|c| {
                        let mut m = Obj::new();
                        m.insert("definitionId".into(), c.definition_id.clone());
                        m.insert("field".into(), Value::String(c.field.to_owned()));
                        m.insert("origin".into(), Value::String(c.origin.to_owned()));
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        o.insert("overrideKey".into(), guid(&n.override_key));
        o.insert("properties".into(), Value::Object(n.properties.clone()));
        o.insert(
            "children".into(),
            Value::Array(n.children.iter().map(|&c| self.to_json(c)).collect()),
        );
        for key in &n.late {
            match key {
                Late::DefaultInstanceName => {
                    o.insert(
                        "defaultInstanceName".into(),
                        n.default_instance_name.clone(),
                    );
                }
                Late::SlotContentId => {
                    if let Some(id) = &n.slot_content_id {
                        o.insert("slotContentId".into(), Value::String(id.clone()));
                    }
                }
                Late::LayoutScale => {
                    if let Some(s) = n.layout_scale {
                        o.insert("layoutScale".into(), num(s));
                    }
                }
                Late::DerivedSize => {
                    if let Some(v) = &n.derived_size {
                        o.insert("derivedSize".into(), v.clone());
                    }
                }
                Late::InheritedOutlineScale => {
                    if let Some((f, s)) = n.inherited_outline_scale {
                        let mut m = Obj::new();
                        m.insert("fill".into(), vec2(f.0, f.1));
                        m.insert("stroke".into(), vec2(s.0, s.1));
                        o.insert("inheritedOutlineScale".into(), Value::Object(m));
                    }
                }
            }
        }
        Value::Object(o)
    }
}

pub fn scales_json(scales: &[(String, f64)]) -> Value {
    let mut m = Obj::new();
    for (k, v) in scales {
        m.insert(k.clone(), num(*v));
    }
    Value::Object(m)
}
