//! Text modification tools (`packages/core/src/tools/modify/text.ts`): `set_text_properties`.

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::shared_styles::style_detachment_changes;
use scene_graph::types::{
    CharacterStyleOverride, Field, FontFeature, HyperlinkTarget, HyperlinkTargetType, JsString,
    NodeField, NodePatch, Slot,
};

use super::args;
use super::host::Host;
use super::json::not_found;
use crate::e8::value::{self, V, obj, s, units};
use crate::{R, assert_node_editable, kind, truthy_parent};

/// `GEOMETRY_FIELDS` (`figma-api/accessor-utils.ts`).
const GEOMETRY_FIELDS: [&str; 8] = [
    "visible", "x", "y", "width", "height", "rotation", "flipX", "flipY",
];

fn text_str(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

/// Whether `typed` begins with a scheme (`^([a-z][a-z\d+.-]*):`) that is not `http`, `https`,
/// `mailto`, `localhost`, or a dotted host (`example.com:8080`).
fn typed_scheme(typed: &str) -> Option<String> {
    let bytes = typed.as_bytes();
    let first = *bytes.first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let colon = typed.find(':')?;
    let prefix = &typed[..colon];
    if prefix
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    {
        Some(prefix.to_ascii_lowercase())
    } else {
        None
    }
}

/// `hasForeignScheme(typed)` (`tools/modify/text.ts`).
fn has_foreign_scheme(typed: &str) -> bool {
    let Some(scheme) = typed_scheme(typed) else {
        return false;
    };
    if scheme.contains('.') || scheme == "localhost" {
        return false;
    }
    !matches!(scheme.as_str(), "http" | "https" | "mailto")
}

/// `SCHEME_PREFIX`: `^([a-z][a-z\d+.-]*):(?!\d)` (case-insensitive).
fn has_scheme_prefix(typed: &str) -> bool {
    let Some(scheme) = typed_scheme(typed) else {
        return false;
    };
    let after = &typed[scheme.len() + 1..];
    !after.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

/// `BARE_EMAIL`: `^[^\s@/:]+@[^\s@/:]+\.[^\s@/:]+$`.
fn is_bare_email(typed: &str) -> bool {
    let Some((local, domain)) = typed.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    let bad = |c: char| c.is_whitespace() || matches!(c, '@' | '/' | ':');
    if local.chars().any(bad) || domain.chars().any(bad) {
        return false;
    }
    let Some((head, tail)) = domain.split_once('.') else {
        return false;
    };
    !head.is_empty() && !tail.is_empty()
}

/// `isOpenableLinkURL` (`text/hyperlink.ts`): `http:`, `https:`, or `mailto:` with a target.
fn is_openable_link_url(candidate: &str) -> bool {
    let Some(scheme) = typed_scheme(candidate) else {
        return false;
    };
    let rest = &candidate[scheme.len() + 1..];
    match scheme.as_str() {
        "mailto" => !rest.is_empty(),
        "http" | "https" => {
            let after_slashes = rest.trim_start_matches('/');
            let host_port = after_slashes
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default();
            let host = host_port.split(':').next().unwrap_or_default();
            !host.is_empty()
        }
        _ => false,
    }
}

/// `normalizeLinkURL(input)` (`text/hyperlink.ts`).
fn normalize_link_url(input: &str) -> Option<String> {
    let typed = input.trim();
    if typed.is_empty() || typed.chars().any(char::is_whitespace) {
        return None;
    }
    let candidate = if typed.starts_with("//") {
        format!("https:{typed}")
    } else if !has_scheme_prefix(typed) {
        if is_bare_email(typed) {
            format!("mailto:{typed}")
        } else {
            format!("https://{typed}")
        }
    } else {
        typed.to_owned()
    };
    is_openable_link_url(&candidate).then_some(candidate)
}

enum RequestedLink {
    None,
    Link(Option<HyperlinkTarget>),
    Error(String),
}

/// `requestedHyperlink(hyperlink)` (`tools/modify/text.ts`).
fn requested_hyperlink(raw: Option<&JsValue>) -> RequestedLink {
    let Some(raw) = raw else {
        return RequestedLink::None;
    };
    let text = match raw {
        JsValue::Null => return RequestedLink::Link(None),
        JsValue::String(u) => text_str(u),
        _ => return RequestedLink::None,
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return RequestedLink::Link(None);
    }
    let url = if has_foreign_scheme(trimmed) {
        None
    } else {
        normalize_link_url(&text)
    };
    let Some(url) = url else {
        return RequestedLink::Error(format!(
            "\"{text}\" is not a link the editor opens: use an http, https, or mailto address"
        ));
    };
    let lowered = if let Some(scheme) = typed_scheme(&url) {
        format!("{scheme}{}", &url[scheme.len()..])
    } else {
        url
    };
    let value = if lowered.starts_with("mailto:") {
        lowered
    } else if let Some(rest) = lowered
        .strip_prefix("http://")
        .or_else(|| lowered.strip_prefix("https://"))
    {
        if !rest.is_empty()
            && !rest.starts_with(['/', '?', '#'])
            && !rest.chars().any(char::is_whitespace)
        {
            lowered
        } else {
            let scheme = if lowered.starts_with("https:") {
                "https"
            } else {
                "http"
            };
            let trimmed_rest = rest.trim_start_matches('/');
            format!("{scheme}://{trimmed_rest}")
        }
    } else {
        let scheme = if lowered.starts_with("https:") {
            "https"
        } else {
            "http"
        };
        let rest = lowered[scheme.len() + 1..].trim_start_matches('/');
        format!("{scheme}://{rest}")
    };
    RequestedLink::Link(Some(HyperlinkTarget {
        type_: HyperlinkTargetType::Url,
        value: JsString(units(&value)),
    }))
}

/// `badFeatureEntry(features)` (`tools/modify/text.ts`).
fn parse_font_features(raw: Option<&JsValue>) -> Result<Option<Vec<(String, bool)>>, String> {
    let Some(JsValue::Object(map)) = raw else {
        return Ok(None);
    };
    let mut entries = Vec::new();
    for (key, value) in map.iter() {
        let tag = text_str(key);
        if tag.len() != 4 {
            return Err(format!(
                "\"{tag}\" is not a four-letter OpenType feature tag"
            ));
        }
        let JsValue::Bool(enabled) = value else {
            let kind = match value {
                JsValue::Undefined => "undefined",
                JsValue::Null | JsValue::Object(_) | JsValue::Array(_) => "object",
                JsValue::Bool(_) => "boolean",
                JsValue::Number(_) => "number",
                JsValue::String(_) => "string",
                JsValue::BigInt(_) => "bigint",
                JsValue::Map(_)
                | JsValue::Set(_)
                | JsValue::Bytes(_)
                | JsValue::Buffer(_)
                | JsValue::Date(_) => "object",
            };
            return Err(format!(
                "Feature \"{tag}\" needs a boolean value, received {kind}"
            ));
        };
        entries.push((tag, *enabled));
    }
    Ok(Some(entries))
}

/// `editNode(graph, id, changes, fitOptions)` (`figma-api/accessor-utils.ts`).
fn edit_text_node(g: &mut Graph, id: &JsString, changes: Vec<(Vec<u16>, V)>) -> R<()> {
    assert_node_editable(g, id)?;
    let applied: Vec<(Vec<u16>, V)> = changes
        .into_iter()
        .filter(|(_, v)| !matches!(v, V::Undef))
        .collect();
    if applied.is_empty() {
        return Ok(());
    }
    let before = g.node(id).cloned();
    let edit = match &before {
        Some(before) => {
            let mut applied = applied;
            let sized = crate::e6::text_auto_resize_changes(
                before,
                &value::to_patch(&V::Obj(applied.clone()))?,
            );
            value::assign(&mut applied, &value::from_patch(&sized));
            let patch = value::to_patch(&V::Obj(applied))?;
            style_detachment_changes(before, &patch)
        }
        None => value::to_patch(&V::Obj(applied))?,
    };
    let edit_value = value::from_patch(&edit);
    let V::Obj(edit_fields) = &edit_value else {
        return Ok(());
    };
    let before_object = before.as_ref().map(value::node_object);
    let changed: Vec<JsString> = edit_fields
        .iter()
        .filter(|(k, v)| match &before_object {
            None => true,
            Some(b) => !v.same(&b.get(&text_str(k))),
        })
        .map(|(k, _)| JsString(k.clone()))
        .collect();
    let geometry = edit_fields
        .iter()
        .any(|(k, _)| GEOMETRY_FIELDS.iter().any(|f| units(f) == *k));
    g.update_node(id, edit)?;
    g.record_instance_override(id, &changed)?;
    if geometry {
        let parent = g.node(id).and_then(truthy_parent).cloned();
        if let Some(parent) = parent
            && g.node(&parent)
                .is_some_and(|p| matches!(kind(p), "GROUP" | "BOOLEAN_OPERATION"))
        {
            let mut fits = 0.0;
            g.fit_enclosing_groups(std::slice::from_ref(&parent), &mut fits)?;
        }
    }
    Ok(())
}

/// `set_text_properties` (`packages/core/src/tools/modify/text.ts`).
pub fn set_text_properties(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node_id) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    let Some(node_type) = host.g.node(&node_id).map(kind) else {
        return Ok(not_found(&id));
    };
    if node_type != "TEXT" {
        return Ok(obj(vec![(
            "error",
            s(&format!("Node \"{}\" is not a TEXT node", text_str(&id.0))),
        )]));
    }
    let hyperlink = match requested_hyperlink(args::raw(input, "hyperlink")) {
        RequestedLink::None => None,
        RequestedLink::Link(link) => Some(link),
        RequestedLink::Error(err) => return Ok(obj(vec![("error", s(&err))])),
    };
    let font_features = match parse_font_features(args::raw(input, "font_features")) {
        Ok(features) => features,
        Err(err) => return Ok(obj(vec![("error", s(&err))])),
    };

    let mut updated: Vec<V> = Vec::new();
    if let Some(align_h) = args::text(input, "align_horizontal") {
        edit_text_node(
            host.g,
            &node_id,
            vec![(units("textAlignHorizontal"), V::Str(align_h))],
        )?;
        updated.push(s("textAlignHorizontal"));
    }
    if let Some(align_v) = args::text(input, "align_vertical") {
        edit_text_node(
            host.g,
            &node_id,
            vec![(units("textAlignVertical"), V::Str(align_v))],
        )?;
        updated.push(s("textAlignVertical"));
    }
    if let Some(auto_resize) = args::text(input, "auto_resize") {
        edit_text_node(
            host.g,
            &node_id,
            vec![(units("textAutoResize"), V::Str(auto_resize))],
        )?;
        updated.push(s("textAutoResize"));
    }
    if let Some(direction) = args::text(input, "direction") {
        edit_text_node(
            host.g,
            &node_id,
            vec![(units("textDirection"), V::Str(direction))],
        )?;
        updated.push(s("textDirection"));
    }
    if let Some(decoration) = args::text(input, "text_decoration") {
        let Some(node) = host.g.node(&node_id).cloned() else {
            return Ok(not_found(&id));
        };
        let patch = value::to_patch(&obj(vec![("textDecoration", V::Str(decoration))]))?;
        let changes = crate::e6::text_style_changes(&node, &patch);
        let V::Obj(fields) = value::from_patch(&changes) else {
            return Ok(obj(vec![
                ("id", V::Str(id.0)),
                ("updated", V::Arr(updated)),
            ]));
        };
        edit_text_node(host.g, &node_id, fields)?;
        updated.push(s("textDecoration"));
    }
    if let Some(features) = font_features {
        let Some(node) = host.g.node(&node_id).cloned() else {
            return Ok(not_found(&id));
        };
        let mut merged: IndexMap<String, bool> = IndexMap::new();
        if let Some(existing) = node.font_features.value() {
            for feature in existing {
                merged.insert(text_str(&feature.tag.0), feature.enabled);
            }
        }
        for (tag, enabled) in features {
            merged.insert(tag.to_ascii_uppercase(), enabled);
        }
        let next: Vec<FontFeature> = merged
            .into_iter()
            .map(|(tag, enabled)| FontFeature {
                tag: JsString(units(&tag)),
                enabled,
            })
            .collect();
        let V::Obj(fields) =
            value::from_patch(&NodePatch(vec![NodeField::Fontfeatures(Slot::Value(next))]))
        else {
            return Ok(obj(vec![
                ("id", V::Str(id.0)),
                ("updated", V::Arr(updated)),
            ]));
        };
        edit_text_node(host.g, &node_id, fields)?;
        updated.push(s("fontFeatures"));
    }
    if let Some(link) = hyperlink {
        let Some(node) = host.g.node(&node_id).cloned() else {
            return Ok(not_found(&id));
        };
        let end = node.text.value().map_or(0.0, |text| text.0.len() as f64);
        let patch = CharacterStyleOverride {
            hyperlink: Field::Value(link),
            ..Default::default()
        };
        let runs = crate::e6::style_runs_with_patch(&node, 0.0, end, &patch);
        let V::Obj(fields) =
            value::from_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]))
        else {
            return Ok(obj(vec![
                ("id", V::Str(id.0)),
                ("updated", V::Arr(updated)),
            ]));
        };
        edit_text_node(host.g, &node_id, fields)?;
        updated.push(s("hyperlink"));
    }
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("updated", V::Arr(updated)),
    ]))
}
