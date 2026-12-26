//! `drawioRoot` (`packages/drawio/src/embedded.ts:87`): the diagram a `.drawio`/`.dio` file, a
//! draw.io PNG, or a draw.io SVG export holds, as its parsed root. Used by `drawio-root-rs` and by
//! the E9 driver's draw.io read.

#![forbid(unsafe_code)]

use serde_json::{Value, json};
use xmldom::{Document, NodeId, NodeKind};

const PNG_SIGNATURE_TAIL: &[u8; 7] = b"PNG\r\n\x1a\n";
const PNG_SIGNATURE_LEN: usize = 8;
const DRAWIO_KEYWORD: &[u8] = b"mxfile";

fn is_png(bytes: &[u8]) -> bool {
    if bytes.get(1..8) != Some(PNG_SIGNATURE_TAIL.as_slice()) {
        return false;
    }
    match bytes.get(12..16) {
        Some(b"IHDR") => bytes.len() >= 24,
        Some(b"CgBI") => bytes.get(28..32) == Some(b"IHDR".as_slice()) && bytes.len() >= 40,
        _ => false,
    }
}

/// `new TextDecoder('latin1')`, which is windows-1252: the bytes 0x80 to 0x9F are these characters.
const WINDOWS_1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

fn latin1_decode(bytes: &[u8]) -> String {
    let decode = |&b: &u8| match b {
        0x80..=0x9F => WINDOWS_1252[usize::from(b - 0x80)],
        _ => char::from(b),
    };
    bytes.iter().map(decode).collect()
}

fn utf8_decode(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text.into_owned(),
    }
}

fn field_end(data: &[u8], from: usize) -> Option<usize> {
    data.get(from..)?
        .iter()
        .position(|&b| b == 0)
        .map(|i| from + i)
}

fn chunk_diagram(chunk_type: &str, data: &[u8], budget: &mut Value) -> Result<Option<String>, ()> {
    let Some(keyword_end) = field_end(data, 0) else {
        return Ok(None);
    };
    if &data[..keyword_end] != DRAWIO_KEYWORD {
        return Ok(None);
    }
    if chunk_type == "tEXt" {
        return Ok(Some(crate::percent_decoded(&latin1_decode(
            &data[keyword_end + 1..],
        ))));
    }
    if chunk_type == "zTXt" {
        let compressed = data.get(keyword_end + 4..).unwrap_or(&[]);
        let inflated = crate::bounded_inflate(compressed, budget).ok_or(())?;
        return Ok(Some(crate::percent_decoded(&latin1_decode(&inflated))));
    }
    let compressed = data.get(keyword_end + 1).copied() == Some(1);
    let language_end = field_end(data, keyword_end + 3);
    let Some(translated_end) = language_end.and_then(|le| field_end(data, le + 1)) else {
        return Ok(None);
    };
    let text = data.get(translated_end + 1..).unwrap_or(&[]);
    let decoded = if compressed {
        let inflated = crate::bounded_inflate(text.get(2..).unwrap_or(&[]), budget).ok_or(())?;
        utf8_decode(&inflated)
    } else {
        utf8_decode(text)
    };
    Ok(Some(crate::percent_decoded(&decoded)))
}

fn diagram_in_png(bytes: &[u8], budget: &mut Value) -> Result<Option<String>, String> {
    let mut offset = PNG_SIGNATURE_LEN;
    while offset + 8 <= bytes.len() {
        let length = u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize;
        let chunk_type = latin1_decode(&bytes[offset + 4..offset + 8]);
        let start = offset + 8;
        if chunk_type == "IEND" {
            return Ok(None);
        }
        if start.saturating_add(length) > bytes.len() {
            return Err("Could not read the draw.io diagram in this image: it is cut short".into());
        }
        if matches!(chunk_type.as_str(), "tEXt" | "zTXt" | "iTXt") {
            let diagram = chunk_diagram(&chunk_type, &bytes[start..start + length], budget)
                .map_err(|()| "Could not read the draw.io diagram in this image".to_owned())?;
            if let Some(text) = diagram.filter(|s| !s.is_empty()) {
                return Ok(Some(text));
            }
        }
        offset = start + length + 4;
    }
    Ok(None)
}

fn svg_content(content: &str) -> String {
    let text =
        if content.starts_with('<') || content.starts_with('%') || !crate::is_valid_base64(content)
        {
            content.to_owned()
        } else {
            crate::to_uint8_array(content)
                .map(|b| utf8_decode(&b))
                .unwrap_or_default()
        };
    if text.starts_with('%') {
        crate::percent_decoded(&text)
    } else {
        text
    }
}

fn drawio_root_doc(bytes: &[u8], budget: &mut Value) -> Result<Option<(Document, NodeId)>, String> {
    let source = if is_png(bytes) {
        diagram_in_png(bytes, budget)?
    } else {
        Some(utf8_decode(bytes))
    };
    let Some(source) = source else {
        return Ok(None);
    };
    let Ok(doc) = xmldom::parse_from_string(&source) else {
        return Ok(None);
    };
    let Some(root_id) = doc.document_element() else {
        return Ok(None);
    };
    let is_svg = doc.element(root_id).is_some_and(|e| e.local_name == "svg");
    if !is_svg {
        return Ok(Some((doc, root_id)));
    }
    let Some(content) = doc
        .element(root_id)
        .and_then(|e| e.get_attribute("content"))
        .filter(|c| !c.is_empty())
    else {
        return Ok(None);
    };
    let content_str = String::from_utf16_lossy(content);
    let inner = svg_content(&content_str);
    let Ok(inner_doc) = xmldom::parse_from_string(&inner) else {
        return Ok(None);
    };
    let Some(inner_root) = inner_doc.document_element() else {
        return Ok(None);
    };
    Ok(Some((inner_doc, inner_root)))
}

fn encode_xml_attr(units: &[u16], out: &mut String) {
    let text = String::from_utf16_lossy(units);
    for ch in text.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(ch),
        }
    }
}

fn encode_xml_text(units: &[u16], out: &mut String) {
    let text = String::from_utf16_lossy(units);
    for ch in text.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            _ => out.push(ch),
        }
    }
}

fn need_namespace_define(
    prefix: &str,
    uri: Option<&[u16]>,
    visible: &[(String, Vec<u16>)],
) -> bool {
    let Some(uri) = uri.filter(|u| !u.is_empty()) else {
        return false;
    };
    if (prefix == "xml" && uri.iter().copied().eq(xmldom::NAMESPACE_XML.encode_utf16()))
        || uri
            .iter()
            .copied()
            .eq(xmldom::NAMESPACE_XMLNS.encode_utf16())
    {
        return false;
    }
    for (p, ns) in visible.iter().rev() {
        if p == prefix {
            return ns.as_slice() != uri;
        }
    }
    true
}

fn serialize_node(doc: &Document, id: NodeId, visible: &[(String, Vec<u16>)], out: &mut String) {
    let Some(node) = doc.node(id) else {
        return;
    };
    match &node.kind {
        NodeKind::Element(el) => {
            let mut prefixed = el.tag_name.clone();
            if el.prefix.is_none()
                && let Some(ns) = el.namespace.as_deref()
            {
                let mut default_ns: Option<&[u16]> = el
                    .attributes
                    .iter()
                    .find(|a| a.name == "xmlns")
                    .map(|a| a.value.as_slice());
                if default_ns.is_none() {
                    default_ns = visible
                        .iter()
                        .rev()
                        .find(|(p, u)| p.is_empty() && u.as_slice() == ns)
                        .map(|(_, u)| u.as_slice());
                }
                if default_ns != Some(ns)
                    && let Some((p, _)) = visible.iter().rev().find(|(_, u)| u.as_slice() == ns)
                    && !p.is_empty()
                {
                    prefixed = format!("{p}:{prefixed}");
                }
            }

            out.push('<');
            out.push_str(&prefixed);

            let mut child_ns = visible.to_vec();
            for attr in &el.attributes {
                if let Some(local) = attr.name.strip_prefix("xmlns:") {
                    child_ns.push((local.to_owned(), attr.value.clone()));
                } else if attr.name == "xmlns" {
                    child_ns.push((String::new(), attr.value.clone()));
                }
            }
            for attr in &el.attributes {
                let attr_prefix = attr.name.split_once(':').map(|(p, _)| p).unwrap_or("");
                if need_namespace_define(attr_prefix, attr.namespace.as_deref(), &child_ns)
                    && let Some(uri) = attr.namespace.as_deref()
                {
                    let ns_name = if attr_prefix.is_empty() {
                        "xmlns".to_owned()
                    } else {
                        format!("xmlns:{attr_prefix}")
                    };
                    out.push(' ');
                    out.push_str(&ns_name);
                    out.push_str("=\"");
                    encode_xml_attr(uri, out);
                    out.push('"');
                    child_ns.push((attr_prefix.to_owned(), uri.to_vec()));
                }
                out.push(' ');
                out.push_str(&attr.name);
                out.push_str("=\"");
                encode_xml_attr(&attr.value, out);
                out.push('"');
            }
            let node_prefix = el.prefix.as_deref().unwrap_or("");
            if el.tag_name == prefixed
                && need_namespace_define(node_prefix, el.namespace.as_deref(), &child_ns)
                && let Some(uri) = el.namespace.as_deref()
            {
                let ns_name = if node_prefix.is_empty() {
                    "xmlns".to_owned()
                } else {
                    format!("xmlns:{node_prefix}")
                };
                out.push(' ');
                out.push_str(&ns_name);
                out.push_str("=\"");
                encode_xml_attr(uri, out);
                out.push('"');
                child_ns.push((node_prefix.to_owned(), uri.to_vec()));
            }

            if node.children.is_empty() {
                out.push_str("/>");
            } else {
                out.push('>');
                for &child in &node.children {
                    serialize_node(doc, child, &child_ns, out);
                }
                out.push_str("</");
                out.push_str(&prefixed);
                out.push('>');
            }
        }
        NodeKind::Text(u) => encode_xml_text(u, out),
        NodeKind::CData(u) => {
            out.push_str("<![CDATA[");
            out.push_str(&String::from_utf16_lossy(u).replace("]]>", "]]]]><![CDATA[>"));
            out.push_str("]]>");
        }
        NodeKind::Comment(u) => {
            out.push_str("<!--");
            out.push_str(&String::from_utf16_lossy(u));
            out.push_str("-->");
        }
        NodeKind::ProcessingInstruction(target) => {
            out.push_str("<?");
            out.push_str(target);
            out.push_str(" ?>");
        }
        NodeKind::Document => {
            for &child in &node.children {
                serialize_node(doc, child, visible, out);
            }
        }
        NodeKind::DocumentType(_) => {}
    }
}

fn serialize_element(doc: &Document, id: NodeId) -> String {
    let mut out = String::new();
    serialize_node(doc, id, &[], &mut out);
    out
}

fn extract_bytes(value: &Value) -> Result<Vec<u8>, String> {
    let Some(arr) = value
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get("$bytes").or_else(|| o.get("$buffer")))
        .and_then(Value::as_array)
    else {
        return Err(
            "TypeError: The \"list\" argument must be an instance of SharedArrayBuffer, ArrayBuffer or ArrayBufferView."
                .into(),
        );
    };
    Ok(arr.iter().map(|b| b.as_u64().unwrap_or(0) as u8).collect())
}

/// The draw.io file in `bytes` (`readDrawIOBytes`, `packages/drawio/src/index.ts:26`): a
/// `.drawio` or `.dio` file, or the diagram a draw.io PNG or SVG export embeds. Null when the
/// bytes hold no draw.io diagram.
pub fn read_draw_io_bytes(bytes: &[u8]) -> Result<Value, String> {
    let mut budget = json!({ "remaining": 32.0 * 1024.0 * 1024.0 });
    let Some((doc, root_id)) = drawio_root_doc(bytes, &mut budget)? else {
        return Ok(Value::Null);
    };
    Ok(crate::read_root_doc(&doc, root_id, &mut budget).unwrap_or(Value::Null))
}

/// Port of `readDrawIORootFromBytes` (`root.ts:25`).
pub fn read_draw_io_root_from_bytes(bytes: Value, budget: &mut Value) -> Result<Value, String> {
    let raw = extract_bytes(&bytes)?;
    let Some((doc, root_id)) = drawio_root_doc(&raw, budget)? else {
        return Ok(json!({ "xml": null, "file": null }));
    };
    let xml = serialize_element(&doc, root_id);
    let file = crate::read_root_doc(&doc, root_id, budget).unwrap_or(Value::Null);
    Ok(json!({ "xml": xml, "file": file }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_drawio_xml_and_serializes_root() {
        let xml = r#"<mxfile host="drawio"><diagram id="p1" name="Page 1"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel></diagram></mxfile>"#;
        let bytes = json!({ "$bytes": xml.as_bytes() });
        let mut budget = json!({ "remaining": 33_554_432 });
        let out = read_draw_io_root_from_bytes(bytes, &mut budget).unwrap_or_default();
        assert_eq!(out["xml"], json!(xml));
        assert_eq!(out["file"]["pages"][0]["id"], json!("p1"));
    }

    #[test]
    fn reads_svg_embedded_content_and_rejects_cut_png() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" content="&lt;mxfile&gt;&lt;diagram id=&quot;s&quot; name=&quot;S&quot;&gt;&lt;mxGraphModel&gt;&lt;root&gt;&lt;mxCell id=&quot;0&quot;/&gt;&lt;/root&gt;&lt;/mxGraphModel&gt;&lt;/diagram&gt;&lt;/mxfile&gt;"/>"#;
        let mut budget = json!({ "remaining": 100_000 });
        let out = read_draw_io_root_from_bytes(json!({ "$bytes": svg.as_bytes() }), &mut budget)
            .unwrap_or_default();
        assert_eq!(out["file"]["pages"][0]["id"], json!("s"));

        let cut_png = json!({
            "$bytes": [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 20, 0x74, 0x45, 0x58, 0x74]
        });
        assert!(
            read_draw_io_root_from_bytes(cut_png, &mut budget)
                .is_err_and(|e| e.contains("cut short"))
        );
    }

    #[test]
    fn reads_raw_png_text_as_windows_1252() {
        let text = b"mxfile\0<mxfile><diagram name=\"\x93a\x94 \x80 \xe9\"><mxGraphModel><root><mxCell id=\"0\"/></root></mxGraphModel></diagram></mxfile>";
        let mut png =
            b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\0\0\0\0".to_vec();
        png.extend((text.len() as u32).to_be_bytes());
        png.extend(b"tEXt");
        png.extend(text);
        png.extend([0; 4]);
        let file = read_draw_io_bytes(&png).unwrap_or_default();
        assert_eq!(
            file["pages"][0]["name"],
            json!("\u{201c}a\u{201d} \u{20ac} \u{e9}")
        );
    }
}
