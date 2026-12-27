# Figma Feature Matrix

Feature-by-feature comparison of Figma Design capabilities with Pairdraw's current implementation status.

::: tip Status Legend
✅ Supported — feature works end-to-end · 🟡 Partial — core behavior exists, some sub-features missing · 🔲 Not yet implemented
:::

**Coverage:** 142 of 158 Figma feature items addressed — 122 ✅ fully supported, 20 🟡 partial, 16 🔲 not yet. Last updated: 2026-12-26.

## Interface & Navigation

| Feature                          | Status | Notes                                                                                                                                                                                                                                                           |
| -------------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Toolbar with design tools | ✅ | Tool dock at the bottom: Move, Frame/Section, shapes, Pen/Pencil, Text, Hand, Comment; customizable, with an icon picker |
| Layers panel (left sidebar) | ✅ | **Layers** tab of the left panel: tree view with expand/collapse, drag reorder, visibility toggle; resizable width |
| Pages panel                      | ✅     | Add, delete, rename pages; per-page viewport state                                                                                                                                                                                                              |
| Properties panel (right sidebar) | ✅ | Appearance, Fill, Stroke, Effects, Typography, Layout, Layout guides, Constraints, Position, Mask, Component properties, Selection colors, Export; resizable width |
| Zoom & pan                       | ✅     | <kbd>Ctrl</kbd> + scroll, pinch, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100%) / <kbd>⌘</kbd><kbd>1</kbd> (fit) / <kbd>⌘</kbd><kbd>2</kbd> (selection), <kbd>Space</kbd> + drag, middle mouse, hand tool (<kbd>H</kbd>) |
| Canvas rulers                    | ✅     | Top/left rulers with selection highlight bands and coordinate badges                                                                                                                                                                                            |
| Canvas background color          | ✅     | Per-page background via properties panel                                                                                                                                                                                                                        |
| Canvas guides | ✅ | Drag guides from rulers onto the canvas or frames; select, move, duplicate, delete, and undo; saved in `.fig` |
| Actions menu / command palette | ✅ | <kbd>⌘</kbd><kbd>K</kbd> opens **Search or run**, with editor and app actions |
| Context menu                     | ✅     | Right-click with clipboard, z-order, grouping, component, visibility, lock, move-to-page actions                                                                                                                                                                |
| Keyboard shortcuts | 🟡 | Tools, zoom tool, editing, booleans, flatten, masks, components, align, z-order, navigation, text formatting; change them in **Settings → Shortcuts** |
| Find and replace                 | 🟡     | Find layers (<kbd>⌘</kbd><kbd>F</kbd>) searches the shown page's layers by name; no text search or replace                                                                                                                                                      |
| Layer outlines view              | 🔲     | Wireframe view of all layers                                                                                                                                                                                                                                    |
| Custom file thumbnails           | 🔲     | Saved files preview their first page, as Figma's do without a Cover page; no thumbnail picker                                                                                                                                                                   |
| Nudge value settings | ✅ | Small and big nudge distances under **Arrow keys** in **Settings → Canvas**, 1 px and 10 px by default |
| App menu | ✅ | File, Edit, View, Object, Text, and Arrange menus |
| AI tools | 🟡 | Coding agents work on the open document through the built-in MCP server; stock photos, image vectorization, and image generation, background removal and replacement, and SVG generation with your own image service keys; no built-in chat or AI search |

## Layers & Shapes

| Feature                                               | Status | Notes                                                                                                                                                                                                                                        |
| ----------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Shape tools (Rectangle, Ellipse, Line, Polygon, Star) | ✅     | All basic shape types; polygon side count and star inner radius configurable                                                                                                                                                                 |
| Frames                                                | ✅     | Clip content, independent coordinate system, and Figma-style creation and resize presets                                                                                                                                                     |
| Groups                                                | ✅     | <kbd>⌘</kbd><kbd>G</kbd> to group, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> to ungroup                                                                                                                                                           |
| Sections                                              | ✅     | Title pills, auto-adopt overlapping nodes, luminance-adaptive text                                                                                                                                                                           |
| Arc tool (arcs, semi-circles, rings)                  | ✅     | arcData with start/end angle and inner radius                                                                                                                                                                                                |
| Masks                                                 | ✅     | Use as Mask (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>); alpha, vector, and luminance mask types in the Mask section                                                                                                                              |
| Layer types & hierarchy | ✅ | Nested layer tree with Figma's layer types |
| Select layers                                         | ✅     | Click, shift-click, marquee selection                                                                                                                                                                                                        |
| Alignment & position                                  | ✅     | Position, rotation, dimensions in properties panel                                                                                                                                                                                           |
| Copy & paste objects | ✅ | Standard clipboard + Figma Kiwi binary format; Copy as text/SVG/PNG/JSX/HTML |
| Scale layers proportionally | 🟡 | Shift-resize keeps proportions; Scale tool (<kbd>K</kbd>) scales strokes, effects, and text |
| Lock & unlock layers                                  | ✅     | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> toggles lock; locked nodes can't be selected/moved from canvas                                                                                                                                          |
| Toggle layer visibility                               | ✅     | Eye icon in layers panel + <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> keyboard shortcut                                                                                                                                                            |
| Rename layers                                         | ✅     | Double-click inline rename in layers panel; <kbd>Enter</kbd>/<kbd>Escape</kbd>/blur to commit                                                                                                                                                |
| Bring to front / Send to back                         | ✅     | ] and [ keyboard shortcuts; also in context menu                                                                                                                                                                                             |
| Move to page                                          | ✅     | Move selected nodes between pages via context menu                                                                                                                                                                                           |
| Constraints (responsive resize)                       | ✅     | Left, right, center, stretch, and scale on each axis in the Constraints section; applied when the parent resizes, in instances too                                                                                                           |
| Smart selection (distribute/align)                    | 🟡     | Align, distribute, and **Tidy Up** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) from the panel and Arrange menu; no smart selection spacing handles                                                                                           |
| Layout guides (columns, rows, grid)                   | ✅     | Grids, columns, and rows on frames with count, type, margin, gutter, and color; grid styles; several frames at once                                                                                                                          |
| Measure distances between layers                      | ✅     | Hold <kbd>⌥</kbd> and hover to show distances from the selection                                                                                                                                                                             |
| Edit objects in bulk                                  | ✅     | Multi-selection properties panel: edit position, size, appearance, fill, stroke, effects across multiple nodes; shared values display normally, differing values show "Mixed"                                                                |
| Identify matching objects                             | 🔲     | Find similar layers                                                                                                                                                                                                                          |
| Copy/paste properties                                 | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> through the system clipboard, to and from Figma: fills, strokes, effects, corners, styles, variables, auto layout between frames, text style between text layers |
| Parent-child relationships                            | ✅     | Full hierarchy with parentIndex, reparenting via drag                                                                                                                                                                                        |

## Vector Tools

| Feature                                                  | Status | Notes                                                                                                                                                            |
| -------------------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Vector networks                                          | ✅     | Figma-compatible model, not simple paths                                                                                                                         |
| Pen tool                                                 | ✅     | Corner points, bezier curves, open/closed paths                                                                                                                  |
| Pencil tool                                              | ✅     | Freehand strokes smoothed into curves, <kbd>⇧</kbd> for straight lines                                                                                           |
| Edit vector layers                                       | 🟡     | Select and drag points, handles, segments, and regions; <kbd>⌘</kbd> bends; Delete splits paths; the pen extends them; no per-point mirroring or corner controls |
| Boolean operations (Union, Subtract, Intersect, Exclude) | ✅     | Object menu (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) and panel control; results stay editable boolean layers          |
| Flatten layers                                           | ✅     | Flatten (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) from the Object and canvas menus                                                                                  |
| Convert strokes to paths                                 | ✅     | Outline stroke replaces each stroked layer with its fill and a stroke vector, keeping rotation, opacity, and effects                                             |
| Convert text to paths                                    | ✅     | Outline text turns text into glyph vectors from the font's outlines                                                                                              |
| Shape builder tool                                       | 🔲     | Interactive boolean tool                                                                                                                                         |
| Offset path                                              | 🔲     | Inset/outset a vector path                                                                                                                                       |
| Simplify path                                            | 🔲     | Reduce vector point count                                                                                                                                        |

## Text & Typography

| Feature                                | Status | Notes                                                                                                                                                                                                   |
| -------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Text tool & inline editing | ✅ | Editing on the canvas, cursor/selection/word select, drag to select, double/triple-click, rich text style runs (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, **S** button) |
| Text on a path                         | 🟡     | Imports, renders, selects, resizes, edits, and exports Figma `TEXT_PATH`; character editing requires the referenced font's outlines to be available locally                                             |
| Text rendering (Paragraph API) | ✅ | Skia paragraph layout for shaping, line-breaking, and metrics |
| Font loading (system fonts) | ✅ | Inter default, installed system fonts, and downloaded web fonts |
| Font family & weight | ✅ | Font picker with search and samples; weight selection in the properties panel |
| Font size & line height                | ✅     | Editable in typography section                                                                                                                                                                          |
| Text alignment                         | ✅     | Left, center, right, and justified; top, middle, and bottom vertical alignment                                                                                                                          |
| Text styles | 🟡 | Character-level styling while editing; applies named text styles from `.fig`, libraries, and design tokens, and creates one from the selection; no UI to edit a style |
| Text resizing modes (auto, fixed, hug) | ✅     | Auto width, Auto height, and Fixed size in Layout                                                                                                                                                       |
| Bulleted & numbered lists              | ✅     | Nested bulleted and numbered lists with list and paragraph spacing and hanging markers; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd>                                                             |
| Links in text | ✅ | Add, edit, or remove a web or email link on a whole text or a range from the Typography panel or the canvas menu; links round-trip through `.fig`, the clipboard, and HTML |
| Emojis & smart symbols                 | ✅     | Color emoji draw with the system emoji font, edit as one character, and survive `.fig` and the clipboard                                                                                                |
| OpenType features                      | 🟡     | Every feature a file sets renders and round-trips; the panel toggles only ligatures, contextual alternates, and kerning                                                                                 |
| Variable fonts | ✅ | Named styles draw at their axis values and optical size follows the font size, as in Figma; the Typography section sets any axis, and optical size can be set by hand |
| CJK text support                       | ✅     | Language-aware CJK fallback fonts load before first paint, including Traditional Chinese and split web fonts                                                                                            |
| RTL text support                       | ✅     | Text direction Auto, LTR, or RTL with Arabic shaping; auto layout flows right to left                                                                                                                   |
| Icon fonts | ✅ | Material Symbols draw from Google's variable fonts at any weight, fill, and grade; the icon picker adds Iconify sets |

## Color, Gradients & Images

| Feature                           | Status | Notes                                                                                |
| --------------------------------- | ------ | ------------------------------------------------------------------------------------ |
| Color picker (HSV)                | ✅     | Color area, hue and alpha sliders, hex, and RGB, HSL, HSB, and OkHCL fields          |
| Solid fills                       | ✅     | Hex color with opacity                                                               |
| Linear gradient                   | ✅     | Gradient stops, transform handles                                                    |
| Radial gradient | ✅ | Rendered with Skia shaders |
| Angular gradient                  | ✅     | Sweep/conic gradient support                                                         |
| Diamond gradient                  | ✅     | Four-point diamond gradient                                                          |
| Image fills                       | ✅     | Fill, Fit, Crop, and Tile, with tile scale and 90° rotation                          |
| Pattern fills                     | 🟡     | Imported Figma pattern fills render and round-trip; no picker to create or edit them |
| Blend modes                       | ✅     | Layer, fill, and effect blend modes, with pass-through for groups and frames         |
| Add images & videos               | 🟡     | Drop or paste PNG, JPEG, GIF, WebP, AVIF, and SVG onto the canvas; no video          |
| Image property adjustment | ✅ | Exposure, contrast, saturation, temperature, tint, highlights, and shadows |
| Crop an image | ✅ | **Crop image** in the image fill picker crops on the canvas |
| Eyedropper tool                   | ✅     | <kbd>I</kbd> or the color picker button; samples the rendered canvas with a loupe of the pixels under the pointer, <kbd>Alt</kbd> targets the stroke |
| Mixed selection color editing     | ✅     | Selection colors changes a color everywhere across a multi-selection                 |
| Color models (RGB, HSL, HSB, Hex) | ✅     | Hex, RGB, HSL, HSB, and OkHCL fields with gamut warnings                             |

## Effects & Properties

| Feature                            | Status | Notes                                                                                                                        |
| ---------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------------------------- |
| Drop shadow | ✅ | Offset, blur radius, and color |
| Inner shadow                       | ✅     | Inset shadow effect                                                                                                          |
| Layer blur                         | ✅     | Gaussian blur on layer                                                                                                       |
| Background blur                    | ✅     | Blur content behind layer                                                                                                    |
| Foreground blur                    | ✅     | Blur in foreground                                                                                                           |
| Stroke weight                      | ✅     | Configurable in properties panel                                                                                             |
| Stroke cap (round, square, arrow)  | ✅     | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL`                                                                |
| Stroke join (miter, bevel, round)  | ✅     | All three join types                                                                                                         |
| Dash patterns                      | ✅     | Dash-on/dash-off stroke pattern                                                                                              |
| Stroke alignment                   | ✅     | Inside/Center/Outside with clip-based rendering matching Figma behavior                                                      |
| Individual stroke weights per side | ✅ | Top/Right/Bottom/Left fields under **Stroke sides** |
| Corner radius                      | ✅     | Uniform and per-corner radius with independent toggle in properties panel; canvas handles on rectangles, polygons, and stars |
| Corner smoothing (iOS-style)       | ✅     | Corner smoothing slider in Appearance; smoothed corners render, dash, and round-trip as Figma's                              |
| Multiple fills/strokes per layer   | ✅     | Add, remove, hide, and blend any number of fills and strokes; strokes take gradients and images                              |

## Auto Layout

| Feature                                       | Status | Notes                                                                                                |
| --------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------- |
| Horizontal & vertical flow | ✅ | Flexbox layout |
| Toggle auto layout (<kbd>⇧</kbd><kbd>A</kbd>) | ✅     | Toggle on frame or wrap selection                                                                    |
| Gap (spacing between children)                | ✅     | Configurable in properties panel                                                                     |
| Padding (uniform & per-side)                  | ✅     | All four sides independently                                                                         |
| Justify content                               | ✅     | Start, center, end, space-between; space-around is Pairdraw-only and Figma reads it as space-between |
| Align items                                   | ✅     | Start, center, end, stretch                                                                          |
| Child sizing (fixed, fill, hug)               | ✅     | Per-child sizing modes                                                                               |
| Wrap                                          | ✅     | Flex wrap for multi-line layout                                                                      |
| Grid auto layout flow | ✅ | Grid layout with column/row tracks, gaps, spans |
| Combined flows (nested)                       | ✅     | Nested auto-layout frames with different directions                                                  |
| Drag reorder within auto layout               | ✅     | Visual insertion indicator                                                                           |
| Min/max width and height                      | ✅     | Min and max width and height in Layout, bindable to number variables                                 |

## Components & Design Systems

| Feature                                    | Status | Notes                                                                                                                                                            |
| ------------------------------------------ | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Create components                          | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> creates from frame/group or wraps selection; component properties UI supports text, visibility, instance swap, and variants |
| Component sets                             | ✅     | **Create component set** combines components; multidimensional sparse variant authoring with duplicate validation and top-left default                           |
| Component instances                        | ✅     | Assets browsing, insertion, editable component properties and overrides, variant switching, live sync, and update review                                         |
| Variants                                   | ✅     | Multidimensional sparse combinations, authoring, instance switching, duplicate validation, and top-left fallback                                                 |
| Component properties                       | ✅     | Boolean, text, instance-swap, and slot properties; expose nested instances and reorder from the panel                                                            |
| Override propagation                       | ✅     | Changes to main component propagate to all instances; overrides preserved                                                                                        |
| Variables (color, number, string, boolean) | ✅ | All four types in the variables editor with aliases, formulas, and per-mode values; bound to paints, sizing, spacing, typography, visibility, and text |
| Variable collections & modes               | ✅     | Collections with modes; apply a mode, or Auto, to layers and pages from Appearance                                                                               |
| Styles (color, text, effect, layout) | 🟡 | Apply, detach, and create fill, stroke, text, effect, and grid styles; styles from `.fig`, libraries, and design tokens apply too; no UI to edit a style |
| Libraries (publish, share, update) | ✅ | Immutable revisions, selective publication, enablement, scoped update review, relinking, and `.fig` persistence |
| Push changes to main component             | ✅     | Applies an instance's overrides to its main component and clears them from the instance                                                                         |
| Detach instance                            | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> converts instance back to frame                                                                                             |
| Go to main component                       | ✅     | Navigate to source component, cross-page                                                                                                                         |

## Prototyping

| Feature                                   | Status | Notes                                                                                                                                         |
| ----------------------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Prototype connections                     | ✅     | The Prototype section adds interactions; the canvas draws a selected layer's connections as dashed arrows; saved as Figma prototype reactions |
| Triggers (click, hover, drag, etc.)       | 🟡     | On click, While hovering, While pressing, Mouse enter, Mouse leave, and After delay; no drag or key triggers                                  |
| Actions (navigate, overlay, scroll, etc.) | 🟡 | Navigate to, Open overlay, Close overlay, Back, Change to, Scroll to, Set variable, Change mode, and Conditional; no Swap overlay or link actions |
| Animations & transitions | 🟡 | Instant, Dissolve, and Smart animate, with easing presets, custom bezier, and custom spring; no move, push, or slide |
| Smart animate | 🟡 | Moves matching layers' position, size, rotation, opacity, corner radius, and solid fills, and fades the rest |
| Overlays                                  | 🟡     | Open and close an overlay over the frame; always fitted to the window, with no position                                                       |
| Scroll & overflow behavior | ✅ | Overflow scrolling plays with the wheel and drag; layers can scroll with their parent, stay fixed, or stick |
| Interactive components                    | ✅     | Change to between variants, set once on the main component; While hovering and While pressing switch back                                     |
| Prototype flows                           | 🔲     | Named starting points                                                                                                                         |
| Variables in prototypes | ✅ | Set variable, change mode, and conditional actions |
| Easing & spring animations | ✅ | Easing presets, custom bezier, and custom spring |
| Present & play prototypes | 🟡 | Preview plays a prototype in the window, with full screen and previous and next screen; no presentation to other people |

## Import & Export

| Feature                   | Status | Notes                                                                                                                                                     |
| ------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| .fig file import          | ✅     | Full Kiwi codec: 605 schema definitions, ~590 fields per `NodeChange`                                                                                     |
| .fig file export | ✅ | Kiwi encoding + Zstd compression + thumbnail generation; `COMPONENT`/COMPONENT_SET mapped to `SYMBOL` for round-trip |
| Save / Save As | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>; native dialogs |
| Figma clipboard (paste)   | ✅     | Decode Kiwi binary from Figma clipboard                                                                                                                   |
| Figma clipboard (copy)    | ✅     | Encode Kiwi binary that Figma can read                                                                                                                    |
| Sketch file import        | 🔲     | .sketch file parsing                                                                                                                                      |
| Image/SVG/PDF export | ✅ | PNG, JPG, WEBP, SVG, PDF with embedded fonts where their files can be embedded, and HTML |
| Version history | 🔲 | No saved versions |
| Copy assets between tools | ✅ | Figma clipboard (Kiwi binary), Copy as text/SVG/PNG/JSX/HTML |

## Plugin API & Scripting

| Feature                            | Status | Notes                                                                                  |
| ---------------------------------- | ------ | -------------------------------------------------------------------------------------- |
| Eval command with Figma Plugin API | ✅ | `pairdraw eval` in the CLI, on files; the app runs no plugins or scripts |

## Collaboration & Dev Mode

| Feature                         | Status | Notes                                                                                                                                                                            |
| ------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Comments (pin, thread, resolve) | ✅     | Comment tool (<kbd>C</kbd>) pins threads to layers with replies, resolving, and a filterable list; saved in `.fig`                                                               |
| Real-time multiplayer | 🔲 | No live editing with other people |
| Cursor chat                     | 🔲     | Inline chat bubbles at cursor                                                                                                                                                    |
| Branching & merging             | 🔲     | Version branches for design files                                                                                                                                                |
| Dev Mode (inspect) | 🟡 | **Code** in the tool dock shows the selection as design JSX, HTML, Vue, or React with CSS or Tailwind; no redline inspect mode |
| Code Connect                    | 🔲     | Link design components to code                                                                                                                                                   |
| Code snippets                   | 🟡     | Design JSX, HTML, Vue, and React with CSS or Tailwind and token-aware values; no Swift, Kotlin, or Compose                                                                       |
| Tailwind CSS v4 export          | ✅     | Export as HTML with Tailwind utility classes from Code panel, CLI, or programmatically                                                                                           |
| Figma for VS Code               | 🔲     | Editor plugin integration                                                                                                                                                        |
| MCP server | ✅ | Built into the app, over stdio and HTTP; tools for documents, layers, variables, export, the browser, and image services |
| CLI tools | ✅ | Commands including info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool, and shell |

## Figma Draw

| Feature            | Status | Notes                                     |
| ------------------ | ------ | ----------------------------------------- |
| Illustration tools | 🔲     | Figma Draw's specialized drawing tools    |
| Pattern transforms | 🔲     | Create repeating patterns with transforms |
