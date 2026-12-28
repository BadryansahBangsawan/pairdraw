//! Field access by name on the typed node, as `node[key]`, `Object.assign(node, changes)` and
//! `Reflect.deleteProperty(node, key)` do in `graph.ts`. One list maps each `NodeField` variant to
//! its `SceneNode` member and its JavaScript name.

use crate::types::{
    Field, KeyOrder, NodeField, NodePatch, OrderedLength, SceneNode, Slot, TextLength,
    TextLengthOrders,
};

fn slot_of<T: Clone>(field: &Field<T>) -> Option<Slot<T>> {
    match field {
        Field::Absent => None,
        Field::Undefined => Some(Slot::Undefined),
        Field::Value(value) => Some(Slot::Value(value.clone())),
    }
}

fn field_of<T>(slot: Slot<T>) -> Field<T> {
    match slot {
        Slot::Undefined => Field::Undefined,
        Slot::Value(value) => Field::Value(value),
    }
}

trait NodeFieldGet<T> {
    fn node_field_slot(
        field: &Field<T>,
        orders: &TextLengthOrders,
        name: &str,
    ) -> Option<Slot<Self>>
    where
        Self: Sized;
}

impl<T: Clone> NodeFieldGet<T> for T {
    fn node_field_slot(
        field: &Field<T>,
        _orders: &TextLengthOrders,
        _name: &str,
    ) -> Option<Slot<Self>> {
        slot_of(field)
    }
}

impl NodeFieldGet<TextLength> for OrderedLength {
    fn node_field_slot(
        field: &Field<TextLength>,
        orders: &TextLengthOrders,
        name: &str,
    ) -> Option<Slot<Self>> {
        let key_order = if name == "letterSpacing" {
            orders.letter_spacing.clone()
        } else {
            orders.line_height.clone()
        };
        Some(match field {
            Field::Absent => return None,
            Field::Undefined => Slot::Undefined,
            Field::Value(length) => Slot::Value(OrderedLength {
                length: length.clone(),
                key_order,
            }),
        })
    }
}

impl NodeFieldGet<Option<TextLength>> for Option<OrderedLength> {
    fn node_field_slot(
        field: &Field<Option<TextLength>>,
        orders: &TextLengthOrders,
        name: &str,
    ) -> Option<Slot<Self>> {
        let key_order = if name == "letterSpacing" {
            orders.letter_spacing.clone()
        } else {
            orders.line_height.clone()
        };
        Some(match field {
            Field::Absent => return None,
            Field::Undefined => Slot::Undefined,
            Field::Value(value) => Slot::Value(
                value
                    .clone()
                    .map(|length| OrderedLength { length, key_order }),
            ),
        })
    }
}

trait NodeFieldSlot<T> {
    fn into_node_field(self, orders: &mut TextLengthOrders, name: &str) -> Field<T>;
}

impl<T> NodeFieldSlot<T> for Slot<T> {
    fn into_node_field(self, _orders: &mut TextLengthOrders, _name: &str) -> Field<T> {
        field_of(self)
    }
}

impl NodeFieldSlot<TextLength> for Slot<OrderedLength> {
    fn into_node_field(self, orders: &mut TextLengthOrders, _name: &str) -> Field<TextLength> {
        match self {
            Slot::Undefined => Field::Undefined,
            Slot::Value(value) => {
                orders.letter_spacing = value.key_order;
                Field::Value(value.length)
            }
        }
    }
}

impl NodeFieldSlot<Option<TextLength>> for Slot<Option<OrderedLength>> {
    fn into_node_field(
        self,
        orders: &mut TextLengthOrders,
        _name: &str,
    ) -> Field<Option<TextLength>> {
        match self {
            Slot::Undefined => Field::Undefined,
            Slot::Value(value) => Field::Value(value.map(|value| {
                orders.line_height = value.key_order;
                value.length
            })),
        }
    }
}

macro_rules! node_fields {
    ($($variant:ident $member:ident $name:literal,)*) => {
        /// Every `SceneNode` field name, in member order.
        pub const FIELD_NAMES: &[&str] = &[$($name,)*];

        /// `node[name]` as a patch field; `None` when the key is absent or unknown.
        pub fn get(node: &SceneNode, name: &str) -> Option<NodeField> {
            match name {
                $($name => NodeFieldGet::node_field_slot(&node.$member, &node.text_length_orders, $name).map(NodeField::$variant),)*
                _ => None,
            }
        }

        /// Whether both layers hold the same typed value under `name`, compared in place.
        pub fn same_member(a: &SceneNode, b: &SceneNode, name: &str) -> bool {
            match name {
                $($name => a.$member == b.$member,)*
                _ => false,
            }
        }

        /// `node[field.name] = value`.
        pub fn set(node: &mut SceneNode, field: NodeField) {
            match field {
                $(NodeField::$variant(slot) => node.$member = NodeFieldSlot::into_node_field(slot, &mut node.text_length_orders, $name),)*
            }
        }

        /// `delete node[name]`.
        pub fn remove(node: &mut SceneNode, name: &str) {
            if name == "lineHeight" {
                node.text_length_orders.line_height = KeyOrder::default();
            } else if name == "letterSpacing" {
                node.text_length_orders.letter_spacing = KeyOrder::default();
            }
            match name {
                $($name => node.$member = Field::Absent,)*
                _ => {}
            }
        }

        /// `Reflect.set(node, name, undefined)` for a known field name.
        pub fn set_undefined(node: &mut SceneNode, name: &str) {
            if name == "lineHeight" {
                node.text_length_orders.line_height = KeyOrder::default();
            } else if name == "letterSpacing" {
                node.text_length_orders.letter_spacing = KeyOrder::default();
            }
            match name {
                $($name => node.$member = Field::Undefined,)*
                _ => {}
            }
        }

        /// The field `name` holding `undefined`, as `Reflect.set(changes, key, undefined)` adds it.
        pub fn undefined_field(name: &str) -> Option<NodeField> {
            match name {
                $($name => Some(NodeField::$variant(Slot::Undefined)),)*
                _ => None,
            }
        }

        /// Whether the field holds `undefined`.
        pub fn holds_undefined(field: &NodeField) -> bool {
            match field {
                $(NodeField::$variant(Slot::Undefined) => true,)*
                _ => false,
            }
        }

        /// An empty node: every key absent.
        pub fn empty_node() -> SceneNode {
            SceneNode {
                $($member: Field::Absent,)*
                text_length_orders: TextLengthOrders::default(),
            }
        }
    };
}

node_fields! {
    Annotations annotations "annotations",
    Arcdata arc_data "arcData",
    Autorename auto_rename "autoRename",
    Blendmode blend_mode "blendMode",
    Booleanoperation boolean_operation "booleanOperation",
    Borderbottomweight border_bottom_weight "borderBottomWeight",
    Borderleftweight border_left_weight "borderLeftWeight",
    Borderrightweight border_right_weight "borderRightWeight",
    Bordertopweight border_top_weight "borderTopWeight",
    Bottomleftradius bottom_left_radius "bottomLeftRadius",
    Bottomrightradius bottom_right_radius "bottomRightRadius",
    Boundvariables bound_variables "boundVariables",
    Childids child_ids "childIds",
    Clipscontent clips_content "clipsContent",
    Componentid component_id "componentId",
    Componentkey component_key "componentKey",
    Componentpropertyassignments component_property_assignments "componentPropertyAssignments",
    Componentpropertydefinitions component_property_definitions "componentPropertyDefinitions",
    Componentpropertyreferences component_property_references "componentPropertyReferences",
    Componentpropertyvalues component_property_values "componentPropertyValues",
    Componentscale component_scale "componentScale",
    Connectorcontrolpoints connector_control_points "connectorControlPoints",
    Connectorcurvehandles connector_curve_handles "connectorCurveHandles",
    Connectorend connector_end "connectorEnd",
    Connectorendcap connector_end_cap "connectorEndCap",
    Connectorlabelposition connector_label_position "connectorLabelPosition",
    Connectorlinetype connector_line_type "connectorLineType",
    Connectorstart connector_start "connectorStart",
    Connectorstartcap connector_start_cap "connectorStartCap",
    Cornerradius corner_radius "cornerRadius",
    Cornersmoothing corner_smoothing "cornerSmoothing",
    Counteraxisalign counter_axis_align "counterAxisAlign",
    Counteraxisaligncontent counter_axis_align_content "counterAxisAlignContent",
    Counteraxissizing counter_axis_sizing "counterAxisSizing",
    Counteraxisspacing counter_axis_spacing "counterAxisSpacing",
    Dashpattern dash_pattern "dashPattern",
    Derivedlayout derived_layout "derivedLayout",
    Derivedtextglyphs derived_text_glyphs "derivedTextGlyphs",
    Derivedtextheight derived_text_height "derivedTextHeight",
    Effectstyleid effect_style_id "effectStyleId",
    Effects effects "effects",
    Expanded expanded "expanded",
    Exportsettings export_settings "exportSettings",
    Fillgeometry fill_geometry "fillGeometry",
    Fillstyleid fill_style_id "fillStyleId",
    Fills fills "fills",
    Flipx flip_x "flipX",
    Flipy flip_y "flipY",
    Fontfamily font_family "fontFamily",
    Fontfeatures font_features "fontFeatures",
    Fontsize font_size "fontSize",
    Fontstyle font_style "fontStyle",
    Fontvariations font_variations "fontVariations",
    Fontweight font_weight "fontWeight",
    Gridchildhorizontalalign grid_child_horizontal_align "gridChildHorizontalAlign",
    Gridchildverticalalign grid_child_vertical_align "gridChildVerticalAlign",
    Gridcolumngap grid_column_gap "gridColumnGap",
    Gridposition grid_position "gridPosition",
    Gridrowgap grid_row_gap "gridRowGap",
    Gridstyleid grid_style_id "gridStyleId",
    Gridtemplatecolumns grid_template_columns "gridTemplateColumns",
    Gridtemplaterows grid_template_rows "gridTemplateRows",
    Guides guides "guides",
    Handlemirroring handle_mirroring "handleMirroring",
    Hanginglist hanging_list "hangingList",
    Height height "height",
    Horizontalconstraint horizontal_constraint "horizontalConstraint",
    Id id "id",
    Independentcorners independent_corners "independentCorners",
    Independentstrokeweights independent_stroke_weights "independentStrokeWeights",
    Instanceoverrides instance_overrides "instanceOverrides",
    Internalonly internal_only "internalOnly",
    Isexposedinstance is_exposed_instance "isExposedInstance",
    Ismask is_mask "isMask",
    Ispublishable is_publishable "isPublishable",
    Issymbolpublishable is_symbol_publishable "isSymbolPublishable",
    Italic italic "italic",
    Itemreversezindex item_reverse_z_index "itemReverseZIndex",
    Itemspacing item_spacing "itemSpacing",
    Layoutalignself layout_align_self "layoutAlignSelf",
    Layoutdirection layout_direction "layoutDirection",
    Layoutgrids layout_grids "layoutGrids",
    Layoutgrow layout_grow "layoutGrow",
    Layoutmode layout_mode "layoutMode",
    Layoutpositioning layout_positioning "layoutPositioning",
    Layoutwrap layout_wrap "layoutWrap",
    Leadingtrim leading_trim "leadingTrim",
    Letterspacing letter_spacing "letterSpacing",
    Librarysource library_source "librarySource",
    Lineheight line_height "lineHeight",
    Listspacing list_spacing "listSpacing",
    Locked locked "locked",
    Maskisoutline mask_is_outline "maskIsOutline",
    Masktype mask_type "maskType",
    Maxheight max_height "maxHeight",
    Maxlines max_lines "maxLines",
    Maxwidth max_width "maxWidth",
    Measurements measurements "measurements",
    Minheight min_height "minHeight",
    Minwidth min_width "minWidth",
    Name name "name",
    Opacity opacity "opacity",
    Opticalsizefromfontsize optical_size_from_font_size "opticalSizeFromFontSize",
    Overflowdirection overflow_direction "overflowDirection",
    Overridekey override_key "overrideKey",
    Paddingbottom padding_bottom "paddingBottom",
    Paddingleft padding_left "paddingLeft",
    Paddingright padding_right "paddingRight",
    Paddingtop padding_top "paddingTop",
    Paragraphindent paragraph_indent "paragraphIndent",
    Paragraphspacing paragraph_spacing "paragraphSpacing",
    Parentid parent_id "parentId",
    Plugindata plugin_data "pluginData",
    Pluginrelaunchdata plugin_relaunch_data "pluginRelaunchData",
    Pointcount point_count "pointCount",
    Primaryaxisalign primary_axis_align "primaryAxisAlign",
    Primaryaxissizing primary_axis_sizing "primaryAxisSizing",
    Prototypereactions prototype_reactions "prototypeReactions",
    Publishid publish_id "publishId",
    Publishedversion published_version "publishedVersion",
    Rotation rotation "rotation",
    Scrollbehavior scroll_behavior "scrollBehavior",
    Shapetruncates shape_truncates "shapeTruncates",
    Shapeuserheight shape_user_height "shapeUserHeight",
    Shapewithtexttype shape_with_text_type "shapeWithTextType",
    Sharedstyletype shared_style_type "sharedStyleType",
    Sharedsymbolversion shared_symbol_version "sharedSymbolVersion",
    Source source "source",
    Sourcelibrarykey source_library_key "sourceLibraryKey",
    Starinnerradius star_inner_radius "starInnerRadius",
    Status status "status",
    Strokealign stroke_align "strokeAlign",
    Strokecap stroke_cap "strokeCap",
    Strokegeometry stroke_geometry "strokeGeometry",
    Strokejoin stroke_join "strokeJoin",
    Strokemiterlimit stroke_miter_limit "strokeMiterLimit",
    Strokestyleid stroke_style_id "strokeStyleId",
    Strokeweight stroke_weight "strokeWeight",
    Strokes strokes "strokes",
    Strokesincludedinlayout strokes_included_in_layout "strokesIncludedInLayout",
    Styleruns style_runs "styleRuns",
    Symboldescription symbol_description "symbolDescription",
    Symbollinks symbol_links "symbolLinks",
    Targetaspectratio target_aspect_ratio "targetAspectRatio",
    Text text "text",
    Textalignhorizontal text_align_horizontal "textAlignHorizontal",
    Textalignvertical text_align_vertical "textAlignVertical",
    Textautoresize text_auto_resize "textAutoResize",
    Textcase text_case "textCase",
    Textdecoration text_decoration "textDecoration",
    Textdecorationfills text_decoration_fills "textDecorationFills",
    Textdecorationskipink text_decoration_skip_ink "textDecorationSkipInk",
    Textdecorationstyle text_decoration_style "textDecorationStyle",
    Textdecorationthickness text_decoration_thickness "textDecorationThickness",
    Textdirection text_direction "textDirection",
    Textlanguage text_language "textLanguage",
    Textparagraphs text_paragraphs "textParagraphs",
    Textpathbox text_path_box "textPathBox",
    Textpathdata text_path_data "textPathData",
    Textpicture text_picture "textPicture",
    Textstyleid text_style_id "textStyleId",
    Texttruncation text_truncation "textTruncation",
    Textunderlineoffset text_underline_offset "textUnderlineOffset",
    Topleftradius top_left_radius "topLeftRadius",
    Toprightradius top_right_radius "topRightRadius",
    Type type_ "type",
    Variableassignmentscales variable_assignment_scales "variableAssignmentScales",
    Variablebindingscales variable_binding_scales "variableBindingScales",
    Variablemodes variable_modes "variableModes",
    Variantpropspecs variant_prop_specs "variantPropSpecs",
    Vectornetwork vector_network "vectorNetwork",
    Verticalconstraint vertical_constraint "verticalConstraint",
    Visible visible "visible",
    Width width "width",
    X x "x",
    Y y "y",
}

/// Every present field of `node`, in member order, as `{...node}` spreads it.
pub fn to_patch(node: &SceneNode) -> NodePatch {
    NodePatch(
        FIELD_NAMES
            .iter()
            .filter_map(|name| get(node, name))
            .collect(),
    )
}

/// `Object.assign(node, patch)`.
pub fn assign(node: &mut SceneNode, patch: &NodePatch) {
    for field in &patch.0 {
        set(node, field.clone());
    }
}

/// [`assign`] with a patch nobody needs after.
pub fn assign_owned(node: &mut SceneNode, patch: NodePatch) {
    for field in patch.0 {
        set(node, field);
    }
}

/// Patch helpers: a patch is a plain object in its own key order.
pub trait PatchExt {
    fn has(&self, name: &str) -> bool;
    fn field(&self, name: &str) -> Option<&NodeField>;
    /// `patch[name] = value`: in place when the key exists, appended otherwise.
    fn put(&mut self, field: NodeField);
    /// `delete patch[name]`.
    fn drop_key(&mut self, name: &str);
    fn keys(&self) -> Vec<&'static str>;
    /// `{...self, ...other}`.
    fn spread(&self, other: &NodePatch) -> NodePatch;
}

impl PatchExt for NodePatch {
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|f| f.name() == name)
    }
    fn field(&self, name: &str) -> Option<&NodeField> {
        self.0.iter().find(|f| f.name() == name)
    }
    fn put(&mut self, field: NodeField) {
        match self.0.iter_mut().find(|f| f.name() == field.name()) {
            Some(slot) => *slot = field,
            None => self.0.push(field),
        }
    }
    fn drop_key(&mut self, name: &str) {
        self.0.retain(|f| f.name() != name);
    }
    fn keys(&self) -> Vec<&'static str> {
        self.0.iter().map(NodeField::name).collect()
    }
    fn spread(&self, other: &NodePatch) -> NodePatch {
        let mut out = self.clone();
        for field in &other.0 {
            out.put(field.clone());
        }
        out
    }
}
