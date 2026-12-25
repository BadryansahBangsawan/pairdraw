//! Which layers follow a variable.

use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, SceneNode, Slot, TextBoundVariablesEntry as RunBound};

/// The variable a style run's field follows.
fn followed(entry: &RunBound) -> Option<&JsString> {
    let slot = match entry {
        RunBound::Fontfamily(slot)
        | RunBound::Fontsize(slot)
        | RunBound::Fontstyle(slot)
        | RunBound::Fontweight(slot)
        | RunBound::Letterspacing(slot)
        | RunBound::Lineheight(slot)
        | RunBound::Paragraphindent(slot)
        | RunBound::Paragraphspacing(slot) => slot,
    };
    match slot {
        Slot::Value(id) => Some(id),
        _ => None,
    }
}

/// Whether a field of the layer, or of a part of its text, follows the variable.
fn follows(node: &SceneNode, variable: &JsString) -> bool {
    let whole = matches!(&node.bound_variables, Field::Value(bound) if bound.0.iter().any(|(_, id)| id == variable));
    whole
        || node.style_runs.value().is_some_and(|runs| {
            runs.iter().any(|run| {
                run.style.bound_variables.value().is_some_and(|bound| {
                    bound
                        .0
                        .iter()
                        .any(|entry| followed(entry) == Some(variable))
                })
            })
        })
}

/// The layers that follow the variable, in the document's order.
pub(super) fn layers_using(graph: &Graph, variable: &JsString) -> Vec<JsString> {
    graph
        .nodes()
        .filter(|node| follows(node, variable))
        .filter_map(|node| node.id.value().cloned())
        .collect()
}

/// Those of `current`, or of the first page that has some.
pub(super) fn on_one_page(
    graph: &Graph,
    variable: &JsString,
    current: &JsString,
) -> Option<(JsString, Vec<JsString>)> {
    let layers = layers_using(graph, variable);
    let of = |page: &JsString| -> Vec<JsString> {
        layers
            .iter()
            .filter(|id| graph.page_of(id).as_ref() == Some(page))
            .cloned()
            .collect()
    };
    let here = of(current);
    if !here.is_empty() {
        return Some((current.clone(), here));
    }
    let page = layers.iter().find_map(|id| graph.page_of(id))?;
    let there = of(&page);
    Some((page, there))
}
