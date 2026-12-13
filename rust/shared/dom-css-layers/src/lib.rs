//! `packages/dom-css/src/export/components/layers.ts`: each layer as a Vue or React component,
//! or as HTML with the stylesheet that styles it, and the images it points at.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};

use dom_css_bundle::{BundleFile, extract_image_assets};
use dom_css_components::model::{ComponentModelOptions, component_model};
use dom_css_graph::components::identifier_name;
use dom_css_html::{Document as HtmlDocument, Options as HtmlOptions, serialize_html};
use dom_css_react::index::{ComponentGeneratorOptions as ReactOptions, react_component};
use dom_css_states::css::state_styles_to_css;
use dom_css_states::layers::{StateElement, StateNode};
use dom_css_states::model::{StateStyles, rest_layer_of, state_styles};
use dom_css_states::tailwind::state_styles_to_tailwind;
use dom_css_vue::index::{ComponentGeneratorOptions as VueOptions, vue_component};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::Value;

/// The frameworks a layer can be generated as a component for.
pub const LAYER_COMPONENT_FRAMEWORKS: [&str; 2] = ["vue", "react"];

/// A generated component's file, with the layer each of its elements draws.
pub struct LayerFile {
    pub path: String,
    pub content: String,
    /// The layer each element draws, in the order they open, `None` for none.
    pub layer_ids: Option<Vec<Option<String>>>,
}

/// A layer as a component: its name and the files that make it up.
pub struct LayerComponent {
    pub name: String,
    pub layer_id: String,
    pub files: Vec<LayerFile>,
}

#[derive(Clone, Default)]
pub struct ComponentOptions {
    /// A stylesheet beside the component, by default, or Tailwind utilities in its markup.
    pub styling: Option<String>,
    /// The package icons come from.
    pub icons: Option<String>,
}

/// `claimName` with a separator, so two layers of one name stay distinct.
fn claim_name_with(base: &str, taken: &mut HashSet<String>, separator: &str) -> String {
    let mut name = base.to_owned();
    let mut n = 2usize;
    while taken.contains(&name) {
        name = format!("{base}{separator}{n}");
        n += 1;
    }
    taken.insert(name.clone());
    name
}

/// A generated file as the layers output carries it.
fn layer_files<T>(
    files: Vec<T>,
    path: impl Fn(&T) -> &String,
    content: impl Fn(&T) -> &String,
    layer_ids: impl Fn(&T) -> &Option<Vec<Option<String>>>,
) -> Vec<LayerFile> {
    files
        .iter()
        .map(|file| LayerFile {
            path: path(file).clone(),
            content: content(file).clone(),
            layer_ids: layer_ids(file).clone(),
        })
        .collect()
}

/// `layerComponents`: each layer as a Vue or React component, names distinct across the layers.
pub fn layer_components(
    graph: &Graph,
    layer_ids: &[String],
    framework: &str,
    options: &ComponentOptions,
) -> Result<Vec<LayerComponent>, String> {
    let mut taken: HashSet<String> = HashSet::new();
    let mut components = Vec::new();
    for layer_id in layer_ids {
        let Some(layer) = graph.node(&JsString::from(layer_id.as_str())) else {
            continue;
        };
        let name = claim_name_with(
            &identifier_name(
                &String::from_utf16_lossy(layer.name.value().map_or(&[], |name| &name.0)),
                "Component",
            ),
            &mut taken,
            "",
        );
        // No other layer is a generated component here, but icons from a set are still used.
        let model = component_model(
            graph,
            layer,
            &ComponentModelOptions {
                name: Some(name.clone()),
                item_name: None,
                item_of: None,
                references: Some(HashMap::new()),
            },
        )?;
        let Some(model) = model else {
            continue;
        };
        let files = if framework == "vue" {
            let generated = vue_component(
                &model,
                &VueOptions {
                    styling: options.styling.clone(),
                    icons: options.icons.clone(),
                },
            )?;
            layer_files(
                generated.files,
                |file| &file.path,
                |file| &file.content,
                |file| &file.layer_ids,
            )
        } else {
            let generated = react_component(
                &model,
                &ReactOptions {
                    styling: options.styling.clone(),
                    icons: options.icons.clone(),
                },
            )?;
            layer_files(
                generated.files,
                |file| &file.path,
                |file| &file.content,
                |file| &file.layer_ids,
            )
        };
        components.push(LayerComponent {
            name,
            layer_id: layer_id.clone(),
            files,
        });
    }
    Ok(components)
}

/// Layers as HTML and the stylesheet that styles it, and the images it points at.
pub struct LayerMarkup {
    pub html: String,
    /// The layer each element of `html` draws, in the order they open, `None` for none.
    pub layer_ids: Vec<Option<String>>,
    pub css: String,
    pub images: Vec<BundleFile>,
}

#[derive(Clone, Default)]
pub struct MarkupOptions {
    pub styling: Option<String>,
    pub icons: Option<String>,
    /// A relative folder for external files, as `assetBasePath` defaulting to `assets`.
    pub asset_base_path: Option<String>,
}

/// The state element each element of markup built from it draws, by its path.
fn drawn_by(state: &StateNode, design: &Value, path: &str, found: &mut HashMap<String, String>) {
    let is_text = |node: &Value| node.get("type").and_then(Value::as_str) == Some("text");
    if is_text(design) {
        return;
    }
    let StateNode::Element(element) = state else {
        return;
    };
    found.insert(path.to_owned(), element.key.clone());
    let Some(children) = design.get("children").and_then(Value::as_array) else {
        return;
    };
    for (index, child) in children.iter().enumerate() {
        let Some(built) = element.children.get(index) else {
            continue;
        };
        drawn_by(built, child, &format!("{path}.{index}"), found);
    }
}

/// The layer an element at `path` draws, through its state element.
fn layer_at(
    graph: &Graph,
    styles: &StateStyles,
    found: &HashMap<String, String>,
    path: &str,
) -> Option<String> {
    let key = found.get(path)?;
    rest_layer_of(
        graph,
        &styles.rest_id,
        &StateElement {
            key: key.clone(),
            kind: None,
            name: String::new(),
            tag_name: "div".to_owned(),
            attrs: Default::default(),
            base: Default::default(),
            rules: Vec::new(),
            children: Vec::new(),
        },
    )
}

/// `VOID_ELEMENTS` of `html.ts`.
fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(_) => true,
    }
}

/// `serializedElements`: each element in the order it opens, and `null` for a shader's frame.
fn serialized(
    graph: &Graph,
    styles: &StateStyles,
    node: &Value,
    path: &str,
    found: &HashMap<String, String>,
    layers: &mut Vec<Option<String>>,
) {
    if node.get("type").and_then(Value::as_str) == Some("text") {
        return;
    }
    layers.push(layer_at(graph, styles, found, path));
    let tag = node
        .get("tagName")
        .and_then(Value::as_str)
        .unwrap_or("div")
        .to_ascii_lowercase();
    if is_void(&tag) {
        return;
    }
    if node
        .get("shader")
        .and_then(|shader| shader.get("frame"))
        .is_some_and(truthy)
    {
        layers.push(None);
    }
    let Some(children) = node.get("children").and_then(Value::as_array) else {
        return;
    };
    for (index, child) in children.iter().enumerate() {
        serialized(
            graph,
            styles,
            child,
            &format!("{path}.{index}"),
            found,
            layers,
        );
    }
}

/// The layer of each element `serializeHTML` writes for the document, in the order they open.
fn markup_layers(graph: &Graph, styles: &StateStyles, document: &Value) -> Vec<Option<String>> {
    let mut found: HashMap<String, String> = HashMap::new();
    let roots = document
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let root = StateNode::Element(Box::new(styles.root.clone()));
    for (index, design_root) in roots.iter().enumerate() {
        drawn_by(&root, design_root, &index.to_string(), &mut found);
    }
    let mut layers = Vec::new();
    for (index, design_root) in roots.iter().enumerate() {
        serialized(
            graph,
            styles,
            design_root,
            &index.to_string(),
            &found,
            &mut layers,
        );
    }
    layers
}

/// `layerMarkup`: layers as indented HTML with a readable class per layer and one stylesheet,
/// or with Tailwind utilities in place of the classes and no stylesheet.
pub fn layer_markup(
    graph: &Graph,
    layer_ids: &[String],
    options: &MarkupOptions,
) -> Result<LayerMarkup, String> {
    let mut taken: HashSet<String> = HashSet::new();
    let mut html: Vec<String> = Vec::new();
    let mut layers: Vec<Option<String>> = Vec::new();
    let mut css: Vec<String> = Vec::new();
    for layer_id in layer_ids {
        let Some(layer) = graph.node(&JsString::from(layer_id.as_str())) else {
            continue;
        };
        let Some(styles) = state_styles(graph, layer)? else {
            continue;
        };
        // Two layers named alike would share class names, and their rules would collide.
        let name = claim_name_with(&styles.name, &mut taken, " ");
        let named = StateStyles {
            name,
            rest_id: styles.rest_id.clone(),
            root: styles.root.clone(),
        };
        let (document, sheet_css) = if options.styling.as_deref() == Some("tailwind") {
            (state_styles_to_tailwind(&named, &[]), String::new())
        } else {
            let sheet = state_styles_to_css(&named);
            (sheet.document, sheet.css)
        };
        html.push(serialize_html(
            &HtmlDocument::from_value(&document),
            &HtmlOptions {
                style: None,
                theme_variables: None,
                indent: true,
            },
        ));
        layers.extend(markup_layers(graph, &named, &document));
        if !sheet_css.is_empty() {
            css.push(sheet_css);
        }
    }
    let base = options
        .asset_base_path
        .clone()
        .unwrap_or_else(|| "assets".to_owned());
    let extracted = extract_image_assets(&html.join("\n\n"), &base);
    Ok(LayerMarkup {
        html: extracted.html,
        layer_ids: layers,
        css: css.join("\n"),
        images: extracted.files,
    })
}
