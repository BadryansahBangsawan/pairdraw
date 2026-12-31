//! The authoring reference agents read (`read_skill`), and the examples in it.

pub const REFERENCE: &str =
    include_str!("../../../../../skills/pairdraw/references/design-authoring.md");

/// The fenced JSX blocks of the reference.
pub fn blocks() -> Vec<String> {
    let mut found = Vec::new();
    let mut open: Option<String> = None;
    for line in REFERENCE.lines() {
        match &mut open {
            Some(_) if line == "```" => found.extend(open.take()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
            None if matches!(line, "```jsx" | "```tsx") => open = Some(String::new()),
            None => {}
        }
    }
    found
}
