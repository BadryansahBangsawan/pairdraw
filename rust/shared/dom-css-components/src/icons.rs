//! `components/icons.ts`: where a generated component takes its icons from and how it imports
//! them, named apart from everything else its code declares.

use std::collections::{HashMap, HashSet};

use dom_css_graph::components::claim_name;
use serde_json::{Value, json};

use crate::model_types::{ComponentModel, ComponentNode};

/// Where generated components take their icons from.
pub const ICON_PACKAGES: [&str; 5] = [
    "iconify",
    "lucide",
    "heroicons",
    "react-icons",
    "fontawesome",
];

/// `isIconPackage(value)`.
pub fn is_icon_package(value: &str) -> bool {
    ICON_PACKAGES.contains(&value)
}

/// The packages a framework's components can take icons from; react-icons is React's alone.
pub fn icon_packages_for(framework: &str) -> Vec<&'static str> {
    ICON_PACKAGES
        .iter()
        .copied()
        .filter(|id| *id != "react-icons" || framework == "react")
        .collect()
}

/// One name a module exports, and the name the component's script knows it by.
#[derive(Clone, Debug, PartialEq)]
pub struct IconImport {
    pub source: String,
    pub imported: String,
    pub local: String,
}

/// How a component draws an icon from a package.
#[derive(Clone, Debug, PartialEq)]
pub enum IconDrawing {
    Component {
        import: IconImport,
    },
    FontAwesome {
        import: IconImport,
        component: IconImport,
    },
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

/// `arrow-down-0-1` → `ArrowDown01`, as the icon packages name their exports.
fn pascal_name(name: &str) -> String {
    name.split('-')
        .filter(|part| !part.is_empty())
        .map(upper_first)
        .collect()
}

fn one(source: &str, imported: &str) -> IconImport {
    IconImport {
        source: source.to_owned(),
        imported: imported.to_owned(),
        local: imported.to_owned(),
    }
}

fn lucide(name: &str, framework: &str) -> IconImport {
    one(
        if framework == "react" {
            "lucide-react"
        } else {
            "lucide-vue-next"
        },
        &format!("Lucide{}", pascal_name(name)),
    )
}

/// Heroicons 2 names on Iconify: `x` outline, `x-solid`, `x-20-solid` mini, `x-16-solid` micro.
const HEROICON_STYLES: [(&str, &str, &str); 3] = [
    ("-20-solid", "20/solid", "HiMini"),
    ("-16-solid", "16/solid", "HiMicro"),
    ("-solid", "24/solid", "Hi"),
];

fn heroicon(name: &str) -> (String, &'static str, &'static str) {
    match HEROICON_STYLES
        .iter()
        .find(|(suffix, _, _)| name.ends_with(suffix))
    {
        Some((suffix, folder, react_icons)) => (
            name[..name.len() - suffix.len()].to_owned(),
            folder,
            react_icons,
        ),
        None => (name.to_owned(), "24/outline", "HiOutline"),
    }
}

/// Iconify sets that `react-icons` ships, by the module and the prefix of its export names.
const REACT_ICONS_SETS: [(&str, &str, &str); 11] = [
    ("lucide", "lu", "Lu"),
    ("tabler", "tb", "Tb"),
    ("feather", "fi", "Fi"),
    ("ri", "ri", "Ri"),
    ("bi", "bs", "Bs"),
    ("ph", "pi", "Pi"),
    ("radix-icons", "rx", "Rx"),
    ("simple-icons", "si", "Si"),
    ("fa6-solid", "fa6", "Fa"),
    ("fa6-brands", "fa6", "Fa"),
    ("fa6-regular", "fa6", "FaReg"),
];

fn react_icon(prefix: &str, name: &str) -> Option<IconImport> {
    if prefix == "heroicons" {
        let (base, _, react_icons) = heroicon(name);
        return Some(one(
            "react-icons/hi2",
            &format!("{react_icons}{}", pascal_name(&base)),
        ));
    }
    REACT_ICONS_SETS
        .iter()
        .find(|(set, _, _)| *set == prefix)
        .map(|(_, module, name_prefix)| {
            one(
                &format!("react-icons/{module}"),
                &format!("{name_prefix}{}", pascal_name(name)),
            )
        })
}

/// Font Awesome's free packages by the Iconify sets of versions 5 and 6.
const FONTAWESOME_STYLES: [(&str, &str, &str); 6] = [
    ("fa6-solid", "@fortawesome/free-solid-svg-icons", ""),
    ("fa-solid", "@fortawesome/free-solid-svg-icons", ""),
    (
        "fa6-regular",
        "@fortawesome/free-regular-svg-icons",
        "Regular",
    ),
    (
        "fa-regular",
        "@fortawesome/free-regular-svg-icons",
        "Regular",
    ),
    ("fa6-brands", "@fortawesome/free-brands-svg-icons", ""),
    ("fa-brands", "@fortawesome/free-brands-svg-icons", ""),
];

fn font_awesome(prefix: &str, name: &str, framework: &str) -> Option<IconDrawing> {
    let (source, suffix) = FONTAWESOME_STYLES
        .iter()
        .find(|(set, _, _)| *set == prefix)
        .map(|(_, source, suffix)| (*source, *suffix))?;
    let imported = format!("fa{}", pascal_name(name));
    Some(IconDrawing::FontAwesome {
        import: IconImport {
            source: source.to_owned(),
            imported: imported.clone(),
            // Solid and regular share names, so a regular icon is known by a name of its own.
            local: format!("{imported}{suffix}"),
        },
        component: one(
            if framework == "react" {
                "@fortawesome/react-fontawesome"
            } else {
                "@fortawesome/vue-fontawesome"
            },
            "FontAwesomeIcon",
        ),
    })
}

/// How `icon`, an Iconify `prefix:name`, is drawn from `icon_package` in a component for
/// `framework`; `None` when that package lacks the icon's set, so Iconify draws it.
pub fn icon_drawing(icon: &str, icon_package: &str, framework: &str) -> Option<IconDrawing> {
    let separator = icon.find(':')?;
    if separator == 0 {
        return None;
    }
    let prefix = &icon[..separator];
    let name = &icon[separator + 1..];
    if name.is_empty() {
        return None;
    }
    match icon_package {
        "lucide" => (prefix == "lucide").then(|| IconDrawing::Component {
            import: lucide(name, framework),
        }),
        "heroicons" => {
            if prefix != "heroicons" {
                return None;
            }
            let (base, folder, _) = heroicon(name);
            Some(IconDrawing::Component {
                import: one(
                    &format!("@heroicons/{framework}/{folder}"),
                    &format!("{}Icon", pascal_name(&base)),
                ),
            })
        }
        "react-icons" => {
            // react-icons is React's alone.
            if framework != "react" {
                return None;
            }
            react_icon(prefix, name).map(|import| IconDrawing::Component { import })
        }
        "fontawesome" => font_awesome(prefix, name, framework),
        _ => None,
    }
}

/// The icon names a component's markup uses in place of its layers.
fn referenced_components(node: &ComponentNode, found: &mut Vec<String>) {
    match node {
        ComponentNode::Reference(reference) => found.push(reference.component.clone()),
        ComponentNode::Element(element) => {
            for child in &element.children {
                referenced_components(child, found);
            }
        }
        _ => {}
    }
}

/// The icons a component's code imports, each with a local name no other name uses.
pub struct IconNamer {
    locals: HashMap<String, String>,
    taken: HashSet<String>,
}

impl IconNamer {
    pub fn new(component: &ComponentModel, reserved: &[&str]) -> Self {
        let mut taken: HashSet<String> = HashSet::new();
        taken.insert(component.name.clone());
        if let Some(item) = &component.item {
            taken.insert(item.name.clone());
        }
        let mut names = Vec::new();
        referenced_components(
            &ComponentNode::Element(Box::new(component.tree.clone())),
            &mut names,
        );
        taken.extend(names);
        for name in reserved {
            taken.insert((*name).to_owned());
        }
        Self {
            locals: HashMap::new(),
            taken,
        }
    }

    fn named(&mut self, entry: &IconImport) -> IconImport {
        let key = format!("{}\u{0}{}", entry.source, entry.imported);
        let local = match self.locals.get(&key) {
            Some(local) => local.clone(),
            None => {
                let local = claim_name(&entry.local, &mut self.taken);
                self.locals.insert(key, local.clone());
                local
            }
        };
        IconImport {
            source: entry.source.clone(),
            imported: entry.imported.clone(),
            local,
        }
    }

    /// The drawing with each import aliased to its component-unique name.
    pub fn name(&mut self, drawing: &IconDrawing) -> IconDrawing {
        match drawing {
            IconDrawing::Component { import } => IconDrawing::Component {
                import: self.named(import),
            },
            IconDrawing::FontAwesome { import, component } => IconDrawing::FontAwesome {
                import: self.named(import),
                component: self.named(component),
            },
        }
    }
}

/// Every import a component's icons need, one declaration per module, in a stable order.
pub fn icon_import_declarations(imports: &[IconImport]) -> Vec<Value> {
    let mut by_local: Vec<&IconImport> = Vec::new();
    for entry in imports {
        match by_local.iter_mut().find(|kept| kept.local == entry.local) {
            Some(kept) => *kept = entry,
            None => by_local.push(entry),
        }
    }
    let mut sources: Vec<&str> = Vec::new();
    for entry in &by_local {
        if !sources.contains(&entry.source.as_str()) {
            sources.push(&entry.source);
        }
    }
    sources.sort();
    sources
        .into_iter()
        .map(|source| {
            let mut specifiers: Vec<&IconImport> = by_local
                .iter()
                .copied()
                .filter(|entry| entry.source == source)
                .collect();
            specifiers.sort_by(|a, b| a.local.cmp(&b.local));
            json!({
                "type": "ImportDeclaration",
                "importKind": "value",
                "specifiers": specifiers
                    .iter()
                    .map(|entry| json!({
                        "type": "ImportSpecifier",
                        "imported": emit::estree::identifier(&entry.imported),
                        "local": emit::estree::identifier(&entry.local)
                    }))
                    .collect::<Vec<_>>(),
                "source": emit::estree::string(source.to_owned())
            })
        })
        .collect()
}

/// The imports a drawing needs.
pub fn drawing_imports(drawing: &IconDrawing) -> Vec<IconImport> {
    match drawing {
        IconDrawing::FontAwesome { import, component } => {
            vec![import.clone(), component.clone()]
        }
        IconDrawing::Component { import } => vec![import.clone()],
    }
}
