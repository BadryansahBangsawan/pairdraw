# What the native app has beside the web app (properties, pickers, variables, assets, code, export, image fill)

164 rows, all present (2026-12-23). The inventory of 2026-12-22 found 76 present, 16 partial and 72 missing. A row gives
the TS and the Rust place and, where one exists, the test that proves it. A row that was present in the first inventory was
found by reading the code only.

Known differences are listed in `rust/HANDOFF.md`, "State on 2026-12-23".

## Left out

Dropped by ADR (`rust/DECISIONS.md`), listed once:

| surface | ADR |
|---|---|
| AI chat, ACP, agent notes | ADR-002, ADR-008 |
| Cloud storage and cloud library source, collaboration, web-only surfaces | ADR-003 |
| Script layers section, code panel live JS preview | ADR-004, ADR-007, ADR-019 |
| Plugins, PPTX and draw.io export, mobile HUD, Goodies, S3 sync | ADR-006 |
| Slides/Present, statuses and variations sections, shader editor and Shader tab/effect editing, Storybook export, prototype video export | ADR-007 |

Assigned elsewhere, not inventoried: canvas context menu, icon picker and icon section, split view, several windows, guided tour.

## Not decided from the code

- ADR-008 keeps a "static HTML/CSS/Tailwind/JSX view". It does not say whether the Vue and React component sources (and their icon package select) stay; they are counted as missing in table 20.
- The TS code panel lets the user edit Design JSX and apply it ("Write JSX"). The Rust view is read-only. I read ADR-008 "static view" as dropping this (inference), so it has no row.
- Present rows were not exercised. Behaviour that only shows at run time (live preview while typing, keyboard focus order, disabled states, mixed values) is not covered.
- Inferred, not seen as a whole in code: the weight list for non-bundled fonts, and the lack of "show more" paging in design check.
- Design check (Lint tab) is in neither half's list; it is included as table 25.

## 1. Panel header and panel-wide controls

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Design / Code / Lint tabs | `src/components/PropertiesPanel.vue:61` | `rust/desktop/ui/panels.slint:5277` | - | - |
| Multi selection header (N selected), combine variants, mask, boolean menu | `src/components/DesignPanel.vue:185` | `rust/desktop/ui/panels.slint:1758` | - | - |
| Layer type menu (frame/group/section/component) | `src/components/DesignPanel.vue:225` | `rust/desktop/ui/u9p2.slint:78` | - | - |
| Instance actions: go to main, detach, push, reset all, reset layer | `src/components/DesignPanel.vue:305` | `rust/desktop/ui/panels.slint:1771` | - | - |
| Add variant button | `src/components/DesignPanel.vue:260` | `rust/desktop/ui/panels.slint:1747` | - | - |
| Instance library update button and menu | `src/components/DesignPanel.vue:286` | `rust/desktop/ui/u9.slint:1103` | - | - |
| Double-click the heading to rename the layer | `src/components/DesignPanel.vue:241` | ui/panels.slint; src/shell/panels.rs `heading_rename`; test: tests/u14.rs `a_double_click_on_the_heading_renames_the_layer` | - | - |
| Swap instance picker button (searchable) | `src/components/DesignPanel.vue:268` | ui/panels.slint:2348; ui/components.slint:510; src/shell/components/picker.rs:128,498; test: tests/u14.rs `the_header_swaps_an_instance` | - | - |
| Restore component layer (layer pasted over an instance layer) | `src/components/DesignPanel.vue:279` | src/shell/u4.rs `restore-layer`; test: tests/u14.rs `a_replaced_layer_gives_its_place_back` | - | - |
| Per-field "overridden" dot with reset-this-override (layout, size, fill, stroke, effects, text, radius, guides) | `src/components/properties/OverriddenMarker.vue:50` | ui/components.slint:467; ui/panels.slint:2863; src/shell/components/marks.rs:85,119; test: tests/u14.rs: a_marked_field_gives_its_own_value_back | - | - |
| Tooltips on icon buttons and fields (every IconButton/Tip) | `src/components/ui/button/IconButton.vue:5` | ui/tooltip.slint:69; ui/panels.slint:608; ui/number-field.slint:462; test: tests/u12.rs: tooltips_open_hop_and_close; tests/variables.rs: tooltips | - | - |

## 2. Nothing selected: page, variables, design memory, document; frame presets; scale

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Page background swatch, hex, opacity, picker | `src/components/properties/PageSection.vue:54` | `rust/desktop/ui/panels.slint:1830` | - | - |
| Page: apply variable mode menu and applied mode rows with remove | `src/components/properties/PageSection.vue:42` | `rust/desktop/ui/panels.slint:1859` | - | - |
| Variables section: counts, open dialog, empty state | `src/components/properties/VariablesSection.vue:29` | `rust/desktop/ui/panels.slint:1869` | - | - |
| Design memory section: summary, edit, create from document | `src/components/properties/design-memory/DesignMemorySection.vue:53` | `rust/desktop/ui/panels.slint:1936` | - | - |
| Design memory on selection: pin example, learn | `src/components/properties/design-memory/DesignMemorySelectionSection.vue:47` | `rust/desktop/ui/panels.slint:4592` | - | - |
| Document compression select | `src/components/properties/DocumentSection.vue:32` | `rust/desktop/ui/panels.slint:4608` | - | - |
| Frame tool presets, collapsible categories | `src/components/properties/frame-presets/FramePresetsSection.vue:13` | `rust/desktop/ui/panels.slint:1621` | - | - |
| Frame preset select on a selected frame | `src/components/properties/frame-presets/FramePresetSelect.vue:45` | `rust/desktop/ui/panels.slint:2501` | - | - |
| Scale panel: W, H, factor, 9-point anchor | `src/components/properties/scale/ScaleSection.vue:14` | `rust/desktop/ui/panels.slint:379` | - | - |

## 3. Position, align, constraints, mask

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| 6 align buttons, ignore auto layout | `src/components/properties/PositionSection.vue:60` | `rust/desktop/ui/panels.slint:2524` | - | - |
| More actions menu (tidy, distribute, pack) | `src/components/properties/AlignmentActionsMenu.vue:47` | `rust/desktop/ui/panels.slint:2558` | - | - |
| More actions menu: auto-arrange submenu and shortcut hints | `src/components/properties/AlignmentActionsMenu.vue:20` | src/shell/context_menu.rs `open_alignment_menu`; test: tests/u14.rs `the_alignment_menu_arranges_and_names_its_shortcuts` | - | - |
| X, Y, rotation, flip H/V, rotate 90 | `src/components/properties/PositionSection.vue:151` | `rust/desktop/ui/panels.slint:2593` | - | - |
| Constraints pin box and two selects | `src/components/properties/constraints/ConstraintsSection.vue:49` | `rust/desktop/ui/panels.slint:2638` | - | - |
| Mask type select | `src/components/properties/MaskSection.vue:13` | `rust/desktop/ui/panels.slint:3489` | - | - |

## 4. Layout and auto layout

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove auto layout, flow (none/vertical/horizontal/grid), wrap | `src/components/properties/layout/LayoutSection.vue:58` | `rust/desktop/ui/panels.slint:2761` | - | - |
| Text resizing control | `src/components/properties/layout/TextResizingControl.vue:22` | `rust/desktop/ui/panels.slint:2774` | - | - |
| W/H with Fixed/Hug/Fill menu, lock ratio, min/max limits add/remove | `src/components/properties/layout/size/SizeControls.vue:56` | `rust/desktop/ui/panels.slint:2910` | - | - |
| Direction, 3x3 alignment, gap + gap mode, cross gap, first on top, wrap alignment | `src/components/properties/layout/flex/FlexControls.vue:10` | `rust/desktop/ui/panels.slint:3032` | - | - |
| Arrow-key navigation inside the 3x3 alignment grid | `src/components/properties/layout/alignment/LayoutAlignmentControl.vue:90` | ui/align-grid.slint:58; ui/panels.slint:3145; test: tests/u12.rs: arrow_keys_move_in_the_alignment_grid | - | - |
| Padding (paired and four sides), clip content, strokes in layout, absolute position | `src/components/properties/layout/padding/PaddingControls.vue:102` | `rust/desktop/ui/panels.slint:3173` | - | - |
| Grid tracks, sizing, gaps, child placement and alignment | `src/components/properties/layout/grid/GridControls.vue:32` | `rust/desktop/ui/panels.slint:3089` | - | - |
| Multi selection: wrap in auto layout, flow, resizing, W/H, spacing, clip | `src/components/properties/selection/SelectionLayoutSection.vue:23` | `rust/desktop/ui/panels.slint:331` | - | - |
| Padding/gap field hover highlights that spacing on the canvas | `src/components/properties/layout/flex/FlexGapField.vue:21` | ui/panels.slint `SpacingArea`; src/shell/panels.rs `spacing_preview`; test: tests/u14.rs `a_spacing_field_shows_its_spacing_on_the_canvas` | - | - |

## 5. Appearance, polygon, star, arc

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Visibility toggle, blend mode, opacity | `src/components/properties/AppearanceSection.vue:91` | `rust/desktop/ui/panels.slint:1546` | - | - |
| Radius, independent corners, corner smoothing | `src/components/properties/AppearanceSection.vue:173` | `rust/desktop/ui/panels.slint:3325` | - | - |
| Point count, star ratio, arc start/sweep/ratio | `src/components/properties/AppearanceSection.vue:276` | `rust/desktop/ui/panels.slint:3441` | - | - |
| Right-click the eye to bind visibility to a variable or property; bound visibility row | `src/components/properties/visibility/VisibilityControl.vue:38` | ui/panels.slint:3383,3392; ui/components.slint:1272; src/shell/components/links.rs:80; test: tests/u14.rs `a_right_click_on_the_eye_binds_the_visibility` | - | - |

## 6. Number fields (used by every section)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Type a value or math expression, Enter commits, Escape cancels | `src/components/properties/VariableNumberField.vue:99` | `rust/desktop/src/shell/panels.rs:2914` | - | - |
| Drag (scrub) on a number field to change it, with live preview | `packages/vue/src/primitives/NumberField/NumberFieldRoot.vue:51` | ui/number-field.slint:27; src/shell/num.rs:297; test: tests/u12.rs: number_fields_scrub_step_and_restore, a_width_scrubs_steps_and_undoes_as_recorded | - | - |
| Arrow up/down (and Shift) stepping inside a field | `packages/vue/src/primitives/NumberField/NumberFieldRoot.vue:295` | src/shell/num.rs:236; test: tests/u12.rs: number_fields_scrub_step_and_restore | - | - |

## 7. Typography and text content

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Text style picker, font family, font settings button | `src/components/properties/TypographySection.vue:131` | `rust/desktop/ui/panels.slint:3535` | - | - |
| Weight, size, variable axes, optical size, line height, letter spacing | `src/components/properties/TypographySection.vue:202` | `rust/desktop/ui/panels.slint:3619` | - | - |
| Direction, horizontal/vertical align, B/I/U/S, link | `src/components/properties/TypographySection.vue:250` | `rust/desktop/ui/panels.slint:3731` | - | - |
| Case, truncation, max lines, list type, hanging, list/paragraph spacing and indent | `src/components/properties/TypographySection.vue:396` | `rust/desktop/ui/panels.slint:3795` | - | - |
| Weight list for installed/web fonts | `src/components/properties/TypographySection.vue:162` | src/shell/fonts.rs:196; src/shell/panels.rs:1503; test: tests/u14.rs `an_installed_font_lists_the_weights_it_has` (installed fonts; web fonts not tested) | - | - |
| OpenType feature switches and "More font features" | `src/components/properties/TypographySection.vue:480` | ui/fonts.slint:43; src/shell/fonts.rs:906; test: tests/u17.rs: opentype_features_and_styles_of_a_text | - | - |
| Missing-font warning icon in Typography | `src/components/properties/TypographySection.vue:136` | ui/panels.slint:3648; ui/fonts.slint:88; test: tests/u17.rs: a_missing_font_is_told_and_replaced | - | - |
| Content section: bind text content to a variable or component property (button + bound row) | `src/components/properties/text-content/TextContentSection.vue:5` | ui/panels.slint:2349; ui/components.slint:489; src/shell/components/links.rs:80; test: tests/u14.rs: a_layer_follows_a_property_and_lets_go, a_text_follows_a_variable_outside_a_component | - | - |

## 8. Fill, stroke, paint rows

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove/show-hide paint, hex, opacity, mixed note | `src/components/properties/FillSection.vue:187` | `rust/desktop/ui/panels.slint:3874` | - | - |
| Per-fill blend mode | `src/components/properties/FillSection.vue:67` | `rust/desktop/ui/panels.slint:3869` | - | - |
| Apply colour variable to a solid fill/stroke | `src/components/properties/FillSection.vue:290` | `rust/desktop/ui/panels.slint:785` | - | - |
| Drag to reorder fills, strokes, effects (drop line) | `src/components/properties/item-list/PropertyItemRow.vue:53` | ui/panels.slint:4004,4067,4219; src/shell/reorder.rs:27; test: tests/u12.rs: rows_reorder_by_drag | - | - |
| Stroke align, weight, sides and per-side weights | `src/components/properties/stroke/StrokeSection.vue:310` | `rust/desktop/ui/panels.slint:3967` | - | - |
| Stroke settings: cap, join, miter limit, dash and gap | `src/components/properties/stroke/StrokeSettingsPopover.vue:12` | `rust/desktop/ui/panels.slint:3960` | - | - |
| Dash on/off switch | `src/components/properties/stroke/StrokeDashControls.vue:24` | ui/panels.slint:4149; src/shell/dp.rs:3198; test: tests/paint.rs: stroke_paints | - | - |

## 9. Colour picker popover (solid)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Saturation/brightness area, hue and alpha sliders | `src/components/color-picker-panel/ColorPickerPanel.vue:10` | `rust/desktop/ui/panels.slint:5493` | - | - |
| RGB / HSL / HSB / OkHCL format select and channel fields | `src/components/color-picker-panel/FormatControls.vue:6` | `rust/desktop/src/shell/panels.rs:1864` | - | - |
| Eyedropper from canvas | `src/components/color-picker-panel/EyedropperButton.vue:46` | `rust/desktop/ui/panels.slint:5719` | - | - |
| Document colours swatches | `src/components/color-picker-panel/DocumentColorsSection.vue:12` | `rust/desktop/ui/panels.slint:5461` | - | - |
| HSL/HSB saturation and lightness/brightness sliders | `src/components/color-picker-panel/HslFields.vue:6` | ui/paint.slint:43; src/shell/paint/mod.rs:1687; test: tests/paint.rs: color_panel | - | - |
| OkHCL preview colour space and "clipped" warning | `src/components/color-picker-panel/OkhclFields.vue:96` | ui/paint.slint:339; test: tests/paint.rs: color_panel | - | - |

## 10. Gradient, mesh, image, shader tabs

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Solid / Linear / Image tabs | `src/components/fill-picker/FillPicker.vue:214` | `rust/desktop/ui/panels.slint:5404` | - | - |
| Gradient type select (linear, radial, angular, diamond) | `src/components/fill-picker/GradientEditor.vue:53` | ui/paint.slint:356; test: tests/paint.rs: gradient_flow | - | - |
| Select a gradient stop and edit its colour | `src/components/fill-picker/GradientEditor.vue:64` | src/shell/paint/fill.rs:253,288; test: tests/paint.rs: gradient_editor | - | - |
| Add / remove gradient stops | `src/components/fill-picker/GradientEditor.vue:90` | ui/paint.slint:417,449; src/shell/paint/fill.rs:262,276; test: tests/paint.rs: gradient_flow | - | - |
| Drag stops, per-stop position/hex/opacity list | `src/components/fill-picker/GradientEditor.vue:118` | ui/paint.slint:434; src/shell/paint/mod.rs:1672; test: tests/paint.rs: gradient_editor, gradient_flow | - | - |
| Gradient handles on the canvas while the picker is open | `src/components/properties/paint/gradient-edit.ts:9` | src/shell/canvas_input/edits.rs:36,96; test: tests/canvas_input.rs: gradient_handles | - | - |
| Gradient and image paints on strokes | `src/components/properties/stroke/StrokeSection.vue:216` | src/shell/paint/fill.rs:84,121; test: tests/paint.rs: stroke_paints | - | - |
| Mesh gradient editor (columns, rows, points) | `src/components/fill-picker/MeshEditor.vue:23` | ui/paint.slint:573; src/shell/paint/fill.rs:336; test: tests/paint.rs: mesh_editor | - | - |
| Image: choose/replace, stock photo, scale mode, tile scale, rotate 90, adjustments | `src/components/fill-picker/ImageFillPicker.vue:225` | `rust/desktop/ui/u8.slint:147` | - | - |
| Image AI: remove/replace background, generate fill | `src/components/fill-picker/ImageFillPickerAIActions.vue:43` | `rust/desktop/ui/u8.slint:153` | - | - |
| Image from URL field with Load button and error | `src/components/fill-picker/ImageFillPickerURLField.vue:70` | ui/paint.slint:812,833; src/shell/paint/mod.rs:1697; test: tests/paint.rs: image_picker | - | - |
| Crop image on canvas button | `src/components/fill-picker/ImageFillPicker.vue:189` | ui/paint.slint:861; src/shell/paint/image.rs:368; test: tests/canvas_input.rs: image_crop | - | - |

## 11. Effects

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove/hide, type select, expand, blend mode | `src/components/properties/EffectsSection.vue:131` | `rust/desktop/ui/panels.slint:4041` | - | - |
| Shadow X/Y/blur/spread, hex, opacity, colour variable; blur radius | `src/components/properties/EffectsSection.vue:317` | `rust/desktop/ui/panels.slint:4134` | - | - |
| Shadow colour swatch opens the colour picker | `src/components/properties/EffectsSection.vue:341` | ui/panels.slint:4314; test: tests/paint.rs: effect_settings | - | - |
| Noise settings (type, size, density, colours) | `src/components/properties/effects/NoiseSettings.vue:6` | ui/panels.slint:1833-1844; test: tests/paint.rs: effect_settings | - | - |
| Texture settings (grain size, radius, clip to shape) | `src/components/properties/effects/TextureSettings.vue:30` | ui/panels.slint:1882-1916; test: tests/paint.rs: effect_settings | - | - |

## 12. Selection colours, shared styles, layout guides

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Selection colours: hex and opacity | `src/components/properties/selection/SelectionColorsSection.vue:30` | `rust/desktop/ui/panels.slint:4202` | - | - |
| Selection colour swatch opens the colour picker | `src/components/properties/selection/SelectionColorsSection.vue:42` | ui/paint-swatch.slint:23; test: tests/paint.rs: selection_colors | - | - |
| Pick / create a shared style (fill, stroke, effect, text, grid) | `src/components/properties/shared-style/SharedStyleField.vue:65` | ui/paint.slint:1016,1100; src/shell/paint/styles.rs:46,76; ui/panels.slint:3983-4000; test: tests/paint.rs: shared_styles | - | - |
| Edit style definition (name, description, colour, number) | `src/components/properties/shared-style/StyleDefinitionRow.vue:112` | ui/panels.slint:1672,1700-1702,1731; src/shell/paint/styles.rs:172; test: tests/paint.rs: shared_styles (text) | - | - |
| Text style: create new text style from selection | `src/components/properties/shared-style/SharedStyleField.vue:85` | ui/panels.slint:1737-1738,3633; src/shell/dp.rs:1493; test: tests/paint.rs: shared_styles (creates the text style through the editor, not this button) | - | - |
| Layout guides: add, pattern, count/type/size/offset/gutter, colour, opacity, show, remove | `src/components/properties/layout/guides/LayoutGridSection.vue:239` | `rust/desktop/ui/panels.slint:4225` | - | - |

## 13. Variable binding and variable modes

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Bind number fields (size, radius, padding, gap, opacity, type, effects); picker with search and detach | `src/components/properties/VariableNumberField.vue:17` | `rust/desktop/ui/u4.slint:1520` | - | - |
| Create a new variable from the current value inside the binding picker | `src/components/properties/VariableNumberField.vue:151` | ui/variables.slint:2459-2511; src/shell/variables/binding.rs:356; test: tests/variables.rs: bindings | - | - |
| Deleted-variable "?" mark and unresolved-variable label | `src/components/ui/binding/DeletedVariableMark.vue:12` | ui/number-field.slint:124,315,390; test: tests/variables.rs: bindings | - | - |
| Bound state shown as a named pill (variable name and value) | `src/components/ui/binding/BindingPill.vue:8` | ui/number-field.slint:96,313; test: tests/variables.rs: bindings | - | - |
| Bind layout-guide count/size/offset/gutter to variables | `src/components/properties/layout/guides/LayoutGridSection.vue:8` | ui/panels.slint:4457-4527; test: tests/variables.rs: bindings | - | - |
| Appearance/page variable mode menu and mode rows | `src/components/properties/variable-modes/VariableModeMenu.vue:56` | `rust/desktop/ui/u4.slint:1662`; `rust/desktop/ui/variables.slint:3316`; test: tests/variables.rs: mode_menu_headings | - | - |

## 14. Components, variants, instances

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Component description and documentation link with URL check | `src/components/properties/component-properties/ComponentDocumentationFields.vue:55` | `rust/desktop/ui/panels.slint:2087` | - | - |
| Annotation text and remove | `src/components/properties/component-properties/AnnotationSection.vue:106` | `rust/desktop/ui/panels.slint:2168` | - | - |
| Annotation category list | `src/components/properties/component-properties/AnnotationSection.vue:30` | src/shell/components/annotations.rs:22,81 (same source as web: the document's categories); test: tests/u14.rs: an_annotation_keeps_its_category_when_its_text_changes | - | - |
| Instance variant selects and variant value fields with duplicate warning | `src/components/properties/component-properties/variant/VariantAuthoringSection.vue:80` | `rust/desktop/ui/panels.slint:2251` | - | - |
| Instance component properties: boolean switch, text field, instance-swap select | `src/components/properties/component-properties/ComponentPropertyControl.vue:45` | src/shell/components/instance.rs:119,359; ui/components.slint:1256; test: tests/u14.rs: a_switch_turns_a_boolean_property, typing_in_a_text_property_is_one_step, a_swap_property_is_picked_by_searching | - | - |
| Exposed nested instance groups on an instance | `src/components/properties/component-properties/ExposedInstanceGroup.vue:2` | src/shell/components/instance.rs:36; ui/components.slint:587; test: tests/u14.rs: an_exposed_instance_shows_its_properties_on_the_outer_one | - | - |
| Instance slot rows: add instances, reset, delete contents, limits popover, select layers | `src/components/properties/component-properties/slot/SlotPropertyRow.vue:77` | ui/components.slint:634-669; src/shell/components/slots.rs:71,169; test: tests/u14.rs: a_slot_takes_instances_and_gives_them_back, a_slot_says_which_limits_it_breaks | - | - |
| Create component property (Text, Boolean, Instance swap), rename, default, delete | `src/components/properties/component-properties/ComponentPropertyListSection.vue:123` | `rust/desktop/ui/panels.slint:2261` | - | - |
| Variant property rows: add property, rename, value list add/rename/reorder/remove, conflict "Select variants" | `src/components/properties/component-properties/variant/VariantValueList.vue:140` | src/shell/components/variants.rs:30,51; test: tests/u14.rs: a_set_gets_a_variant_property_and_new_values, variant_values_reorder_by_drag, variants_that_share_their_values_are_named_and_selected | - | - |
| Nested instances: expose/hide popover | `src/components/properties/component-properties/ComponentPropertyListSection.vue:37` | ui/components.slint:974-988; test: tests/u14.rs: a_component_exposes_and_hides_its_nested_instances | - | - |
| Link a layer inside a component to a property (apply button, bound row, go to property, detach, used-in layers list) | `src/components/properties/component-properties/PropertyBindButton.vue:33` | ui/components.slint:489; src/shell/components/links.rs:80,104; test: tests/u14.rs: a_layer_follows_a_property_and_lets_go | - | - |
| Reorder component properties by drag | `src/components/properties/component-properties/ComponentPropertyListSection.vue:85` | src/shell/components/properties.rs:106; test: tests/u14.rs: properties_reorder_by_drag | - | - |

## 15. Slots authoring and behaviour

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Create slot, rename, description, min/max, preferred instances, preferred only, remove | `src/components/properties/component-properties/slot/SlotAuthoringSection.vue:56` | `rust/desktop/ui/panels.slint:1957` | - | - |
| Preferred instance picker thumbnails and search | `src/components/properties/component-properties/slot/SlotSettingsPopover.vue:155` | src/shell/components/picker.rs:303; test: tests/u14.rs: a_component_sets_what_its_slot_takes | - | - |
| Add / remove behaviour (7 kinds) | `src/components/properties/component-properties/behaviour/BehaviourSection.vue:115` | `rust/desktop/ui/panels.slint:2395` | - | - |
| Behaviour parts: bind slots/properties/text, boolean value mapping, number min/max/step, More options | `src/components/properties/component-properties/behaviour/BehaviourRow.vue:123` | src/shell/components/behaviour.rs:480; ui/components.slint:1303; test: tests/u14.rs: a_switch_binds_the_variants_that_mean_on_and_off, a_slider_has_a_range_and_makes_its_slots | - | - |
| Behaviour states mapping and completeness / next-step message | `src/components/properties/component-properties/behaviour/BehaviourStates.vue:50` | src/shell/components/behaviour.rs:452-462; test: tests/u14.rs: a_button_draws_its_states_with_variants | - | - |

## 16. Prototype section (properties panel)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove interaction, trigger, delay, action, destination, animation, duration, overflow, scroll behaviour, inherited count, play | `src/components/properties/prototype/PrototypeSection.vue:286` | `rust/desktop/ui/panels.slint:4447` | - | - |
| Easing select, custom bezier and spring fields | `src/components/properties/prototype/PrototypeSection.vue:153` | src/shell/prototype/section.rs:79,731; test: tests/prototype.rs: easing_curve_and_spring_fields | - | - |
| Set variable: variable + value editor (number/text/boolean/colour/expression) | `src/components/properties/prototype/PrototypeValueEditor.vue:37` | src/shell/prototype/section.rs:56; ui/panels.slint:850; test: tests/prototype.rs: set_variable_writes_every_kind | - | - |
| Set variable mode: collection + mode selects | `src/components/properties/prototype/PrototypeSection.vue:400` | src/shell/prototype/section.rs:57; test: tests/prototype.rs: set_variable_mode_picks_collection_and_mode | - | - |
| Conditional: condition blocks, else, add/remove | `src/components/properties/prototype/PrototypeSection.vue:462` | src/shell/prototype/section.rs:58; test: tests/prototype.rs: conditions_are_added_and_removed | - | - |
| Inherited-interactions row selects the main component; "no frames" and "overflow needs clip" hints | `src/components/properties/prototype/PrototypeSection.vue:42` | ui/panels.slint:909; src/shell/prototype/section.rs:187; test: tests/prototype.rs: hints_and_the_inherited_row | - | - |

## 17. Sticky, shape with text, connector sections

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Sticky: colour swatches, text size, typeface, show author | `src/components/properties/sticky/StickyControls.vue:107` | ui/boards.slint; src/shell/boards.rs; src/render.rs `show_hints`; test: tests/u17.rs `sticky_shape_and_connector_controls`; tests/left.rs | - | - |
| Shape with text: shape kind picker, fill/line palettes, transparent/dashed, text size, typeface | `src/components/properties/shape-with-text/ShapeWithTextControls.vue:19` | ui/boards.slint:130-173; ui/panels.slint:2659; test: tests/u17.rs: sticky_shape_and_connector_controls, a_shape_edits_the_typography_of_its_label | - | - |
| Connector: line type, start/end caps, colour, thick, dashed | `src/components/properties/connector/ConnectorControls.vue:128` | ui/boards.slint:177-205; test: tests/u17.rs: sticky_shape_and_connector_controls | - | - |

## 18. Browser snapshot section

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Address, device preset, refresh, open in browser, refreshed time, error | `src/components/properties/browser-node/BrowserNodeFields.vue:151` | `rust/desktop/ui/u7.slint:567` | - | - |

## 19. Export section

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove setting, format, scale field, quality, HTML options popover | `src/components/properties/ExportSection.vue:197` | `rust/desktop/ui/panels.slint:4618` | - | - |
| Export button, preview toggle and rendering state, sRGB and PDF notes | `src/components/properties/ExportSection.vue:275` | `rust/desktop/ui/panels.slint:4756` | - | - |
| Scale preset dropdown (0.5x, 1x, 2x ...) | `src/components/properties/ExportScaleInput.vue:101` | ui/panels.slint:4662; src/shell/exports.rs:16; test: tests/u17.rs: export_scales_and_mixed_settings | - | - |
| "Mixed" note when selected layers have different export settings | `src/components/properties/ExportSection.vue:201` | ui/panels.slint:4647; src/shell/exports.rs:50; test: tests/u17.rs: export_scales_and_mixed_settings | - | - |

## 20. Code panel

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Source select Design JSX / HTML+CSS, CSS/Tailwind, copy, export HTML + options, empty and error states | `src/components/CodePanel.vue:143` | `rust/desktop/ui/panels.slint:4924` | - | - |
| Vue and React component sources (check ADR-008 wording) | `src/components/CodePanel.vue:144` | src/shell/code.rs:1406-1411; ui/panels.slint:4844; test: tests/u17.rs: the_code_panel_shows_code_in_four_forms | - | - |
| Icon package select (Vue/React) | `src/components/CodePanel.vue:502` | ui/panels.slint:4888-4907; test: tests/u17.rs: the_code_panel_shows_code_in_four_forms | - | - |
| Syntax highlighting and line numbers | `src/components/code-editor/CodeViewer.vue:39` | ui/code-view.slint:2; src/shell/code.rs:1131; test: tests/u17.rs: the_code_panel_shows_code_in_four_forms, code_folds_and_shows_what_the_check_found | - | - |

## 21. Variables dialog

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Collections list, create collection, search, type filter, create variable, expand, close, empty states | `src/components/variables/TokensPanel.vue:376` | `rust/desktop/ui/u4.slint:268` | - | - |
| Table with name, CSS name and mode columns; rename; value inspector; scopes; description; delete variable | `src/components/variables/TokenTable.vue:234` | `rust/desktop/ui/u4.slint:267` | - | - |
| Add mode, copy stylesheet, stylesheet view | `src/components/variables/CollectionInspector.vue:52` | `rust/desktop/ui/u4.slint:272` | - | - |
| Rename and delete a collection | `src/components/variables/CollectionInspector.vue:233` | ui/variables.slint:1231; src/shell/variables/actions.rs:190,731; test: tests/variables.rs: collections_and_modes | - | - |
| Rename, delete, duplicate, set-default mode | `src/components/variables/CollectionInspector.vue:55` | ui/variables.slint:1275,1288; src/shell/variables/actions.rs:784; test: tests/variables.rs: collections_and_modes | - | - |
| Mode condition (applies when: width, custom), attribute name | `src/components/variables/CollectionInspector.vue:337` | ui/variables.slint:1294; src/shell/variables/actions.rs:494,798; test: tests/variables.rs: collections_and_modes | - | - |
| Groups sidebar, group headings, move to group, new group | `src/components/variables/TokenSidebar.vue:64` | src/shell/variables/actions.rs:218; test: tests/variables.rs: groups_search_and_filter, table_rows | - | - |
| Row right-click menu (rename, duplicate, move, delete) and multi-select bulk inspector | `src/components/variables/TokenRowMenu.vue:3` | src/shell/variables/menus.rs:234; src/shell/variables/actions.rs:275; test: tests/variables.rs: table_rows | - | - |
| Drag to reorder variables | `src/components/variables/TokenTable.vue:211` | src/shell/reorder.rs:27; test: tests/u12.rs: rows_reorder_by_drag | - | - |
| Edit a value by double-clicking the table cell | `src/components/variables/TokenTable.vue:181` | ui/variables.slint:1112; test: tests/variables.rs: table_rows | - | - |
| Colour variable picker (values are hex text only) | `src/components/variables/TokenInspector.vue:407` | src/shell/variables/color.rs:22; test: tests/variables.rs: inspector_values | - | - |
| Alias a value to another variable (use variable, detach) | `src/components/variables/TokenInspector.vue:481` | ui/variables.slint:1433; src/shell/variables/color.rs:38; test: tests/variables.rs: inspector_values | - | - |
| Formulas, CSS expressions, number unit | `src/components/variables/TokenCSSExpression.vue:21` | src/shell/variables/formula.rs:82; src/shell/variables/complete.rs:1; src/shell/variables/menus.rs:177; test: tests/variables.rs: formulas_and_expressions, inspector_values, references_as_one_piece, completion_list, percentages | - | - |
| Hidden-from-publishing checkbox, library-collection badge | `src/components/variables/TokenInspector.vue:516` | ui/variables.slint:1538; src/shell/variables/actions.rs:258; test: tests/variables.rs: inspector_values, library_badge | - | - |
| Import design tokens (file/folder, mapping dialog, skipped list) | `src/components/variables/TokenImportDialog.vue:320` | ui/variables.slint:2761-2918; src/shell/variables/import.rs:168-212; test: tests/variables.rs: import_and_export; tests/canvas_input.rs: token_files_start_the_import | - | - |
| Export design tokens (DTCG archive) / copy as CSS or Tailwind | `src/components/variables/TokenOutput.vue:94` | src/shell/variables/menus.rs:204-206,473; test: tests/variables.rs: import_and_export | - | - |
| CSS file sync menu, drift status, review-changes dialog | `src/components/variables/TokenCSSSyncMenu.vue:93` | ui/variables.slint:3087; src/shell/variables/sync.rs:68; test: tests/variables.rs: stylesheet_sync, stylesheet_watch | - | - |

## 22. Fonts: picker, replace, banners

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Font list with search, preview in own face, source tag, selected tick | `src/components/font-picker/FontPicker.vue:71` | `rust/desktop/ui/panels.slint:5908` | - | - |
| Keyboard navigation and empty/"no fonts" states in the font list | `packages/vue/src/primitives/FontPicker/FontPickerRoot.vue:4` | ui/fonts.slint:105; test: tests/u17.rs: the_font_list_by_keyboard | - | - |
| "Replace fonts..." footer and Replace fonts dialog | `src/components/fonts/ReplaceFontsDialog.vue:107` | ui/fonts.slint:478; src/shell/fonts.rs:1298; test: tests/u17.rs: a_missing_font_is_told_and_replaced | - | - |
| Missing-font banner (expand, select affected layers, retry) | `src/components/font-status/FontStatusBanner.vue:46` | ui/fonts.slint:337; src/shell/fonts.rs:1239; test: tests/u17.rs: a_missing_font_is_told_and_replaced | - | - |
| Wide-gamut (Display P3) banner | `src/components/canvas/ColorSpaceBanner.vue:29` | ui/states.slint:2; src/shell/states.rs:17; test: tests/u18a.rs: a_wide_gamut_document_says_once_that_it_shows_in_srgb | - | - |

## 23. Assets panel and libraries

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Search, grid/list, groups, loading/error/empty, library button with update count | `src/components/assets-panel/AssetsPanel.vue:354` | `rust/desktop/ui/u9.slint:822` | - | - |
| Card/row: details dialog, right-click menu, insert, docs link, drag to canvas | `src/components/assets-panel/AssetsPanel.vue:407` | `rust/desktop/ui/u9.slint:1204` | - | - |
| Manage libraries: browse, enable, prefer, updates, update all, show all pages | `src/components/libraries/LibraryManagerDialog.vue:199` | `rust/desktop/ui/u9.slint:1499` | - | - |
| Missing libraries relink | `src/components/libraries/MissingLibraries.vue:69` | `rust/desktop/ui/u9.slint:1680` | - | - |
| Publish library dialog | `src/components/libraries/PublishLibraryDialog.vue:148` | `rust/desktop/ui/u9.slint:2007` | - | - |
| Update review: side by side, overlay slider, instance stepping, update one/all | `src/components/libraries/review/LibraryUpdateReviewDialog.vue:239` | `rust/desktop/ui/u9.slint:2345` | - | - |

## 24. Design memory dialog

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Tabs, remove rule, add/remove decision, show/unpin example, delete memory | `src/components/design-memory/DesignMemoryDialog.vue:43` | `rust/desktop/ui/u4.slint:2543` | - | - |
| Rules: add value / pick colour, enforcement level, "from design system" | `src/components/design-memory/DesignMemoryDialogRules.vue:68` | ui/memory.slint:138; src/shell/memory.rs:501; test: tests/u17.rs: the_design_memory_is_edited_and_learned | - | - |
| Decisions: edit text, move up/down, agent badge | `src/components/design-memory/DesignMemoryDialogDecisions.vue:50` | ui/memory.slint:286-295; src/shell/memory.rs:492,700; test: tests/u17.rs: the_design_memory_is_edited_and_learned | - | - |
| Learn from selection: checklist of proposed values | `src/components/design-memory/DesignMemoryDialogLearn.vue:64` | ui/memory.slint:447,470; src/shell/memory.rs:441,522; test: tests/u17.rs: the_design_memory_is_edited_and_learned | - | - |

## 25. Design check (Lint tab; in neither half, included here)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Scope page/selection/document, severity counts and filters, groups, open issue, fix, fix all, allow | `src/components/design-check/DesignCheckPanel.vue:52` | `rust/desktop/ui/u4.slint:2811` | - | - |
| Rules menu presets and "turn on N rules" | `src/components/design-check/DesignCheckRulesMenu.vue:19` | ui/design-check.slint:460-486; src/shell/design_check.rs:38,966; test: tests/u17.rs: the_design_check_marks_fixes_and_turns_off_rules | - | - |
| Turn off a rule from a group menu | `src/components/design-check/IssueGroup.vue:86` | src/shell/design_check.rs:982,999; test: tests/u17.rs: the_design_check_marks_fixes_and_turns_off_rules | - | - |
| Hover an issue to highlight the layer on canvas | `src/components/design-check/DesignCheckPanel.vue:109` | ui/design-check.slint:161; test: tests/u17.rs: the_design_check_marks_fixes_and_turns_off_rules | - | - |
| "Show more" paging and "Clear filters" button | `src/components/design-check/IssueGroup.vue:34` | ui/design-check.slint:318,372; test: tests/u17.rs: the_design_check_marks_fixes_and_turns_off_rules | - | - |

DONE
