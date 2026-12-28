//! `exportWebFontFaceAssets` (`packages/core/src/text/web-font/assets.ts`): the font files an HTML
//! page ships beside it, the document's own first and a provider's otherwise.

use core_web_font::{
    FaceWeight, FetchInit, FontFace, FontSource, ProviderId, ProviderSet, RemoteSource,
    ResolveOptions, WebFontFetch,
};
use dom_css_bundle::FontFaceAsset;
use dom_css_project::{DesignNode, Document};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::Out;
use crate::doc::text;

const PROVIDERS: [ProviderId; 4] = [
    ProviderId::Google,
    ProviderId::Fontsource,
    ProviderId::Bunny,
    ProviderId::Fontshare,
];

/// `WebFontFaceRequest`.
#[derive(Clone, PartialEq)]
struct Request {
    family: String,
    weight: f64,
    italic: bool,
}

impl Request {
    fn style(&self) -> &'static str {
        if self.italic { "italic" } else { "normal" }
    }

    /// Where the file goes, without its extension.
    fn path(&self, folder: &str) -> String {
        let weight = crate::jsjson::number(self.weight);
        format!("{folder}/{}-{weight}-{}", slug(&self.family), self.style())
    }
}

/// `designFontRequests`: every font face a document's text uses, once each.
fn requests(graph: &Graph, document: &Document) -> Vec<Request> {
    fn collect(graph: &Graph, node: &DesignNode, found: &mut Vec<Request>) {
        let DesignNode::Element(element) = node else {
            return;
        };
        if element.source_type == "TEXT"
            && let Some(source) = graph.node(&JsString::from(element.source_id.as_str()))
        {
            let family = source.font_family.value().map(text).unwrap_or_default();
            let request = Request {
                family: sg_font_style::normalize_font_family(&family),
                weight: source.font_weight.value().copied().unwrap_or(400.0),
                italic: source.italic.value().copied().unwrap_or(false),
            };
            if !found.contains(&request) {
                found.push(request);
            }
        }
        for child in &element.children {
            collect(graph, child, found);
        }
    }
    let mut found = Vec::new();
    for child in &document.children {
        collect(graph, child, &mut found);
    }
    found
}

/// `slugFontFamily`: lower-case letters and digits, anything between them one dash.
fn slug(family: &str) -> String {
    let mut slug = String::new();
    for c in family.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.strip_suffix('-').map(str::to_owned).unwrap_or(slug)
}

/// `documentFontAsset`: the file the document carries for the face.
fn document_font(request: &Request, folder: &str) -> Result<Option<FontFaceAsset>, String> {
    let host = core_font_host::process_host()?;
    let host = host.borrow();
    let style = sg_font_style::face_load_key(request.weight, request.italic);
    let own = host.loaded_font_source(&request.family, &style)
        == Some(core_font_host::LoadedSource::Registered);
    let Some(content) = own
        .then(|| host.loaded_data(&request.family, &style))
        .flatten()
    else {
        return Ok(None);
    };
    let (extension, format) = match content.get(..4) {
        Some([0, 1, 0, 0] | b"true") => ("ttf", "truetype"),
        Some(b"OTTO") => ("otf", "opentype"),
        Some(b"wOFF") => ("woff", "woff"),
        Some(b"wOF2") => ("woff2", "woff2"),
        _ => return Ok(None),
    };
    Ok(Some(FontFaceAsset {
        family: request.family.clone(),
        weight: crate::jsjson::number(request.weight),
        style: request.style().to_owned(),
        display: None,
        stretch: None,
        unicode_range: Vec::new(),
        format,
        path: format!("{}.{extension}", request.path(folder)),
        content,
    }))
}

/// `resolveRemoteFontSource`: the first file of the provider's faces, the best subset first.
fn remote_source(
    request: &Request,
    provider: &mut ProviderSet,
    fetch: &mut dyn WebFontFetch,
) -> Option<(RemoteSource, FontFace)> {
    let options = ResolveOptions {
        weights: vec![crate::jsjson::number(request.weight)],
        styles: vec![request.style().to_owned()],
        formats: ["woff2", "woff", "ttf"].map(str::to_owned).to_vec(),
        subsets: vec!["latin".to_owned()],
        ..ResolveOptions::default()
    };
    let mut faces = provider
        .resolve_font(fetch, &request.family, &options)?
        .fonts;
    faces.sort_by_key(|face| {
        face.meta
            .as_ref()
            .and_then(|meta| meta.priority)
            .unwrap_or(0)
    });
    faces.into_iter().find_map(|face| {
        let remote = face.src.iter().find_map(|source| match source {
            FontSource::Remote(remote) => Some(remote.clone()),
            FontSource::Local { .. } => None,
        });
        remote.map(|remote| (remote, face))
    })
}

fn downloaded(
    request: &Request,
    source: &RemoteSource,
    face: FontFace,
    content: Vec<u8>,
    folder: &str,
) -> FontFaceAsset {
    let (extension, format) = match source.format.as_deref() {
        Some("woff2") => ("woff2", "woff2"),
        Some("woff") => ("woff", "woff"),
        Some("opentype" | "otf") => ("otf", "opentype"),
        _ => ("ttf", "truetype"),
    };
    FontFaceAsset {
        family: request.family.clone(),
        weight: match face.weight {
            Some(FaceWeight::Number(weight)) => crate::jsjson::number(weight),
            Some(FaceWeight::Range(range)) => range,
            None => crate::jsjson::number(request.weight),
        },
        style: face.style.unwrap_or_else(|| request.style().to_owned()),
        display: face.display,
        stretch: face.stretch,
        unicode_range: face.unicode_range.unwrap_or_default(),
        format,
        path: format!("{}.{extension}", request.path(folder)),
        content,
    }
}

/// The font files for a document's text, below `folder`. A face no provider has is left out.
pub fn export(
    graph: &Graph,
    document: &Document,
    folder: &str,
    out: &mut Out,
) -> Result<Vec<FontFaceAsset>, String> {
    let mut fetch = core_web_font::process_web_font_fetch();
    let mut providers = PROVIDERS.map(|id| (id, ProviderSet::new(id)));
    let mut assets = Vec::new();
    for request in requests(graph, document) {
        if let Some(asset) = document_font(&request, folder)? {
            assets.push(asset);
            continue;
        }
        let Some(fetch) = &mut fetch else {
            continue;
        };
        for (id, provider) in &mut providers {
            let Some((source, face)) = remote_source(&request, provider, &mut **fetch) else {
                continue;
            };
            match fetch.fetch(&source.url, &FetchInit::none()) {
                Ok(response) if response.ok() => {
                    let content = response.body;
                    assets.push(downloaded(&request, &source, face, content, folder));
                    break;
                }
                Ok(_) => {}
                Err(error) => out.err_line(&format!(
                    "Failed to export {} from {} fonts {}",
                    request.family,
                    id.label(),
                    error.0
                )),
            }
        }
    }
    Ok(assets)
}
