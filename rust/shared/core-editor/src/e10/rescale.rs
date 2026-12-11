//! The `rescale` tool (`tools/modify/geometry.ts`): the Scale tool's change on the graph.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::components::failure;
use super::host::Host;
use super::json::not_found;
use crate::Editor;
use crate::R;
use crate::e5::scale::Anchor;
use crate::e8::value::{V, obj, s, units};

fn is_locked_false(host: &Host<'_>, id: &JsString) -> bool {
    host.g
        .node(id)
        .is_some_and(|n| n.locked.value() == Some(&false))
}

pub fn rescale(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids: Vec<JsString> = args::texts(input, "ids")
        .unwrap_or_default()
        .into_iter()
        .map(JsString)
        .collect();
    let factor = args::num(input, "factor").unwrap_or_default();
    let anchor = args::text(input, "anchor")
        .map(|a| String::from_utf16_lossy(&a))
        .unwrap_or_else(|| "top-left".to_owned());
    host.fresh()?;
    if let Some(missing) = ids.iter().find(|id| host.g.node(id).is_none()) {
        return Ok(not_found(missing));
    }
    let unlocked: Vec<JsString> = ids
        .iter()
        .filter(|id| is_locked_false(host, id))
        .cloned()
        .collect();
    let scaled: R<Vec<JsString>> = (|| {
        for id in &unlocked {
            crate::assert_node_editable(host.g, id)?;
        }
        Editor::rescale_graph(host.g, &unlocked, factor, &Anchor::Named(anchor.clone()))
    })();
    let scaled = match scaled {
        Ok(scaled) => scaled,
        Err(error) => return Ok(failure(&error)),
    };
    if scaled.is_empty() {
        return Ok(obj(vec![(
            "error",
            s(
                "None of these layers can be scaled: they are locked, inside instances, or of a kind the Scale tool leaves alone",
            ),
        )]));
    }
    // A layer below a scaled one scaled with it; the rest were left as they are.
    let scaled_with_root = |host: &Host<'_>, id: &JsString| {
        let mut at = host.g.node(id).and_then(crate::truthy_parent).cloned();
        while let Some(parent) = at {
            if scaled.contains(&parent) {
                return true;
            }
            at = host.g.node(&parent).and_then(crate::truthy_parent).cloned();
        }
        false
    };
    let skipped: Vec<V> = ids
        .iter()
        .filter(|id| !scaled.contains(id) && !scaled_with_root(host, id))
        .map(|id| V::Str(id.0.clone()))
        .collect();
    let mut fields = vec![
        (
            "scaled",
            V::Arr(scaled.iter().map(|id| V::Str(id.0.clone())).collect()),
        ),
        ("factor", V::Num(factor)),
        ("anchor", V::Str(units(&anchor))),
    ];
    if !skipped.is_empty() {
        fields.push(("skipped", V::Arr(skipped)));
    }
    Ok(obj(fields))
}
