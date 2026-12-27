//! `document/bindings/references.ts` and `document/property-records.ts`: resolving a record's
//! binding references in place, and normalizing its component property records.

use fig_graph::interpret::E;
use fig_graph::interpret::closure::Resolver;
use fig_graph::interpret::val::{get, guid_string, list, num, opt, str_of, truthy, undef};
use serde_json::{Map, Value};

use crate::value::{chain_mut, get_mut, list_mut, set};

/// `STYLE_REFERENCE_FIELDS`.
pub const STYLE_REFERENCE_FIELDS: [&str; 5] = [
    "styleIdForFill",
    "styleIdForStrokeFill",
    "styleIdForText",
    "styleIdForEffect",
    "styleIdForGrid",
];

const MAX_EXPRESSION_DEPTH: usize = 64;

/// A reference that names no record, as `BindingReferenceDiagnostic`.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub source_id: String,
    pub field: String,
    pub key: Value,
    pub path: Vec<Value>,
}

impl Diagnostic {
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("sourceId".into(), Value::String(self.source_id.clone()));
        o.insert("field".into(), Value::String(self.field.clone()));
        o.insert("key".into(), self.key.clone());
        o.insert("path".into(), Value::Array(self.path.clone()));
        Value::Object(o)
    }
}

/// `stringToGuid(guidToString(guid))`.
fn string_to_guid(id: &str) -> Value {
    let (session, local) = id.split_once(':').unwrap_or((id, ""));
    let part = |text: &str| num_of(text.parse::<f64>().unwrap_or(f64::NAN));
    let mut o = Map::new();
    o.insert("sessionID".into(), part(session));
    o.insert("localID".into(), part(local));
    Value::Object(o)
}

fn num_of(x: f64) -> Value {
    num(x)
}

/// `createBindingNormalizer(resources)`.
pub struct Normalizer {
    resolver: Resolver,
}

struct Ctx<'a> {
    source_id: &'a str,
    report: Option<&'a mut Vec<Diagnostic>>,
}

impl Normalizer {
    pub fn new<'a>(resources: impl IntoIterator<Item = &'a Value>) -> Result<Normalizer, E> {
        Ok(Normalizer {
            resolver: Resolver::new(resources)?,
        })
    }

    /// Resolves a whole record's references in place, reporting what names nothing.
    pub fn normalize(
        &self,
        record: &mut Value,
        report: Option<&mut Vec<Diagnostic>>,
    ) -> Result<(), E> {
        let source_id = get(record, "guid")
            .filter(|g| truthy(Some(g)))
            .map_or_else(|| "unknown".to_owned(), guid_string);
        let mut ctx = Ctx {
            source_id: &source_id,
            report,
        };
        self.visit(record, &[], &mut ctx)
    }

    fn reference(&self, reference: Option<&mut Value>, field: &str, path: &[Value], ctx: &mut Ctx) {
        let Some(reference) = reference else { return };
        let Some(asset) = get(reference, "assetRef").filter(|a| truthy(Some(a))) else {
            return;
        };
        if truthy(get(reference, "guid")) {
            return;
        }
        let key_value = get(asset, "key").cloned().unwrap_or_else(undef);
        let version = str_of(get(asset, "version")).map(str::to_owned);
        let id = str_of(Some(&key_value))
            .and_then(|key| self.resolver.resolve_asset(key, version.as_deref()));
        match id {
            None => {
                if let Some(report) = ctx.report.as_deref_mut() {
                    report.push(Diagnostic {
                        source_id: ctx.source_id.to_owned(),
                        field: field.to_owned(),
                        key: key_value,
                        path: path.to_vec(),
                    });
                }
            }
            Some(id) => set(reference, "guid", string_to_guid(&id)),
        }
    }

    fn visit(&self, node: &mut Value, path: &[Value], ctx: &mut Ctx) -> Result<(), E> {
        normalize_component_property_records(node);
        for (map, index) in consumption_entries(node) {
            let Some(entry) = get_mut(node, map)
                .and_then(|m| get_mut(m, "entries"))
                .and_then(|e| list_mut(Some(e)).get_mut(index))
            else {
                continue;
            };
            let field = get(entry, "variableField")
                .filter(|f| !f.is_null())
                .and_then(|f| f.as_str().map(str::to_owned))
                .unwrap_or_else(|| "unknown".to_owned());
            if let Some(data) = get_mut(entry, "variableData") {
                self.visit_references(data, 0, &field, path, ctx)?;
            }
        }
        for field in ["fillPaints", "strokePaints"] {
            for paint in list_mut(get_mut(node, field)) {
                let alias = chain_mut(Some(paint), &["colorVar", "value", "alias"]);
                self.reference(alias, field, path, ctx);
            }
        }
        for entry in list_mut(chain_mut(Some(node), &["variableModeBySetMap", "entries"])) {
            self.reference(
                get_mut(entry, "variableSetID"),
                "variableModeBySetMap",
                path,
                ctx,
            );
        }
        for field in STYLE_REFERENCE_FIELDS {
            self.reference(get_mut(node, field), field, path, ctx);
        }
        // A text's ranges bind variables and use styles in their own style overrides.
        for range in list_mut(chain_mut(Some(node), &["textData", "styleOverrideTable"])) {
            self.visit(range, path, ctx)?;
        }
        self.visit_children(node, path, ctx)
    }

    fn visit_children(&self, node: &mut Value, path: &[Value], ctx: &mut Ctx) -> Result<(), E> {
        for override_record in list_mut(chain_mut(Some(node), &["symbolData", "symbolOverrides"])) {
            let inner = extend(path, override_record);
            self.visit(override_record, &inner, ctx)?;
        }
        for derived in list_mut(get_mut(node, "derivedSymbolData")) {
            let inner = extend(path, derived);
            self.visit(derived, &inner, ctx)?;
        }
        Ok(())
    }

    /// `visitVariableReferences(data, visit, depth)` with the normalizing visit.
    fn visit_references(
        &self,
        data: &mut Value,
        depth: usize,
        field: &str,
        path: &[Value],
        ctx: &mut Ctx,
    ) -> Result<(), E> {
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(E::Err(
                "Error: Variable expression exceeds maximum depth".into(),
            ));
        }
        let alias = chain_mut(Some(&mut *data), &["value", "alias"]);
        if alias.as_ref().is_some_and(|a| truthy(Some(a))) {
            self.reference(alias, field, path, ctx);
        }
        let arguments = chain_mut(
            Some(data),
            &["value", "expressionValue", "expressionArguments"],
        );
        for argument in list_mut(arguments) {
            self.visit_references(argument, depth + 1, field, path, ctx)?;
        }
        Ok(())
    }
}

/// `[...path, ...(override.guidPath?.guids ?? [])]`.
fn extend(path: &[Value], record: &Value) -> Vec<Value> {
    let mut out = path.to_vec();
    out.extend(list(opt(get(record, "guidPath"), "guids")).iter().cloned());
    out
}

/// `variableConsumptionEntries(node)` as places: the map each entry sits in and its index, the
/// unkeyed ones first, then the last entry of each field in first-seen field order.
fn consumption_entries(node: &Value) -> Vec<(&'static str, usize)> {
    let mut all: Vec<(&'static str, usize, Option<String>)> = Vec::new();
    for map in ["variableConsumptionMap", "parameterConsumptionMap"] {
        for (index, entry) in list(opt(get(node, map), "entries")).iter().enumerate() {
            let field = get(entry, "variableField").filter(|f| truthy(Some(f)));
            all.push((
                map,
                index,
                field.and_then(|f| f.as_str()).map(str::to_owned),
            ));
        }
    }
    let mut unkeyed = Vec::new();
    let mut keyed: Vec<(String, (&'static str, usize))> = Vec::new();
    for (map, index, field) in all {
        match field {
            None => unkeyed.push((map, index)),
            Some(field) => match keyed.iter_mut().find(|(f, _)| *f == field) {
                Some(slot) => slot.1 = (map, index),
                None => keyed.push((field, (map, index))),
            },
        }
    }
    unkeyed.extend(keyed.into_iter().map(|(_, place)| place));
    unkeyed
}

const BOUND_FIELDS: [&str; 4] = [
    "VISIBLE",
    "TEXT_DATA",
    "OVERRIDDEN_SYMBOL_ID",
    "SLOT_CONTENT_ID",
];

/// `normalizeComponentPropertyRecords(node)`.
pub fn normalize_component_property_records(node: &mut Value) {
    for definition in list_mut(get_mut(node, "componentPropDefs")) {
        let value = opt(get(definition, "varValue"), "value").cloned();
        if truthy(get(definition, "initialValue")) {
            continue;
        }
        let Some(value) = value.filter(|v| truthy(Some(v))) else {
            continue;
        };
        let initial = match opt(get(&value, "symbolIdValue"), "guid").filter(|g| truthy(Some(g))) {
            Some(guid) => {
                let mut o = Map::new();
                o.insert("guidValue".into(), guid.clone());
                Value::Object(o)
            }
            None => value,
        };
        set(definition, "initialValue", initial);
    }
    let mut refs = Vec::new();
    for entry in list(opt(get(node, "parameterConsumptionMap"), "entries")) {
        let data = get(entry, "variableData");
        let id = opt(opt(opt(data, "value"), "propRefValue"), "defId").filter(|d| truthy(Some(d)));
        let field = get(entry, "variableField")
            .and_then(Value::as_str)
            .filter(|f| !f.is_empty());
        let (Some(id), Some(field)) = (id, field) else {
            continue;
        };
        if str_of(opt(data, "dataType")) != Some("PROP_REF") || !BOUND_FIELDS.contains(&field) {
            continue;
        }
        let mut o = Map::new();
        o.insert("defID".into(), id.clone());
        o.insert(
            "componentPropNodeField".into(),
            Value::String(field.to_owned()),
        );
        refs.push(Value::Object(o));
    }
    if refs.is_empty() {
        if let Value::Object(o) = node {
            o.shift_remove("componentPropRefs");
        }
    } else {
        set(node, "componentPropRefs", Value::Array(refs));
    }
}
