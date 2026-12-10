//! The `SceneGraph` (`graph.ts`): the node map, tree edits, and the events they deliver.

use std::collections::HashMap;

use indexmap::IndexMap;

use crate::js::{Js, Obj, math_min, number_to_string};
use crate::matrix::{self, IDENTITY, Mat3};
use crate::node::{FRAME_LAYOUT_DEFAULTS, Node, default_node, field, parent_of, type_is};

/// What a graph delivers to `onNodeEvents` handlers and `observeNodeChanges` observers, in order.
#[derive(Clone, Debug)]
pub enum GraphEvent {
    /// `observer.created(node)`.
    ObserveCreated(Js),
    /// `observer.before(node)`: the node as it was before the change.
    Before(Node),
    /// `node:created`.
    Created(Node),
    /// `node:updated`.
    Updated(Js, Obj),
    /// `node:deleted`.
    Deleted(Js, Js),
    /// `node:reparented`.
    Reparented(Js, Js, Js),
    /// `node:reordered`.
    Reordered(Js, Js, f64, Js),
}

/// An error a graph method throws, or a path this port does not cover yet.
#[derive(Clone, Debug, PartialEq)]
pub enum GraphError {
    Thrown { name: &'static str, message: String },
    Unported(&'static str),
}

fn thrown(name: &'static str, message: String) -> GraphError {
    GraphError::Thrown { name, message }
}

pub type GraphResult<T> = Result<T, GraphError>;

/// Fields whose change moves a layer or its children (`LAYOUT_AFFECTING_KEYS`).
const LAYOUT_AFFECTING_KEYS: [&str; 36] = [
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "width",
    "height",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "counterAxisAlignContent",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "horizontalConstraint",
    "verticalConstraint",
    "gridPosition",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
];
const TRANSFORM_FIELDS: [&str; 5] = ["x", "y", "rotation", "flipX", "flipY"];
const GRID_FIELDS: [&str; 4] = [
    "gridRowGap",
    "gridColumnGap",
    "gridTemplateRows",
    "gridTemplateColumns",
];

pub struct SceneGraph {
    pub nodes: IndexMap<String, Node>,
    pub root_id: String,
    pub events: Vec<GraphEvent>,
    id_generator: Box<dyn FnMut() -> String>,
    abs_pos_cache: HashMap<String, (f64, f64)>,
}

impl SceneGraph {
    /// `new SceneGraph(idGenerator)`: a document root and its first page. Nothing is subscribed
    /// yet, so the construction delivers no events.
    pub fn new(mut id_generator: Box<dyn FnMut() -> String>) -> GraphResult<Self> {
        let root_id = id_generator();
        let mut overrides = Obj::new();
        overrides.insert("name".into(), Js::str("Document"));
        overrides.insert("width".into(), Js::Num(0.0));
        overrides.insert("height".into(), Js::Num(0.0));
        let root = default_node(Js::str(&root_id), "FRAME", &overrides);
        let mut graph = SceneGraph {
            nodes: IndexMap::new(),
            root_id: root_id.clone(),
            events: Vec::new(),
            id_generator,
            abs_pos_cache: HashMap::new(),
        };
        graph.nodes.insert(root_id, root);
        graph.add_page("Page 1")?;
        graph.events.clear();
        Ok(graph)
    }

    pub fn node(&self, id: &Js) -> Option<&Node> {
        id.as_str().and_then(|key| self.nodes.get(key))
    }

    fn before(&mut self, id: &Js) {
        if let Some(node) = self.node(id) {
            let copy = node.clone();
            self.events.push(GraphEvent::Before(copy));
        }
    }

    pub fn add_page(&mut self, name: &str) -> GraphResult<Js> {
        let mut overrides = Obj::new();
        overrides.insert("name".into(), Js::str(name));
        overrides.insert("width".into(), Js::Num(0.0));
        overrides.insert("height".into(), Js::Num(0.0));
        let root = Js::str(&self.root_id);
        self.create_node("CANVAS", &root, &overrides)
    }

    /// `generateEntityId()`: the generator's next ID no node holds.
    fn generate_entity_id(&mut self) -> GraphResult<String> {
        let mut limit = f64::INFINITY;
        let mut attempt = 0.0;
        while attempt < limit {
            let id = (self.id_generator)();
            if self.nodes.contains_key(&id) {
                if limit.is_infinite() {
                    limit = (self.nodes.len() + 1) as f64;
                }
                attempt += 1.0;
                continue;
            }
            return Ok(id);
        }
        Err(thrown(
            "Error",
            "The ID generator only returned IDs that are in use".into(),
        ))
    }

    /// `createNode(type, parentId, overrides)`; returns the new node's `id` field.
    pub fn create_node(&mut self, kind: &str, parent_id: &Js, overrides: &Obj) -> GraphResult<Js> {
        let Some(parent) = self.node(parent_id) else {
            return Err(thrown(
                "Error",
                format!("Parent \"{}\" does not exist", parent_id.to_js_string()),
            ));
        };
        if type_is(parent, "SLICE") {
            return Err(thrown(
                "Error",
                "Cannot add a layer to a slice: a slice is an export region.".into(),
            ));
        }
        if GRID_FIELDS.iter().any(|key| overrides.contains_key(*key))
            || overrides.contains_key("strokes")
        {
            return Err(GraphError::Unported("grid or stroke overrides"));
        }
        if kind == "CANVAS"
            && FRAME_LAYOUT_DEFAULTS
                .iter()
                .any(|(key, _)| overrides.contains_key(*key))
        {
            return Err(GraphError::Unported("page layout overrides"));
        }
        if overrides.get("id").is_some_and(|id| id.as_str().is_none()) {
            return Err(GraphError::Unported("a non-string id"));
        }
        let id = self.generate_entity_id()?;
        let mut node = default_node(Js::Str(id), kind, overrides);
        match field(&node, "effects") {
            Js::Arr(effects) if effects.is_empty() => {}
            _ => return Err(GraphError::Unported("effects")),
        }
        let node_id = field(&node, "id").clone();
        let Some(key) = node_id.as_str().map(str::to_owned) else {
            return Err(GraphError::Unported("a non-string id"));
        };
        self.before(parent_id);
        self.child_ids_mut(parent_id)?.push(node_id.clone());
        node.insert("parentId".into(), parent_id.clone());
        self.events
            .push(GraphEvent::ObserveCreated(node_id.clone()));
        self.events.push(GraphEvent::Created(node.clone()));
        self.nodes.insert(key, node);
        Ok(node_id)
    }

    fn child_ids_mut(&mut self, id: &Js) -> GraphResult<&mut Vec<Js>> {
        let node = id.as_str().and_then(|key| self.nodes.get_mut(key));
        match node.and_then(|node| node.get_mut("childIds")) {
            Some(Js::Arr(ids)) => Ok(ids),
            _ => Err(GraphError::Unported("childIds that are not a list")),
        }
    }

    fn child_ids(&self, id: &Js) -> GraphResult<Vec<Js>> {
        match self.node(id).map(|node| field(node, "childIds")) {
            Some(Js::Arr(ids)) => Ok(ids.clone()),
            None => Ok(Vec::new()),
            Some(_) => Err(GraphError::Unported("childIds that are not a list")),
        }
    }

    /// `getChildren(id)`: the `id` fields of the children that exist.
    pub fn get_children(&self, id: &Js) -> GraphResult<Vec<Js>> {
        Ok(self
            .child_ids(id)?
            .iter()
            .filter_map(|child| self.node(child).map(|node| field(node, "id").clone()))
            .collect())
    }

    /// `closest(id, node => node.id === target)`, walking at most as many nodes as the graph holds.
    fn closest_with_id(&self, id: &Js, target: &Js) -> bool {
        let mut current = self.node(id);
        let mut steps = 0;
        while let Some(node) = current {
            if steps >= self.nodes.len() {
                break;
            }
            if field(node, "id").strict_eq(target) {
                return true;
            }
            current = parent_of(node).and_then(|parent| self.node(parent));
            steps += 1;
        }
        false
    }

    pub fn is_descendant(&self, child_id: &Js, ancestor_id: &Js) -> bool {
        self.closest_with_id(child_id, ancestor_id)
    }

    /// `getWorldMatrix(node)`.
    fn world_matrix(&self, node: &Node) -> Mat3 {
        let mut chain: Vec<&Node> = Vec::new();
        let mut visited: Vec<&Js> = Vec::new();
        let mut current = Some(node);
        while let Some(node) = current {
            let id = field(node, "id");
            if visited.iter().any(|seen| seen.same_value_zero(id)) {
                break;
            }
            visited.push(id);
            chain.push(node);
            let Some(parent) = parent_of(node) else { break };
            current = self.node(parent);
        }
        chain.iter().rev().fold(IDENTITY, |world, node| {
            matrix::multiply(&world, &matrix::node_local_matrix(node))
        })
    }

    fn parent_world_matrix(&self, parent: Option<&Node>) -> Mat3 {
        match parent {
            Some(node) if field(node, "id").as_str() != Some(self.root_id.as_str()) => {
                self.world_matrix(node)
            }
            _ => IDENTITY,
        }
    }

    pub fn get_absolute_position(&mut self, id: &str) -> (f64, f64) {
        if let Some(cached) = self.abs_pos_cache.get(id) {
            return *cached;
        }
        let Some(node) = self.nodes.get(id) else {
            return (0.0, 0.0);
        };
        let position = matrix::map_point(&self.world_matrix(node), 0.0, 0.0);
        self.abs_pos_cache.insert(id.to_owned(), position);
        position
    }

    /// `getAbsoluteBounds(id)`: the position with the node's raw `width` and `height`.
    pub fn get_absolute_bounds(&mut self, id: &str) -> (f64, f64, Js, Js) {
        let (x, y) = self.get_absolute_position(id);
        let size = |key: &str| match self.nodes.get(id).map(|node| field(node, key)) {
            Some(Js::Undefined | Js::Null) | None => Js::Num(0.0),
            Some(value) => value.clone(),
        };
        (x, y, size("width"), size("height"))
    }

    /// `updateNode(id, changes)`.
    pub fn update_node(&mut self, id: &str, changes: &Obj) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        let mut given: Obj = changes
            .iter()
            .filter(|(_, value)| **value != Js::Undefined)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for key in ["x", "y", "width", "height"] {
            if given
                .get(key)
                .is_some_and(|value| !matches!(value, Js::Num(n) if n.is_finite()))
            {
                given.shift_remove(key);
            }
        }
        if GRID_FIELDS.iter().any(|key| given.contains_key(*key)) {
            return Err(GraphError::Unported("grid fields"));
        }
        if type_is(node, "CANVAS") {
            for (key, empty) in FRAME_LAYOUT_DEFAULTS {
                if given
                    .get(key)
                    .is_some_and(|value| !value.strict_eq(&empty.value()))
                {
                    let page = field(node, "id").to_js_string();
                    return Err(thrown(
                        "CanvasLayoutError",
                        format!(
                            "A page cannot hold auto layout ({key} was set on {page}). Set auto layout on a frame inside the page."
                        ),
                    ));
                }
            }
        }
        if ["STICKY", "SHAPE_WITH_TEXT", "CONNECTOR", "TEXT", "INSTANCE"]
            .iter()
            .any(|kind| type_is(node, kind))
            || given.get("strokes").is_some_and(Js::truthy)
            || !matches!(field(node, "strokes"), Js::Arr(strokes) if strokes.is_empty())
        {
            return Err(GraphError::Unported(
                "generated frames, text, instances or strokes",
            ));
        }
        self.apply_node_changes(id, given)
    }

    fn apply_node_changes(&mut self, id: &str, changes: Obj) -> GraphResult<()> {
        let node_id = Js::str(id);
        self.before(&node_id);
        if changes
            .keys()
            .any(|key| LAYOUT_AFFECTING_KEYS.contains(&key.as_str()))
        {
            self.abs_pos_cache.clear();
        }
        if ["type", "componentId", "vectorNetwork"]
            .iter()
            .any(|key| changes.contains_key(*key))
        {
            return Err(GraphError::Unported(
                "type, component or vector network changes",
            ));
        }
        let keys: Vec<String> = changes.keys().cloned().collect();
        self.mark_edited(id, &keys)?;
        match changes.get("effects") {
            None => {}
            Some(Js::Arr(effects)) if effects.is_empty() => {}
            Some(effects) if !effects.truthy() => {}
            Some(_) => return Err(GraphError::Unported("effects")),
        }
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        let published_id = field(node, "id").clone();
        let paints = changes.get("fills").is_some_and(Js::truthy);
        if paints && !matches!(field(node, "boundVariables"), Js::Obj(bound) if bound.is_empty()) {
            return Err(GraphError::Unported("bound variables"));
        }
        for (key, value) in &changes {
            node.insert(key.clone(), value.clone());
        }
        self.events.push(GraphEvent::Updated(published_id, changes));
        Ok(())
    }

    /// `markSourceFieldsEdited(node, keys)`.
    fn mark_edited(&mut self, id: &str, keys: &[String]) -> GraphResult<()> {
        let edited: Vec<&String> = keys
            .iter()
            .filter(|key| key.as_str() != "textPicture")
            .collect();
        if edited.is_empty() {
            return Ok(());
        }
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        let mut missing = Js::Undefined;
        let source = node.get_mut("source").unwrap_or(&mut missing);
        let target = match source {
            Js::Undefined | Js::Null => {
                let kind = source.to_js_string();
                return Err(thrown(
                    "TypeError",
                    format!("Cannot read properties of {kind} (reading 'editedFields')"),
                ));
            }
            Js::Str(text) => return Err(cannot_create("string", &format!("'{text}'"))),
            Js::Num(n) => {
                return Err(cannot_create(
                    "number",
                    &format!("'{}'", number_to_string(*n)),
                ));
            }
            Js::Bool(flag) => return Err(cannot_create("boolean", &format!("'{flag}'"))),
            Js::Arr(_) | Js::Map(_) => {
                return Err(GraphError::Unported("source that is not an object"));
            }
            Js::Obj(fields) => fields,
        };
        let mut fields: Vec<Js> = match target.get("editedFields") {
            None | Some(Js::Undefined | Js::Null) => Vec::new(),
            Some(Js::Arr(items)) => items.clone(),
            Some(_) => return Err(GraphError::Unported("editedFields that are not a list")),
        };
        let mut unique: Vec<Js> = Vec::new();
        for item in fields.drain(..) {
            if !unique.iter().any(|seen| seen.same_value_zero(&item)) {
                unique.push(item);
            }
        }
        for key in edited {
            let key = Js::str(key);
            if !unique.contains(&key) {
                unique.push(key);
            }
        }
        target.insert("editedFields".into(), Js::Arr(unique));
        Ok(())
    }

    fn is_instance_or_component_move(&self, node_id: &Js, new_parent_id: &Js) -> GraphResult<bool> {
        // `movesInstanceIntoItsComponent`: no layer in the moved subtree names a component.
        let mut stack = vec![node_id.clone()];
        while let Some(id) = stack.pop() {
            let Some(node) = self.node(&id) else { continue };
            let component = field(node, "componentId");
            if component.truthy() && self.closest_with_id(new_parent_id, component) {
                return Ok(true);
            }
            stack.extend(self.child_ids(&id)?);
        }
        // `movesIntoInstanceOutsideSlot`.
        let mut current = self.node(new_parent_id);
        while let Some(node) = current {
            match field(node, "componentPropertyReferences") {
                Js::Arr(references) if references.is_empty() => {}
                _ => return Err(GraphError::Unported("component property references")),
            }
            if type_is(node, "INSTANCE") {
                return Ok(true);
            }
            current = parent_of(node).and_then(|parent| self.node(parent));
        }
        Ok(false)
    }

    /// `reparentNode(nodeId, newParentId)`.
    pub fn reparent_node(&mut self, node_id: &Js, new_parent_id: &Js) -> GraphResult<()> {
        let Some(node) = self.node(node_id) else {
            return Ok(());
        };
        if node_id.as_str() == Some(self.root_id.as_str()) || type_is(node, "CANVAS") {
            return Ok(());
        }
        if self.is_descendant(new_parent_id, node_id) {
            return Ok(());
        }
        let old_parent_id = field(node, "parentId").clone();
        let old_parent = parent_of(node).and_then(|parent| self.node(parent));
        let Some(new_parent) = self.node(new_parent_id) else {
            return Ok(());
        };
        if type_is(new_parent, "SLICE") {
            return Err(thrown(
                "Error",
                "Cannot add a layer to a slice: a slice is an export region.".into(),
            ));
        }
        if old_parent_id.strict_eq(new_parent_id)
            || self.is_instance_or_component_move(node_id, new_parent_id)?
        {
            return Ok(());
        }
        let old_parent_exists = old_parent.is_some();
        let old_world = self.parent_world_matrix(old_parent);
        let new_world = self.parent_world_matrix(Some(new_parent));
        let local = matrix::node_local_matrix(node);
        let before: Vec<Js> = TRANSFORM_FIELDS
            .iter()
            .map(|key| field(node, key).clone())
            .collect();

        self.before(node_id);
        let old_parent_lookup = if old_parent_id.truthy() {
            Some(old_parent_id.clone())
        } else {
            None
        };
        if let Some(parent) = &old_parent_lookup {
            self.before(parent);
        }
        self.before(new_parent_id);
        self.abs_pos_cache.clear();
        if old_parent_exists && let Some(parent) = &old_parent_lookup {
            self.child_ids_mut(parent)?
                .retain(|child| !child.strict_eq(node_id));
        }
        self.child_ids_mut(new_parent_id)?.push(node_id.clone());
        let Some(node) = node_id.as_str().and_then(|key| self.nodes.get_mut(key)) else {
            return Ok(());
        };
        node.insert("parentId".into(), new_parent_id.clone());
        if matrix::is_translation_only(&old_world) && matrix::is_translation_only(&new_world) {
            let x = field(node, "x").plus_number(old_world[2] - new_world[2]);
            let y = field(node, "y").plus_number(old_world[5] - new_world[5]);
            node.insert("x".into(), x);
            node.insert("y".into(), y);
        } else {
            let world = matrix::multiply(&old_world, &local);
            if let Some(transform) = matrix::local_transform_from_world(node, &world, &new_world) {
                node.insert("rotation".into(), Js::Num(transform.rotation));
                node.insert("flipX".into(), Js::Bool(transform.flip_x));
                node.insert("flipY".into(), Js::Bool(transform.flip_y));
                node.insert("x".into(), Js::Num(transform.x));
                node.insert("y".into(), Js::Num(transform.y));
            }
        }
        let changed: Vec<String> = TRANSFORM_FIELDS
            .iter()
            .zip(&before)
            .filter(|(key, was)| !field(node, key).strict_eq(was))
            .map(|(key, _)| (*key).to_owned())
            .collect();
        let key = node_id.to_js_string();
        self.mark_edited(&key, &changed)?;
        self.events.push(GraphEvent::Reparented(
            node_id.clone(),
            old_parent_id,
            new_parent_id.clone(),
        ));
        Ok(())
    }

    /// `insertChildAt(childId, parentId, index)`.
    pub fn insert_child_at(
        &mut self,
        child_id: &Js,
        parent_id: &Js,
        index: f64,
    ) -> GraphResult<()> {
        let (Some(node), Some(new_parent)) = (self.node(child_id), self.node(parent_id)) else {
            return Ok(());
        };
        if self.is_descendant(parent_id, child_id) {
            return Ok(());
        }
        if type_is(new_parent, "SLICE") {
            return Err(thrown(
                "Error",
                "Cannot add a layer to a slice: a slice is an export region.".into(),
            ));
        }
        let previous = field(node, "parentId").clone();
        let old_parent = if previous.truthy() && self.node(&previous).is_some() {
            Some(previous.clone())
        } else {
            None
        };
        self.before(child_id);
        if let Some(parent) = &old_parent {
            self.before(parent);
        }
        self.before(parent_id);
        if let Some(parent) = &old_parent {
            self.child_ids_mut(parent)?
                .retain(|id| !id.strict_eq(child_id));
        }
        let siblings = self.child_ids_mut(parent_id)?;
        siblings.retain(|id| !id.strict_eq(child_id));
        let at = math_min(index, siblings.len() as f64);
        siblings.insert(splice_start(at, siblings.len()), child_id.clone());
        if let Some(node) = child_id.as_str().and_then(|key| self.nodes.get_mut(key)) {
            node.insert("parentId".into(), parent_id.clone());
        }
        self.abs_pos_cache.clear();
        self.events.push(GraphEvent::Reordered(
            child_id.clone(),
            parent_id.clone(),
            at,
            previous,
        ));
        Ok(())
    }

    /// `deleteNode(id)`.
    pub fn delete_node(&mut self, id: &Js) -> GraphResult<()> {
        let Some(node) = self.node(id) else {
            return Ok(());
        };
        if id.as_str() == Some(self.root_id.as_str()) {
            return Ok(());
        }
        let parent = field(node, "parentId").clone();
        self.before(id);
        if parent.truthy() {
            self.before(&parent);
            if self.node(&parent).is_some() {
                self.child_ids_mut(&parent)?
                    .retain(|child| !child.strict_eq(id));
            }
        }
        self.delete_subtree(id)
    }

    fn delete_subtree(&mut self, key: &Js) -> GraphResult<()> {
        let Some(node) = key.as_str().and_then(|key| self.nodes.get_mut(key)) else {
            return Ok(());
        };
        if type_is(node, "INSTANCE") {
            return Err(GraphError::Unported("instances"));
        }
        let id = field(node, "id").clone();
        let children = match node.insert("childIds".into(), Js::Arr(Vec::new())) {
            Some(Js::Arr(children)) => children,
            _ => return Err(GraphError::Unported("childIds that are not a list")),
        };
        for child in &children {
            if self.node(child).is_none() {
                continue;
            }
            self.before(child);
            self.delete_subtree(child)?;
        }
        let parent = self
            .node(key)
            .map(|node| field(node, "parentId").clone())
            .unwrap_or(Js::Undefined);
        if let Some(name) = id.as_str() {
            self.nodes.shift_remove(name);
        }
        self.events.push(GraphEvent::Deleted(id, parent));
        Ok(())
    }
}

fn cannot_create(kind: &str, shown: &str) -> GraphError {
    thrown(
        "TypeError",
        format!("Cannot create property 'editedFields' on {kind} {shown}"),
    )
}

/// Where `Array.prototype.splice(start, 0, item)` inserts in a list of `len` items.
fn splice_start(start: f64, len: usize) -> usize {
    let relative = if start.is_nan() { 0.0 } else { start.trunc() };
    let len_f = len as f64;
    let at = if relative < 0.0 {
        (len_f + relative).max(0.0)
    } else {
        relative.min(len_f)
    };
    // `at` is a whole number in 0..=len.
    at as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> SceneGraph {
        let mut counter = 0;
        let ids = Box::new(move || {
            counter += 1;
            format!("0:{counter}")
        });
        match SceneGraph::new(ids) {
            Ok(graph) => graph,
            Err(error) => panic!("{error:?}"),
        }
    }

    #[test]
    fn builds_a_root_and_a_page() {
        let graph = graph();
        assert_eq!(graph.root_id, "0:1");
        assert_eq!(
            graph.get_children(&Js::str("0:1")),
            Ok(vec![Js::str("0:2")])
        );
        assert!(graph.events.is_empty());
    }

    #[test]
    fn reparent_keeps_the_canvas_position() {
        let mut graph = graph();
        let mut at = Obj::new();
        at.insert("x".into(), Js::Num(100.0));
        let frame = graph.create_node("FRAME", &Js::str("0:2"), &at);
        let rect = graph.create_node("RECTANGLE", &Js::str("0:2"), &Obj::new());
        assert_eq!(frame, Ok(Js::str("0:3")));
        assert_eq!(
            graph.reparent_node(&Js::str("0:4"), &Js::str("0:3")),
            Ok(())
        );
        assert!(rect.is_ok());
        assert_eq!(graph.get_absolute_position("0:4"), (0.0, 0.0));
        assert_eq!(
            graph.nodes.get("0:4").map(|node| field(node, "x").clone()),
            Some(Js::Num(-100.0))
        );
    }

    #[test]
    fn splice_clamps_like_javascript() {
        assert_eq!(splice_start(-1.0, 3), 2);
        assert_eq!(splice_start(1.5, 3), 1);
        assert_eq!(splice_start(f64::NAN, 3), 0);
        assert_eq!(splice_start(f64::NEG_INFINITY, 3), 0);
    }
}
