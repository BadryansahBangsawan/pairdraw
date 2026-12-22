# Lane INV-B: what the native app lacks (properties, pickers, variables, assets, code, export, image fill)

## Counts

164 rows: **76 present, 16 partial, 72 missing**.

"Present" means a wired control for the behaviour was found in the code; it was not clicked, and the app was not built or run.
Second-search check: every MISSING row was searched again in `rust/desktop/src` and `rust/desktop/ui`; hits were read and are unrelated, or are noted in the row.

## The 15 most noticeable gaps, in order

1. Gradients are barely editable: clicking a stop does nothing (`rust/desktop/src/shell/panels.rs:4667`), colour edits always go to the first stop, stops cannot be added, removed or moved, only linear exists, no canvas handles.
2. No tooltips on any icon button or field.
3. Number fields have no drag-to-scrub and no arrow-key stepping.
4. Instances expose only variant selects: no boolean, text or instance-swap controls, no swap button, no exposed nested instances, no slot rows.
5. Component properties cannot be connected to layers; variant properties and values cannot be managed; nested instances cannot be exposed.
6. Sticky, shape-with-text and connector layers have no settings section.
7. Variables dialog cannot rename or delete collections or modes (callbacks declared, never called).
8. Variables dialog lacks groups, row menu, multi-select, duplicate, reorder, in-cell editing, colour picker and aliases.
9. Prototype "Set variable", "Set variable mode" and "Conditional" can be chosen but have no fields; no easing or spring.
10. Token import reads only `--name: #hex` lines; no import dialog, DTCG, or CSS file sync.
11. Fonts: no missing-font banner or warning, no Replace fonts, no OpenType features.
12. Image and linear gradient tabs do nothing on strokes; Mesh is greyed out.
13. Fills, strokes and effects cannot be reordered; shadow and selection colour swatches open no picker; Noise and Texture effects have only a Radius field.
14. Instance overrides are not marked and cannot be reset per field; bound variables show no name.
15. Behaviours can only be added or removed, not configured.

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
| Double-click the heading to rename the layer | `src/components/DesignPanel.vue:241` | MISSING | double-click on the layer name in the right panel does nothing | S |
| Swap instance picker button (searchable) | `src/components/DesignPanel.vue:268` | MISSING | an instance cannot be swapped to another component from the panel | M |
| Restore component layer (layer pasted over an instance layer) | `src/components/DesignPanel.vue:279` | MISSING | no way to give the place back to the component | S |
| Per-field "overridden" dot with reset-this-override (layout, size, fill, stroke, effects, text, radius, guides) | `src/components/properties/OverriddenMarker.vue:50` | MISSING | in an instance you cannot see or undo which field was changed | M |
| Tooltips on icon buttons and fields (every IconButton/Tip) | `src/components/ui/button/IconButton.vue:5` | MISSING | hovering any icon in the panels shows no name or shortcut | M |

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
| More actions menu: auto-arrange submenu and shortcut hints | `src/components/properties/AlignmentActionsMenu.vue:20` | PARTIAL `rust/desktop/src/shell/dp.rs:1702`: only tidy/distribute/pack entries | the menu is short; auto-arrange spread/layout choices are absent | M |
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
| Arrow-key navigation inside the 3x3 alignment grid | `src/components/properties/layout/alignment/LayoutAlignmentControl.vue:90` | PARTIAL `rust/desktop/ui/panels.slint:3015`: no key handling on the cells | the grid cannot be driven by keyboard | S |
| Padding (paired and four sides), clip content, strokes in layout, absolute position | `src/components/properties/layout/padding/PaddingControls.vue:102` | `rust/desktop/ui/panels.slint:3173` | - | - |
| Grid tracks, sizing, gaps, child placement and alignment | `src/components/properties/layout/grid/GridControls.vue:32` | `rust/desktop/ui/panels.slint:3089` | - | - |
| Multi selection: wrap in auto layout, flow, resizing, W/H, spacing, clip | `src/components/properties/selection/SelectionLayoutSection.vue:23` | `rust/desktop/ui/panels.slint:331` | - | - |
| Padding/gap field hover highlights that spacing on the canvas | `src/components/properties/layout/flex/FlexGapField.vue:21` | MISSING | hovering a padding or gap field shows nothing on the canvas | M |

## 5. Appearance, polygon, star, arc

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Visibility toggle, blend mode, opacity | `src/components/properties/AppearanceSection.vue:91` | `rust/desktop/ui/panels.slint:1546` | - | - |
| Radius, independent corners, corner smoothing | `src/components/properties/AppearanceSection.vue:173` | `rust/desktop/ui/panels.slint:3325` | - | - |
| Point count, star ratio, arc start/sweep/ratio | `src/components/properties/AppearanceSection.vue:276` | `rust/desktop/ui/panels.slint:3441` | - | - |
| Right-click the eye to bind visibility to a variable or property; bound visibility row | `src/components/properties/visibility/VisibilityControl.vue:38` | MISSING | visibility cannot be linked to a boolean variable or component property | M |

## 6. Number fields (used by every section)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Type a value or math expression, Enter commits, Escape cancels | `src/components/properties/VariableNumberField.vue:99` | `rust/desktop/src/shell/panels.rs:2914` | - | - |
| Drag (scrub) on a number field to change it, with live preview | `packages/vue/src/primitives/NumberField/NumberFieldRoot.vue:51` | MISSING | dragging a field label/value does nothing; every change must be typed | L |
| Arrow up/down (and Shift) stepping inside a field | `packages/vue/src/primitives/NumberField/NumberFieldRoot.vue:295` | MISSING | arrow keys do not step the value | S |

## 7. Typography and text content

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Text style picker, font family, font settings button | `src/components/properties/TypographySection.vue:131` | `rust/desktop/ui/panels.slint:3535` | - | - |
| Weight, size, variable axes, optical size, line height, letter spacing | `src/components/properties/TypographySection.vue:202` | `rust/desktop/ui/panels.slint:3619` | - | - |
| Direction, horizontal/vertical align, B/I/U/S, link | `src/components/properties/TypographySection.vue:250` | `rust/desktop/ui/panels.slint:3731` | - | - |
| Case, truncation, max lines, list type, hanging, list/paragraph spacing and indent | `src/components/properties/TypographySection.vue:396` | `rust/desktop/ui/panels.slint:3795` | - | - |
| Weight list for installed/web fonts | `src/components/properties/TypographySection.vue:162` | PARTIAL `rust/desktop/src/shell/panels.rs:2098`: faces read from bundled fonts only; other families get a fixed standard list (inferred from code) | weights offered may not match the chosen system font | S |
| OpenType feature switches and "More font features" | `src/components/properties/TypographySection.vue:480` | MISSING | ligatures, tabular figures, stylistic sets cannot be toggled | M |
| Missing-font warning icon in Typography | `src/components/properties/TypographySection.vue:136` | MISSING | a layer with a missing font looks normal in the panel | S |
| Content section: bind text content to a variable or component property (button + bound row) | `src/components/properties/text-content/TextContentSection.vue:5` | MISSING | text content cannot be linked to a string variable or property | M |

## 8. Fill, stroke, paint rows

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove/show-hide paint, hex, opacity, mixed note | `src/components/properties/FillSection.vue:187` | `rust/desktop/ui/panels.slint:3874` | - | - |
| Per-fill blend mode | `src/components/properties/FillSection.vue:67` | `rust/desktop/ui/panels.slint:3869` | - | - |
| Apply colour variable to a solid fill/stroke | `src/components/properties/FillSection.vue:290` | `rust/desktop/ui/panels.slint:785` | - | - |
| Drag to reorder fills, strokes, effects (drop line) | `src/components/properties/item-list/PropertyItemRow.vue:53` | MISSING | paint and effect order cannot be changed | M |
| Stroke align, weight, sides and per-side weights | `src/components/properties/stroke/StrokeSection.vue:310` | `rust/desktop/ui/panels.slint:3967` | - | - |
| Stroke settings: cap, join, miter limit, dash and gap | `src/components/properties/stroke/StrokeSettingsPopover.vue:12` | `rust/desktop/ui/panels.slint:3960` | - | - |
| Dash on/off switch | `src/components/properties/stroke/StrokeDashControls.vue:24` | PARTIAL `rust/desktop/ui/panels.slint:3993`: only Dash and Gap number fields, no switch | no one-click dashed stroke | S |

## 9. Colour picker popover (solid)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Saturation/brightness area, hue and alpha sliders | `src/components/color-picker-panel/ColorPickerPanel.vue:10` | `rust/desktop/ui/panels.slint:5493` | - | - |
| RGB / HSL / HSB / OkHCL format select and channel fields | `src/components/color-picker-panel/FormatControls.vue:6` | `rust/desktop/src/shell/panels.rs:1864` | - | - |
| Eyedropper from canvas | `src/components/color-picker-panel/EyedropperButton.vue:46` | `rust/desktop/ui/panels.slint:5719` | - | - |
| Document colours swatches | `src/components/color-picker-panel/DocumentColorsSection.vue:12` | `rust/desktop/ui/panels.slint:5461` | - | - |
| HSL/HSB saturation and lightness/brightness sliders | `src/components/color-picker-panel/HslFields.vue:6` | PARTIAL `rust/desktop/ui/panels.slint:5725`: number inputs only | no sliders in HSL/HSB mode | S |
| OkHCL preview colour space and "clipped" warning | `src/components/color-picker-panel/OkhclFields.vue:96` | MISSING | out-of-gamut colour is shown without warning | S |

## 10. Gradient, mesh, image, shader tabs

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Solid / Linear / Image tabs | `src/components/fill-picker/FillPicker.vue:214` | `rust/desktop/ui/panels.slint:5404` | - | - |
| Gradient type select (linear, radial, angular, diamond) | `src/components/fill-picker/GradientEditor.vue:53` | MISSING | only linear gradients can be made | M |
| Select a gradient stop and edit its colour | `src/components/fill-picker/GradientEditor.vue:64` | PARTIAL `rust/desktop/src/shell/panels.rs:4667`: callback is empty; set_paint_color writes only the first stop (stops.first_mut) | clicking a stop does nothing and colour changes always hit the first stop | M |
| Add / remove gradient stops | `src/components/fill-picker/GradientEditor.vue:90` | MISSING | a gradient is stuck at 2 stops | M |
| Drag stops, per-stop position/hex/opacity list | `src/components/fill-picker/GradientEditor.vue:118` | MISSING | stops cannot be moved | M |
| Gradient handles on the canvas while the picker is open | `src/components/properties/paint/gradient-edit.ts:9` | MISSING | gradient direction/length cannot be changed | L |
| Gradient and image paints on strokes | `src/components/properties/stroke/StrokeSection.vue:216` | MISSING | Linear/Image tabs on a stroke do nothing (set_paint_kind handles fills only) | M |
| Mesh gradient editor (columns, rows, points) | `src/components/fill-picker/MeshEditor.vue:23` | MISSING (tab drawn disabled, panels.slint:5405) | Mesh tab is greyed out | L |
| Image: choose/replace, stock photo, scale mode, tile scale, rotate 90, adjustments | `src/components/fill-picker/ImageFillPicker.vue:225` | `rust/desktop/ui/u8.slint:147` | - | - |
| Image AI: remove/replace background, generate fill | `src/components/fill-picker/ImageFillPickerAIActions.vue:43` | `rust/desktop/ui/u8.slint:153` | - | - |
| Image from URL field with Load button and error | `src/components/fill-picker/ImageFillPickerURLField.vue:70` | MISSING | cannot paste an image address | M |
| Crop image on canvas button | `src/components/fill-picker/ImageFillPicker.vue:189` | MISSING | Crop mode can be picked but the crop cannot be adjusted | M |

## 11. Effects

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove/hide, type select, expand, blend mode | `src/components/properties/EffectsSection.vue:131` | `rust/desktop/ui/panels.slint:4041` | - | - |
| Shadow X/Y/blur/spread, hex, opacity, colour variable; blur radius | `src/components/properties/EffectsSection.vue:317` | `rust/desktop/ui/panels.slint:4134` | - | - |
| Shadow colour swatch opens the colour picker | `src/components/properties/EffectsSection.vue:341` | MISSING | shadow colour can only be typed as hex | S |
| Noise settings (type, size, density, colours) | `src/components/properties/effects/NoiseSettings.vue:6` | PARTIAL `rust/desktop/src/shell/dp.rs:3654`: only one "Radius" field, which writes noise size | type, density and colours cannot be changed | M |
| Texture settings (grain size, radius, clip to shape) | `src/components/properties/effects/TextureSettings.vue:30` | PARTIAL `rust/desktop/src/shell/dp.rs:3661`: only Radius | grain size and clip-to-shape cannot be changed | M |

## 12. Selection colours, shared styles, layout guides

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Selection colours: hex and opacity | `src/components/properties/selection/SelectionColorsSection.vue:30` | `rust/desktop/ui/panels.slint:4202` | - | - |
| Selection colour swatch opens the colour picker | `src/components/properties/selection/SelectionColorsSection.vue:42` | MISSING | clicking the swatch does nothing | S |
| Pick / create a shared style (fill, stroke, effect, text, grid) | `src/components/properties/shared-style/SharedStyleField.vue:65` | PARTIAL `rust/desktop/ui/panels.slint:3501`: plain menu, no search | long style lists cannot be searched | S |
| Edit style definition (name, description, colour, number) | `src/components/properties/shared-style/StyleDefinitionRow.vue:112` | MISSING | an existing style cannot be renamed or changed | M |
| Text style: create new text style from selection | `src/components/properties/shared-style/SharedStyleField.vue:85` | MISSING | no + / create button for text styles | S |
| Layout guides: add, pattern, count/type/size/offset/gutter, colour, opacity, show, remove | `src/components/properties/layout/guides/LayoutGridSection.vue:239` | `rust/desktop/ui/panels.slint:4225` | - | - |

## 13. Variable binding and variable modes

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Bind number fields (size, radius, padding, gap, opacity, type, effects); picker with search and detach | `src/components/properties/VariableNumberField.vue:17` | `rust/desktop/ui/u4.slint:1520` | - | - |
| Create a new variable from the current value inside the binding picker | `src/components/properties/VariableNumberField.vue:151` | MISSING | you must make the variable in the dialog first | M |
| Deleted-variable "?" mark and unresolved-variable label | `src/components/ui/binding/DeletedVariableMark.vue:12` | MISSING | a binding to a deleted variable looks normal | S |
| Bound state shown as a named pill (variable name and value) | `src/components/ui/binding/BindingPill.vue:8` | PARTIAL `rust/desktop/ui/panels.slint:666`: only a tinted field and blue diamond | the user cannot see which variable is bound without opening the picker | M |
| Bind layout-guide count/size/offset/gutter to variables | `src/components/properties/layout/guides/LayoutGridSection.vue:8` | MISSING | guide numbers cannot use variables | S |
| Appearance/page variable mode menu and mode rows | `src/components/properties/variable-modes/VariableModeMenu.vue:56` | `rust/desktop/ui/u4.slint:1662` | - | - |

## 14. Components, variants, instances

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Component description and documentation link with URL check | `src/components/properties/component-properties/ComponentDocumentationFields.vue:55` | `rust/desktop/ui/panels.slint:2087` | - | - |
| Annotation text and remove | `src/components/properties/component-properties/AnnotationSection.vue:106` | `rust/desktop/ui/panels.slint:2168` | - | - |
| Annotation category list | `src/components/properties/component-properties/AnnotationSection.vue:30` | PARTIAL `rust/desktop/src/shell/u4.rs:2387`: only "Default" is offered | categories cannot be chosen | S |
| Instance variant selects and variant value fields with duplicate warning | `src/components/properties/component-properties/variant/VariantAuthoringSection.vue:80` | `rust/desktop/ui/panels.slint:2251` | - | - |
| Instance component properties: boolean switch, text field, instance-swap select | `src/components/properties/component-properties/ComponentPropertyControl.vue:45` | MISSING (u4.rs:1192 keeps VARIANT only) | on an instance you cannot toggle/edit its component properties | L |
| Exposed nested instance groups on an instance | `src/components/properties/component-properties/ExposedInstanceGroup.vue:2` | MISSING | nested instance settings are unreachable | M |
| Instance slot rows: add instances, reset, delete contents, limits popover, select layers | `src/components/properties/component-properties/slot/SlotPropertyRow.vue:77` | MISSING | slots cannot be filled from the instance panel | L |
| Create component property (Text, Boolean, Instance swap), rename, default, delete | `src/components/properties/component-properties/ComponentPropertyListSection.vue:123` | `rust/desktop/ui/panels.slint:2261` | - | - |
| Variant property rows: add property, rename, value list add/rename/reorder/remove, conflict "Select variants" | `src/components/properties/component-properties/variant/VariantValueList.vue:140` | MISSING (panels.slint:2300 shows name and value as read-only text) | variant properties and their values cannot be managed from the set | L |
| Nested instances: expose/hide popover | `src/components/properties/component-properties/ComponentPropertyListSection.vue:37` | MISSING | nested instances cannot be exposed | M |
| Link a layer inside a component to a property (apply button, bound row, go to property, detach, used-in layers list) | `src/components/properties/component-properties/PropertyBindButton.vue:33` | MISSING | created properties cannot be connected to any layer | L |
| Reorder component properties by drag | `src/components/properties/component-properties/ComponentPropertyListSection.vue:85` | MISSING | property order is fixed | S |

## 15. Slots authoring and behaviour

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Create slot, rename, description, min/max, preferred instances, preferred only, remove | `src/components/properties/component-properties/slot/SlotAuthoringSection.vue:56` | `rust/desktop/ui/panels.slint:1957` | - | - |
| Preferred instance picker thumbnails and search | `src/components/properties/component-properties/slot/SlotSettingsPopover.vue:155` | PARTIAL `rust/desktop/ui/panels.slint:2053`: plain menu | no search or preview when choosing | S |
| Add / remove behaviour (7 kinds) | `src/components/properties/component-properties/behaviour/BehaviourSection.vue:115` | `rust/desktop/ui/panels.slint:2395` | - | - |
| Behaviour parts: bind slots/properties/text, boolean value mapping, number min/max/step, More options | `src/components/properties/component-properties/behaviour/BehaviourRow.vue:123` | MISSING | behaviour can be named but not configured | L |
| Behaviour states mapping and completeness / next-step message | `src/components/properties/component-properties/behaviour/BehaviourStates.vue:50` | MISSING | no hover/pressed/disabled state mapping, no "what is missing" hint | M |

## 16. Prototype section (properties panel)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove interaction, trigger, delay, action, destination, animation, duration, overflow, scroll behaviour, inherited count, play | `src/components/properties/prototype/PrototypeSection.vue:286` | `rust/desktop/ui/panels.slint:4447` | - | - |
| Easing select, custom bezier and spring fields | `src/components/properties/prototype/PrototypeSection.vue:153` | MISSING | animation curve cannot be chosen | M |
| Set variable: variable + value editor (number/text/boolean/colour/expression) | `src/components/properties/prototype/PrototypeValueEditor.vue:37` | MISSING | "Set variable" can be picked but has no fields | L |
| Set variable mode: collection + mode selects | `src/components/properties/prototype/PrototypeSection.vue:400` | MISSING | action has no fields | M |
| Conditional: condition blocks, else, add/remove | `src/components/properties/prototype/PrototypeSection.vue:462` | MISSING | "Conditional" can be picked but has no fields | L |
| Inherited-interactions row selects the main component; "no frames" and "overflow needs clip" hints | `src/components/properties/prototype/PrototypeSection.vue:42` | MISSING | the inherited note is plain text, hints are absent | S |

## 17. Sticky, shape with text, connector sections

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Sticky: colour swatches, text size, typeface, show author | `src/components/properties/sticky/StickyControls.vue:107` | MISSING | selecting a sticky note offers none of its settings | M |
| Shape with text: shape kind picker, fill/line palettes, transparent/dashed, text size, typeface | `src/components/properties/shape-with-text/ShapeWithTextControls.vue:19` | MISSING | shape kind and its colours cannot be changed | L |
| Connector: line type, start/end caps, colour, thick, dashed | `src/components/properties/connector/ConnectorControls.vue:128` | MISSING | a connector cannot be restyled | M |

## 18. Browser snapshot section

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Address, device preset, refresh, open in browser, refreshed time, error | `src/components/properties/browser-node/BrowserNodeFields.vue:151` | `rust/desktop/ui/u7.slint:567` | - | - |

## 19. Export section

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Add/remove setting, format, scale field, quality, HTML options popover | `src/components/properties/ExportSection.vue:197` | `rust/desktop/ui/panels.slint:4618` | - | - |
| Export button, preview toggle and rendering state, sRGB and PDF notes | `src/components/properties/ExportSection.vue:275` | `rust/desktop/ui/panels.slint:4756` | - | - |
| Scale preset dropdown (0.5x, 1x, 2x ...) | `src/components/properties/ExportScaleInput.vue:101` | MISSING | the scale must be typed | S |
| "Mixed" note when selected layers have different export settings | `src/components/properties/ExportSection.vue:201` | MISSING | mixed export settings are not announced | S |

## 20. Code panel

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Source select Design JSX / HTML+CSS, CSS/Tailwind, copy, export HTML + options, empty and error states | `src/components/CodePanel.vue:143` | `rust/desktop/ui/panels.slint:4924` | - | - |
| Vue and React component sources (check ADR-008 wording) | `src/components/CodePanel.vue:144` | MISSING | the source list has two entries instead of four | M |
| Icon package select (Vue/React) | `src/components/CodePanel.vue:502` | MISSING | icon import style cannot be chosen | S |
| Syntax highlighting and line numbers | `src/components/code-editor/CodeViewer.vue:39` | MISSING | code is one-colour plain text | M |

## 21. Variables dialog

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Collections list, create collection, search, type filter, create variable, expand, close, empty states | `src/components/variables/TokensPanel.vue:376` | `rust/desktop/ui/u4.slint:268` | - | - |
| Table with name, CSS name and mode columns; rename; value inspector; scopes; description; delete variable | `src/components/variables/TokenTable.vue:234` | `rust/desktop/ui/u4.slint:267` | - | - |
| Add mode, copy stylesheet, stylesheet view | `src/components/variables/CollectionInspector.vue:52` | `rust/desktop/ui/u4.slint:272` | - | - |
| Rename and delete a collection | `src/components/variables/CollectionInspector.vue:233` | MISSING (declared u4.slint:270-271) | no control for it (callbacks exist, nothing calls them) | S |
| Rename, delete, duplicate, set-default mode | `src/components/variables/CollectionInspector.vue:55` | MISSING (declared u4.slint:273-274, never called) | modes can only be added | M |
| Mode condition (applies when: width, custom), attribute name | `src/components/variables/CollectionInspector.vue:337` | MISSING | responsive/dark conditions cannot be set | M |
| Groups sidebar, group headings, move to group, new group | `src/components/variables/TokenSidebar.vue:64` | MISSING | long variable lists cannot be organised | L |
| Row right-click menu (rename, duplicate, move, delete) and multi-select bulk inspector | `src/components/variables/TokenRowMenu.vue:3` | MISSING | right-click does nothing; one variable at a time | M |
| Drag to reorder variables | `src/components/variables/TokenTable.vue:211` | MISSING | order is fixed | M |
| Edit a value by double-clicking the table cell | `src/components/variables/TokenTable.vue:181` | MISSING | cells are read-only; must use the side inspector | S |
| Colour variable picker (values are hex text only) | `src/components/variables/TokenInspector.vue:407` | MISSING | no visual picker for colour variables | M |
| Alias a value to another variable (use variable, detach) | `src/components/variables/TokenInspector.vue:481` | MISSING | variables cannot reference each other | M |
| Formulas, CSS expressions, number unit | `src/components/variables/TokenCSSExpression.vue:21` | MISSING | no calc/formula values or units | L |
| Hidden-from-publishing checkbox, library-collection badge | `src/components/variables/TokenInspector.vue:516` | MISSING | cannot hide a variable from a library | S |
| Import design tokens (file/folder, mapping dialog, skipped list) | `src/components/variables/TokenImportDialog.vue:320` | PARTIAL `rust/desktop/src/shell/u4.rs:4451`: reads only "--name: #hex" lines into the current collection; no dialog | token JSON files import nothing | L |
| Export design tokens (DTCG archive) / copy as CSS or Tailwind | `src/components/variables/TokenOutput.vue:94` | PARTIAL `rust/desktop/src/shell/u4.rs:4423`: writes one CSS file of the current collection | no DTCG export | M |
| CSS file sync menu, drift status, review-changes dialog | `src/components/variables/TokenCSSSyncMenu.vue:93` | MISSING | variables cannot be linked to a stylesheet | L |

## 22. Fonts: picker, replace, banners

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Font list with search, preview in own face, source tag, selected tick | `src/components/font-picker/FontPicker.vue:71` | `rust/desktop/ui/panels.slint:5908` | - | - |
| Keyboard navigation and empty/"no fonts" states in the font list | `packages/vue/src/primitives/FontPicker/FontPickerRoot.vue:4` | PARTIAL `rust/desktop/ui/panels.slint:5908`: no key handling, no empty-result text | arrows/Enter do nothing; empty search shows a blank list | S |
| "Replace fonts..." footer and Replace fonts dialog | `src/components/fonts/ReplaceFontsDialog.vue:107` | MISSING | no bulk font replacement | M |
| Missing-font banner (expand, select affected layers, retry) | `src/components/font-status/FontStatusBanner.vue:46` | MISSING | opening a file with missing fonts gives no warning | M |
| Wide-gamut (Display P3) banner | `src/components/canvas/ColorSpaceBanner.vue:29` | MISSING | no notice on unsupported display (native may not need it) | S |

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
| Rules: add value / pick colour, enforcement level, "from design system" | `src/components/design-memory/DesignMemoryDialogRules.vue:68` | MISSING | rules can only be removed | M |
| Decisions: edit text, move up/down, agent badge | `src/components/design-memory/DesignMemoryDialogDecisions.vue:50` | MISSING | decisions cannot be edited or reordered | S |
| Learn from selection: checklist of proposed values | `src/components/design-memory/DesignMemoryDialogLearn.vue:64` | PARTIAL `rust/desktop/ui/u4.slint:2596`: text and "Add rules" only; no list, no checkboxes | user adds rules without seeing or choosing them | M |

## 25. Design check (Lint tab; in neither half, included here)

| what | TS file:line | Rust file:line or MISSING or PARTIAL (what lacks) | how a user notices | size |
|---|---|---|---|---|
| Scope page/selection/document, severity counts and filters, groups, open issue, fix, fix all, allow | `src/components/design-check/DesignCheckPanel.vue:52` | `rust/desktop/ui/u4.slint:2811` | - | - |
| Rules menu presets and "turn on N rules" | `src/components/design-check/DesignCheckRulesMenu.vue:19` | MISSING (u4.rs:867) | the Rules button only repeats severity toggles; preset is fixed to recommended | M |
| Turn off a rule from a group menu | `src/components/design-check/IssueGroup.vue:86` | MISSING (handler at u4.rs:4258 only refreshes, nothing calls it) | a noisy rule cannot be disabled | S |
| Hover an issue to highlight the layer on canvas | `src/components/design-check/DesignCheckPanel.vue:109` | MISSING | no highlight | S |
| "Show more" paging and "Clear filters" button | `src/components/design-check/IssueGroup.vue:34` | MISSING | inferred: all rows shown at once; filtered-empty state has no reset | S |

DONE
