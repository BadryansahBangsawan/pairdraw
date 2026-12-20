//! `sanitize.ts`: making foreign HTML safe to style in the app's own document.

use std::sync::LazyLock;

use html_dom::{Element, Node};
use regex::Regex;

use crate::dom;
use crate::limits::MAX_WEB_HTML_LENGTH;
use crate::urls::{js_trim, safe_image_source, safe_link_url};

/// Elements that run code, load other documents, or change how the rest is read.
#[expect(dead_code, reason = "the selector is built from the same list")]
const REMOVED_TAGS: [&str; 21] = [
    "script",
    "iframe",
    "frame",
    "frameset",
    "object",
    "embed",
    "applet",
    "portal",
    "base",
    "link",
    "meta",
    "noscript",
    "template",
    "animate",
    "animatemotion",
    "animatetransform",
    "set",
    "foreignobject",
    // MathML and its table-breaking leaves are where re-parsing turns style text into elements.
    "math",
    "mglyph",
    "malignmark",
];

/// `REMOVED_TAGS.join(',')`, the selector the removed elements are found with.
const REMOVED_SELECTOR: &str = "script,iframe,frame,frameset,object,embed,applet,portal,base,link,meta,noscript,template,animate,animatemotion,animatetransform,set,foreignobject,math,mglyph,malignmark";

fn link_attributes(name: &str) -> bool {
    matches!(
        name,
        "href" | "xlink:href" | "action" | "formaction" | "cite"
    )
}

fn image_attributes(name: &str) -> bool {
    matches!(name, "src" | "poster" | "background")
}

/// Attributes dropped outright: inline documents, pings, and alternate image candidates.
fn removed_attributes(name: &str) -> bool {
    matches!(
        name,
        "srcdoc" | "ping" | "srcset" | "http-equiv" | "imagesrcset"
    )
}

static CSS_IMPORT: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)@import[^;]*;?").ok());

/// `text.replaceAll(CSS_IMPORT, '')`, or `text` when the pattern did not compile.
fn without_css_imports(text: &str) -> String {
    match CSS_IMPORT.as_ref() {
        Some(pattern) => pattern.replace_all(text, "").into_owned(),
        None => text.to_owned(),
    }
}

/// Parses of the output a sanitize may take. Serialized HTML can parse into a different tree
/// (mutation XSS), so each pass reads the previous output; HTML that has not settled by the last
/// pass is refused.
const MAX_SANITIZE_PASSES: usize = 4;

/// Sets an attribute to a cleaned value, or removes it; true when that changed it.
fn replace_attribute(element: &mut Element, name: &str, value: &str, url: Option<String>) -> bool {
    match url {
        Some(url) if url == value => false,
        Some(url) => {
            dom::set_attribute(element, name, &url);
            true
        }
        None => {
            dom::remove_attribute(element, name);
            true
        }
    }
}

/// Cleans an element's attributes; true when any was removed or rewritten.
fn clean_attributes(element: &mut Element, base_url: Option<&str>) -> bool {
    let mut changed = false;
    // A copy, since removing attributes changes the live list.
    for (name, value) in dom::attributes(element) {
        let lower = name.to_lowercase();
        if lower.starts_with("on") || removed_attributes(&lower) {
            dom::remove_attribute(element, &name);
            changed = true;
        } else if link_attributes(&lower) {
            changed = replace_attribute(element, &name, &value, safe_link_url(&value, base_url))
                || changed;
        } else if image_attributes(&lower) {
            changed =
                replace_attribute(element, &name, &value, safe_image_source(&value, base_url))
                    || changed;
        }
    }
    changed
}

/// One parse of the HTML, cleaned and serialized, and whether cleaning changed anything.
fn sanitize_pass(html: &str, base_url: Option<&str>) -> (String, bool) {
    let mut document = html_dom::parse_document_nodes(html);
    let removed = dom::remove_matching(&mut document, REMOVED_SELECTOR);
    let mut changed = removed > 0;
    walk_elements(&mut document, &mut |element| {
        changed = clean_attributes(element, base_url) || changed;
    });
    let mut styles: Vec<String> = Vec::new();
    collect_styles(&mut document, false, &mut styles, &mut changed);
    let html = format!("{}{}", styles.join(""), dom::body_inner_html(&document));
    (html, changed)
}

fn walk_elements(nodes: &mut [Node], action: &mut dyn FnMut(&mut Element)) {
    for node in nodes.iter_mut() {
        if let Node::Element(element) = node {
            action(element);
            walk_elements(&mut element.children, action);
        }
    }
}

/// For every `style` element in document order: drops its `@import`s, and keeps the serialized
/// element for the output when it sits outside the body (whose HTML is written separately).
fn collect_styles(nodes: &mut [Node], in_body: bool, styles: &mut Vec<String>, changed: &mut bool) {
    for node in nodes.iter_mut() {
        let Node::Element(element) = node else {
            continue;
        };
        let inside_body = in_body || element.tag == "body";
        if element.tag == "style" {
            let old = dom::text_content(&Node::Element(element.clone()));
            let css = without_css_imports(&old);
            if css != old {
                element.children = vec![Node::Text(css)];
                *changed = true;
            }
            if !inside_body {
                styles.push(html_dom::serialize::serialize_nodes(&[Node::Element(
                    element.clone(),
                )]));
            }
        }
        collect_styles(&mut element.children, inside_body, styles, changed);
    }
}

/// HTML from outside, such as a web page's clipboard fragment, made safe to style in the app's
/// own document: no scripts, event handlers, frames, MathML, or script URLs, and no stylesheets
/// loaded from elsewhere. The parser builds an inert document, so nothing runs while it is
/// cleaned. The result is a fixed point: parsing it again finds nothing to clean and serializes
/// to the same HTML, so a later parse cannot grow elements the cleaning never saw. Returns an
/// empty string for HTML above `MAX_WEB_HTML_LENGTH` or HTML that never settles.
pub fn sanitize_web_html(html: &str, base_url: Option<&str>) -> String {
    if html.encode_utf16().count() > MAX_WEB_HTML_LENGTH {
        return String::new();
    }
    let mut current = html.to_owned();
    for _pass in 0..MAX_SANITIZE_PASSES {
        let (next, changed) = sanitize_pass(&current, base_url);
        if !changed && next == current {
            return current;
        }
        current = next;
    }
    String::new()
}

/// Whether HTML draws anything: text other than whitespace, or an image.
pub fn has_web_content(html: &str) -> bool {
    let document = html_dom::parse_document_nodes(html);
    let Some(body) = dom::body(&document) else {
        return false;
    };
    let text = dom::text_content(&Node::Element(body.clone()));
    !js_trim(&text).is_empty()
        || !dom::query_selector_all(&body.children, "img, svg, picture, video, canvas").is_empty()
}
