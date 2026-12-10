//! Icon names and options of `packages/pen/src/assets.ts`, shared by the reader and
//! `rust/assets-rs`.

/// `ICON_SETS[library]` as JavaScript reads it: the table's own sets, and what a plain object
/// inherits from `Object.prototype`, printed as `${}` prints it.
fn icon_set(library: &str) -> Option<String> {
    let set = match library {
        "lucide" => "lucide",
        "feather" => "feather",
        "phosphor" => "ph",
        "Material Symbols Outlined" => "material-symbols-outlined",
        "Material Symbols Rounded" => "material-symbols-rounded",
        "Material Symbols Sharp" => "material-symbols-sharp",
        _ => return js_object::inherited(library).map(js_object::Inherited::to_js_string),
    };
    Some(set.to_owned())
}

/// `iconName(library, icon)` (`assets.ts:28`).
pub fn icon_name(library: &str, icon: &str) -> Option<String> {
    icon_set(library).map(|set| format!("{set}:{icon}"))
}

/// `iconOptions(library, weight)` (`assets.ts:34`): the `wght` axis value, for Material Symbols.
pub fn icon_weight(library: &str, weight: Option<f64>) -> Option<f64> {
    let weighted = matches!(
        library,
        "Material Symbols Outlined" | "Material Symbols Rounded" | "Material Symbols Sharp"
    );
    weighted.then(|| weight.unwrap_or(200.0))
}
