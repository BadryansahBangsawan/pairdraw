//! The lint tools (`tools/analyze/lint.ts`): `lint` and `lint_fix`, on slice E7's linter
//! (`crate::e7::lint`) and its `editorApplyLintFixes` operation.

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::types::{JsString, NodeField, NodePatch, NodeType, Slot};
use sg_script::read::{field, node_fields};

use super::args;
use super::host::Host;
use crate::R;
use crate::e7::lint::{LintOptions, lint as run_linter};
use crate::e8::value::{V, decode, node_object, obj, s, units};

/// `Object.keys(allRules)` (`lint/rules/index.ts`), as the schema's picklist reads it.
pub const ALL_RULES: [&str; 23] = [
    "no-hardcoded-colors",
    "no-unbound-token-values",
    "no-default-names",
    "prefer-auto-layout",
    "consistent-spacing",
    "consistent-radius",
    "color-contrast",
    "touch-target-size",
    "text-style-required",
    "min-text-size",
    "no-hidden-layers",
    "no-deeply-nested",
    "no-empty-frames",
    "pixel-perfect",
    "no-groups",
    "effect-style-required",
    "no-mixed-styles",
    "no-detached-instances",
    "design-memory-colors",
    "design-memory-fonts",
    "design-memory-font-sizes",
    "design-memory-spacing",
    "design-memory-radius",
];

/// `Object.keys(presets)` (`lint/presets.ts`).
pub const PRESETS: [&str; 3] = ["recommended", "strict", "accessibility"];

fn member<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value {
        Json::Obj(entries) => field(entries, key),
        _ => None,
    }
}

fn json_text(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(units_of)) => String::from_utf16_lossy(units_of),
        _ => String::new(),
    }
}

/// `runLint(figma, scope)`: the linter's messages, as `runLinter` encodes them.
fn messages(host: &mut Host<'_>, input: &JsValue) -> R<Vec<Json>> {
    host.fresh()?;
    let ids = args::texts(input, "ids").unwrap_or_default();
    let roots = if ids.is_empty() {
        vec![host.current_page()?]
    } else {
        ids.iter()
            .map(|id| JsString::from(String::from_utf16_lossy(id).as_str()))
            .collect()
    };
    let options = LintOptions {
        preset: Some(
            args::text(input, "preset")
                .map(|preset| String::from_utf16_lossy(&preset))
                .unwrap_or_else(|| "recommended".to_owned()),
        ),
        rules: args::texts(input, "rules").map(|rules| {
            rules
                .iter()
                .map(|rule| String::from_utf16_lossy(rule))
                .collect()
        }),
        root_ids: roots,
        ..LintOptions::default()
    };
    let encoded: Vec<u16> = run_linter(host.g, &options)?.encode_utf16().collect();
    let parsed =
        js_json::parse(&encoded).ok_or_else(|| "InvalidOp: unreadable lint result".to_owned())?;
    match member(&parsed, "messages") {
        Some(Json::Arr(items)) => Ok(items.clone()),
        _ => Ok(Vec::new()),
    }
}

fn count(messages: &[Json], severity: &str) -> f64 {
    messages
        .iter()
        .filter(|message| json_text(member(message, "severity")) == severity)
        .count() as f64
}

/// `safeFixes(messages).length`: the findings whose `fix` applies as they are.
fn fixable(messages: &[Json]) -> f64 {
    messages
        .iter()
        .filter(|message| member(message, "fix").is_some())
        .count() as f64
}

fn severity_rank(message: &Json) -> u8 {
    match json_text(member(message, "severity")).as_str() {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    }
}

/// `array.slice(0, limit)`: `limit` through `ToIntegerOrInfinity`, as `slice` reads it.
pub(super) fn head<T: Clone>(items: &[T], limit: f64) -> Vec<T> {
    let end = if limit.is_nan() {
        0.0
    } else {
        let n = limit.trunc();
        if n >= 0.0 {
            n.min(items.len() as f64)
        } else {
            (items.len() as f64 + n).max(0.0)
        }
    };
    items[..end as usize].to_vec()
}

/// `describeMessage(message)`.
fn describe(message: &Json) -> V {
    let path = match member(message, "nodePath") {
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| json_text(Some(item)))
            .collect::<Vec<_>>()
            .join(" / "),
        _ => String::new(),
    };
    let value = |key: &str| member(message, key).map_or(V::Undef, |json| decode(json, true));
    obj(vec![
        ("rule", value("ruleId")),
        ("severity", value("severity")),
        ("message", value("message")),
        ("node_id", value("nodeId")),
        ("node_name", value("nodeName")),
        ("path", V::Str(units(&path))),
        ("suggest", value("suggest")),
        ("fix", value("fix")),
        ("suggestions", value("suggestions")),
    ])
}

fn summary(messages: &[Json]) -> V {
    obj(vec![
        ("errors", V::Num(count(messages, "error"))),
        ("warnings", V::Num(count(messages, "warning"))),
        ("info", V::Num(count(messages, "info"))),
    ])
}

/// `lint`: the findings, sorted by severity, the first `limit` of them.
pub fn lint(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let mut messages = messages(host, input)?;
    let limit = args::num(input, "limit").unwrap_or(30.0);
    messages.sort_by_key(severity_rank);
    let mut fields = vec![
        ("errors", V::Num(count(&messages, "error"))),
        ("warnings", V::Num(count(&messages, "warning"))),
        ("info", V::Num(count(&messages, "info"))),
        ("fixable", V::Num(fixable(&messages))),
        (
            "issues",
            V::Arr(head(&messages, limit).iter().map(describe).collect()),
        ),
    ];
    if messages.len() as f64 > limit {
        fields.push(("truncated", V::Num(messages.len() as f64 - limit)));
    }
    Ok(obj(fields))
}

/// `lintFixRequests`: one `{nodeId, fix}` per finding, its own fix or (with `suggestions`) its
/// first suggestion.
fn lint_fix_requests(messages: &[Json], suggestions: bool) -> Vec<(JsString, Json)> {
    let mut requests = Vec::new();
    for message in messages {
        let fix = member(message, "fix").or_else(|| {
            suggestions
                .then(|| member(message, "suggestions"))
                .flatten()
                .and_then(|list| match list {
                    Json::Arr(items) => items.first(),
                    _ => None,
                })
        });
        let (Some(Json::Str(node_id)), Some(fix)) = (member(message, "nodeId"), fix) else {
            continue;
        };
        requests.push((JsString(node_id.clone()), fix.clone()));
    }
    requests
}

/// `Reflect.get(node, key) !== value`, over the raw layer's fields.
fn same_value(value: &V, expected: &Json) -> bool {
    match (value, expected) {
        (V::Num(a), Json::Num(b)) => a == b,
        (V::Str(a), Json::Str(b)) => a == b,
        (V::Bool(a), Json::Bool(b)) => a == b,
        (V::Null, Json::Null) => true,
        _ => false,
    }
}

fn ancestors(g: &Graph, id: &JsString) -> Vec<JsString> {
    let mut out = Vec::new();
    let mut current = g.node(id).and_then(|n| crate::truthy_parent(n).cloned());
    while let Some(parent) = current {
        current = g
            .node(&parent)
            .and_then(|n| crate::truthy_parent(n).cloned());
        out.push(parent);
    }
    out
}

/// `applyLintFixes(graphFixTarget(graph), requests)` (`lint/fixes.ts:107`): the graph written
/// directly, without the app's layout pass, as the headless tool writes it.
fn apply_fixes(host: &mut Host<'_>, requests: &[(JsString, Json)]) -> R<f64> {
    let mut updates: Vec<(JsString, NodePatch)> = Vec::new();
    let mut conversions: Vec<JsString> = Vec::new();
    let mut deletions: Vec<JsString> = Vec::new();
    let mut components: Vec<JsString> = Vec::new();
    let mut applied = 0.0;
    for (id, fix) in requests {
        let Json::Obj(entries) = fix else { continue };
        let Some(node) = host.g.node(id) else {
            continue;
        };
        let raw = node_object(node);
        match json_text(field(entries, "kind")).as_str() {
            "bind-variable" => {
                let path = json_text(field(entries, "path"));
                let Some(Json::Str(variable_id)) = field(entries, "variableId") else {
                    continue;
                };
                host.g
                    .bind_variable(id, &path, &JsString(variable_id.clone()))?;
            }
            "set" => {
                let Some(Json::Obj(changes)) = field(entries, "changes") else {
                    continue;
                };
                let kept: Vec<(Vec<u16>, Json)> = changes
                    .iter()
                    .filter(|(key, value)| {
                        !same_value(&raw.get(&String::from_utf16_lossy(key)), value)
                    })
                    .cloned()
                    .collect();
                if kept.is_empty() {
                    continue;
                }
                let op: Vec<(Vec<u16>, Json)> = vec![(units("changes"), Json::Obj(kept))];
                let patch = node_fields(&op, "changes")?;
                // The graph's own component sync follows an edit: the instance that inherits the
                // changed field takes it, as `editDocument`'s drain does.
                if let Some(component) = host
                    .g
                    .closest(id, &mut |_, node| Ok(crate::kind(node) == "COMPONENT"))?
                    && !components.contains(&component)
                {
                    components.push(component);
                }
                match updates.iter_mut().find(|(u, _)| u == id) {
                    Some(entry) => entry.1 = entry.1.spread(&patch),
                    None => updates.push((id.clone(), patch)),
                }
            }
            "convert-to-frame" => {
                if !raw.get("type").same(&s("GROUP")) || conversions.contains(id) {
                    continue;
                }
                conversions.push(id.clone());
            }
            "delete" => {
                if raw.get("visible").truthy() || deletions.contains(id) {
                    continue;
                }
                deletions.push(id.clone());
            }
            _ => continue,
        }
        applied += 1.0;
    }
    for (id, patch) in updates {
        host.g.update_node(&id, patch)?;
    }
    for id in conversions {
        // `graph.updateNode(nodeId, { type: 'FRAME' })`, the only change `convertToFrame` makes.
        host.g.update_node(
            &id,
            NodePatch(vec![NodeField::Type(Slot::Value(NodeType::Frame))]),
        )?;
    }
    let roots: Vec<JsString> = deletions
        .iter()
        .filter(|id| g_ancestors_clear(host.g, id, &deletions))
        .cloned()
        .collect();
    for id in roots {
        host.g.delete_node(&id)?;
    }
    if !components.is_empty() {
        components.sort_by_key(|id| ancestors(host.g, id).len());
        host.g.sync_instances_together(&components)?;
        // `flushComponentSync` lays out the pages its sync changed; do the same so the instances
        // take the component's new size before the tool returns.
        let mut seeds = components.clone();
        for component in &components {
            seeds.extend(host.g.get_instances(component));
        }
        let mut pages: Vec<JsString> = Vec::new();
        for seed in seeds {
            if let Some(page) = host
                .g
                .closest(&seed, &mut |_, node| Ok(crate::kind(node) == "CANVAS"))?
                && !pages.contains(&page)
            {
                pages.push(page);
            }
        }
        let script = &mut *host.script;
        let g = &mut *host.g;
        crate::driver::with_editor(script, |editor| {
            for page in &pages {
                crate::layout::compute_all_layouts(&mut editor.layout, g, Some(page))?;
            }
            Ok(())
        })?;
    }
    Ok(applied)
}

fn g_ancestors_clear(g: &Graph, id: &JsString, deletions: &[JsString]) -> bool {
    !ancestors(g, id)
        .iter()
        .any(|parent| deletions.contains(parent))
}

/// `lint_fix`: apply each finding's fix, then report what remains.
pub fn lint_fix(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let found = messages(host, input)?;
    let requests = lint_fix_requests(&found, args::boolean(input, "suggestions").unwrap_or(false));
    let applied = apply_fixes(host, &requests)?;
    let remaining = summary(&messages(host, input)?);
    Ok(obj(vec![
        ("applied", V::Num(applied)),
        ("remaining", remaining),
    ]))
}
