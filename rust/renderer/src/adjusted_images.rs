//! `packages/core/src/io/formats/raster/adjusted-images.ts` `bakeAdjustedImages` on the Rust
//! renderer: each adjusted image paint is drawn by the raster pipeline at the image's own size,
//! PNG-encoded and named by its SHA-1; a copy of the graph replaces the adjusted paints with the
//! baked image.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use core_raster_export::adjusted_images::{
    adjusted_paints, compute_image_hash, decoded_image_size, image_paint_key, subtree_nodes,
    with_baked_fill, with_baked_stroke,
};
use indexmap::IndexMap;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{Field, Fill, JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::SkiaState;
use crate::export::{self, RasterFormat, RenderOptions};

fn empty_graph() -> Result<Graph, String> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    Graph::new(ids).map_err(|error| error.to_string())
}

/// The temporary graph and rectangle `bakeAdjustedImages` draws one paint on.
fn paint_graph(
    source_hash: &JsString,
    source: &[u8],
    width: u32,
    height: u32,
    fill: Fill,
) -> Result<(Graph, JsString, JsString), String> {
    let mut temp = empty_graph()?;
    let page_id = temp
        .get_pages(false)
        .first()
        .cloned()
        .ok_or_else(|| "the temporary graph has no page".to_owned())?;
    temp.images.insert(source_hash.clone(), source.to_vec());
    let layer_id = temp
        .create_node(
            "RECTANGLE",
            &page_id,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(f64::from(width))),
                NodeField::Height(Slot::Value(f64::from(height))),
                NodeField::Fills(Slot::Value(vec![fill])),
            ]),
        )
        .map_err(|error| error.to_string())?;
    Ok((temp, page_id, layer_id))
}

/// The PNG `renderNodesToImage` writes for the temporary rectangle (`scale: 1, format: 'PNG'`).
fn render_paint(
    source_hash: &JsString,
    source: &[u8],
    width: u32,
    height: u32,
    fill: Fill,
) -> Result<Option<Vec<u8>>, String> {
    let (mut temp, page_id, layer_id) = paint_graph(source_hash, source, width, height, fill)?;
    let mut state = SkiaState::new();
    state.export_fonts_settled = true;
    export::render_nodes_to_image(
        &mut state,
        &mut temp,
        &page_id,
        std::slice::from_ref(&layer_id),
        &RenderOptions {
            scale: 1.0,
            format: RasterFormat::Png,
            quality: None,
            trim_transparent: false,
        },
    )
}

/// The graph with the baked PNGs in `images` and every adjusted paint replaced by
/// `withBakedImage`; the rest is shared.
fn clone_with_baked(
    graph: &Graph,
    baked: &HashMap<String, String>,
    pngs: &IndexMap<String, Vec<u8>>,
) -> Result<Graph, String> {
    let mut nodes: IndexMap<JsString, SceneNode> = IndexMap::new();
    for node in graph.nodes() {
        let Some(id) = node.id.value().cloned() else {
            continue;
        };
        let mut copy = node.clone();
        if let Some(fills) = node.fills.value() {
            let mut changed = false;
            let mut next = Vec::with_capacity(fills.len());
            for fill in fills {
                match with_baked_fill(fill, baked) {
                    Some(baked_fill) => {
                        changed = true;
                        next.push(baked_fill);
                    }
                    None => next.push(fill.clone()),
                }
            }
            if changed {
                copy.fills = Field::Value(next);
            }
        }
        if let Some(strokes) = node.strokes.value() {
            let mut changed = false;
            let mut next = Vec::with_capacity(strokes.len());
            for stroke in strokes {
                match with_baked_stroke(stroke, baked) {
                    Some(baked_stroke) => {
                        changed = true;
                        next.push(baked_stroke);
                    }
                    None => next.push(stroke.clone()),
                }
            }
            if changed {
                copy.strokes = Field::Value(next);
            }
        }
        nodes.insert(id, copy);
    }
    let mut clone = empty_graph()?;
    clone.fig_kiwi_version = graph.fig_kiwi_version;
    clone.fig_schema_deflated = graph.fig_schema_deflated.clone();
    clone.document_color_space = graph.document_color_space.clone();
    clone.document_kind = graph.document_kind.clone();
    clone.enabled_libraries = graph.enabled_libraries.clone();
    clone.annotation_categories = graph.annotation_categories.clone();
    clone.replace_nodes(nodes, graph.root_id().clone());
    clone.restore_variables(graph.vars().clone());
    clone.images = graph.images.clone();
    for (hash, png) in pngs {
        clone
            .images
            .insert(JsString::from(hash.as_str()), png.clone());
    }
    clone.drain();
    Ok(clone)
}

/// `bakeAdjustedImages(graph, nodeIds)`: the graph with every adjusted image paint replaced by
/// the PNG the raster pipeline draws for it at the image's own size, so a vector format embeds
/// the adjusted pixels instead of the untouched bytes. `None` when nothing was baked (TS returns
/// the same graph). The original graph is not changed.
pub fn bake_adjusted_images(graph: &Graph, node_ids: &[JsString]) -> Result<Option<Graph>, String> {
    let mut baked: HashMap<String, String> = HashMap::new();
    let mut pngs: IndexMap<String, Vec<u8>> = IndexMap::new();
    for node in subtree_nodes(graph, node_ids) {
        for paint in adjusted_paints(node) {
            let key = image_paint_key(paint.image_hash, paint.filters);
            if baked.contains_key(&key) {
                continue;
            }
            let Some(source) = graph.images.get(paint.image_hash) else {
                continue;
            };
            let Some((width, height)) = decoded_image_size(source) else {
                continue;
            };
            let Some(png) =
                render_paint(paint.image_hash, source, width, height, paint.render_fill)?
            else {
                continue;
            };
            let hash = compute_image_hash(&png);
            pngs.insert(hash.clone(), png);
            baked.insert(key, hash);
        }
    }
    if baked.is_empty() {
        return Ok(None);
    }
    clone_with_baked(graph, &baked, &pngs).map(Some)
}
