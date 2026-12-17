//! What a tool runs on: the script's Figma API (`figma`) and graph, as `execute(figma, args)`
//! sees them. Every call to the API goes through slice E8's driver operations, so edits record
//! their pending layout and instance sync as they do for a script of that slice.

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::Script;

use crate::R;
use crate::e8;
use crate::e8::value::{self, V};

pub struct Host<'a> {
    pub script: &'a mut Script,
    pub g: &'a mut Graph,
}

/// `value` as the JSON an E8 operation takes: a layer proxy as `{"$node": id}`.
fn to_json(value: &V) -> Json {
    match value {
        V::Undef => Json::Obj(vec![(value::units("$undefined"), Json::Bool(true))]),
        V::Null | V::Other(_) | V::Func => Json::Null,
        V::Mixed => Json::Null,
        V::Bool(b) => Json::Bool(*b),
        V::Num(n) => Json::Num(*n),
        V::Str(u) => Json::Str(u.clone()),
        V::Arr(items) => Json::Arr(items.iter().map(to_json).collect()),
        V::Obj(fields) => Json::Obj(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), to_json(v)))
                .collect(),
        ),
        V::Node(id) => Json::Obj(vec![(value::units("$node"), Json::Str(id.0.clone()))]),
        V::Bytes(b) => Json::Obj(vec![(
            value::units("$bytes"),
            Json::Arr(b.iter().map(|x| Json::Num(f64::from(*x))).collect()),
        )]),
    }
}

fn text(value: &str) -> Json {
    Json::Str(value::units(value))
}

impl Host<'_> {
    /// A read of `figma.graph` (`freshReadGraph`): pending layout and instance sync land first.
    pub fn fresh(&mut self) -> R<()> {
        let g = &mut *self.g;
        crate::driver::with_editor(self.script, |e| e.flush_pending_layout(g))
    }

    /// `runLayoutForImpact` after edits written straight to `g`: `runLayoutForNode` on each
    /// root of the pending layout scope, as TS's pending layout recorder flushes on a fresh read.
    pub fn layout_after_direct_edits(&mut self, ids: &[JsString]) -> R<()> {
        crate::e9::layout_for_impact(self.g, ids, &[])
    }

    fn run(&mut self, name: &str, fields: Vec<(&str, Json)>) -> R<V> {
        let mut op: Vec<(Vec<u16>, Json)> = fields
            .into_iter()
            .map(|(k, v)| (value::units(k), v))
            .collect();
        op.push((value::units("any"), Json::Bool(true)));
        let Some(result) = e8::ops(self.script, self.g, name, &op) else {
            return Err(format!("InvalidOp: no operation {name}"));
        };
        let encoded: Vec<u16> = result?.encode_utf16().collect();
        match js_json::parse(&encoded) {
            Some(json) => Ok(value::decode(&json, true)),
            None => Err("InvalidOp: unreadable result".to_owned()),
        }
    }

    /// `figma[prop]`.
    pub fn api_get(&mut self, prop: &str) -> R<V> {
        self.run("figmaGet", vec![("prop", text(prop))])
    }

    /// `figma[prop] = value`.
    pub fn api_set(&mut self, prop: &str, value: &V) -> R<()> {
        self.run(
            "figmaSet",
            vec![("prop", text(prop)), ("value", to_json(value))],
        )
        .map(|_| ())
    }

    /// `figma[method](...args)`.
    pub fn api_call(&mut self, method: &str, args: &[V]) -> R<V> {
        self.run(
            "figmaCall",
            vec![
                ("method", text(method)),
                ("args", Json::Arr(args.iter().map(to_json).collect())),
            ],
        )
    }

    /// `proxy[prop]`.
    pub fn get(&mut self, id: &JsString, prop: &str) -> R<V> {
        self.run(
            "figmaGet",
            vec![("node", Json::Str(id.0.clone())), ("prop", text(prop))],
        )
    }

    /// `proxy[prop] = value`.
    pub fn set(&mut self, id: &JsString, prop: &str, value: &V) -> R<()> {
        self.run(
            "figmaSet",
            vec![
                ("node", Json::Str(id.0.clone())),
                ("prop", text(prop)),
                ("value", to_json(value)),
            ],
        )
        .map(|_| ())
    }

    /// `proxy[method](...args)`.
    pub fn call(&mut self, id: &JsString, method: &str, args: &[V]) -> R<V> {
        self.run(
            "figmaCall",
            vec![
                ("node", Json::Str(id.0.clone())),
                ("method", text(method)),
                ("args", Json::Arr(args.iter().map(to_json).collect())),
            ],
        )
    }

    /// `figma.getNodeById(id)`: the layer's proxy, or `None`.
    pub fn node_by_id(&mut self, id: &JsString) -> R<Option<JsString>> {
        match self.api_call("getNodeById", &[V::Str(id.0.clone())])? {
            V::Node(found) => Ok(Some(found)),
            _ => Ok(None),
        }
    }

    /// `figma.currentPage`.
    pub fn current_page(&mut self) -> R<JsString> {
        match self.api_get("currentPage")? {
            V::Node(id) => Ok(id),
            _ => Err("TypeError: figma.currentPage is not a layer".to_owned()),
        }
    }

    /// A proxy list (`children`, `selection`) as ids.
    pub fn nodes(&mut self, id: &JsString, prop: &str) -> R<Vec<JsString>> {
        match self.get(id, prop)? {
            V::Arr(items) => Ok(items
                .into_iter()
                .filter_map(|item| match item {
                    V::Node(id) => Some(id),
                    _ => None,
                })
                .collect()),
            _ => Ok(Vec::new()),
        }
    }
}
