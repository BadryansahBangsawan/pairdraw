//! The variation tools of `tools/structure/variations.ts` (`create_variations`,
//! `list_variations`, `pick_variation`) on the graph-level model of `pairdraw-api/variations.ts`.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variations::VariationSetView;
use scene_graph::types::JsString;

use super::args;
use super::components::failure;
use super::host::Host;
use crate::R;
use crate::e4::variations::create_variations;
use crate::e8::value::{self, V, obj, s, units};

const NEXT_STEPS: &str = "Change each version in its own direction by editing the layers inside it (batch_update, set_*, or render with parent_id or replace_id inside the version); keep each version's root layer. Then check them together with export_image of set_id. Do not call pick_variation unless the person asks you to pick or discard.";

/// `nodeOf(graph, ref)`: the layer, or `No node <id>`.
fn node_of(g: &Graph, id: &JsString) -> R<()> {
    if g.node(id).is_none() {
        return Err(format!(
            "Error: No node {}",
            String::from_utf16_lossy(&id.0)
        ));
    }
    Ok(())
}

fn name_of(g: &Graph, id: &JsString) -> V {
    g.node(id)
        .map_or(V::Undef, |n| value::node_field(n, "name"))
}

/// A layer as `toJSON` reports it: `{id, name}`.
fn info(g: &Graph, id: &JsString) -> V {
    obj(vec![("id", V::Str(id.0.clone())), ("name", name_of(g, id))])
}

/// `this.view` of a set handle: the set read again, or `Variations <id> are gone`.
fn view_of(g: &Graph, section: &JsString) -> R<VariationSetView> {
    match g.variation_set_of(section)? {
        Some(view) if view.section == *section => Ok(view),
        _ => Err(format!(
            "Error: Variations {} are gone",
            String::from_utf16_lossy(&section.0)
        )),
    }
}

/// A set as `toJSON` reads it: the section id, the original and the versions as reported, and the original's id.
type SetInfo = (JsString, Option<V>, Vec<V>, Option<JsString>);

/// `set.toJSON()`: `{id, original, versions}`.
fn set_info(g: &Graph, section: &JsString) -> R<SetInfo> {
    let view = view_of(g, section)?;
    let original = view.original.as_ref().map(|id| info(g, id));
    let versions = view.versions.iter().map(|id| info(g, id)).collect();
    Ok((view.section, original, versions, view.original))
}

/// `setResult(set)`: `{set_id, original, versions}`.
fn set_result(g: &Graph, section: &JsString) -> R<V> {
    let (id, original, versions, _) = set_info(g, section)?;
    Ok(obj(vec![
        ("set_id", V::Str(id.0)),
        ("original", original.unwrap_or(V::Null)),
        ("versions", V::Arr(versions)),
    ]))
}

pub fn create_variations_tool(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let count = args::num(input, "count").unwrap_or_default();
    let labels: Vec<JsString> = args::texts(input, "labels")
        .unwrap_or_default()
        .into_iter()
        .map(JsString)
        .collect();
    host.fresh()?;
    let made = (|| {
        node_of(host.g, &id)?;
        create_variations(host.g, &id, count, &labels)
    })();
    let (section, _, versions) = match made {
        Ok(made) => made,
        Err(error) => return Ok(failure(&error)),
    };
    // `figma.wrapNode(version.id)` for each copy.
    for version in &versions {
        host.node_by_id(version)?;
    }
    host.fresh()?;
    let reported = (|| {
        let (set_id, _, _, original) = set_info(host.g, &section)?;
        let infos: Vec<V> = versions.iter().map(|v| info(host.g, v)).collect();
        Ok::<_, String>(obj(vec![
            ("set_id", V::Str(set_id.0)),
            (
                "original_id",
                V::Str(original.map_or_else(|| id.0.clone(), |o| o.0)),
            ),
            ("versions", V::Arr(infos)),
            ("next", s(NEXT_STEPS)),
        ]))
    })();
    Ok(reported.unwrap_or_else(|error| failure(&error)))
}

pub fn list_variations(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = args::text(input, "id").map(JsString);
    let listed = (|| match &id {
        None => {
            let page = host.current_page()?;
            host.fresh()?;
            let sections: Vec<JsString> = host
                .g
                .variation_sets_on_page(&page)
                .into_iter()
                .map(|view| view.section)
                .collect();
            let sets = sections
                .iter()
                .map(|section| set_result(host.g, section))
                .collect::<R<Vec<V>>>()?;
            Ok(obj(vec![("sets", V::Arr(sets))]))
        }
        Some(id) => {
            host.fresh()?;
            node_of(host.g, id)?;
            let sets = match host.g.variation_set_of(id)? {
                Some(view) => vec![set_result(host.g, &view.section)?],
                None => Vec::new(),
            };
            Ok(obj(vec![("sets", V::Arr(sets))]))
        }
    })();
    Ok(listed.unwrap_or_else(|error: String| failure(&error)))
}

/// What a pick settled: an answer already, or a version used and the original it became.
enum Picked {
    Answer(V),
    Used { original: JsString, removed: usize },
}

pub fn pick_variation(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let set_id = JsString(args::text(input, "set_id").unwrap_or_default());
    let keep = args::text(input, "keep").map(JsString);
    host.fresh()?;
    let picked: R<Picked> = (|| {
        node_of(host.g, &set_id)?;
        let Some(found) = host.g.variation_set_of(&set_id)? else {
            let mut message = units("\"");
            message.extend(&set_id.0);
            message.extend(units("\" is not in a set of variations"));
            return Ok(Picked::Answer(obj(vec![("error", V::Str(message))])));
        };
        let (section, _, versions, original) = set_info(host.g, &found.section)?;
        let Some(keep) = &keep else {
            host.g.discard_variations(&section)?;
            return Ok(Picked::Answer(obj(vec![
                ("original_id", original.map_or(V::Null, |o| V::Str(o.0))),
                ("kept", V::Null),
                ("removed", V::Num(versions.len() as f64)),
            ])));
        };
        // `set.use(keep)`.
        node_of(host.g, keep)?;
        let parent = host.g.node(keep).and_then(crate::truthy_parent).cloned();
        view_of(host.g, &section)?;
        if parent.as_ref() != Some(&section) {
            let name = name_of(host.g, keep).js_string();
            return Err(format!("Error: {name} is not one of these variations"));
        }
        let (view, _, problem) = host.g.variation_to_pick(keep)?;
        if let Some(problem) = problem {
            return Err(problem.error(keep));
        }
        if let Some(original) = &view.original {
            crate::assert_node_editable(host.g, original)?;
        }
        let restored = host.g.apply_variation(keep)?;
        Ok(Picked::Used {
            original: restored,
            removed: versions.len().saturating_sub(1),
        })
    })();
    match picked {
        Ok(Picked::Answer(answer)) => Ok(answer),
        Ok(Picked::Used { original, removed }) => {
            // `this.figma.wrapNode(originalId)`.
            host.node_by_id(&original)?;
            Ok(obj(vec![
                ("original_id", V::Str(original.0)),
                ("kept", keep.map_or(V::Null, |keep| V::Str(keep.0))),
                ("removed", V::Num(removed as f64)),
            ]))
        }
        Err(error) => Ok(failure(&error)),
    }
}
