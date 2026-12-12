//! `format.ts`: a patch body of hunks, each naming a node by path and by ID.

use crate::operations::DiffOperation;

fn format_operation(operation: &DiffOperation) -> Vec<String> {
    match operation {
        DiffOperation::Update {
            path,
            id,
            removed,
            added,
        } => {
            let mut lines = vec![format!("@@ {path} #{id}")];
            lines.extend(removed.iter().map(|source| format!("-{source}")));
            lines.extend(added.iter().map(|source| format!("+{source}")));
            lines
        }
        DiffOperation::Remove { path, id } => vec![format!("@@ {path} #{id} removed")],
        DiffOperation::Move { path, id, index } => {
            vec![format!("@@ {path} #{id} moved to {index}")]
        }
        DiffOperation::Add {
            path,
            parent_id,
            index,
            jsx,
        } => {
            let mut lines = vec![format!("@@ {path} added to #{parent_id} at {index}")];
            lines.extend(jsx.split('\n').map(|line| format!("+{line}")));
            lines
        }
    }
}

#[must_use]
pub fn format_operations(operations: &[DiffOperation]) -> String {
    let mut lines = Vec::new();
    for operation in operations {
        lines.extend(format_operation(operation));
    }
    lines.join("\n")
}
