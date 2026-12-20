//! `src/app/editor/prototype/destinations.ts`: the destinations the prototype panel lists for
//! Change to and Scroll to, and how many interactions an instance inherits from its component.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, PrototypeTriggerType, SceneNode};
use serde_json::{Map, Value};

/// A destination the panel lists: the layer's id and the name it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationOption {
    pub value: String,
    pub label: String,
}

impl DestinationOption {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("value".into(), Value::String(self.value.clone()));
        map.insert("label".into(), Value::String(self.label.clone()));
        Value::Object(map)
    }
}

fn text_of(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// `parseVariantName(name)` (`packages/scene-graph/src/variant-name.ts:1`): variant property
/// values in `Object.values` order (integer-like keys first ascending, then insertion order).
pub fn parse_variant_name(name: &str) -> Vec<String> {
    let mut entries: Vec<(String, String)> = Vec::new();
    for part in name.split(',').map(js_trim) {
        let Some(eq) = part.find('=') else {
            continue;
        };
        let key = js_trim(&part[..eq]).to_owned();
        let value = js_trim(&part[eq + 1..]).to_owned();
        if let Some(existing) = entries.iter_mut().find(|(candidate, _)| *candidate == key) {
            existing.1 = value;
        } else {
            entries.push((key, value));
        }
    }
    let mut indexed: Vec<(u32, String)> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    for (key, value) in entries {
        if let Some(index) = array_index(&key) {
            indexed.push((index, value));
        } else {
            named.push(value);
        }
    }
    indexed.sort_by_key(|(index, _)| *index);
    indexed
        .into_iter()
        .map(|(_, value)| value)
        .chain(named)
        .collect()
}

/// Whether `key` is an array index (`"0"` to `"4294967294"` without leading zero).
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty() || key.len() > 10 || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    if !key.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value: u32 = key.parse().ok()?;
    (value < 4_294_967_295).then_some(value)
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_
        .value()
        .map_or("", |node_type| node_type.as_str())
}

fn node_kind(graph: &Graph, id: &JsString) -> Option<&'static str> {
    graph.node(id).map(kind_of)
}

/// The component set a node is a variant of, or that an instance's main component is a variant
/// of (`variantSetOf`, `components/variants.ts:57`).
fn variant_set_of(graph: &Graph, node_id: &JsString, node: &SceneNode) -> Option<JsString> {
    let variant_id = if kind_of(node) == "INSTANCE" {
        graph.instance_main_component(node_id)?
    } else {
        node_id.clone()
    };
    let variant = graph.node(&variant_id)?;
    if kind_of(variant) != "COMPONENT" {
        return None;
    }
    let parent = variant.parent_id.value().and_then(Option::as_ref)?;
    let set = graph.node(parent)?;
    (kind_of(set) == "COMPONENT_SET").then(|| set.id.value().cloned().unwrap_or_default())
}

/// The component sets around a layer, nearest first (`variantSetsAround`, `variants.ts:68`).
fn variant_sets_around(graph: &Graph, node_id: &JsString) -> Vec<JsString> {
    let mut sets: Vec<JsString> = Vec::new();
    let mut current = Some(node_id.clone());
    let mut seen: std::collections::HashSet<JsString> = std::collections::HashSet::new();
    while let Some(id) = current {
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(node) = graph.node(&id) else {
            break;
        };
        if let Some(set) = variant_set_of(graph, &id, node)
            && !sets.contains(&set)
        {
            sets.push(set);
        }
        current = node.parent_id.value().and_then(Option::as_ref).cloned();
    }
    sets
}

/// The variants a Change to on this layer can show, as the panel lists them.
pub fn variant_destinations(graph: &Graph, node_id: &JsString) -> Vec<DestinationOption> {
    let sets = variant_sets_around(graph, node_id);
    let mut options = Vec::new();
    for set_id in &sets {
        let set_name = graph
            .node(set_id)
            .and_then(|node| node.name.value())
            .map_or_else(String::new, text_of);
        for variant_id in graph.get_children(set_id) {
            let Some(variant) = graph.node(&variant_id) else {
                continue;
            };
            if kind_of(variant) != "COMPONENT" {
                continue;
            }
            let variant_name = variant.name.value().map_or_else(String::new, text_of);
            let values = parse_variant_name(&variant_name);
            let name = if values.len() == 1 {
                values[0].clone()
            } else {
                variant_name
            };
            let label = if sets.len() > 1 {
                format!("{set_name}: {name}")
            } else {
                name
            };
            options.push(DestinationOption {
                value: text_of(&variant_id),
                label,
            });
        }
    }
    options
}

fn reactions_of(node: &SceneNode) -> &[scene_graph::types::PrototypeReaction] {
    node.prototype_reactions.value().map_or(&[], Vec::as_slice)
}

/// How many interactions an instance runs from its main component: those whose trigger none of
/// its own reactions takes over. A layer that is no instance inherits none.
pub fn inherited_reaction_count(graph: &Graph, node_id: &JsString) -> usize {
    let Some(node) = graph.node(node_id) else {
        return 0;
    };
    if kind_of(node) != "INSTANCE" {
        return 0;
    }
    let inherited: &[scene_graph::types::PrototypeReaction] = graph
        .instance_main_component(node_id)
        .and_then(|main_id| graph.node(&main_id))
        .map_or(&[], reactions_of);
    let own: Vec<PrototypeTriggerType> = reactions_of(node)
        .iter()
        .filter(|reaction| !inherited.iter().any(|main| main.id == reaction.id))
        .map(|reaction| reaction.trigger.type_)
        .collect();
    inherited
        .iter()
        .filter(|reaction| !own.contains(&reaction.trigger.type_))
        .count()
}

/// At most this many layers are offered to scroll to; a screen with more lists its first ones.
const SCROLL_DESTINATION_LIMIT: usize = 300;

/// The layers a Scroll to on this layer can bring into view: the visible layers inside the frames
/// that scroll on its screen, or every layer of a screen that scrolls itself, indented by depth.
pub fn scroll_destinations(graph: &Graph, node_id: &JsString) -> Vec<DestinationOption> {
    let mut screen: Option<JsString> = None;
    let mut current = Some(node_id.clone());
    let mut seen: std::collections::HashSet<JsString> = std::collections::HashSet::new();
    while let Some(id) = current {
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(node) = graph.node(&id) else {
            break;
        };
        let parent_id = node.parent_id.value().and_then(Option::as_ref);
        let parent_is_canvas = parent_id
            .and_then(|parent| node_kind(graph, parent))
            .is_some_and(|kind| kind == "CANVAS");
        if parent_is_canvas {
            screen = Some(id);
            break;
        }
        current = parent_id.cloned();
    }
    let Some(screen) = screen else {
        return Vec::new();
    };
    let Some(screen_node) = graph.node(&screen) else {
        return Vec::new();
    };
    let mut options: Vec<DestinationOption> = Vec::new();
    fn visible(node: &SceneNode) -> bool {
        node.visible.value().copied().unwrap_or(true)
    }
    fn list(
        graph: &Graph,
        parent_id: &JsString,
        depth: usize,
        options: &mut Vec<DestinationOption>,
    ) {
        for child_id in graph.get_children(parent_id) {
            let Some(child) = graph.node(&child_id) else {
                continue;
            };
            if !visible(child) || options.len() >= SCROLL_DESTINATION_LIMIT {
                continue;
            }
            let name = child.name.value().map_or_else(String::new, text_of);
            options.push(DestinationOption {
                value: text_of(&child_id),
                label: format!("{}{}", "\u{a0}\u{a0}".repeat(depth), name),
            });
            list(graph, &child_id, depth + 1, options);
        }
    }
    fn find(graph: &Graph, parent_id: &JsString, options: &mut Vec<DestinationOption>) {
        for child_id in graph.get_children(parent_id) {
            let Some(child) = graph.node(&child_id) else {
                continue;
            };
            if !visible(child) {
                continue;
            }
            let overflow = child.overflow_direction.value().copied();
            let clips = child.clips_content.value().copied().unwrap_or(false);
            let scrolls = overflow.is_some_and(|direction| {
                !matches!(direction, scene_graph::types::OverflowDirection::None)
            });
            if scrolls && clips {
                list(graph, &child_id, 0, options);
            } else {
                find(graph, &child_id, options);
            }
        }
    }
    let screen_scrolls = screen_node
        .overflow_direction
        .value()
        .copied()
        .is_some_and(|direction| !matches!(direction, scene_graph::types::OverflowDirection::None));
    if screen_scrolls {
        list(graph, &screen, 0, &mut options);
    } else {
        find(graph, &screen, &mut options);
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_variant_names_in_object_order() {
        assert_eq!(
            parse_variant_name("Size=Large, State=On"),
            vec!["Large", "On"]
        );
        assert_eq!(parse_variant_name(" State = On "), vec!["On"]);
        assert_eq!(parse_variant_name("no equals"), Vec::<String>::new());
    }
}
