//! Port of `relinkConnectorEnds` from `packages/fig/src/node-change/generated/connector.ts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType};

use crate::guid::{Guid, guid_to_string};

/// `relinkConnectorEnds(records, graph, nodeIdToGuid)` (`connector.ts:303`).
pub fn relink_connector_ends(
    records: &mut [JsObject],
    graph: &Graph,
    node_id_to_guid: &IndexMap<JsString, Guid>,
) {
    let mut record_by_guid: HashMap<String, usize> = HashMap::new();
    for (idx, record) in records.iter().enumerate() {
        if let Some(JsValue::Object(guid_obj)) = record.get("guid")
            && let Some(guid) = Guid::from_js_object(guid_obj)
        {
            record_by_guid.insert(guid_to_string(&guid), idx);
        }
    }
    for (node_id, guid) in node_id_to_guid {
        let Some(node) = graph.node(node_id) else {
            continue;
        };
        let Some(&record_idx) = record_by_guid.get(&guid_to_string(guid)) else {
            continue;
        };
        let is_connector_node = matches!(node.type_.value(), Some(NodeType::Connector));
        let is_connector_record = matches!(
            records[record_idx].get("type"),
            Some(JsValue::String(u)) if String::from_utf16_lossy(u) == "CONNECTOR"
        );
        if !is_connector_node || !is_connector_record {
            continue;
        }
        let endpoints = [
            (
                "connectorStart",
                node.connector_start.value().and_then(|o| o.as_ref()),
            ),
            (
                "connectorEnd",
                node.connector_end.value().and_then(|o| o.as_ref()),
            ),
        ];
        for (field, endpoint) in endpoints {
            let Some(ep) = endpoint else {
                continue;
            };
            let Some(ep_node_id) = ep.node_id.as_ref().filter(|id| !id.0.is_empty()) else {
                continue;
            };
            let Some(joined) = node_id_to_guid.get(ep_node_id) else {
                continue;
            };
            if !record_by_guid.contains_key(&guid_to_string(joined)) {
                continue;
            }
            let mut pos = JsObject::new();
            pos.insert("x", JsValue::Number(ep.position.x));
            pos.insert("y", JsValue::Number(ep.position.y));
            let mut ep_obj = JsObject::new();
            ep_obj.insert("endpointNodeID", JsValue::Object(joined.to_js_object()));
            ep_obj.insert("position", JsValue::Object(pos));
            ep_obj.insert("magnet", JsValue::string(ep.magnet.as_str()));
            records[record_idx].insert(field, JsValue::Object(ep_obj));
        }
    }
}
