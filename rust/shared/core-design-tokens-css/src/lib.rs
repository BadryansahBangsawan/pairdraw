//! The CSS design-token reader (`packages/core/src/io/formats/design-tokens/css/`): a custom
//! property's value as a token reads it, the document's names and modes as a stylesheet writes
//! them, and a stylesheet as the collection/mode bundle `planTokenImport` takes.

#![forbid(unsafe_code)]

pub mod known;
pub mod names;
pub mod read;
pub mod values;

pub use known::{KnownMode, KnownTokens, KnownVariable, known_tokens};
pub use names::{
    collection_variables, css_name_code_syntax, css_name_variable_name, default_mode_condition,
    is_library_collection, variable_css_names, variable_namespace, variable_unit,
};
pub use read::{ReadOptions, read_css_design_tokens};
pub use values::{
    CssTokenValue, format_css_color, names_font, read_css_token_value, rewrite_css_token_value,
    same_css_token_value, token_number_from_unit, token_number_in_unit,
};
