//! The JSX tools (`tools/read/jsx.ts`): `get_jsx` and `diff_jsx`, over the design export of
//! `packages/design-jsx/src/export` (`design_jsx::export::node`) and `jsxPatch`
//! (`tools/analyze/diff/jsx.ts`).

use js_value::JsValue;
use jsdiff::{FILE_HEADERS_ONLY, PatchOptions, create_two_files_patch};
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::not_found;
use crate::R;
use crate::e8::value::{V, obj, s};

const MAX_JSX_LENGTH: usize = 12_000;

fn id_of(units: Vec<u16>) -> JsString {
    JsString(units)
}

/// `sceneNodeToJSX(id, figma.graph)`.
fn export(host: &mut Host<'_>, id: &JsString) -> R<Vec<u16>> {
    host.fresh()?;
    design_jsx::export::node::scene_node_to_jsx(host.g, id)
        .map(|text| text.encode_utf16().collect())
}

pub fn get_jsx(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_of(args::text(input, "id").unwrap_or_default());
    let Some(found) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let name = host.get(&found, "name")?;
    let jsx = export(host, &id)?;
    if jsx.len() > MAX_JSX_LENGTH {
        return Ok(obj(vec![
            ("id", V::Str(id.0)),
            ("name", name),
            ("jsx", V::Str(jsx[..MAX_JSX_LENGTH].to_vec())),
            ("truncated", V::Bool(true)),
            ("totalLength", V::Num(jsx.len() as f64)),
        ]));
    }
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("name", name),
        ("jsx", V::Str(jsx)),
    ]))
}

/// `jsxPatch(fromName, toName, fromJSX, toJSX)`: `None` when the sources match.
fn jsx_patch(from_name: &[u16], to_name: &[u16], from: &[u16], to: &[u16]) -> Option<V> {
    if from == to {
        return None;
    }
    // Line-terminated sources keep "No newline at end of file" out of the patch.
    let lines = |jsx: &[u16]| -> Vec<u16> {
        let mut out = jsx.to_vec();
        if !out.is_empty() {
            out.push(u16::from(b'\n'));
        }
        out
    };
    let patch = create_two_files_patch(
        from_name,
        to_name,
        &lines(from),
        &lines(to),
        None,
        None,
        PatchOptions {
            context: 3,
            header_options: Some(FILE_HEADERS_ONLY),
        },
    );
    Some(patch.map_or(V::Undef, V::Str))
}

pub fn diff_jsx(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let from = id_of(args::text(input, "from").unwrap_or_default());
    let to = id_of(args::text(input, "to").unwrap_or_default());
    let Some(from_node) = host.node_by_id(&from)? else {
        return Ok(not_found(&from));
    };
    let Some(to_node) = host.node_by_id(&to)? else {
        return Ok(not_found(&to));
    };
    let from_name = host.get(&from_node, "name")?;
    let to_name = host.get(&to_node, "name")?;
    let from_jsx = export(host, &from)?;
    let to_jsx = export(host, &to)?;
    let units = |value: &V| match value {
        V::Str(text) => text.clone(),
        _ => Vec::new(),
    };
    Ok(
        match jsx_patch(&units(&from_name), &units(&to_name), &from_jsx, &to_jsx) {
            None => obj(vec![("diff", V::Null), ("message", s("No differences"))]),
            Some(diff) => obj(vec![("diff", diff)]),
        },
    )
}
