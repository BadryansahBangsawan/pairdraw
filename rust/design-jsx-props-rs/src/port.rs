//! Port of `applyEffectOverridesDriver` and `propsToOverridesDriver` (`overrides.ts`).

#![forbid(unsafe_code)]

use js_value::JsValue;
use serde_json::Value;

use crate::js;

fn js_from_serde(v: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&v.to_string())
}

fn serde_from_js(v: &JsValue) -> Result<Value, String> {
    js::from_json(&js_value::to_marker_json(v))
}

/// Port of `applyEffectOverridesDriver` (`overrides.ts:9`).
pub fn apply_effect_overrides_driver(
    props: Value,
    o: Value,
    profile: Option<String>,
) -> Result<Value, String> {
    let js_props = js_from_serde(&props)?;
    let js_o = js_from_serde(&o)?;
    let mut out = design_jsx::props_overrides::spread_js(&js_o);
    let prof = profile.as_deref().unwrap_or("srgb");
    design_jsx::props_overrides::apply_effect_overrides(&js_props, &mut out, prof)?;
    serde_from_js(&JsValue::Object(out))
}

/// Port of `propsToOverridesDriver` (`overrides.ts:19`).
pub fn props_to_overrides_driver(
    props: Value,
    is_text: bool,
    parent_layout: String,
    profile: Option<String>,
) -> Result<Value, String> {
    let js_props = js_from_serde(&props)?;
    let prof = profile.as_deref().unwrap_or("srgb");
    let out = design_jsx::props_overrides::props_to_overrides(
        &js_props,
        is_text,
        &JsValue::String(parent_layout.encode_utf16().collect()),
        prof,
    )?;
    serde_from_js(&JsValue::Object(out))
}
