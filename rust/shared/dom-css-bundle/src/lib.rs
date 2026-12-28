//! `exportHTMLBundle` (`packages/dom-css/src/export/bundle.ts`) for the HTML export's own
//! projection: a fragment or a standalone page, with the stylesheet inline or beside it.
//!
//! External images and fonts are files beside the page.

use std::fmt::Write as _;

use dom_css_html::{HtmlStyle, Options as HtmlOptions, merge_class_names, serialize_html};
use dom_css_project::{DesignNode, Document, Element, SourcePlacement, to_html_document};
use indexmap::IndexMap;

const RESET_CSS: &str = "*,*::before,*::after{box-sizing:border-box}html,body{margin:0;padding:0}body{font-family:system-ui,sans-serif;background:#fff}";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HtmlMode {
    #[default]
    Fragment,
    Standalone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CssStyle {
    #[default]
    Inline,
    Tailwind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssetMode {
    #[default]
    Inline,
    External,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub html: HtmlMode,
    pub style: CssStyle,
    pub assets: AssetMode,
    /// A relative folder for external files, as `assetBasePath` defaulting to `assets`.
    pub asset_base_path: String,
    /// `tokenCSS(document, 'css')`: the stylesheet for the tokens the projection references.
    pub token_css: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            html: HtmlMode::Fragment,
            style: CssStyle::Inline,
            assets: AssetMode::Inline,
            asset_base_path: "assets".to_owned(),
            token_css: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BundleFile {
    pub path: String,
    pub content: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    pub entrypoint: String,
    pub files: Vec<BundleFile>,
}

/// The page the fragment holds: the document's roots only, as `serializeHTML` writes them.
fn fragment_html(document: &Document, style: CssStyle) -> String {
    serialize_html(
        &to_html_document(document),
        &HtmlOptions {
            style: Some(match style {
                CssStyle::Inline => HtmlStyle::Inline,
                CssStyle::Tailwind => HtmlStyle::Tailwind,
            }),
            theme_variables: None,
            indent: false,
        },
    )
}

fn style_to_css(style: &IndexMap<String, String>) -> String {
    style
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(property, value)| format!("{property}: {value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn standalone_style_for_node(
    node: &Element,
    parent: Option<&Element>,
    origin: &SourcePlacement,
) -> IndexMap<String, String> {
    let mut style = node.inline_style.clone().unwrap_or_default();
    let Some(source) = &node.source else {
        return style;
    };
    style.insert("position".to_owned(), "absolute".to_owned());
    let left = if parent.is_some() {
        source.x
    } else {
        source.x - origin.x
    };
    let top = if parent.is_some() {
        source.y
    } else {
        source.y - origin.y
    };
    style.insert(
        "left".to_owned(),
        format!("{}px", js_json::number_to_string(left)),
    );
    style.insert(
        "top".to_owned(),
        format!("{}px", js_json::number_to_string(top)),
    );
    style
}

fn standalone_node(
    node: &DesignNode,
    origin: &SourcePlacement,
    parent: Option<&Element>,
) -> DesignNode {
    match node {
        DesignNode::Text(text) => DesignNode::Text(text.clone()),
        DesignNode::Element(element) => DesignNode::Element(Box::new(Element {
            tag_name: element.tag_name.clone(),
            attrs: element.attrs.clone(),
            inline_style: Some(standalone_style_for_node(element, parent, origin)),
            children: element
                .children
                .iter()
                .map(|child| standalone_node(child, origin, Some(element)))
                .collect(),
            source_id: element.source_id.clone(),
            source_type: element.source_type.clone(),
            source_name: element.source_name.clone(),
            source: element.source.clone(),
        })),
    }
}

fn node_bounds(node: &DesignNode) -> Option<&SourcePlacement> {
    match node {
        DesignNode::Text(_) => None,
        DesignNode::Element(element) => element.source.as_ref(),
    }
}

/// `standaloneSize`: the layer boxes' union, at least one pixel.
fn standalone_size(document: &Document) -> SourcePlacement {
    let bounds: Vec<&SourcePlacement> = document.children.iter().filter_map(node_bounds).collect();
    if bounds.is_empty() {
        return SourcePlacement {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
    }
    let min_x = bounds.iter().map(|b| b.x).fold(f64::INFINITY, f64::min);
    let min_y = bounds.iter().map(|b| b.y).fold(f64::INFINITY, f64::min);
    let max_x = bounds
        .iter()
        .map(|b| b.x + b.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = bounds
        .iter()
        .map(|b| b.y + b.height)
        .fold(f64::NEG_INFINITY, f64::max);
    SourcePlacement {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(1.0),
        height: (max_y - min_y).max(1.0),
    }
}

fn css_class_name(index: usize) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if index == 0 {
        return "op-0".to_owned();
    }
    let mut digits = Vec::new();
    let mut rest = index;
    while rest > 0 {
        digits.push(DIGITS[rest % 36]);
        rest /= 36;
    }
    let mut name = String::from("op-");
    for digit in digits.into_iter().rev() {
        name.push(char::from(digit));
    }
    name
}

/// `extractInlineStyles`: each element with a style becomes a class rule, children first.
fn extract_inline_styles(
    node: DesignNode,
    rules: &mut Vec<String>,
    next_index: &mut usize,
) -> DesignNode {
    match node {
        DesignNode::Text(text) => DesignNode::Text(text),
        DesignNode::Element(element) => {
            let mut element = *element;
            let children = std::mem::take(&mut element.children)
                .into_iter()
                .map(|child| extract_inline_styles(child, rules, next_index))
                .collect();
            if !element
                .inline_style
                .as_ref()
                .is_some_and(|style| !style.is_empty())
            {
                element.children = children;
                return DesignNode::Element(Box::new(element));
            }
            let style = element.inline_style.clone().unwrap_or_default();
            let class_name = css_class_name(*next_index);
            *next_index += 1;
            let mut css = String::new();
            let _ = write!(css, ".{class_name}{{{}}}", style_to_css(&style));
            rules.push(css);
            let existing = element.attrs.get("class").map(String::as_str);
            let merged = merge_class_names(&[existing, Some(&class_name)]);
            if let Some(merged) = merged {
                element.attrs.insert("class".to_owned(), merged);
            }
            element.inline_style = None;
            element.children = children;
            DesignNode::Element(Box::new(element))
        }
    }
}

/// A relative path as a URL that points at it: each folder and file name percent-encoded.
fn asset_url(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            let mut out = String::new();
            for byte in segment.bytes() {
                let plain = byte.is_ascii_alphanumeric()
                    || matches!(
                        byte,
                        b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
                    );
                if plain {
                    out.push(char::from(byte));
                } else {
                    let _ = write!(out, "%{byte:02X}");
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn stylesheet_link(path: &str) -> String {
    format!("<link rel=\"stylesheet\" href=\"{}\">", asset_url(path))
}

/// A `<style>` element holding `css`, with `</style` made unreadable as a tag end.
fn style_tag(css: &str) -> String {
    if css.is_empty() {
        return String::new();
    }
    let lower = css.to_ascii_lowercase();
    let mut escaped = String::with_capacity(css.len() + 8);
    let mut at = 0;
    while let Some(offset) = lower[at..].find("</style") {
        let end = at + offset;
        escaped.push_str(&css[at..end]);
        escaped.push_str("<\\/");
        at = end + 2;
    }
    escaped.push_str(&css[at..]);
    format!("<style>{escaped}</style>")
}

fn standalone_document(document: &Document, size: &SourcePlacement) -> Document {
    Document {
        children: document
            .children
            .iter()
            .map(|node| standalone_node(node, size, None))
            .collect(),
        theme_variables: document.theme_variables.clone(),
        stylesheet_variables: document.stylesheet_variables.clone(),
    }
}

fn page_html(head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{head}</head><body><main data-pairdraw-html=\"standalone\" class=\"pairdraw-stage\">{body}</main></body></html>"
    )
}

fn page_with_files(html: String, files: Vec<BundleFile>) -> Bundle {
    let page = BundleFile {
        path: "index.html".to_owned(),
        content: html.into_bytes(),
    };
    Bundle {
        entrypoint: page.path.clone(),
        files: std::iter::once(page).chain(files).collect(),
    }
}

/// A standalone page whose stylesheet and images are files beside it.
fn external_page(body: &str, css: String, options: &Options) -> Bundle {
    let extracted = extract_image_assets(body, &options.asset_base_path);
    let stylesheet = BundleFile {
        path: format!("{}/pairdraw.css", options.asset_base_path),
        content: css.into_bytes(),
    };
    let html = page_html(&stylesheet_link(&stylesheet.path), &extracted.html);
    let files = std::iter::once(stylesheet).chain(extracted.files);
    page_with_files(html, files.collect())
}

/// A font file to ship beside the page (`WebFontFaceAsset`).
#[derive(Clone, Debug)]
pub struct FontFaceAsset {
    pub family: String,
    /// A weight, or the lowest and highest of a variable file: `100 900`.
    pub weight: String,
    pub style: String,
    pub display: Option<String>,
    pub stretch: Option<String>,
    pub unicode_range: Vec<String>,
    pub format: &'static str,
    pub path: String,
    pub content: Vec<u8>,
}

fn json_text(text: &str) -> String {
    let mut quoted = Vec::new();
    js_json::quote(&text.encode_utf16().collect::<Vec<_>>(), &mut quoted);
    String::from_utf16_lossy(&quoted)
}

/// `fontFaceCSS`: the rule for a font file, its path relative to the folder `from`.
fn font_face_css(asset: &FontFaceAsset, from: &str) -> String {
    let path = asset.path.strip_prefix(from);
    let path = path.and_then(|path| path.strip_prefix('/'));
    let url = json_text(&asset_url(path.unwrap_or(&asset.path)));
    let format = json_text(asset.format);
    let mut body = format!(
        "  font-family: {};\n  src: url({url}) format({format});\n  font-weight: {};\n  font-style: {};\n  font-display: {};\n",
        json_text(&asset.family),
        asset.weight,
        asset.style,
        asset.display.as_deref().unwrap_or("swap"),
    );
    if let Some(stretch) = asset.stretch.as_ref().filter(|stretch| !stretch.is_empty()) {
        let _ = writeln!(body, "  font-stretch: {stretch};");
    }
    if !asset.unicode_range.is_empty() {
        let _ = writeln!(body, "  unicode-range: {};", asset.unicode_range.join(","));
    }
    format!("@font-face {{\n{body}}}\n")
}

/// `fontFaceAssets`: the fonts as files beside a standalone page with external assets, declared at
/// the start of its stylesheet. Any other page has no stylesheet file to declare them in.
pub fn add_font_assets(bundle: &mut Bundle, assets: Vec<FontFaceAsset>, asset_base_path: &str) {
    let stylesheet = format!("{asset_base_path}/pairdraw.css");
    let Some(at) = bundle.files.iter().position(|file| file.path == stylesheet) else {
        return;
    };
    let rules = assets
        .iter()
        .map(|asset| font_face_css(asset, asset_base_path));
    let mut css: Vec<u8> = rules.collect::<String>().into_bytes();
    css.append(&mut bundle.files[at].content);
    bundle.files[at].content = css;
    let files = assets.into_iter().map(|asset| BundleFile {
        path: asset.path,
        content: asset.content,
    });
    bundle.files.splice(at + 1..at + 1, files);
}

/// `exportHTMLBundle`: the page and every file it refers to.
pub fn export_html_bundle(document: &Document, options: &Options) -> Result<Bundle, String> {
    if options.html == HtmlMode::Fragment {
        let html = fragment_html(document, options.style);
        if options.assets == AssetMode::External {
            // A fragment has no stylesheet, so only its images become files.
            let extracted = extract_image_assets(&html, &options.asset_base_path);
            return Ok(page_with_files(extracted.html, extracted.files));
        }
        return Ok(Bundle {
            entrypoint: "index.html".to_owned(),
            files: vec![BundleFile {
                path: "index.html".to_owned(),
                content: html.into_bytes(),
            }],
        });
    }

    if options.style == CssStyle::Tailwind {
        return Err("standalone Tailwind needs the compiled stylesheet".to_owned());
    }
    let size = standalone_size(document);
    let mut doc = standalone_document(document, &size);
    let theme_variables = std::mem::take(&mut doc.theme_variables);
    let stage_css = format!(
        ".pairdraw-stage{{position:relative;width:{}px;height:{}px;overflow:hidden;background:transparent}}",
        js_json::number_to_string(size.width),
        js_json::number_to_string(size.height)
    );
    let mut rules = Vec::new();
    let mut next_index = 0;
    let styled = Document {
        children: doc
            .children
            .into_iter()
            .map(|node| extract_inline_styles(node, &mut rules, &mut next_index))
            .collect(),
        theme_variables,
        stylesheet_variables: doc.stylesheet_variables.clone(),
    };
    let body = serialize_html(
        &to_html_document(&styled),
        &HtmlOptions {
            style: Some(HtmlStyle::Inline),
            theme_variables: None,
            indent: false,
        },
    );
    let css = format!(
        "{RESET_CSS}{stage_css}{}{}",
        options.token_css,
        rules.join("")
    );
    if options.assets == AssetMode::External {
        return Ok(external_page(&body, css, options));
    }
    let html = page_html(&style_tag(&css), &body);
    Ok(Bundle {
        entrypoint: "index.html".to_owned(),
        files: vec![BundleFile {
            path: "index.html".to_owned(),
            content: html.into_bytes(),
        }],
    })
}

/// `classNamesFromHTML`: every class of the elements, once each.
fn collect_class_names(nodes: &[html_dom::Node], classes: &mut Vec<String>) {
    for node in nodes {
        let html_dom::Node::Element(element) = node else {
            continue;
        };
        if let Some(class) = element.attrs.iter().find(|attr| attr.name == "class") {
            for name in class.value.split_whitespace() {
                if !classes.iter().any(|kept| kept == name) {
                    classes.push(name.to_owned());
                }
            }
        }
        collect_class_names(&element.children, classes);
    }
}

/// The standalone page's body in Tailwind classes, and the classes it uses in first-met order.
pub fn standalone_tailwind_body(document: &Document) -> (String, Vec<String>) {
    let size = standalone_size(document);
    let doc = standalone_document(document, &size);
    let body = serialize_html(
        &to_html_document(&doc),
        &HtmlOptions {
            style: Some(HtmlStyle::Tailwind),
            theme_variables: None,
            indent: false,
        },
    );
    let mut classes = Vec::new();
    collect_class_names(&html_dom::parse_fragment_nodes(&body), &mut classes);
    (body, classes)
}

/// The standalone stage stylesheet, before a Tailwind compile.
pub fn standalone_tailwind_base(document: &Document) -> String {
    let size = standalone_size(document);
    format!(
        "{RESET_CSS}.pairdraw-stage{{position:relative;width:{}px;height:{}px;overflow:hidden;background:transparent}}",
        js_json::number_to_string(size.width),
        js_json::number_to_string(size.height)
    )
}

/// The page around a standalone Tailwind body and the compiled stylesheet.
pub fn assemble_standalone_tailwind(
    body: &str,
    base_css: &str,
    compiled_css: &str,
    options: &Options,
) -> Bundle {
    let css = format!("{base_css}{compiled_css}");
    if options.assets == AssetMode::External {
        return external_page(body, css, options);
    }
    let html = page_html(&style_tag(&css), body);
    Bundle {
        entrypoint: "index.html".to_owned(),
        files: vec![BundleFile {
            path: "index.html".to_owned(),
            content: html.into_bytes(),
        }],
    }
}

/// js-base64's `isValid`: the base64 or base64url alphabet, whitespace and up to two closing
/// `=` allowed.
fn is_valid_base64(value: &str) -> bool {
    let stripped: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let body = stripped.trim_end_matches('=');
    let plain = body
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/');
    let urlsafe = body
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    plain || urlsafe
}

/// js-base64's `toUint8Array`: base64url mapped to base64, every other character dropped, then
/// every whole group decoded and a 2- or 3-character tail as one or two bytes.
fn base64_bytes(value: &str) -> Vec<u8> {
    fn digit(c: char) -> Option<u8> {
        match c {
            'A'..='Z' => Some(c as u8 - b'A'),
            'a'..='z' => Some(c as u8 - b'a' + 26),
            '0'..='9' => Some(c as u8 - b'0' + 52),
            '+' | '-' => Some(62),
            '/' | '_' => Some(63),
            _ => None,
        }
    }
    let digits: Vec<u8> = value.chars().filter_map(digit).collect();
    let mut out = Vec::with_capacity(digits.len() / 4 * 3);
    let mut at = 0;
    while at + 1 < digits.len() {
        let remaining = digits.len() - at;
        let (a, b) = (digits[at], digits[at + 1]);
        let c = digits.get(at + 2).copied();
        let d = digits.get(at + 3).copied();
        out.push((a << 2) | (b >> 4));
        if remaining > 2
            && let Some(c) = c
        {
            out.push(((b & 0x0f) << 4) | (c >> 2));
            if remaining > 3
                && let Some(d) = d
            {
                out.push(((c & 0x03) << 6) | d);
            }
        }
        at += 4;
    }
    out
}

/// `dataImageParts`: a `data:image/…;base64,` URL's MIME type and payload.
fn data_image_parts(value: &str) -> Option<(String, String)> {
    if !value.starts_with("data:image/") {
        return None;
    }
    let marker = ";base64,";
    let at = value.find(marker)?;
    let base64 = value.get(at + marker.len()..)?;
    // Documents can come from parsed HTML; an invalid payload stays inline.
    if !is_valid_base64(base64) {
        return None;
    }
    let mime = value.get("data:".len()..at)?;
    Some((mime.to_owned(), base64.to_owned()))
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

/// The HTML an image extraction writes, and the files it points at.
pub struct ExtractedImages {
    pub html: String,
    pub files: Vec<BundleFile>,
}

/// Inline images moved into files under `asset_base_path`, the HTML pointing at them.
pub fn extract_image_assets(html: &str, asset_base_path: &str) -> ExtractedImages {
    use std::collections::HashMap;

    let mut roots = html_dom::parse_fragment_nodes(html);
    let mut files: Vec<BundleFile> = Vec::new();
    let mut sources: HashMap<String, String> = HashMap::new();
    fn walk(
        nodes: &mut [html_dom::Node],
        files: &mut Vec<BundleFile>,
        sources: &mut HashMap<String, String>,
        asset_base_path: &str,
    ) {
        for node in nodes {
            let html_dom::Node::Element(element) = node else {
                continue;
            };
            let Some(src) = element.attrs.iter_mut().find(|attr| attr.name == "src") else {
                walk(&mut element.children, files, sources, asset_base_path);
                continue;
            };
            if let Some((mime, base64)) = data_image_parts(&src.value) {
                let source = src.value.clone();
                let path = match sources.get(&source) {
                    Some(path) => path.clone(),
                    None => {
                        let path = format!(
                            "{asset_base_path}/images/image-{}.{}",
                            sources.len() + 1,
                            extension_for_mime(&mime)
                        );
                        files.push(BundleFile {
                            path: path.clone(),
                            content: base64_bytes(&base64),
                        });
                        sources.insert(source, path.clone());
                        path
                    }
                };
                src.value = asset_url(&path);
            }
            walk(&mut element.children, files, sources, asset_base_path);
        }
    }
    walk(&mut roots, &mut files, &mut sources, asset_base_path);
    ExtractedImages {
        html: html_dom::serialize::serialize_nodes(&roots),
        files,
    }
}
