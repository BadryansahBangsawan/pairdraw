//! `packages/design-jsx/src/helpers.ts`: the one list of Design JSX helpers, and the warning a
//! helper gives for an option it does not read. The helper functions themselves live in
//! `paints`, `effects`, `variables` and `component_properties`; the sandbox registers them in
//! `js-sandbox`'s `jsx_helpers`.

#![forbid(unsafe_code)]

/// One helper as `designJSXHelpers` binds it: its name, the options it reads, and which argument
/// holds them.
#[derive(Clone, Copy, Debug)]
pub struct HelperSpec {
    pub name: &'static str,
    pub options: &'static [&'static str],
    pub options_at: usize,
}

const SHADOW_OPTIONS: &[&str] = &[
    "color",
    "x",
    "y",
    "offset",
    "radius",
    "spread",
    "visible",
    "blendMode",
    "showShadowBehindNode",
];
const BLUR_OPTIONS: &[&str] = &["radius", "visible"];
const NOISE_OPTIONS: &[&str] = &[
    "noiseType",
    "noiseSize",
    "density",
    "color",
    "secondaryColor",
    "opacity",
    "seed",
    "visible",
];
const TEXTURE_OPTIONS: &[&str] = &["noiseSize", "radius", "clipToShape", "seed", "visible"];
const SOLID_OPTIONS: &[&str] = &["opacity", "visible", "blendMode"];
const SHADER_SOURCE_OPTIONS: &[&str] = &["opacity", "visible", "blendMode", "uniforms"];
const GRADIENT_OPTIONS: &[&str] = &["opacity", "visible", "blendMode", "transform"];

/// `designJSXHelpers([])`: every helper, in the order that object lists them.
pub const HELPERS: &[HelperSpec] = &[
    HelperSpec {
        name: "solid",
        options: SOLID_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "gradient",
        options: GRADIENT_OPTIONS,
        options_at: 2,
    },
    HelperSpec {
        name: "linearGradient",
        options: GRADIENT_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "radialGradient",
        options: GRADIENT_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "angularGradient",
        options: GRADIENT_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "diamondGradient",
        options: GRADIENT_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "shader",
        options: SOLID_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "shaderSource",
        options: SHADER_SOURCE_OPTIONS,
        options_at: 1,
    },
    HelperSpec {
        name: "dropShadow",
        options: SHADOW_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "innerShadow",
        options: SHADOW_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "layerBlur",
        options: BLUR_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "backgroundBlur",
        options: BLUR_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "foregroundBlur",
        options: BLUR_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "noise",
        options: NOISE_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "texture",
        options: TEXTURE_OPTIONS,
        options_at: 0,
    },
    HelperSpec {
        name: "defineVars",
        options: &[],
        options_at: 0,
    },
    HelperSpec {
        name: "defineMode",
        options: &[],
        options_at: 0,
    },
    HelperSpec {
        name: "designVar",
        options: &[],
        options_at: 0,
    },
    HelperSpec {
        name: "designMode",
        options: &[],
        options_at: 0,
    },
    HelperSpec {
        name: "property",
        options: &[],
        options_at: 0,
    },
    HelperSpec {
        name: "ref",
        options: &[],
        options_at: 0,
    },
];

/// The helper `name` binds, if any.
#[must_use]
pub fn helper(name: &str) -> Option<&'static HelperSpec> {
    HELPERS.iter().find(|spec| spec.name == name)
}

/// `unsupportedOptionWarning(name, key, known)`: what a helper says for an option it ignores.
#[must_use]
pub fn unsupported_option_warning(name: &str, key: &str, known: &[&str]) -> String {
    let hint = if key == "blur" && known.contains(&"radius") {
        "Use \"radius\", the name Figma uses.".to_owned()
    } else {
        format!("Supported options: {}.", known.join(", "))
    };
    format!("Unsupported option \"{key}\" in {name}() is ignored. {hint}")
}

/// `checked`: each option the helper does not read adds a warning, in the passed order. The six
/// helpers at the end of the list are not wrapped in `checked` and never warn.
#[must_use]
pub fn unsupported_option_warnings(spec: &HelperSpec, passed: &[&str]) -> Vec<String> {
    if spec.options.is_empty() {
        return Vec::new();
    }
    passed
        .iter()
        .filter(|key| !spec.options.contains(key))
        .map(|key| unsupported_option_warning(spec.name, key, spec.options))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_every_helper_in_order() {
        let names: Vec<&str> = HELPERS.iter().map(|spec| spec.name).collect();
        assert_eq!(names.first(), Some(&"solid"));
        assert_eq!(names.last(), Some(&"ref"));
        assert_eq!(names.len(), 21);
        assert!(helper("gradient").is_some_and(|spec| spec.options_at == 2));
    }

    #[test]
    fn warns_about_options_the_helper_does_not_read() {
        let shadow = helper("dropShadow").unwrap_or(&HELPERS[8]);
        assert_eq!(
            unsupported_option_warnings(shadow, &["blur", "colour"]),
            [
                "Unsupported option \"blur\" in dropShadow() is ignored. Use \"radius\", the name Figma uses.",
                "Unsupported option \"colour\" in dropShadow() is ignored. Supported options: color, x, y, offset, radius, spread, visible, blendMode, showShadowBehindNode."
            ]
        );
        assert!(unsupported_option_warnings(shadow, &["radius", "color"]).is_empty());
        let reference = helper("ref").unwrap_or(&HELPERS[20]);
        assert!(unsupported_option_warnings(reference, &["x"]).is_empty());
    }
}
