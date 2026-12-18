//! The Rust port of `svg-export.ts`: the S1 interpreter of `rust/shared/sg-script` with the
//! `renderNodesToSVG` operation, a call into `rust/shared/core-svg-export`.

#![forbid(unsafe_code)]

use core_svg_export::{
    RenderColorSpace, SvgElementOptions, SvgExportOptions, render_node_svg_element,
    render_nodes_to_svg, render_svg_node,
};
use js_out::V;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::{optional_bool, optional_text, text_list};
use sg_script::{Op, Script};

fn text(op: Op<'_>, key: &str) -> Result<Option<String>, String> {
    Ok(optional_text(op, key)?.map(|text| String::from_utf16_lossy(&text.0)))
}

fn color_space(op: Op<'_>, key: &str) -> Result<Option<RenderColorSpace>, String> {
    let Some(value) = text(op, key)? else {
        return Ok(None);
    };
    match value.as_str() {
        "srgb" => Ok(Some(RenderColorSpace::Srgb)),
        "display-p3" => Ok(Some(RenderColorSpace::DisplayP3)),
        // The TS driver throws a plain `Error` here, whose text starts `Error: `.
        _ => Err(format!(
            "Error: InvalidOp: \"{key}\" must be srgb or display-p3"
        )),
    }
}

fn svg_options(op: Op<'_>) -> Result<SvgExportOptions<'_>, String> {
    let mut options = SvgExportOptions::default();
    if let Some(xml_declaration) = optional_bool(op, "xmlDeclaration")? {
        options.xml_declaration = xml_declaration;
    }
    if let Some(color_space) = color_space(op, "colorSpace")? {
        options.color_space = color_space;
    }
    if let Some(document_color_space) = color_space(op, "documentColorSpace")? {
        options.document_color_space = Some(document_color_space.as_str().to_owned());
    }
    Ok(options)
}

/// `vectorElement`'s call (`html/vectors.ts:42-49`): one layer as the inline `<svg>`, with
/// `readIconTint` for an icon and the document's own color space, serialized.
fn render_node_element(op: Op<'_>, g: &Graph) -> Result<String, String> {
    let node_id = optional_text(op, "nodeId")?.unwrap_or_else(|| JsString::from("0:3"));
    let Some(node) = g.node(&node_id) else {
        return Ok("null".to_owned());
    };
    let profile = String::from_utf16_lossy(&g.document_color_space.0);
    let (profile, color_space) = match color_space(op, "colorSpace")? {
        Some(space) => (space.as_str().to_owned(), space),
        None => {
            let space = if profile == "display-p3" {
                RenderColorSpace::DisplayP3
            } else {
                RenderColorSpace::Srgb
            };
            (profile, space)
        }
    };
    let icon = scene_graph::scene::icons::read_icon(node).is_some();
    let drawn = render_node_svg_element(
        g,
        node,
        &SvgElementOptions {
            id_prefix: text(op, "idPrefix")?.unwrap_or_else(|| "p-".to_owned()),
            color_space,
            document_color_space: Some(profile),
            tint: icon.then_some(core_svg_export::icon_tint),
        },
    )?;
    Ok(match drawn {
        Some(node) => V::Str(render_svg_node(&node, 0).encode_utf16().collect()).json(),
        None => "null".to_owned(),
    })
}

fn ops(_: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<Result<String, String>> {
    if name == "renderNodeSVGElement" {
        return Some(render_node_element(op, g));
    }
    (name == "renderNodesToSVG").then(|| {
        let page_id = optional_text(op, "pageId")?.unwrap_or_else(|| JsString::from("0:2"));
        let node_ids: Vec<JsString> = text_list(op, "nodeIds")?
            .into_iter()
            .map(|id| JsString::from(id.as_str()))
            .collect();
        let options = svg_options(op)?;
        Ok(
            match render_nodes_to_svg(g, &page_id, &node_ids, &options)? {
                Some(svg) => V::Str(svg.encode_utf16().collect()).json(),
                None => V::Null.json(),
            },
        )
    })
}

/// Port of `runSvgExportScript` (`svg-export.ts:62`).
pub fn run_svg_export_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
