//! `packages/core/src/io/formats/svg/filter.ts`.

use scene_graph::types::Color;

use crate::defs::{RenderColorSpace, format_color};
use crate::node::{AttrVal, SvgChild, SvgNode, svg};

pub fn flood_color(
    color: &Color,
    color_space: RenderColorSpace,
    document_color_space: &str,
) -> String {
    format_color(
        &Color {
            a: 1.0,
            ..color.clone()
        },
        1.0,
        color_space,
        document_color_space,
    )
}

pub struct FilterBuilder {
    pub primitives: Vec<SvgNode>,
    count: usize,
    id: String,
    pub color_space: RenderColorSpace,
    pub document_color_space: String,
}

impl FilterBuilder {
    pub fn new(id: String, color_space: RenderColorSpace, document_color_space: String) -> Self {
        Self {
            primitives: Vec::new(),
            count: 0,
            id,
            color_space,
            document_color_space,
        }
    }

    pub fn result(&mut self, name: &str) -> String {
        self.count += 1;
        format!("{}_{name}{}", self.id, self.count)
    }

    pub fn push(
        &mut self,
        tag: &str,
        attrs: Vec<(&str, Option<AttrVal>)>,
        children: Vec<Option<SvgChild>>,
    ) {
        self.primitives.push(svg(tag, attrs, children));
    }
}
