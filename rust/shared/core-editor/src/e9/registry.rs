//! `io/registry.ts` over the built-in adapters of `io/formats.ts` and `io/formats/pen/index.ts`:
//! the adapters' data, and how the registry finds, lists and dispatches them. What an adapter
//! does with a document (`readDocument`, `writeDocument`, `exportContent`) lives beside it.

use js_value::{JsObject, JsValue};

use crate::R;

/// How an adapter tells the files it reads (`matchesFile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// No `matchesFile`: the adapter's extensions decide.
    Extensions,
    Fig,
    Drawio,
    Mermaid,
    Pen,
}

/// The built-in adapters' ids, so `read`/`write` can say which one they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Fig,
    Pen,
    Drawio,
    Mermaid,
    Png,
    Jpg,
    Webp,
    Svg,
    Pdf,
    Pptx,
    Jsx,
    TailwindJsx,
    Html,
}

/// `IOFormatSupport`, in the key order the adapters write it.
#[derive(Clone, Copy, Debug)]
pub struct Support {
    pub read: bool,
    pub write: bool,
    pub export_document: bool,
    pub export_page: bool,
    pub export_selection: bool,
    pub export_node: bool,
    /// Keys present, in order: `readDocument`, `writeDocument`, then the four export ones.
    keys: &'static [&'static str],
}

/// `IOFormatExportOptions`: `scale`, `quality` and `colorSpace` where the adapter sets them.
#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub scale: bool,
    pub quality: bool,
    pub color_space: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Adapter {
    pub id: Id,
    pub name: &'static str,
    pub label: &'static str,
    pub role: &'static str,
    pub category: &'static str,
    pub extensions: &'static [&'static str],
    pub mime_types: &'static [&'static str],
    pub support: Support,
    pub export_options: Option<ExportOptions>,
    pub lays_out_on_read: bool,
    pub matcher: Matcher,
}

const KEYS_ALL: &[&str] = &[
    "readDocument",
    "writeDocument",
    "exportDocument",
    "exportPage",
    "exportSelection",
    "exportNode",
];
const KEYS_EXPORT: &[&str] = &[
    "exportDocument",
    "exportPage",
    "exportSelection",
    "exportNode",
];

const ALL: Support = Support {
    read: true,
    write: true,
    export_document: true,
    export_page: true,
    export_selection: true,
    export_node: true,
    keys: KEYS_ALL,
};
const EXPORT_EVERY_TARGET: Support = Support {
    read: false,
    write: false,
    export_document: true,
    export_page: true,
    export_selection: true,
    export_node: true,
    keys: KEYS_EXPORT,
};
const FIXED: Option<ExportOptions> = Some(ExportOptions {
    scale: false,
    quality: false,
    color_space: None,
});

const fn raster(
    id: Id,
    name: &'static str,
    label: &'static str,
    extensions: &'static [&'static str],
    mime_types: &'static [&'static str],
) -> Adapter {
    Adapter {
        id,
        name,
        label,
        role: "derived-export",
        category: "raster",
        extensions,
        mime_types,
        support: EXPORT_EVERY_TARGET,
        export_options: Some(ExportOptions {
            scale: true,
            quality: !matches!(id, Id::Png),
            color_space: Some(false),
        }),
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    }
}

/// `BUILTIN_IO_FORMATS`, in order.
pub static BUILTIN: [Adapter; 13] = [
    Adapter {
        id: Id::Fig,
        name: "fig",
        label: "Pairdraw Document",
        role: "native-document",
        category: "document",
        extensions: &["fig", "jam"],
        mime_types: &["application/octet-stream"],
        support: ALL,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Fig,
    },
    Adapter {
        id: Id::Pen,
        name: "pen",
        label: "Pencil Document",
        role: "interchange-document",
        category: "document",
        extensions: &["pen"],
        mime_types: &["application/json", "text/plain"],
        support: Support {
            read: true,
            write: true,
            export_document: false,
            export_page: false,
            export_selection: false,
            export_node: false,
            keys: &["readDocument", "writeDocument"],
        },
        export_options: None,
        lays_out_on_read: true,
        matcher: Matcher::Pen,
    },
    Adapter {
        id: Id::Drawio,
        name: "drawio",
        label: "draw.io Diagram",
        role: "interchange-document",
        category: "document",
        extensions: &["drawio", "dio"],
        mime_types: &["application/vnd.jgraph.mxfile"],
        support: ALL,
        export_options: FIXED,
        lays_out_on_read: true,
        matcher: Matcher::Drawio,
    },
    Adapter {
        id: Id::Mermaid,
        name: "mermaid",
        label: "Mermaid Diagram",
        role: "interchange-document",
        category: "document",
        extensions: &["mmd", "mermaid"],
        mime_types: &["text/vnd.mermaid"],
        support: Support {
            read: true,
            write: false,
            export_document: false,
            export_page: false,
            export_selection: false,
            export_node: false,
            keys: &["readDocument"],
        },
        export_options: None,
        lays_out_on_read: true,
        matcher: Matcher::Mermaid,
    },
    raster(Id::Png, "png", "PNG", &["png"], &["image/png"]),
    raster(Id::Jpg, "jpg", "JPG", &["jpg"], &["image/jpeg"]),
    raster(Id::Webp, "webp", "WEBP", &["webp"], &["image/webp"]),
    Adapter {
        id: Id::Svg,
        name: "svg",
        label: "SVG",
        role: "derived-export",
        category: "vector",
        extensions: &["svg"],
        mime_types: &["image/svg+xml"],
        support: EXPORT_EVERY_TARGET,
        export_options: Some(ExportOptions {
            scale: false,
            quality: false,
            color_space: Some(true),
        }),
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
    Adapter {
        id: Id::Pdf,
        name: "pdf",
        label: "PDF",
        role: "derived-export",
        category: "vector",
        extensions: &["pdf"],
        mime_types: &["application/pdf"],
        support: EXPORT_EVERY_TARGET,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
    Adapter {
        id: Id::Pptx,
        name: "pptx",
        label: "PowerPoint",
        role: "derived-export",
        category: "print",
        extensions: &["pptx"],
        mime_types: &["application/vnd.openxmlformats-officedocument.presentationml.presentation"],
        support: EXPORT_EVERY_TARGET,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
    Adapter {
        id: Id::Jsx,
        name: "jsx",
        label: "JSX",
        role: "derived-export",
        category: "code",
        extensions: &["jsx"],
        mime_types: &["text/plain", "text/jsx"],
        support: EXPORT_EVERY_TARGET,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
    Adapter {
        id: Id::TailwindJsx,
        name: "tailwind-jsx",
        label: "Tailwind JSX",
        role: "derived-export",
        category: "code",
        extensions: &["jsx"],
        mime_types: &["text/plain", "text/jsx"],
        support: EXPORT_EVERY_TARGET,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
    Adapter {
        id: Id::Html,
        name: "html",
        label: "HTML",
        role: "derived-export",
        category: "code",
        extensions: &["html"],
        mime_types: &["text/html"],
        support: EXPORT_EVERY_TARGET,
        export_options: FIXED,
        lays_out_on_read: false,
        matcher: Matcher::Extensions,
    },
];

/// The scope an export is asked for (`ExportRequest['target']['scope']`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Document,
    Page,
    Selection,
    Node,
}

/// `lowerExt(name)` (formats.ts:45): what follows the last `.`, lower-cased; `""` when the name
/// has no dot or ends in one.
fn lower_ext(name: &str) -> String {
    let lower = name.to_lowercase();
    match lower.rfind('.') {
        Some(at) if at + 1 < lower.len() => lower[at + 1..].to_owned(),
        _ => String::new(),
    }
}

/// `isDrawIOExportFileName` (embedded.ts:108).
fn is_drawio_export_file_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".drawio.png") || lower.ends_with(".drawio.svg")
}

impl Adapter {
    /// Whether the adapter has `exportContent`: those that export any target.
    pub fn has_export_content(&self) -> bool {
        self.support.export_document
            || self.support.export_page
            || self.support.export_selection
            || self.support.export_node
    }

    /// `adapter.matchesFile(fileName, mimeType)`.
    fn matches(&self, name: &str, mime: Option<&str>) -> bool {
        match self.matcher {
            Matcher::Extensions => {
                let lower = name.to_lowercase();
                self.extensions
                    .iter()
                    .any(|ext| lower.ends_with(&format!(".{ext}")))
            }
            Matcher::Fig => matches!(lower_ext(name).as_str(), "fig" | "jam"),
            Matcher::Drawio => {
                matches!(lower_ext(name).as_str(), "drawio" | "dio")
                    || is_drawio_export_file_name(name)
                    || mime == Some("application/vnd.jgraph.mxfile")
            }
            Matcher::Mermaid => {
                matches!(lower_ext(name).as_str(), "mmd" | "mermaid")
                    || mime == Some("text/vnd.mermaid")
            }
            Matcher::Pen => {
                name.to_lowercase().ends_with(".pen") || mime == Some("application/json")
            }
        }
    }
}

/// `new IORegistry(adapters)`.
pub struct Registry(pub Vec<&'static Adapter>);

impl Registry {
    pub fn builtin() -> Self {
        Registry(BUILTIN.iter().collect())
    }

    /// The adapters `ids` names, in its order.
    pub fn of_ids(ids: &[String]) -> R<Self> {
        ids.iter()
            .map(|id| {
                BUILTIN
                    .iter()
                    .find(|a| a.name == id)
                    .ok_or_else(|| sg_script::read::invalid(format!("unknown format \"{id}\"")))
            })
            .collect::<R<Vec<_>>>()
            .map(Registry)
    }

    pub fn get_format(&self, id: &str) -> Option<&'static Adapter> {
        self.0.iter().copied().find(|a| a.name == id)
    }

    pub fn list_readable(&self) -> Vec<&'static Adapter> {
        self.0.iter().copied().filter(|a| a.support.read).collect()
    }

    pub fn list_writable(&self) -> Vec<&'static Adapter> {
        self.0.iter().copied().filter(|a| a.support.write).collect()
    }

    pub fn list_export(&self, scope: Scope) -> Vec<&'static Adapter> {
        self.0
            .iter()
            .copied()
            .filter(|a| match scope {
                Scope::Document => a.support.export_document,
                Scope::Page => a.support.export_page,
                Scope::Selection => a.support.export_selection,
                Scope::Node => a.support.export_node,
            })
            .collect()
    }

    /// `findWriter(fileName)`.
    pub fn find_writer(&self, name: &str) -> Option<&'static Adapter> {
        let lower = name.to_lowercase();
        self.0.iter().copied().find(|a| {
            a.support.write
                && a.extensions
                    .iter()
                    .any(|ext| lower.ends_with(&format!(".{ext}")))
        })
    }

    /// `findReader(fileName, mimeType)`.
    pub fn find_reader(&self, name: &str, mime: Option<&str>) -> Option<&'static Adapter> {
        self.0
            .iter()
            .copied()
            .find(|a| a.support.read && a.matches(name, mime))
    }
}

/// An adapter's data as the driver writes it (`adapterData` of `e9.ts`).
pub fn adapter_data(a: &Adapter) -> JsValue {
    let list = |items: &[&str]| JsValue::Array(items.iter().map(|s| JsValue::string(s)).collect());
    let flags = [
        a.support.read,
        a.support.write,
        a.support.export_document,
        a.support.export_page,
        a.support.export_selection,
        a.support.export_node,
    ];
    let mut support = JsObject::new();
    for (key, flag) in KEYS_ALL.iter().zip(flags) {
        if a.support.keys.contains(key) {
            support.insert(*key, JsValue::Bool(flag));
        }
    }
    let mut o = JsObject::new();
    o.insert("id", JsValue::string(a.name));
    o.insert("label", JsValue::string(a.label));
    o.insert("role", JsValue::string(a.role));
    o.insert("category", JsValue::string(a.category));
    o.insert("extensions", list(a.extensions));
    o.insert("mimeTypes", list(a.mime_types));
    o.insert("support", JsValue::Object(support));
    if let Some(options) = a.export_options {
        let mut e = JsObject::new();
        e.insert("scale", JsValue::Bool(options.scale));
        e.insert("quality", JsValue::Bool(options.quality));
        if let Some(space) = options.color_space {
            e.insert("colorSpace", JsValue::Bool(space));
        }
        o.insert("exportOptions", JsValue::Object(e));
    }
    if a.lays_out_on_read {
        o.insert("laysOutOnRead", JsValue::Bool(true));
    }
    o.insert(
        "hasMatcher",
        JsValue::Bool(a.matcher != Matcher::Extensions),
    );
    JsValue::Object(o)
}
