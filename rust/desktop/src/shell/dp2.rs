//! Design panel Pass 2 extensions (lane DP-2):
//! - `FramePresetsSection` (`activeTool === "FRAME"`)
//! - `ScaleSection` (`activeTool === "SCALE"`)
//! - Fill per-row blend mode menu
//! - Typography secondary controls (variable font axes + optical size Auto/Fixed,
//!   line-height Auto/Fixed menu, list style segmented control)

use crate::shell::language::tr;
use core_editor::e5::scale::Anchor;
use scene_graph::types::{
    BlendMode, Field, FontVariation, JsString, NodeField, NodePatch, SceneNode, Slot, TextLength,
    TextLengthUnit, TextListType, TextParagraphStyle,
};
use slint::{ModelRc, VecModel};

use super::panels::{
    PanelState, blend_label, blend_modes, num, number_text, shared, sync_rows, typed,
};
use crate::{App, FontAxisRowData, FramePresetCategoryData, FramePresetItemData, Panels};

pub(super) struct PresetCategory {
    pub id: &'static str,
    /// The message of its name, and its English.
    pub label: (&'static str, &'static str),
    pub presets: &'static [(&'static str, &'static str, f64, f64)],
}

/// All categories and presets from `src/app/editor/frame-presets.ts`.
pub(super) const FRAME_PRESET_CATEGORIES: &[PresetCategory] = &[
    PresetCategory {
        id: "phone",
        label: ("framePresetCategoryPhone", "Phone"),
        presets: &[
            ("iphone-17", "iPhone 17", 402.0, 874.0),
            ("iphone-16-17-pro", "iPhone 16 & 17 Pro", 402.0, 874.0),
            ("iphone-16", "iPhone 16", 393.0, 852.0),
            (
                "iphone-16-17-pro-max",
                "iPhone 16 & 17 Pro Max",
                440.0,
                956.0,
            ),
            ("iphone-16-plus", "iPhone 16 Plus", 430.0, 932.0),
            ("iphone-air", "iPhone Air", 420.0, 912.0),
            (
                "iphone-14-15-pro-max",
                "iPhone 14 & 15 Pro Max",
                430.0,
                932.0,
            ),
            ("iphone-14-15-pro", "iPhone 14 & 15 Pro", 393.0, 852.0),
            ("iphone-13-14", "iPhone 13 & 14", 390.0, 844.0),
            ("iphone-14-plus", "iPhone 14 Plus", 428.0, 926.0),
            ("android-compact", "Android Compact", 412.0, 917.0),
            ("android-medium", "Android Medium", 700.0, 840.0),
        ],
    },
    PresetCategory {
        id: "tablet",
        label: ("framePresetCategoryTablet", "Tablet"),
        presets: &[
            ("ipad-mini-8-3", "iPad mini 8.3", 744.0, 1133.0),
            ("surface-pro-8", "Surface Pro 8", 1440.0, 960.0),
            ("ipad-pro-11", "iPad Pro 11\"", 834.0, 1194.0),
            ("ipad-pro-12-9", "iPad Pro 12.9\"", 1024.0, 1366.0),
            ("android-expanded", "Android Expanded", 1280.0, 800.0),
        ],
    },
    PresetCategory {
        id: "desktop",
        label: ("framePresetCategoryDesktop", "Desktop"),
        presets: &[
            ("macbook-air", "MacBook Air", 1280.0, 832.0),
            ("macbook-pro-14", "MacBook Pro 14\"", 1512.0, 982.0),
            ("macbook-pro-16", "MacBook Pro 16\"", 1728.0, 1117.0),
            ("desktop", "Desktop", 1440.0, 1024.0),
            ("wireframe", "Wireframe", 1440.0, 1024.0),
            ("tv", "TV", 1280.0, 720.0),
        ],
    },
    PresetCategory {
        id: "presentation",
        label: ("framePresetCategoryPresentation", "Presentation"),
        presets: &[
            ("slide-16-9", "Slide 16:9", 1920.0, 1080.0),
            ("slide-4-3", "Slide 4:3", 1024.0, 768.0),
        ],
    },
    PresetCategory {
        id: "watch",
        label: ("framePresetCategoryWatch", "Watch"),
        presets: &[
            (
                "apple-watch-series-10-42",
                "Apple Watch Series 10 42mm",
                187.0,
                223.0,
            ),
            (
                "apple-watch-series-10-46",
                "Apple Watch Series 10 46mm",
                208.0,
                248.0,
            ),
            ("apple-watch-41", "Apple Watch 41mm", 176.0, 215.0),
            ("apple-watch-45", "Apple Watch 45mm", 198.0, 242.0),
            ("apple-watch-44", "Apple Watch 44mm", 184.0, 224.0),
            ("apple-watch-40", "Apple Watch 40mm", 162.0, 197.0),
        ],
    },
    PresetCategory {
        id: "paper",
        label: ("framePresetCategoryPaper", "Paper"),
        presets: &[
            ("a4", "A4", 595.0, 842.0),
            ("a5", "A5", 420.0, 595.0),
            ("a6", "A6", 297.0, 420.0),
            ("letter", "Letter", 612.0, 792.0),
            ("tabloid", "Tabloid", 792.0, 1224.0),
        ],
    },
    PresetCategory {
        id: "social-media",
        label: ("framePresetCategorySocialMedia", "Social media"),
        presets: &[
            ("twitter-post", "Twitter post", 1200.0, 675.0),
            ("twitter-header", "Twitter header", 1500.0, 500.0),
            ("facebook-post", "Facebook post", 1200.0, 630.0),
            ("facebook-cover", "Facebook cover", 820.0, 312.0),
            ("instagram-post", "Instagram post", 1080.0, 1350.0),
            ("instagram-story", "Instagram story", 1080.0, 1920.0),
            ("dribbble-shot", "Dribbble shot", 400.0, 300.0),
            ("dribbble-shot-hd", "Dribbble shot HD", 800.0, 600.0),
            ("linkedin-cover", "LinkedIn cover", 1584.0, 396.0),
        ],
    },
    PresetCategory {
        id: "figma-community",
        label: ("framePresetCategoryFigmaCommunity", "Figma Community"),
        presets: &[
            ("plugin-icon", "Plugin icon", 128.0, 128.0),
            ("profile-banner", "Profile banner", 1680.0, 240.0),
            ("plugin-file-cover", "Plugin / file cover", 1920.0, 1080.0),
        ],
    },
    PresetCategory {
        id: "archive",
        label: ("framePresetCategoryArchive", "Archive"),
        presets: &[
            ("iphone-13-mini", "iPhone 13 mini", 375.0, 812.0),
            ("iphone-se", "iPhone SE", 320.0, 568.0),
            ("iphone-13-pro-max", "iPhone 13 Pro Max", 428.0, 926.0),
            ("iphone-13-pro", "iPhone 13 / 13 Pro", 390.0, 844.0),
            ("iphone-11-pro-max", "iPhone 11 Pro Max", 414.0, 896.0),
            ("iphone-11-pro-x", "iPhone 11 Pro / X", 375.0, 812.0),
            ("iphone-8-plus", "iPhone 8 Plus", 414.0, 736.0),
            ("iphone-8", "iPhone 8", 375.0, 667.0),
            ("android-small", "Android Small", 360.0, 640.0),
            ("android-large", "Android Large", 360.0, 800.0),
            ("google-pixel-2", "Google Pixel 2", 411.0, 731.0),
            ("google-pixel-2-xl", "Google Pixel 2 XL", 411.0, 823.0),
            ("ipad-mini-5", "iPad mini 5", 768.0, 1024.0),
            ("surface-pro-4", "Surface Pro 4", 1368.0, 912.0),
            ("macbook", "MacBook", 1152.0, 700.0),
            ("macbook-pro", "MacBook Pro", 1440.0, 900.0),
            ("surface-book", "Surface Book", 1500.0, 1000.0),
            ("apple-watch-42", "Apple Watch 42mm", 156.0, 195.0),
            ("apple-watch-38", "Apple Watch 38mm", 136.0, 170.0),
            ("imac", "iMac", 1280.0, 720.0),
            ("macintosh-128k", "Macintosh 128k", 512.0, 342.0),
        ],
    },
];

const SCALE_ANCHORS: [&str; 9] = [
    "top-left",
    "top",
    "top-right",
    "left",
    "center",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];

fn axis_label(tag: &str) -> &str {
    match tag {
        "wght" => tr("panels", "iconWeight", "Weight"),
        "wdth" => tr("panels", "width", "Width"),
        "slnt" => "Slant",
        "ital" => tr("menu", "italic", "Italic"),
        "opsz" => tr("panels", "iconOpticalSize", "Optical size"),
        _ => tag,
    }
}

fn find_preset_by_id(id: &str) -> Option<(&'static str, f64, f64)> {
    FRAME_PRESET_CATEGORIES
        .iter()
        .flat_map(|c| c.presets.iter())
        .find(|(pid, ..)| *pid == id)
        .map(|(_, name, w, h)| (*name, *w, *h))
}

fn create_frame_from_preset(
    app: &mut App,
    preset_id: &str,
    (x, y): (f64, f64),
) -> Result<(), String> {
    let Some((name, w, h)) = find_preset_by_id(preset_id) else {
        return Ok(());
    };
    let zoom = app.viewport.zoom.max(0.01);
    let cx = (x - app.viewport.pan_x) / zoom;
    let cy = (y - app.viewport.pan_y) / zoom;
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let label = JsString::from("Create frame");
    let created = editor.run_batch(g, &label, |e, g| {
        let id = e.create_shape(g, "FRAME", cx - w * 0.5, cy - h * 0.5, w, h, None, None)?;
        e.update_node_with_undo(
            g,
            &id,
            &NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(name)))]),
            label.clone(),
        )?;
        Ok(id)
    })?;
    editor.set_selected_ids(vec![created]);
    editor.set_active_tool("SELECT");
    Ok(())
}

/// Parses `{"x":...,"y":...,"width":...,"height":...}` returned by `scale_selection_bounds_text`.
fn parse_scale_bounds(text: &str) -> Option<(f64, f64)> {
    if text == "null" || text.is_empty() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(text).ok()?;
    let w = val.get("width")?.as_f64()?;
    let h = val.get("height")?.as_f64()?;
    (w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0).then_some((w, h))
}

fn parse_scale_factor(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if let Some(pct) = trimmed.strip_suffix('%') {
        let v = typed(pct, "")?;
        let f = v / 100.0;
        (f.is_finite() && f >= 0.01).then_some(f)
    } else {
        let stripped = trimmed
            .strip_suffix('x')
            .or_else(|| trimmed.strip_suffix('X'))
            .unwrap_or(trimmed);
        let f = typed(stripped, "")?;
        (f.is_finite() && f >= 0.01).then_some(f)
    }
}

fn apply_scale(app: &mut App, state: &PanelState, factor: f64) -> Result<(), String> {
    let ids = app.editor.state.selected_ids.clone();
    if ids.is_empty() || !factor.is_finite() || factor <= 0.0 {
        return Ok(());
    }
    let anchor_name = SCALE_ANCHORS
        .get(state.scale_anchor.clamp(0, 8) as usize)
        .copied()
        .unwrap_or("top-left");
    let App {
        document, editor, ..
    } = app;
    let _ = editor.scale_nodes(
        document.graph_mut(),
        &ids,
        factor,
        &Anchor::Named(anchor_name.to_owned()),
    )?;
    Ok(())
}

fn fill_font_axes(panels: &Panels<'_>, app: &App, nodes: &[&SceneNode]) {
    let text_nodes: Vec<&SceneNode> = (nodes.iter())
        .filter_map(|n| super::panels::typography_text(app.document.graph(), n))
        .collect();
    if text_nodes.is_empty() {
        sync_rows(panels.get_font_axes(), Vec::new(), |m| {
            panels.set_font_axes(m)
        });
        return;
    }
    let first = text_nodes[0];
    let family = first
        .font_family
        .value()
        .map(JsString::spelled)
        .unwrap_or_default();
    if family.is_empty() {
        sync_rows(panels.get_font_axes(), Vec::new(), |m| {
            panels.set_font_axes(m)
        });
        return;
    }
    let italic = first.italic.value().copied();
    let Some(host) = app.render.font_host() else {
        sync_rows(panels.get_font_axes(), Vec::new(), |m| {
            panels.set_font_axes(m)
        });
        return;
    };
    let Some((_, axes)) = host
        .faces()
        .family(&family)
        .and_then(|fam| fam.variation(italic))
    else {
        sync_rows(panels.get_font_axes(), Vec::new(), |m| {
            panels.set_font_axes(m)
        });
        return;
    };
    let optical_auto = text_nodes
        .iter()
        .all(|n| n.optical_size_from_font_size.value() != Some(&false));
    let mut rows = Vec::with_capacity(axes.len());
    for axis in axes {
        let cur_val = first
            .font_variations
            .value()
            .and_then(|vars| vars.iter().find(|v| v.axis.spelled() == axis.tag))
            .map_or(axis.default, |v| v.value);
        let is_int =
            axis.min.fract() == 0.0 && axis.max.fract() == 0.0 && axis.default.fract() == 0.0;
        let step = if is_int { 1.0 } else { 0.1 };
        rows.push(FontAxisRowData {
            tag: axis.tag.as_str().into(),
            label: axis_label(&axis.tag).into(),
            min: axis.min as f32,
            max: axis.max as f32,
            step: step as f32,
            value: cur_val as f32,
            value_text: number_text((cur_val * 100.0).round() / 100.0).into(),
            is_opsz: axis.tag == "opsz",
            optical_auto: axis.tag == "opsz" && optical_auto,
        });
    }
    sync_rows(panels.get_font_axes(), rows, |m| panels.set_font_axes(m));
}

fn fill_text_extras(panels: &Panels<'_>, app: &App, nodes: &[&SceneNode]) {
    let text_nodes: Vec<&SceneNode> = (nodes.iter())
        .filter_map(|n| super::panels::typography_text(app.document.graph(), n))
        .collect();
    if text_nodes.is_empty() {
        panels.set_line_height_auto(false);
        panels.set_text_list_type(0);
        return;
    }
    let lh_auto = text_nodes
        .iter()
        .all(|n| n.line_height.value().and_then(|o| o.as_ref()).is_none());
    panels.set_line_height_auto(lh_auto);
    let list_codes: Vec<i32> = text_nodes
        .iter()
        .map(|n| {
            let first_para = n.text_paragraphs.value().and_then(|p| p.first());
            match first_para.map(|p| p.list_type) {
                Some(TextListType::Unordered) => 1,
                Some(TextListType::Ordered) => 2,
                _ => 0,
            }
        })
        .collect();
    let list_code = match list_codes.first() {
        Some(f) if list_codes.iter().all(|c| c == f) => *f,
        _ => -1,
    };
    panels.set_text_list_type(list_code);
    let first = text_nodes[0];
    let has_ff_bind = first
        .bound_variables
        .value()
        .is_some_and(|m| m.0.iter().any(|(k, _)| k.spelled() == "fontFamily"));
    let has_lh_bind = first
        .bound_variables
        .value()
        .is_some_and(|m| m.0.iter().any(|(k, _)| k.spelled() == "lineHeight"));
    let has_ls_bind = first
        .bound_variables
        .value()
        .is_some_and(|m| m.0.iter().any(|(k, _)| k.spelled() == "letterSpacing"));
    panels.set_bound_font_family(has_ff_bind);
    panels.set_bound_line_height(has_lh_bind);
    panels.set_bound_letter_spacing(has_ls_bind);
    // Letter spacing suffix (`%` or `px`).
    let ls_unit = shared(text_nodes.iter().map(|n| {
        n.letter_spacing
            .value()
            .map_or("%", |ls| match ls.unit {
                TextLengthUnit::Pixels => "px",
                TextLengthUnit::Percent => "%",
            })
            .to_owned()
    }));
    panels.set_letter_spacing_suffix(if ls_unit == "Mixed" {
        "".into()
    } else {
        ls_unit.into()
    });
}

/// Fills all Pass 2 DP properties on `Panels`.
pub(super) fn fill_dp2(panels: &Panels<'_>, app: &App, state: &mut PanelState) {
    let tool = app.editor.view.active_tool;
    panels.set_active_tool(tool.into());

    // Frame presets (`FramePresetsSection.vue`) when FRAME tool is active.
    if tool == "FRAME" {
        if state.preset_open_cats.is_empty() {
            state.preset_open_cats.insert("phone".to_owned());
        }
        let cats: Vec<FramePresetCategoryData> = FRAME_PRESET_CATEGORIES
            .iter()
            .map(|c| FramePresetCategoryData {
                id: c.id.into(),
                label: tr("panels", c.label.0, c.label.1).into(),
                open: state.preset_open_cats.contains(c.id),
                presets: ModelRc::new(VecModel::from(
                    c.presets
                        .iter()
                        .map(|(pid, pname, w, h)| FramePresetItemData {
                            id: (*pid).into(),
                            name: (*pname).into(),
                            size: format!("{} × {}", number_text(*w), number_text(*h)).into(),
                        })
                        .collect::<Vec<_>>(),
                )),
            })
            .collect();
        panels.set_frame_preset_categories(ModelRc::new(VecModel::from(cats)));
    }

    // Scale section (`ScaleSection.vue`) when SCALE tool is active.
    if tool == "SCALE" {
        let bounds_json = app.editor.scale_selection_bounds_text(app.document.graph());
        if let Some((bw, bh)) = parse_scale_bounds(&bounds_json) {
            panels.set_show_scale_section(true);
            panels.set_scale_width(number_text((bw * 100.0).round() / 100.0).into());
            panels.set_scale_height(number_text((bh * 100.0).round() / 100.0).into());
            panels.set_scale_factor("1".into());
            panels.set_scale_anchor(state.scale_anchor);
        } else {
            panels.set_show_scale_section(false);
        }
    } else {
        panels.set_show_scale_section(false);
    }

    let graph = app.document.graph();
    let nodes: Vec<&SceneNode> = app
        .editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();

    // Typography extras & variable font axes.
    fill_text_extras(panels, app, &nodes);
    fill_font_axes(panels, app, &nodes);
}

pub(super) type MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);

pub(super) fn open_dp2_menu(
    menu: &str,
    index: usize,
    app: &App,
    nodes: &[SceneNode],
) -> Option<MenuSpec> {
    match menu {
        "fill-blend" => {
            let cur = nodes
                .first()
                .and_then(|n| n.fills.value())
                .and_then(|list| list.get(index))
                .and_then(|f| f.blend_mode.value())
                .map(|b| b.as_str().to_owned());
            let opts = blend_modes()
                .iter()
                .map(|(code, label)| ((*code).to_owned(), (*label).to_owned()))
                .collect();
            Some((tr("panels", "blendMode", "Blend mode"), opts, cur))
        }
        "line-height-mode" => {
            let is_auto = (super::panels::selected_texts(app).iter())
                .all(|n| n.line_height.value().and_then(|o| o.as_ref()).is_none());
            Some((
                tr("panels", "lineHeightMode", "Line height mode"),
                vec![
                    (
                        "AUTO".to_owned(),
                        tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                    ),
                    (
                        "FIXED".to_owned(),
                        tr("panels", "sizingFixed", "Fixed").to_owned(),
                    ),
                ],
                Some(if is_auto { "AUTO" } else { "FIXED" }.to_owned()),
            ))
        }
        "optical-size-mode" => {
            let is_auto = (super::panels::selected_texts(app).iter())
                .all(|n| n.optical_size_from_font_size.value() != Some(&false));
            Some((
                tr("panels", "opticalSizeMode", "Optical size mode"),
                vec![
                    (
                        "AUTO".to_owned(),
                        tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                    ),
                    (
                        "FIXED".to_owned(),
                        tr("panels", "sizingFixed", "Fixed").to_owned(),
                    ),
                ],
                Some(if is_auto { "AUTO" } else { "FIXED" }.to_owned()),
            ))
        }
        _ => None,
    }
}

pub(super) fn pick_dp2_menu(
    app: &mut App,
    menu: &str,
    rest: &str,
    value: &str,
) -> Result<bool, String> {
    match menu {
        "fill-blend" => {
            let Ok(index) = rest.parse::<usize>() else {
                return Ok(true);
            };
            let Some(mode) = BlendMode::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let ids = app.editor.state.selected_ids.clone();
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change fill blend mode");
            editor.run_batch(g, &label, |e, g| {
                for id in &ids {
                    let Some(fresh) = g.node(id).cloned() else {
                        continue;
                    };
                    let Some(mut list) = fresh.fills.value().cloned() else {
                        continue;
                    };
                    let Some(paint) = list.get_mut(index) else {
                        continue;
                    };
                    paint.blend_mode = Field::Value(mode);
                    e.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Fills(Slot::Value(list))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "line-height-mode" => {
            let ids = super::panels::selected_text_ids(app);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from(if value == "AUTO" {
                "Use automatic line height"
            } else {
                "Set line height"
            });
            editor.run_batch(g, &label, |e, g| {
                for id in &ids {
                    let Some(fresh) = g.node(id).cloned() else {
                        continue;
                    };
                    if fresh.type_.value().map(|t| t.as_str()) != Some("TEXT") {
                        continue;
                    }
                    let lh = if value == "AUTO" {
                        None
                    } else {
                        let fs = num(&fresh.font_size).max(1.0);
                        Some(scene_graph::types::OrderedLength {
                            length: TextLength {
                                unit: TextLengthUnit::Pixels,
                                value: (fs * 1.2).round(),
                            },
                            key_order: scene_graph::types::KeyOrder(vec!["unit", "value"]),
                        })
                    };
                    e.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Lineheight(Slot::Value(lh))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "optical-size-mode" => {
            let auto = value == "AUTO";
            let ids = super::panels::selected_text_ids(app);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change optical size mode");
            editor.run_batch(g, &label, |e, g| {
                for id in &ids {
                    let Some(fresh) = g.node(id) else { continue };
                    if fresh.type_.value().map(|t| t.as_str()) != Some("TEXT") {
                        continue;
                    }
                    e.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Opticalsizefromfontsize(Slot::Value(auto))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub(super) fn run_dp2_action(
    app: &mut App,
    state: &mut PanelState,
    action: &str,
) -> Result<bool, String> {
    let (head, rest) = action.split_once(':').unwrap_or((action, ""));
    match head {
        "preset-cat-toggle" => {
            if !state.preset_open_cats.remove(rest) {
                state.preset_open_cats.insert(rest.to_owned());
            }
            Ok(true)
        }
        "preset-create" => {
            create_frame_from_preset(app, rest, state.landing)?;
            Ok(true)
        }
        "scale-anchor" => {
            if let Ok(idx) = rest.parse::<i32>() {
                state.scale_anchor = idx.clamp(0, 8);
            }
            Ok(true)
        }
        "text-list-type" => {
            let list_type = match rest {
                "1" => TextListType::Unordered,
                "2" => TextListType::Ordered,
                _ => TextListType::None,
            };
            let ids = super::panels::selected_text_ids(app);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change list style");
            editor.run_batch(g, &label, |e, g| {
                for id in &ids {
                    let Some(fresh) = g.node(id).cloned() else {
                        continue;
                    };
                    if fresh.type_.value().map(|t| t.as_str()) != Some("TEXT") {
                        continue;
                    }
                    let line_count = fresh
                        .text
                        .value()
                        .map(|s| s.spelled().split('\n').count().max(1))
                        .unwrap_or(1);
                    let mut paras = fresh.text_paragraphs.value().cloned().unwrap_or_default();
                    if paras.is_empty() {
                        for _ in 0..line_count {
                            paras.push(TextParagraphStyle {
                                indentation: if list_type == TextListType::None {
                                    0.0
                                } else {
                                    1.0
                                },
                                list_spacing: Field::Absent,
                                list_type,
                                paragraph_indent: Field::Absent,
                                paragraph_spacing: Field::Absent,
                            });
                        }
                    } else {
                        for p in &mut paras {
                            p.list_type = list_type;
                            if list_type != TextListType::None && p.indentation < 1.0 {
                                p.indentation = 1.0;
                            } else if list_type == TextListType::None {
                                p.indentation = 0.0;
                            }
                        }
                    }
                    e.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Textparagraphs(Slot::Value(paras))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub(super) fn commit_dp2_field(
    app: &mut App,
    state: &mut PanelState,
    id: &str,
    text: &str,
) -> Result<bool, String> {
    if let Some(tag) = id.strip_prefix("font-axis:") {
        let Some(val) = typed(text, "") else {
            return Ok(true);
        };
        let ids = super::panels::selected_text_ids(app);
        let App {
            document, editor, ..
        } = app;
        let g = document.graph_mut();
        let label = JsString::from("Change font axis");
        let tag_js = JsString::from(tag);
        editor.run_batch(g, &label, |e, g| {
            for nid in &ids {
                let Some(fresh) = g.node(nid).cloned() else {
                    continue;
                };
                if fresh.type_.value().map(|t| t.as_str()) != Some("TEXT") {
                    continue;
                }
                let mut vars = fresh.font_variations.value().cloned().unwrap_or_default();
                if let Some(existing) = vars.iter_mut().find(|v| v.axis == tag_js) {
                    existing.value = val;
                } else {
                    vars.push(FontVariation {
                        axis: tag_js.clone(),
                        value: val,
                    });
                }
                let mut fields = vec![NodeField::Fontvariations(Slot::Value(vars))];
                if tag == "opsz" {
                    fields.push(NodeField::Opticalsizefromfontsize(Slot::Value(false)));
                }
                e.update_node_with_undo(g, nid, &NodePatch(fields), label.clone())?;
            }
            Ok(())
        })?;
        return Ok(true);
    }
    match id {
        "scale-factor" => {
            if let Some(f) = parse_scale_factor(text) {
                apply_scale(app, state, f)?;
            }
            return Ok(true);
        }
        "scale-width" | "scale-height" => {
            let bounds_json = app.editor.scale_selection_bounds_text(app.document.graph());
            let Some((bw, bh)) = parse_scale_bounds(&bounds_json) else {
                return Ok(true);
            };
            let current = if id == "scale-width" { bw } else { bh };
            let Some(next) = typed(text, &number_text(current)) else {
                return Ok(true);
            };
            if next > 0.0 && current > 0.0 {
                apply_scale(app, state, next / current)?;
            }
            return Ok(true);
        }
        _ => {}
    }
    Ok(false)
}

/// Helper used by `panels.rs` to show a fill's blend mode label.
pub(super) fn fill_blend_label(blend_mode: Option<&BlendMode>) -> &'static str {
    blend_label(blend_mode.map_or("NORMAL", |b| b.as_str()))
}
