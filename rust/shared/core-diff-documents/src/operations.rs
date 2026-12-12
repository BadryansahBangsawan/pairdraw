//! `operations.ts`: the edits a diff between two projected trees describes.

use serde_json::Value;
use serde_json::json;

use crate::projection::ProjectedNode;

/// One edit to a node tree; together they turn the old tree into the new one.
pub enum DiffOperation {
    Update {
        path: String,
        id: String,
        /// Attribute sources the node has now and loses.
        removed: Vec<String>,
        /// Attribute sources the node gains.
        added: Vec<String>,
    },
    Remove {
        path: String,
        id: String,
    },
    Move {
        path: String,
        id: String,
        index: usize,
    },
    Add {
        path: String,
        parent_id: String,
        index: usize,
        jsx: String,
    },
}

impl DiffOperation {
    #[must_use]
    pub fn to_json(&self) -> Value {
        match self {
            DiffOperation::Update {
                path,
                id,
                removed,
                added,
            } => json!({
                "kind": "update",
                "path": path,
                "id": id,
                "removed": removed,
                "added": added,
            }),
            DiffOperation::Remove { path, id } => {
                json!({ "kind": "remove", "path": path, "id": id })
            }
            DiffOperation::Move { path, id, index } => json!({
                "kind": "move",
                "path": path,
                "id": id,
                "index": index,
            }),
            DiffOperation::Add {
                path,
                parent_id,
                index,
                jsx,
            } => json!({
                "kind": "add",
                "path": path,
                "parentId": parent_id,
                "index": index,
                "jsx": jsx,
            }),
        }
    }
}

/// Paths are for reading; IDs locate nodes, so a name's line breaks can become spaces.
fn child_path(parent_path: &str, node: &ProjectedNode) -> String {
    let mut name = String::new();
    let mut line_break = false;
    for character in node.name.chars() {
        if character == '\n' || character == '\r' {
            if !line_break {
                name.push(' ');
                line_break = true;
            }
        } else {
            name.push(character);
            line_break = false;
        }
    }
    format!("{parent_path}/{name}")
}

/// `union(Object.keys(before), Object.keys(after))`, in that order.
fn attribute_names(before: &ProjectedNode, after: &ProjectedNode) -> Vec<String> {
    let mut names: Vec<String> = before
        .attributes
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    for (name, _) in &after.attributes {
        if !names.iter().any(|existing| existing == name) {
            names.push(name.clone());
        }
    }
    names
}

fn attribute_changes(before: &ProjectedNode, after: &ProjectedNode) -> (Vec<String>, Vec<String>) {
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for name in attribute_names(before, after) {
        let from = before
            .attributes
            .iter()
            .find(|(attribute, _)| *attribute == name)
            .map(|(_, value)| value);
        let to = after
            .attributes
            .iter()
            .find(|(attribute, _)| *attribute == name)
            .map(|(_, value)| value);
        if from == to {
            continue;
        }
        if let Some(from) = from {
            removed.push(from.clone());
        }
        if let Some(to) = to {
            added.push(to.clone());
        }
    }
    (removed, added)
}

type JsxFor<'a> = &'a mut dyn FnMut(&str) -> Result<String, String>;

fn node_operations(
    before: &ProjectedNode,
    after: &ProjectedNode,
    path: String,
    out: &mut Vec<DiffOperation>,
    jsx: JsxFor<'_>,
) -> Result<(), String> {
    if before.attributes != after.attributes {
        let (removed, added) = attribute_changes(before, after);
        out.push(DiffOperation::Update {
            path: path.clone(),
            id: before.id.clone(),
            removed,
            added,
        });
    }
    if let (Some(before_children), Some(after_children)) = (&before.children, &after.children) {
        child_operations(before_children, after_children, before, &path, out, jsx)?;
    }
    Ok(())
}

/// jsondiffpatch's array diff with `objectHash` by key: the LCS matches the rest, unmatched new
/// items pair with unmatched old items of the same key as moves.
fn lcs_indices(old: &[ProjectedNode], new: &[ProjectedNode]) -> (Vec<usize>, Vec<usize>) {
    let len1 = old.len();
    let len2 = new.len();
    let mut matrix = vec![vec![0usize; len2 + 1]; len1 + 1];
    for x in 1..=len1 {
        for y in 1..=len2 {
            matrix[x][y] = if old[x - 1].key == new[y - 1].key {
                matrix[x - 1][y - 1] + 1
            } else {
                matrix[x - 1][y].max(matrix[x][y - 1])
            };
        }
    }
    let (mut index1, mut index2) = (len1, len2);
    let mut indices1 = Vec::new();
    let mut indices2 = Vec::new();
    while index1 != 0 && index2 != 0 {
        if old[index1 - 1].key == new[index2 - 1].key {
            indices1.push(index1 - 1);
            indices2.push(index2 - 1);
            index1 -= 1;
            index2 -= 1;
        } else if matrix[index1][index2 - 1] > matrix[index1 - 1][index2] {
            index2 -= 1;
        } else {
            index1 -= 1;
        }
    }
    indices1.reverse();
    indices2.reverse();
    (indices1, indices2)
}

fn child_operations(
    old: &[ProjectedNode],
    new: &[ProjectedNode],
    before: &ProjectedNode,
    path: &str,
    out: &mut Vec<DiffOperation>,
    jsx: JsxFor<'_>,
) -> Result<(), String> {
    let len1 = old.len();
    let len2 = new.len();
    let mut matched: Vec<Option<usize>> = vec![None; len2];
    let mut head = 0;
    while head < len1 && head < len2 && old[head].key == new[head].key {
        matched[head] = Some(head);
        head += 1;
    }
    let mut tail = 0;
    while tail + head < len1
        && tail + head < len2
        && old[len1 - 1 - tail].key == new[len2 - 1 - tail].key
    {
        matched[len2 - 1 - tail] = Some(len1 - 1 - tail);
        tail += 1;
    }
    let old_middle = &old[head..len1 - tail];
    let new_middle = &new[head..len2 - tail];
    let (indices1, indices2) = lcs_indices(old_middle, new_middle);
    for (position, old_index) in indices1.iter().enumerate() {
        matched[head + indices2[position]] = Some(head + old_index);
    }
    let mut in_lcs = vec![false; old_middle.len()];
    for old_index in &indices1 {
        in_lcs[*old_index] = true;
    }
    let mut removed: Vec<usize> = (0..old_middle.len())
        .filter(|old_index| !in_lcs[*old_index])
        .map(|old_index| head + old_index)
        .collect();
    let mut moves: Vec<(usize, usize)> = Vec::new();
    for (relative_new, _) in new_middle.iter().enumerate() {
        if matched[head + relative_new].is_some() {
            continue;
        }
        let new_key = &new_middle[relative_new].key;
        if let Some(position) = removed
            .iter()
            .position(|old_index| &old[*old_index].key == new_key)
        {
            let old_index = removed.remove(position);
            moves.push((old_index, head + relative_new));
            matched[head + relative_new] = Some(old_index);
        }
    }
    for (new_index, old_index) in matched.iter().enumerate() {
        if let Some(old_index) = old_index {
            node_operations(
                &old[*old_index],
                &new[new_index],
                child_path(path, &old[*old_index]),
                out,
                jsx,
            )?;
        } else {
            let jsx = jsx(&new[new_index].id)?;
            out.push(DiffOperation::Add {
                path: child_path(path, &new[new_index]),
                parent_id: before.id.clone(),
                index: new_index,
                jsx,
            });
        }
    }
    moves.sort_by_key(|(old_index, _)| *old_index);
    for (old_index, new_index) in moves {
        out.push(DiffOperation::Move {
            path: child_path(path, &old[old_index]),
            id: old[old_index].id.clone(),
            index: new_index,
        });
    }
    for old_index in removed {
        out.push(DiffOperation::Remove {
            path: child_path(path, &old[old_index]),
            id: old[old_index].id.clone(),
        });
    }
    Ok(())
}

/// `deltaOperations`: the edits that apply to the old tree.
///
/// # Errors
/// The JSX writer's error for an added node.
pub fn operations(
    before: &ProjectedNode,
    after: &ProjectedNode,
    jsx: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<Vec<DiffOperation>, String> {
    let mut out = Vec::new();
    node_operations(before, after, child_path("", before), &mut out, jsx)?;
    Ok(out)
}
