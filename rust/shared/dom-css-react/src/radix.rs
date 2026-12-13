//! `react/radix.ts`: the Radix primitive a kind renders and each part's component.

use serde_json::Value;

/// The Radix primitive a kind renders, and the component of it each part uses.
pub fn radix(kind: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    Some(match kind {
        "switch" => ("Switch", &[("root", "Root"), ("thumb", "Thumb")]),
        "checkbox" => ("Checkbox", &[("root", "Root"), ("indicator", "Indicator")]),
        "toggle" => ("Toggle", &[("root", "Root")]),
        "collapsible" => (
            "Collapsible",
            &[
                ("root", "Root"),
                ("trigger", "Trigger"),
                ("content", "Content"),
            ],
        ),
        "tabs" => (
            "Tabs",
            &[
                ("root", "Root"),
                ("list", "List"),
                ("trigger", "Trigger"),
                ("content", "Content"),
            ],
        ),
        "radioGroup" => ("RadioGroup", &[("root", "Root")]),
        "toggleGroup" => ("ToggleGroup", &[("root", "Root")]),
        "accordion" => ("Accordion", &[("root", "Root")]),
        "radioGroupItem" => (
            "RadioGroup",
            &[("root", "Item"), ("indicator", "Indicator")],
        ),
        "toggleGroupItem" => ("ToggleGroup", &[("root", "Item")]),
        "accordionItem" => (
            "Accordion",
            &[
                ("root", "Item"),
                ("trigger", "Trigger"),
                ("content", "Content"),
            ],
        ),
        "slider" => (
            "Slider",
            &[
                ("root", "Root"),
                ("track", "Track"),
                ("range", "Range"),
                ("thumb", "Thumb"),
            ],
        ),
        "progress" => ("Progress", &[("root", "Root"), ("indicator", "Indicator")]),
        _ => return None,
    })
}

/// The local name a Radix namespace is imported as, such as `SwitchPrimitive`.
pub fn primitive(namespace: &str) -> String {
    format!("{namespace}Primitive")
}

/// `defaultChecked`: Radix's uncontrolled value, which a nested control starts from.
pub fn default_of(model: &str) -> String {
    format!("default{}", upper_first(model))
}

fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().collect();
    out.push_str(chars.as_str());
    out
}

/// The root of a kind's Radix primitive, when it has one.
pub fn radix_root(kind: &str) -> Option<(&'static str, &'static str)> {
    let (namespace, parts) = radix(kind)?;
    parts
        .iter()
        .find(|(part, _)| *part == "root")
        .map(|(_, component)| (namespace, *component))
}

/// A Radix namespace used as a TypeScript member: `SwitchPrimitive.Root`.
pub fn qualified(namespace: &str, name: &str) -> Value {
    serde_json::json!({
        "type": "TSQualifiedName",
        "left": emit::estree::identifier(&primitive(namespace)),
        "right": emit::estree::identifier(name)
    })
}
