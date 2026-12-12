//! `dist/common/foreign-content.js`: SVG/MathML adjustments and integration points.

use super::html::{attrs, get_tag_id, ns};
use super::html_data::TagId;
use super::token::{Attr, Token};

const MIME_TEXT_HTML: &str = "text/html";
const MIME_APPLICATION_XML: &str = "application/xhtml+xml";
const DEFINITION_URL_ATTR: &str = "definitionurl";
const ADJUSTED_DEFINITION_URL_ATTR: &str = "definitionURL";

/// `SVG_ATTRS_ADJUSTMENT_MAP` (`foreign-content.js:13-63`): lower-case name → adjusted name.
const SVG_ATTRS_ADJUSTMENT_MAP: &[(&str, &str)] = &[
    ("attributename", "attributeName"),
    ("attributetype", "attributeType"),
    ("basefrequency", "baseFrequency"),
    ("baseprofile", "baseProfile"),
    ("calcmode", "calcMode"),
    ("clippathunits", "clipPathUnits"),
    ("diffuseconstant", "diffuseConstant"),
    ("edgemode", "edgeMode"),
    ("filterunits", "filterUnits"),
    ("glyphref", "glyphRef"),
    ("gradienttransform", "gradientTransform"),
    ("gradientunits", "gradientUnits"),
    ("kernelmatrix", "kernelMatrix"),
    ("kernelunitlength", "kernelUnitLength"),
    ("keypoints", "keyPoints"),
    ("keysplines", "keySplines"),
    ("keytimes", "keyTimes"),
    ("lengthadjust", "lengthAdjust"),
    ("limitingconeangle", "limitingConeAngle"),
    ("markerheight", "markerHeight"),
    ("markerunits", "markerUnits"),
    ("markerwidth", "markerWidth"),
    ("maskcontentunits", "maskContentUnits"),
    ("maskunits", "maskUnits"),
    ("numoctaves", "numOctaves"),
    ("pathlength", "pathLength"),
    ("patterncontentunits", "patternContentUnits"),
    ("patterntransform", "patternTransform"),
    ("patternunits", "patternUnits"),
    ("pointsatx", "pointsAtX"),
    ("pointsaty", "pointsAtY"),
    ("pointsatz", "pointsAtZ"),
    ("preservealpha", "preserveAlpha"),
    ("preserveaspectratio", "preserveAspectRatio"),
    ("primitiveunits", "primitiveUnits"),
    ("refx", "refX"),
    ("refy", "refY"),
    ("repeatcount", "repeatCount"),
    ("repeatdur", "repeatDur"),
    ("requiredextensions", "requiredExtensions"),
    ("requiredfeatures", "requiredFeatures"),
    ("specularconstant", "specularConstant"),
    ("specularexponent", "specularExponent"),
    ("spreadmethod", "spreadMethod"),
    ("startoffset", "startOffset"),
    ("stddeviation", "stdDeviation"),
    ("stitchtiles", "stitchTiles"),
    ("surfacescale", "surfaceScale"),
    ("systemlanguage", "systemLanguage"),
    ("tablevalues", "tableValues"),
    ("targetx", "targetX"),
    ("targety", "targetY"),
    ("textlength", "textLength"),
    ("viewbox", "viewBox"),
    ("viewtarget", "viewTarget"),
    ("xchannelselector", "xChannelSelector"),
    ("ychannelselector", "yChannelSelector"),
    ("zoomandpan", "zoomAndPan"),
];

/// `XML_ATTRS_ADJUSTMENT_MAP` (`foreign-content.js:64-76`).
const XML_ATTRS_ADJUSTMENT_MAP: &[(&str, &str, &str, &str)] = &[
    ("xlink:actuate", "xlink", "actuate", ns::XLINK),
    ("xlink:arcrole", "xlink", "arcrole", ns::XLINK),
    ("xlink:href", "xlink", "href", ns::XLINK),
    ("xlink:role", "xlink", "role", ns::XLINK),
    ("xlink:show", "xlink", "show", ns::XLINK),
    ("xlink:title", "xlink", "title", ns::XLINK),
    ("xlink:type", "xlink", "type", ns::XLINK),
    ("xml:lang", "xml", "lang", ns::XML),
    ("xml:space", "xml", "space", ns::XML),
    ("xmlns", "", "xmlns", ns::XMLNS),
    ("xmlns:xlink", "xmlns", "xlink", ns::XMLNS),
];

/// `SVG_TAG_NAMES_ADJUSTMENT_MAP` (`foreign-content.js:78-113`).
pub const SVG_TAG_NAMES_ADJUSTMENT_MAP: &[(&str, &str)] = &[
    ("altglyph", "altGlyph"),
    ("altglyphdef", "altGlyphDef"),
    ("altglyphitem", "altGlyphItem"),
    ("animatecolor", "animateColor"),
    ("animatemotion", "animateMotion"),
    ("animatetransform", "animateTransform"),
    ("clippath", "clipPath"),
    ("feblend", "feBlend"),
    ("fecolormatrix", "feColorMatrix"),
    ("fecomponenttransfer", "feComponentTransfer"),
    ("fecomposite", "feComposite"),
    ("feconvolvematrix", "feConvolveMatrix"),
    ("fediffuselighting", "feDiffuseLighting"),
    ("fedisplacementmap", "feDisplacementMap"),
    ("fedistantlight", "feDistantLight"),
    ("feflood", "feFlood"),
    ("fefunca", "feFuncA"),
    ("fefuncb", "feFuncB"),
    ("fefuncg", "feFuncG"),
    ("fefuncr", "feFuncR"),
    ("fegaussianblur", "feGaussianBlur"),
    ("feimage", "feImage"),
    ("femerge", "feMerge"),
    ("femergenode", "feMergeNode"),
    ("femorphology", "feMorphology"),
    ("feoffset", "feOffset"),
    ("fepointlight", "fePointLight"),
    ("fespecularlighting", "feSpecularLighting"),
    ("fespotlight", "feSpotLight"),
    ("fetile", "feTile"),
    ("feturbulence", "feTurbulence"),
    ("foreignobject", "foreignObject"),
    ("glyphref", "glyphRef"),
    ("lineargradient", "linearGradient"),
    ("radialgradient", "radialGradient"),
    ("textpath", "textPath"),
];

/// `EXITS_FOREIGN_CONTENT` (`foreign-content.js:115-166`).
const EXITS_FOREIGN_CONTENT: &[TagId] = &[
    TagId::B,
    TagId::Big,
    TagId::Blockquote,
    TagId::Body,
    TagId::Br,
    TagId::Center,
    TagId::Code,
    TagId::Dd,
    TagId::Div,
    TagId::Dl,
    TagId::Dt,
    TagId::Em,
    TagId::Embed,
    TagId::H1,
    TagId::H2,
    TagId::H3,
    TagId::H4,
    TagId::H5,
    TagId::H6,
    TagId::Head,
    TagId::Hr,
    TagId::I,
    TagId::Img,
    TagId::Li,
    TagId::Listing,
    TagId::Menu,
    TagId::Meta,
    TagId::Nobr,
    TagId::Ol,
    TagId::P,
    TagId::Pre,
    TagId::Ruby,
    TagId::S,
    TagId::Small,
    TagId::Span,
    TagId::Strong,
    TagId::Strike,
    TagId::Sub,
    TagId::Sup,
    TagId::Table,
    TagId::Tt,
    TagId::U,
    TagId::Ul,
    TagId::Var,
];

/// `causesExit` (`foreign-content.js:168-173`).
pub fn causes_exit(start_tag_token: &Token) -> bool {
    let tag_id = start_tag_token.tag_id;
    let is_font_with_attrs = tag_id == TagId::Font
        && start_tag_token.attrs.iter().any(|attr| {
            attr.name == attrs::COLOR || attr.name == attrs::SIZE || attr.name == attrs::FACE
        });
    is_font_with_attrs || EXITS_FOREIGN_CONTENT.contains(&tag_id)
}

/// `adjustTokenMathMLAttrs` (`foreign-content.js:175-182`).
pub fn adjust_token_mathml_attrs(token: &mut Token) {
    for attr in &mut token.attrs {
        if attr.name == DEFINITION_URL_ATTR {
            attr.name = ADJUSTED_DEFINITION_URL_ATTR.to_owned();
            break;
        }
    }
}

/// `adjustTokenSVGAttrs` (`foreign-content.js:183-191`).
pub fn adjust_token_svg_attrs(token: &mut Token) {
    for attr in &mut token.attrs {
        if let Some((_, adjusted)) = SVG_ATTRS_ADJUSTMENT_MAP
            .iter()
            .find(|(name, _)| *name == attr.name)
        {
            attr.name = (*adjusted).to_owned();
        }
    }
}

/// `adjustTokenXMLAttrs` (`foreign-content.js:192-203`).
pub fn adjust_token_xml_attrs(token: &mut Token) {
    for attr in &mut token.attrs {
        if let Some((_, prefix, name, namespace)) = XML_ATTRS_ADJUSTMENT_MAP
            .iter()
            .find(|(key, ..)| *key == attr.name)
        {
            attr.prefix = Some((*prefix).to_owned());
            attr.name = (*name).to_owned();
            attr.namespace = Some((*namespace).to_owned());
        }
    }
}

/// `adjustTokenSVGTagName` (`foreign-content.js:204-211`).
pub fn adjust_token_svg_tag_name(token: &mut Token) {
    if let Some((_, adjusted)) = SVG_TAG_NAMES_ADJUSTMENT_MAP
        .iter()
        .find(|(name, _)| *name == token.tag_name)
    {
        token.tag_name = (*adjusted).to_owned();
        token.tag_id = get_tag_id(&token.tag_name);
    }
}

fn is_mathml_text_integration_point(tag_id: TagId, namespace: &str) -> bool {
    namespace == ns::MATHML
        && matches!(
            tag_id,
            TagId::Mi | TagId::Mo | TagId::Mn | TagId::Ms | TagId::Mtext
        )
}

fn is_html_integration_point(tag_id: TagId, namespace: &str, attrs: &[Attr]) -> bool {
    if namespace == ns::MATHML && tag_id == TagId::AnnotationXml {
        for attr in attrs {
            if attr.name == attrs::ENCODING {
                let value = attr.value.to_lowercase();
                return value == MIME_TEXT_HTML || value == MIME_APPLICATION_XML;
            }
        }
    }
    namespace == ns::SVG && matches!(tag_id, TagId::ForeignObject | TagId::Desc | TagId::Title)
}

/// `isIntegrationPoint` (`foreign-content.js:213-228`). `foreign_ns` is `Some(ns)` where parse5
/// passes the current node's namespace, `None` for the tokenizer's `!foreignNS` first case.
pub fn is_integration_point(
    tag_id: TagId,
    namespace: &str,
    attrs: &[Attr],
    foreign_ns: Option<&str>,
) -> bool {
    ((foreign_ns.is_none() || foreign_ns == Some(ns::HTML))
        && is_html_integration_point(tag_id, namespace, attrs))
        || ((foreign_ns.is_none() || foreign_ns == Some(ns::MATHML))
            && is_mathml_text_integration_point(tag_id, namespace))
}
