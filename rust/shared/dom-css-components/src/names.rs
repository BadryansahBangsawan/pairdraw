//! `storybook/names.ts` helpers the component model uses, over the shared ports.

use std::collections::HashSet;

pub use dom_css_graph::components::{claim_name, identifier_name};

/// `camelCase(identifierName(property, fallback))`, for a prop's identifier.
pub fn prop_identifier(property: &str, fallback: &str) -> String {
    let identifier = identifier_name(property, fallback);
    let units: Vec<u16> = identifier.encode_utf16().collect();
    String::from_utf16_lossy(&es_toolkit::camel_case(&units))
}

/// `claimName(camelCase(identifierName(property, fallback)), taken)`: a prop name no other uses.
pub fn claim_prop_name(property: &str, taken: &mut HashSet<String>, fallback: &str) -> String {
    claim_name(&prop_identifier(property, fallback), taken)
}
