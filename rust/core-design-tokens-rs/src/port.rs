//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/design-tokens/`: a thin
//! layer over `rust/shared/design-tokens`, which holds the port itself and is shared with the
//! editor's own token import (`rust/shared/core-editor/src/e9/tokens`).

#![forbid(unsafe_code)]

/// Port of `referencePath` (`packages/core/src/io/formats/design-tokens/decode.ts:22`).
pub fn reference_path(value: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::reference_path(value)
}

/// Port of `decodeColor` (`packages/core/src/io/formats/design-tokens/decode.ts:62`).
pub fn decode_color(
    value: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    design_tokens::port::decode_color(value, profile)
}

/// Port of `decodeFontWeight` (`packages/core/src/io/formats/design-tokens/decode.ts:115`).
pub fn decode_font_weight(value: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::decode_font_weight(value)
}

/// Port of `decodeFontFamily` (`packages/core/src/io/formats/design-tokens/decode.ts:121`).
pub fn decode_font_family(value: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::decode_font_family(value)
}

/// Port of `variableTypeOf` (`packages/core/src/io/formats/design-tokens/decode.ts:168`).
pub fn variable_type_of(token: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::variable_type_of(token)
}

/// Port of `tokenPath` (`packages/core/src/io/formats/design-tokens/paths.ts:13`).
pub fn token_path(name: String) -> Result<Vec<String>, String> {
    design_tokens::port::token_path(name)
}

/// Port of `pathName` (`packages/core/src/io/formats/design-tokens/paths.ts:19`).
pub fn path_name(path: Vec<String>) -> Result<String, String> {
    design_tokens::port::path_name(path)
}

/// Port of `fileSegment` (`packages/core/src/io/formats/design-tokens/paths.ts:27`).
pub fn file_segment(name: String) -> Result<String, String> {
    design_tokens::port::file_segment(name)
}

/// Port of `tokenTree` (`packages/core/src/io/formats/design-tokens/paths.ts:68`).
pub fn token_tree(tokens: &mut serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::token_tree(tokens)
}

/// Port of `tokenReference` (`packages/core/src/io/formats/design-tokens/paths.ts:86`).
pub fn token_reference(path: Vec<String>) -> Result<String, String> {
    design_tokens::port::token_reference(path)
}

/// Port of `confinedDesignSystemPath` (`packages/core/src/io/formats/design-tokens/project.ts:73`).
pub fn confined_design_system_path(path: String) -> Result<bool, String> {
    design_tokens::port::confined_design_system_path(path)
}

/// Port of `documentTokens` (`packages/core/src/io/formats/design-tokens/read.ts:116`).
pub fn document_tokens(parsed: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::document_tokens(parsed)
}

/// Port of `readDesignTokens` (`packages/core/src/io/formats/design-tokens/read.ts:348`).
pub fn read_design_tokens(files: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::read_design_tokens(files)
}

/// Port of `isShadow` (`packages/core/src/io/formats/design-tokens/styles.ts:129`).
pub fn is_shadow(effect: serde_json::Value) -> Result<bool, String> {
    design_tokens::port::is_shadow(effect)
}

/// Port of `withOriginalName` (`packages/core/src/io/formats/design-tokens/styles.ts:238`).
pub fn with_original_name(
    token: serde_json::Value,
    name: String,
    path: Vec<String>,
) -> Result<serde_json::Value, String> {
    design_tokens::port::with_original_name(token, name, path)
}

/// Port of `designTokenIssueMessage` (`packages/core/src/io/formats/design-tokens/types.ts:45`).
pub fn design_token_issue_message(issue: serde_json::Value) -> Result<serde_json::Value, String> {
    design_tokens::port::design_token_issue_message(issue)
}

/// Port of `trimNumber` (`packages/core/src/io/formats/design-tokens/values.ts:9`).
pub fn trim_number(value: f64) -> Result<f64, String> {
    design_tokens::port::trim_number(value)
}

/// Port of `colorTokenValue` (`packages/core/src/io/formats/design-tokens/values.ts:40`).
pub fn color_token_value(
    color: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    design_tokens::port::color_token_value(color, profile)
}

/// Port of `dimensionTokenValue` (`packages/core/src/io/formats/design-tokens/values.ts:51`).
pub fn dimension_token_value(px: f64) -> Result<serde_json::Value, String> {
    design_tokens::port::dimension_token_value(px)
}

/// Port of `shadowTokenValue` (`packages/core/src/io/formats/design-tokens/styles.ts:145`).
pub fn shadow_token_value(
    effects: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    design_tokens::port::shadow_token_value(effects, profile)
}
