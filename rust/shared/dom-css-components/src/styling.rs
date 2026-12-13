//! `components/styling.ts`: the class each readable class name stands for, styled with a
//! stylesheet or with Tailwind utilities.

use crate::model_types::ComponentModel;
use crate::shaders::shader_elements_of;
use dom_css_states::names::layer_class_names;
use dom_css_states::tailwind::state_tailwind_classes;
use std::collections::HashMap;

/// How a generated component is styled: a stylesheet, or Tailwind utilities in its markup.
pub const COMPONENT_STYLINGS: [&str; 2] = ["css", "tailwind"];

/// Where a layer's shader plays: filling the layer, beneath its content, inside its corners.
pub const SHADER_UTILITIES: &str = "pointer-events-none absolute inset-0 -z-10 rounded-[inherit]";

/// The utilities each readable class stands for under Tailwind; empty under a stylesheet.
pub fn component_classes(component: &ComponentModel, styling: &str) -> HashMap<String, String> {
    if styling == "css" {
        return HashMap::new();
    }
    let utilities: HashMap<String, String> = state_tailwind_classes(&component.styles, &[])
        .into_iter()
        .collect();
    let mut by_class = HashMap::new();
    for (element, class_name) in layer_class_names(&component.styles) {
        by_class.insert(
            class_name,
            utilities.get(&element).cloned().unwrap_or_default(),
        );
    }
    for element in shader_elements_of(&component.tree) {
        if let Some(shader) = &element.shader {
            by_class.insert(shader.class_name.clone(), SHADER_UTILITIES.to_owned());
        }
    }
    by_class
}
