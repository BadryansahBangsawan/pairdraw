//! `export/variables.ts`, `variables/graph.ts`: how an export writes the variables its layers
//! bind and the modes they pin: `variable`, `mode` and `declarations()`.

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Collection, VarType, VarValue, Variable, modes_default_first};
use scene_graph::types::JsString;

use crate::connectors::layers_under;
use crate::values::{helper_call, node_value, object};

/// `Reference(name, member?)` as the driver writes it.
fn reference(name: &[u16], member: Option<&JsString>) -> JsValue {
    let name = JsValue::String(name.to_vec());
    match member {
        Some(member) => object([("$ref", name), ("member", text_value(member))]),
        None => object([("$ref", name)]),
    }
}

fn text_value(text: &JsString) -> JsValue {
    JsValue::String(text.0.clone())
}

/// `collectionNamed(graph, name)`: the one collection with this name; `Err` for a name several share.
fn collection_named<'g>(graph: &'g Graph, name: &JsString) -> Result<Option<&'g Collection>, ()> {
    let mut matches = graph
        .vars()
        .collections()
        .values()
        .filter(|item| item.name == *name);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(());
    }
    Ok(first)
}

/// `variableNamed(graph, collection, name)`.
fn variable_named<'g>(
    graph: &'g Graph,
    collection: &Collection,
    name: &JsString,
) -> Option<&'g Variable> {
    collection
        .variable_ids
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .find(|variable| variable.name == *name)
}

/// `resolveVariableId(graph, designVar(...))` as `variableReferences` calls it: `Err` where TS
/// throws, which every caller catches.
fn resolve_variable_id(
    graph: &Graph,
    collection: Option<&JsString>,
    name: &JsString,
) -> Result<Option<JsString>, ()> {
    if let Some(collection) = collection {
        let found = collection_named(graph, collection)?;
        return Ok(found
            .and_then(|found| variable_named(graph, found, name))
            .map(|variable| variable.id.clone()));
    }
    if graph.vars().variables().contains_key(name) {
        return Ok(Some(name.clone()));
    }
    let live = graph.live_variables();
    let mut matches = live
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .filter(|item| item.name == *name);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(());
    }
    Ok(first.map(|variable| variable.id.clone()))
}

/// `finds(handle, variableId)`.
fn finds(graph: &Graph, collection: Option<&JsString>, name: &JsString, id: &JsString) -> bool {
    matches!(resolve_variable_id(graph, collection, name), Ok(Some(found)) if found == *id)
}

/// `findsMode(collection, mode, collectionId, modeId)`: `variableModes(graph, designMode(...))`.
fn finds_mode(
    graph: &Graph,
    collection: &JsString,
    mode: &JsString,
    collection_id: &JsString,
    mode_id: &JsString,
) -> bool {
    let found = match graph.vars().collections().get(collection) {
        Some(found) => Some(found),
        None => match collection_named(graph, collection) {
            Ok(found) => found,
            Err(()) => return false,
        },
    };
    let Some(found) = found else {
        return false;
    };
    let Some(wanted) = found.modes.iter().find(|item| item.name == *mode) else {
        return false;
    };
    found.id == *collection_id && wanted.mode_id == *mode_id
}

fn references_variable(graph: &Graph, id: &JsString) -> JsValue {
    let Some(variable) = graph.vars().variables().get(id) else {
        return text_value(id);
    };
    if finds(graph, None, &variable.name, id) {
        return helper_call("designVar", vec![text_value(&variable.name)]);
    }
    match graph.vars().collections().get(&variable.collection_id) {
        Some(collection) if finds(graph, Some(&collection.name), &variable.name, id) => {
            helper_call(
                "designVar",
                vec![text_value(&collection.name), text_value(&variable.name)],
            )
        }
        _ => text_value(id),
    }
}

fn references_mode(graph: &Graph, collection_id: &JsString, mode_id: &JsString) -> JsValue {
    let collection = graph.vars().collections().get(collection_id);
    let mode = collection.and_then(|c| c.modes.iter().find(|item| item.mode_id == *mode_id));
    let (Some(collection), Some(mode)) = (collection, mode) else {
        return text_value(mode_id);
    };
    let named = [&collection.name, collection_id]
        .into_iter()
        .find(|name| finds_mode(graph, name, &mode.name, collection_id, mode_id));
    // `named ? helperCall(...) : modeId`: an empty name found is falsy.
    match named {
        Some(name) if !name.0.is_empty() => {
            helper_call("designMode", vec![text_value(name), text_value(&mode.name)])
        }
        _ => text_value(mode_id),
    }
}

/// Words JavaScript reserves, which no `const` may be named.
const RESERVED_WORDS: &[&str] = &[
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "arguments",
    "eval",
    "undefined",
    "NaN",
    "Infinity",
];

/// `DESIGN_JSX_ELEMENTS`' names.
const ELEMENT_NAMES: &[&str] = &[
    "Frame",
    "Text",
    "Span",
    "Paragraph",
    "Rectangle",
    "Ellipse",
    "Line",
    "Star",
    "Polygon",
    "Vector",
    "Group",
    "Section",
    "Component",
    "ComponentSet",
    "Instance",
    "View",
    "Rect",
    "Icon",
    "Sticky",
    "Shape",
    "Connector",
    "Button.Root",
    "Toggle.Root",
    "Switch.Root",
    "Switch.Thumb",
    "Checkbox.Root",
    "Checkbox.Indicator",
    "RadioGroup.Root",
    "RadioGroup.Item",
    "RadioGroup.Indicator",
    "ToggleGroup.Root",
    "ToggleGroup.Item",
    "Slider.Root",
    "Slider.Track",
    "Slider.Range",
    "Slider.Thumb",
    "Progress.Root",
    "Progress.Track",
    "Progress.Indicator",
    "Tabs.Root",
    "Tabs.List",
    "Tabs.Trigger",
    "Tabs.Content",
    "Collapsible.Root",
    "Collapsible.Trigger",
    "Collapsible.Content",
    "Accordion.Root",
    "Accordion.Item",
    "Accordion.Header",
    "Accordion.Trigger",
    "Accordion.Content",
    "NumberField.Root",
    "NumberField.Input",
    "NumberField.Increment",
    "NumberField.Decrement",
    "TextField.Root",
    "TextField.Input",
    "Textarea.Root",
    "Textarea.Input",
];

/// `DESIGN_JSX_HELPERS`' names.
const HELPER_NAMES: &[&str] = &[
    "solid",
    "gradient",
    "linearGradient",
    "radialGradient",
    "angularGradient",
    "diamondGradient",
    "shader",
    "shaderSource",
    "dropShadow",
    "innerShadow",
    "layerBlur",
    "backgroundBlur",
    "foregroundBlur",
    "noise",
    "texture",
    "defineVars",
    "defineMode",
    "designVar",
    "designMode",
    "property",
    "ref",
];

/// `/^[A-Za-z_$][\w$]*$/`.
#[must_use]
pub fn is_handle(units: &[u16]) -> bool {
    let word = |unit: u16| matches!(unit, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A | 0x5F | 0x24);
    match units.split_first() {
        Some((first, rest)) => {
            word(*first) && !matches!(first, 0x30..=0x39) && rest.iter().all(|u| word(*u))
        }
        None => false,
    }
}

/// `handleName(name, taken, fallback)`.
fn handle_name(name: &JsString, taken: &mut IndexSet<Vec<u16>>, fallback: &[u16]) -> Vec<u16> {
    let camel = es_toolkit::camel_case(&name.0);
    let base = if is_handle(&camel) {
        camel
    } else {
        fallback.to_vec()
    };
    let mut candidate = base.clone();
    let mut count = 2;
    while taken.contains(&candidate) {
        candidate = base.clone();
        candidate.extend(count.to_string().encode_utf16());
        count += 1;
    }
    taken.insert(candidate.clone());
    candidate
}

/// `aliasOf(value)`.
fn alias_of(value: Option<&VarValue>) -> Option<&JsString> {
    match value {
        Some(VarValue::Alias(id)) => Some(id),
        _ => None,
    }
}

/// `definable(variable)`: a value `defineVars` can write is a color, a number, a boolean or an alias.
fn definable(variable: &Variable) -> bool {
    variable.type_ != VarType::String
        && variable.values_by_mode.0.iter().all(|(_, value)| {
            matches!(
                value,
                VarValue::Num(_) | VarValue::Bool(_) | VarValue::Alias(_) | VarValue::Color(_)
            )
        })
}

fn values(variable: &Variable) -> impl Iterator<Item = &VarValue> {
    variable.values_by_mode.0.iter().map(|(_, value)| value)
}

fn value_in<'v>(variable: &'v Variable, mode: &JsString) -> Option<&'v VarValue> {
    variable
        .values_by_mode
        .0
        .iter()
        .find(|(key, _)| key == mode)
        .map(|(_, value)| value)
}

/// `boundVariableIds(graph, rootIds)`.
fn bound_variable_ids(graph: &Graph, root_ids: &[JsString]) -> Result<IndexSet<JsString>, String> {
    let mut ids = IndexSet::new();
    for layer in layers_under(graph, root_ids) {
        let value = node_value(layer)?;
        if let JsValue::Object(bound) = crate::values::get(&value, "boundVariables")? {
            for (_, item) in bound.iter() {
                if let JsValue::String(units) = item {
                    ids.insert(JsString(units.clone()));
                }
            }
        }
    }
    Ok(ids)
}

/// `findsByName(graph, variable)`.
fn finds_by_name(graph: &Graph, variable: &Variable) -> bool {
    let Some(collection) = graph.vars().collections().get(&variable.collection_id) else {
        return false;
    };
    match collection_named(graph, &collection.name) {
        Ok(Some(found)) if found.id == collection.id => {}
        _ => return false,
    }
    matches!(
        resolve_variable_id(graph, Some(&collection.name), &variable.name),
        Ok(Some(found)) if found == variable.id
    )
}

/// `definableVariables(graph, rootIds)`.
fn definable_variables(graph: &Graph, bound: &IndexSet<JsString>) -> IndexSet<JsString> {
    fn include(graph: &Graph, id: &JsString, included: &mut IndexSet<JsString>) {
        let Some(variable) = graph.vars().variables().get(id) else {
            return;
        };
        if included.contains(id) || !definable(variable) || !finds_by_name(graph, variable) {
            return;
        }
        included.insert(id.clone());
        for value in values(variable) {
            if let Some(target) = alias_of(Some(value)) {
                include(graph, target, included);
            }
        }
    }
    let mut included = IndexSet::new();
    for id in bound {
        include(graph, id, &mut included);
    }
    included
}

/// `byCollectionOf(graph, included)`.
fn by_collection_of(
    graph: &Graph,
    included: &IndexSet<JsString>,
) -> IndexMap<JsString, Vec<JsString>> {
    let mut by_collection: IndexMap<JsString, Vec<JsString>> = IndexMap::new();
    for id in included {
        if let Some(variable) = graph.vars().variables().get(id) {
            by_collection
                .entry(variable.collection_id.clone())
                .or_default()
                .push(id.clone());
        }
    }
    for (collection_id, variables) in &mut by_collection {
        let listed: &[JsString] = graph
            .vars()
            .collections()
            .get(collection_id)
            .map_or(&[], |c| c.variable_ids.as_slice());
        let position = |id: &JsString| -> i64 {
            listed
                .iter()
                .position(|item| item == id)
                .map_or(-1, |at| at as i64)
        };
        variables.sort_by_key(position);
    }
    by_collection
}

/// `declarationOrder(graph, byCollection)`.
fn declaration_order(
    graph: &Graph,
    by_collection: &IndexMap<JsString, Vec<JsString>>,
) -> Vec<JsString> {
    fn visit(
        graph: &Graph,
        by_collection: &IndexMap<JsString, Vec<JsString>>,
        id: &JsString,
        order: &mut Vec<JsString>,
        visiting: &mut IndexSet<JsString>,
    ) {
        if order.contains(id) || visiting.contains(id) {
            return;
        }
        visiting.insert(id.clone());
        let collection = graph.vars().collections().get(id);
        for variable_id in by_collection.get(id).map_or(&[][..], Vec::as_slice) {
            let Some(variable) = graph.vars().variables().get(variable_id) else {
                continue;
            };
            let target = collection.and_then(|c| alias_of(value_in(variable, &c.default_mode_id)));
            let aliased = target.and_then(|t| graph.vars().variables().get(t));
            if let Some(aliased) = aliased {
                visit(
                    graph,
                    by_collection,
                    &aliased.collection_id,
                    order,
                    visiting,
                );
            }
        }
        order.push(id.clone());
    }
    let mut order = Vec::new();
    let mut visiting = IndexSet::new();
    for id in by_collection.keys() {
        visit(graph, by_collection, id, &mut order, &mut visiting);
    }
    order
}

/// What `declaredVariables` finds.
struct Declared {
    included: IndexSet<JsString>,
    by_collection: IndexMap<JsString, Vec<JsString>>,
    order: Vec<JsString>,
}

/// `declaredVariables(graph, rootIds)`.
fn declared_variables(graph: &Graph, bound: &IndexSet<JsString>) -> Declared {
    let mut included = definable_variables(graph, bound);
    let by_collection = by_collection_of(graph, &included);
    let order = declaration_order(graph, &by_collection);
    let position = |id: &JsString| order.iter().position(|item| item == id);
    let declared_earlier = |included: &IndexSet<JsString>, variable: &Variable| -> bool {
        let collection = graph.vars().collections().get(&variable.collection_id);
        let target = collection.and_then(|c| alias_of(value_in(variable, &c.default_mode_id)));
        let aliased = target
            .filter(|t| included.contains(*t))
            .and_then(|t| graph.vars().variables().get(t));
        match aliased {
            None => true,
            Some(aliased) => position(&aliased.collection_id) < position(&variable.collection_id),
        }
    };
    let aliases_declared = |included: &IndexSet<JsString>, variable: &Variable| -> bool {
        values(variable).all(|value| alias_of(Some(value)).is_none_or(|t| included.contains(t)))
    };
    let listed: Vec<JsString> = by_collection.values().flatten().cloned().collect();
    for id in &listed {
        if let Some(variable) = graph.vars().variables().get(id)
            && !declared_earlier(&included, variable)
        {
            included.shift_remove(id);
        }
    }
    loop {
        let unresolved: Vec<JsString> = included
            .iter()
            .filter(|id| {
                graph
                    .vars()
                    .variables()
                    .get(*id)
                    .is_some_and(|variable| !aliases_declared(&included, variable))
            })
            .cloned()
            .collect();
        for id in &unresolved {
            included.shift_remove(id);
        }
        if unresolved.is_empty() {
            break;
        }
    }
    // What is left is declared only if a layer still uses it, itself or through an alias.
    fn use_variable(
        graph: &Graph,
        id: &JsString,
        included: &IndexSet<JsString>,
        used: &mut IndexSet<JsString>,
    ) {
        let Some(variable) = graph.vars().variables().get(id) else {
            return;
        };
        if used.contains(id) || !included.contains(id) {
            return;
        }
        used.insert(id.clone());
        for value in values(variable) {
            if let Some(target) = alias_of(Some(value)) {
                use_variable(graph, target, included, used);
            }
        }
    }
    let mut used = IndexSet::new();
    for id in bound {
        use_variable(graph, id, &included, &mut used);
    }
    included.retain(|id| used.contains(id));
    let by_collection = by_collection_of(graph, &included);
    Declared {
        included,
        by_collection,
        order,
    }
}

/// One collection `defineVars` declares: its handle, and handles for the modes after the first.
struct Defined {
    name: Vec<u16>,
    variables: Vec<JsString>,
    modes: IndexMap<JsString, Vec<u16>>,
}

/// `definitionExport(graph, rootIds)`'s `variable` and `mode`.
pub struct Definitions {
    included: IndexSet<JsString>,
    defined: IndexMap<JsString, Defined>,
}

fn definitions(graph: &Graph, root_ids: &[JsString]) -> Result<Definitions, String> {
    let bound = bound_variable_ids(graph, root_ids)?;
    let Declared {
        included,
        by_collection,
        order,
    } = declared_variables(graph, &bound);
    let mut taken: IndexSet<Vec<u16>> = RESERVED_WORDS
        .iter()
        .chain(ELEMENT_NAMES)
        .chain(HELPER_NAMES)
        .chain(&["svg", "React"])
        .map(|word| word.encode_utf16().collect())
        .collect();
    let mut defined: IndexMap<JsString, Defined> = IndexMap::new();
    for collection_id in &order {
        let Some(collection) = graph.vars().collections().get(collection_id) else {
            continue;
        };
        if by_collection.get(collection_id).is_none_or(Vec::is_empty) {
            continue;
        }
        let name = handle_name(
            &collection.name,
            &mut taken,
            &"vars".encode_utf16().collect::<Vec<_>>(),
        );
        defined.insert(
            collection_id.clone(),
            Defined {
                name,
                variables: by_collection
                    .get(collection_id)
                    .cloned()
                    .unwrap_or_default(),
                modes: IndexMap::new(),
            },
        );
    }
    for (collection_id, entry) in &mut defined {
        let Some(collection) = graph.vars().collections().get(collection_id) else {
            continue;
        };
        for mode in modes_default_first(collection).iter().skip(1) {
            let mut fallback = entry.name.clone();
            fallback.extend("Mode".encode_utf16());
            let name = handle_name(&mode.name, &mut taken, &fallback);
            entry.modes.insert(mode.mode_id.clone(), name);
        }
    }
    Ok(Definitions { included, defined })
}

/// `VariableExport`: how an export writes variables and modes.
pub enum VariableExport {
    /// `variableReferences(graph)`.
    References,
    /// `variableExport(graph, rootIds, true)`.
    Definitions(Box<Definitions>),
}

impl VariableExport {
    /// `variableExport(graph, rootIds, declare)`.
    ///
    /// # Errors
    /// A node's canonical text that is not marker JSON.
    pub fn new(graph: &Graph, root_ids: &[JsString], declare: bool) -> Result<Self, String> {
        if declare {
            Ok(VariableExport::Definitions(Box::new(definitions(
                graph, root_ids,
            )?)))
        } else {
            Ok(VariableExport::References)
        }
    }

    /// `variables.variable(variableId)`: a reference, a helper call, or the id.
    #[must_use]
    pub fn variable(&self, graph: &Graph, id: &JsString) -> JsValue {
        if let VariableExport::Definitions(defs) = self {
            let found = graph.vars().variables().get(id);
            if let Some(found) = found
                && defs.included.contains(id)
                && let Some(entry) = defs.defined.get(&found.collection_id)
            {
                return reference(&entry.name, Some(&found.name));
            }
        }
        references_variable(graph, id)
    }

    /// `variables.variable(id)` of a definition export.
    fn variable_of(defs: &Definitions, graph: &Graph, id: &JsString) -> JsValue {
        let found = graph.vars().variables().get(id);
        if let Some(found) = found
            && defs.included.contains(id)
            && let Some(entry) = defs.defined.get(&found.collection_id)
        {
            return reference(&entry.name, Some(&found.name));
        }
        references_variable(graph, id)
    }

    /// `declarations()`: empty for references.
    ///
    /// # Errors
    /// A color helper's error, or a value JSX cannot write.
    pub fn declarations(&self, graph: &Graph, profile: &str) -> Result<String, String> {
        match self {
            VariableExport::References => Ok(String::new()),
            VariableExport::Definitions(defs) => defs.declarations(graph, profile),
        }
    }

    /// `variables.mode(collectionId, modeId)`.
    #[must_use]
    pub fn mode(&self, graph: &Graph, collection_id: &JsString, mode_id: &JsString) -> JsValue {
        if let VariableExport::Definitions(defs) = self
            && let Some(name) = defs
                .defined
                .get(collection_id)
                .and_then(|entry| entry.modes.get(mode_id))
        {
            return reference(name, None);
        }
        references_mode(graph, collection_id, mode_id)
    }
}

impl Definitions {
    /// `value(raw)` of `declarations`: a number or boolean as it is, an alias as its reference, a
    /// color as text; anything else is left out.
    fn written(
        &self,
        graph: &Graph,
        raw: Option<&VarValue>,
        profile: &str,
    ) -> Result<Option<JsValue>, String> {
        Ok(match raw {
            Some(VarValue::Num(x)) => Some(JsValue::Number(*x)),
            Some(VarValue::Bool(b)) => Some(JsValue::Bool(*b)),
            Some(VarValue::Alias(id)) => Some(VariableExport::variable_of(self, graph, id)),
            Some(VarValue::Color(c)) => {
                let color = object([
                    ("r", JsValue::Number(c.r)),
                    ("g", JsValue::Number(c.g)),
                    ("b", JsValue::Number(c.b)),
                    ("a", JsValue::Number(c.a)),
                ]);
                Some(JsValue::String(
                    super::helpers::format_color(&color, c.a, profile)?
                        .encode_utf16()
                        .collect(),
                ))
            }
            _ => None,
        })
    }

    /// `values(variables, modeId, base)`: name to written value, left out when it is undefined or
    /// equals the base mode's.
    fn values(
        &self,
        graph: &Graph,
        variables: &[JsString],
        mode_id: &JsString,
        base: Option<&JsString>,
        profile: &str,
    ) -> Result<JsValue, String> {
        let mut out = js_value::JsObject::new();
        for id in variables {
            let Some(item) = graph.vars().variables().get(id) else {
                continue;
            };
            let written = self.written(graph, value_in(item, mode_id), profile)?;
            let first = match base {
                Some(base) => self.written(graph, value_in(item, base), profile)?,
                None => None,
            };
            let Some(written) = written else { continue };
            if base.is_some()
                && super::bindings::is_equal(&written, &first.unwrap_or(JsValue::Undefined))
            {
                continue;
            }
            out.insert(item.name.0.as_slice(), written);
        }
        Ok(JsValue::Object(out))
    }

    /// `declarations()`: the `defineVars` and `defineMode` statements, each printed as JSX values
    /// are, joined by newlines.
    ///
    /// # Errors
    /// A color helper's error, or a value JSX cannot write.
    pub fn declarations(&self, graph: &Graph, profile: &str) -> Result<String, String> {
        let mut statements: Vec<String> = Vec::new();
        let mut declare = |name: &[u16], value: &JsValue| -> Result<(), String> {
            let syntax = super::value::value_syntax(value)?;
            statements.push(format!(
                "const {} = {}",
                String::from_utf16_lossy(name),
                emit::print::print_jsx(&syntax)?
            ));
            Ok(())
        };
        for (collection_id, entry) in &self.defined {
            let Some(collection) = graph.vars().collections().get(collection_id) else {
                continue;
            };
            let modes = modes_default_first(collection);
            let Some(first) = modes.first() else { continue };
            let options = if first.name.0 == "Mode 1".encode_utf16().collect::<Vec<u16>>() {
                JsValue::Undefined
            } else {
                object([("mode", JsValue::String(first.name.0.clone()))])
            };
            let call = helper_call(
                "defineVars",
                vec![
                    JsValue::String(collection.name.0.clone()),
                    self.values(graph, &entry.variables, &first.mode_id, None, profile)?,
                    options,
                ],
            );
            declare(&entry.name, &call)?;
        }
        for (collection_id, entry) in &self.defined {
            let Some(collection) = graph.vars().collections().get(collection_id) else {
                continue;
            };
            let modes = modes_default_first(collection);
            let Some(first) = modes.first() else { continue };
            for (mode_id, name) in &entry.modes {
                let mode_name = collection
                    .modes
                    .iter()
                    .find(|item| item.mode_id == *mode_id)
                    .map(|item| item.name.0.clone())
                    .unwrap_or_default();
                let call = helper_call(
                    "defineMode",
                    vec![
                        reference(&entry.name, None),
                        JsValue::String(mode_name),
                        self.values(
                            graph,
                            &entry.variables,
                            mode_id,
                            Some(&first.mode_id),
                            profile,
                        )?,
                    ],
                );
                declare(name, &call)?;
            }
        }
        Ok(statements.join("\n"))
    }
}
