//! `figma`'s own members (`figma-api/index.ts`, `FigmaAPI`).

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::value::{self, V, obj, s};
use super::{error, type_error, unported};
use crate::{Editor, R};

/// A solid paint of `newLayerDefaults` (`editor/shapes/defaults.ts`), as a plain object.
fn solid(r: f64, g: f64, b: f64, opacity: f64) -> V {
    obj(vec![
        ("type", s("SOLID")),
        (
            "color",
            obj(vec![
                ("r", V::Num(r)),
                ("g", V::Num(g)),
                ("b", V::Num(b)),
                ("a", V::Num(1.0)),
            ]),
        ),
        ("opacity", V::Num(opacity)),
        ("visible", V::Bool(true)),
    ])
}

fn stroke(paint: V, weight: f64, align: &str) -> V {
    let V::Obj(mut fields) = paint else {
        return paint;
    };
    fields.push((value::units("weight"), V::Num(weight)));
    fields.push((value::units("align"), s(align)));
    V::Obj(fields)
}

/// `newLayerDefaults(type, theme)` plus `_createNode`'s plugin API sizes, for the types this
/// slice creates; `None` for the others. `section` is the theme's section grey.
pub(super) fn create_defaults(kind: &str, section: f64) -> Option<V> {
    let grey = 217.0 / 255.0;
    let mut fields = match kind {
        "FRAME" => vec![
            ("fills", V::Arr(vec![solid(1.0, 1.0, 1.0, 1.0)])),
            ("clipsContent", V::Bool(true)),
        ],
        "RECTANGLE" | "ELLIPSE" | "STAR" => {
            vec![("fills", V::Arr(vec![solid(grey, grey, grey, 1.0)]))]
        }
        "POLYGON" => vec![
            ("fills", V::Arr(vec![solid(grey, grey, grey, 1.0)])),
            ("pointCount", V::Num(3.0)),
        ],
        "LINE" | "VECTOR" => vec![
            ("fills", V::Arr(Vec::new())),
            (
                "strokes",
                V::Arr(vec![stroke(solid(0.0, 0.0, 0.0, 1.0), 1.0, "CENTER")]),
            ),
        ],
        "SECTION" => vec![
            ("fills", V::Arr(vec![solid(section, section, section, 1.0)])),
            (
                "strokes",
                V::Arr(vec![stroke(solid(1.0, 1.0, 1.0, 0.1), 1.0, "INSIDE")]),
            ),
            ("cornerRadius", V::Num(2.0)),
        ],
        "COMPONENT" => vec![("fills", V::Arr(vec![solid(1.0, 1.0, 1.0, 1.0)]))],
        "SLICE" => Vec::new(),
        _ => return None,
    };
    match kind {
        "LINE" => fields.push(("height", V::Num(0.0))),
        "SECTION" => {
            fields.push(("width", V::Num(496.0)));
            fields.push(("height", V::Num(496.0)));
        }
        "FRAME" | "COMPONENT" => fields.push(("primaryAxisSizing", s("HUG"))),
        _ => {}
    }
    Some(obj(fields))
}

/// `strictly equal` for the viewport's change check.
fn strict_eq(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Undef, V::Undef) | (V::Null, V::Null) => true,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Num(x), V::Num(y)) => x == y,
        (V::Str(x), V::Str(y)) => x == y,
        (V::Mixed, V::Mixed) => true,
        _ => false,
    }
}

/// `value[member]`: `TypeError` on `undefined` and `null`.
fn read_member(value: &V, member: &str) -> R<V> {
    match value {
        V::Undef | V::Null => Err(type_error(format!(
            "Cannot read properties of {} (reading '{member}')",
            if matches!(value, V::Null) {
                "null"
            } else {
                "undefined"
            }
        ))),
        other => Ok(other.get(member)),
    }
}

impl Editor {
    pub(super) fn api_get(&mut self, g: &mut Graph, prop: &str) -> R<V> {
        match prop {
            "root" => {
                let root = g.root_id().clone();
                self.wrap_node(g, &root)
            }
            "currentPage" => {
                let page = self.api()?.current_page.clone();
                let proxy = self.wrap_node(g, &page)?;
                self.api()?.page_proxies.insert(page);
                Ok(proxy)
            }
            "currentPageId" => Ok(V::Str(self.api()?.current_page.0.clone())),
            "mixed" => Ok(self.api()?.mixed.clone()),
            "theme" => Ok(self.api()?.theme.clone()),
            "viewport" => {
                let (x, y, zoom) = self.api()?.viewport.clone();
                Ok(obj(vec![
                    ("center", obj(vec![("x", x), ("y", y)])),
                    ("zoom", zoom),
                    ("scrollAndZoomIntoView", V::Func),
                ]))
            }
            _ => Err(unported(prop)),
        }
    }

    pub(super) fn api_set(&mut self, g: &mut Graph, prop: &str, value: V) -> R<()> {
        let _ = g;
        match prop {
            "root" | "currentPageId" => Err(type_error(format!(
                "Cannot set property {prop} of #<FigmaAPI> which has only a getter"
            ))),
            "currentPage" => {
                let V::Node(page) = value else {
                    return Err(unported("currentPage"));
                };
                let api = self.api()?;
                api.page_switch += 1;
                if page == api.current_page {
                    return Ok(());
                }
                api.current_page = page.clone();
                api.log.push(V::Arr(vec![s("page"), V::Str(page.0)]));
                Ok(())
            }
            "mixed" => {
                self.api()?.mixed = value;
                Ok(())
            }
            "theme" => {
                self.api()?.theme = value;
                Ok(())
            }
            "viewport" => {
                let center = read_member(&value, "center")?;
                let x = read_member(&center, "x")?;
                let center = read_member(&value, "center")?;
                let y = read_member(&center, "y")?;
                let zoom = read_member(&value, "zoom")?;
                let api = self.api()?;
                let (cx, cy, cz) = &api.viewport;
                let same = strict_eq(cx, &x) && strict_eq(cy, &y) && strict_eq(cz, &zoom);
                api.viewport = (x.clone(), y.clone(), zoom.clone());
                if !same {
                    api.log.push(V::Arr(vec![
                        s("viewport"),
                        obj(vec![
                            ("center", obj(vec![("x", x), ("y", y)])),
                            ("zoom", zoom),
                        ]),
                    ]));
                }
                Ok(())
            }
            _ => Err(unported(prop)),
        }
    }

    pub(super) fn api_call(&mut self, g: &mut Graph, method: &str, args: &[V]) -> R<V> {
        match method {
            "loadFontAsync" => {
                // `loadFigmaFont({ family, style })` (`figma-api/fonts/load.ts`): loads the
                // bundled or host faces into this editor's font manager.
                let input = args.first().cloned().unwrap_or(V::Undef);
                let family = input.get("family").js_string();
                let style = match input.get("style") {
                    V::Undef => None,
                    V::Str(units) => Some(String::from_utf16_lossy(&units)),
                    other => {
                        return Err(super::error(format!(
                            "The font \"{family} {}\" could not be loaded",
                            other.js_string()
                        )));
                    }
                };
                let loaded = self
                    .e10
                    .font_manager
                    .borrow_mut()
                    .load_figma_font(&family, style.as_deref());
                loaded.map_err(super::error)?;
                let snapshot = self.e10.font_manager.borrow().clone();
                super::sync_e8_font_state(&snapshot);
                Ok(V::Undef)
            }
            "getNodeById" => {
                let Some(id) = args.first().and_then(V::as_str) else {
                    return Ok(V::Null);
                };
                self.flush_pending_layout(g)?;
                if g.node(&id).is_none() {
                    return Ok(V::Null);
                }
                self.wrap_node(g, &id)
            }
            "createFrame" | "createSlice" | "createRectangle" | "createEllipse" | "createLine"
            | "createPolygon" | "createStar" | "createVector" | "createSection"
            | "createComponent" => {
                let kind = method.trim_start_matches("create").to_uppercase();
                let theme = self.api()?.theme.clone();
                // `SECTION_DEFAULT_FILLS[theme]` reads a property key, so `['dark']` finds the
                // dark fill; a key the table has no entry for makes `copyFill` throw reading its
                // color (defaults.ts). An undefined theme takes the default parameter, light.
                let section = match theme {
                    V::Undef => 1.0,
                    other => match other.js_string().as_str() {
                        "light" => 1.0,
                        "dark" => f64::from(0x44) / 255.0,
                        _ if kind == "SECTION" => {
                            return Err(type_error(
                                "Cannot read properties of undefined (reading 'color')",
                            ));
                        }
                        _ => 1.0,
                    },
                };
                let Some(defaults) = create_defaults(&kind, section) else {
                    return Err(unported(method));
                };
                let page = self.api()?.current_page.clone();
                let id = g.create_node(&kind, &page, &value::to_patch(&defaults)?)?;
                self.stage_wrap(JsString(id.0))
            }
            "createConnector" => {
                // `createConnector(graph, page, ...)` (index.ts): free from the page origin to 200
                // px right of it, no start cap, an arrow at the end.
                let free = |x: f64| scene_graph::types::ConnectorEndpoint {
                    magnet: scene_graph::types::ConnectorMagnet::None,
                    node_id: None,
                    position: scene_graph::types::Vector { x, y: 0.0 },
                };
                let page = self.api()?.current_page.clone();
                let id = g.create_connector(
                    &page,
                    free(0.0),
                    free(200.0),
                    None,
                    Some(scene_graph::types::StrokeCap::None),
                    Some(scene_graph::types::StrokeCap::ArrowLines),
                    None,
                    scene_graph::types::NodePatch::default(),
                )?;
                self.wrap_node(g, &id)
            }
            "createShapeWithText" => {
                // `newShapeWithText(api)` (shape-with-text.ts:33): the shape tool's new layer
                // defaults as an ellipse, on the current page.
                let defaults = crate::e5::shape_text::new_shape_fields().replace(
                    r#""shapeWithTextType":"SQUARE""#,
                    r#""shapeWithTextType":"ELLIPSE""#,
                );
                let props = scene_graph::types::decode_node_patch(&defaults)?;
                let page = self.api()?.current_page.clone();
                let id = g.create_shape_with_text(
                    &page,
                    &props,
                    &scene_graph::types::NodePatch::default(),
                )?;
                self.wrap_node(g, &id)
            }
            "createText" => {
                // `_createNode('TEXT')`, then the plugin text's defaults: empty at 12px, sizing
                // itself to its content (index.ts:652); `graph.getNode` there is a fresh read.
                let page = self.api()?.current_page.clone();
                let fills = obj(vec![("fills", V::Arr(vec![solid(0.0, 0.0, 0.0, 1.0)]))]);
                let id = JsString(g.create_node("TEXT", &page, &value::to_patch(&fills)?)?.0);
                let proxy = self.wrap_node(g, &id)?;
                self.flush_pending_layout(g)?;
                let Some(node) = g.node(&id).cloned() else {
                    return Err(type_error(
                        "Cannot read properties of undefined (reading 'type')",
                    ));
                };
                let defaults = value::to_patch(&obj(vec![
                    ("fontSize", V::Num(12.0)),
                    ("textAutoResize", s("WIDTH_AND_HEIGHT")),
                    ("width", V::Num(0.0)),
                ]))?;
                let sized = crate::e6::text_auto_resize_changes(&node, &defaults);
                let mut changes = Vec::new();
                value::assign(&mut changes, &value::from_patch(&defaults));
                value::assign(&mut changes, &value::from_patch(&sized));
                g.update_node(&id, value::to_patch(&V::Obj(changes))?)?;
                Ok(proxy)
            }
            "commitUndo" | "triggerUndo" | "showUI" | "closePlugin" => Ok(V::Undef),
            "createPage" => {
                // `PAGE_DEFAULT_BACKGROUNDS[theme]` (constants.ts).
                let theme = self.api()?.theme.clone();
                let default = if theme.same(&s("light")) || matches!(theme, V::Undef) {
                    Some(crate::e3::InterfaceTheme::Light)
                } else if theme.same(&s("dark")) {
                    Some(crate::e3::InterfaceTheme::Dark)
                } else {
                    None
                };
                let color = if let Some(theme) = default {
                    let c = crate::e3::PAGE_DEFAULT_BACKGROUNDS.get(theme);
                    obj(vec![
                        ("r", V::Num(c.r)),
                        ("g", V::Num(c.g)),
                        ("b", V::Num(c.b)),
                        ("a", V::Num(c.a)),
                    ])
                } else {
                    obj(vec![
                        ("r", V::Undef),
                        ("g", V::Undef),
                        ("b", V::Undef),
                        ("a", V::Num(1.0)),
                    ])
                };
                let page = g.add_page(&JsString::from("Page"))?;
                // An invariant of a valid graph: `addPage` always makes the page it returns.
                let node = g
                    .node(&page)
                    .cloned()
                    .ok_or_else(|| error("addPage did not make the page it returned"))?;
                let source = value::node_field(&node, "source");
                let fig = source.get("fig");
                let (V::Obj(mut source_fields), V::Obj(mut fig_fields), V::Obj(mut raw)) =
                    (source.clone(), fig.clone(), fig.get("rawNodeFields"))
                else {
                    // An invariant of a valid graph: every page carries its source raw fields.
                    return Err(error("a page source without raw fields"));
                };
                // `setDefaultPageBackground` with `fillToKiwiPaint` of one solid paint.
                let paint = obj(vec![
                    ("type", s("SOLID")),
                    ("color", color.clone()),
                    ("opacity", V::Num(1.0)),
                    ("visible", V::Bool(true)),
                    ("blendMode", s("NORMAL")),
                ]);
                let background_color = if theme.same(&s("light"))
                    || theme.same(&s("dark"))
                    || matches!(theme, V::Undef)
                {
                    color.clone()
                } else {
                    obj(Vec::new())
                };
                value::assign(
                    &mut raw,
                    &obj(vec![
                        ("backgroundPaints", V::Arr(vec![paint])),
                        ("backgroundColor", background_color),
                    ]),
                );
                value::assign(&mut fig_fields, &obj(vec![("rawNodeFields", V::Obj(raw))]));
                value::assign(&mut source_fields, &obj(vec![("fig", V::Obj(fig_fields))]));
                let patch = value::to_patch(&obj(vec![("source", V::Obj(source_fields))]))?;
                g.update_node(&page, patch)?;
                self.stage_wrap(page)
            }
            "createComponentFromNode" => self.figma_component_from_node(g, args),
            "combineAsVariants" => self.figma_combine_as_variants(g, args),
            "union" => self.figma_boolean_operation(g, "UNION", args),
            "subtract" => self.figma_boolean_operation(g, "SUBTRACT", args),
            "intersect" => self.figma_boolean_operation(g, "INTERSECT", args),
            "exclude" => self.figma_boolean_operation(g, "EXCLUDE", args),
            "group" => self.figma_group(g, args),
            "ungroup" => self.figma_ungroup(g, args),
            "flatten" => self.figma_flatten(g, args),
            _ => Err(unported(method)),
        }
    }
}
