# Glossary: Pairdraw terms and their Rust names

Every unit names the same thing the same way. "Rust name" is the name the port uses; until the
owning crate exists it is the planned name. Add a row when a unit brings a new term.

| Term | Meaning | TS source | Rust name |
|---|---|---|---|
| Document | One design file the editor has open: a scene graph plus document-level data (comments, libraries, color space, plugin data). | `packages/scene-graph/src/graph.ts:67` | `SceneGraph` (planned) |
| Scene graph | The tree of nodes of a document, with ids, parents and child order. | `packages/scene-graph/src/graph.ts:67` (`SceneGraph`) | `SceneGraph` |
| Node | One layer in the scene graph. Its kind is its node type. | `packages/scene-graph/src/types.ts:1053` (`SceneNode`) | `SceneNode` |
| Node type | The kind of a node: `CANVAS` (a page), `FRAME`, `RECTANGLE`, `ROUNDED_RECTANGLE`, `ELLIPSE`, `TEXT`, `LINE`, `STAR`, `POLYGON`, `VECTOR`, `BOOLEAN_OPERATION`, `GROUP`, `SECTION`, `COMPONENT`, `COMPONENT_SET`, `INSTANCE`, `CONNECTOR`, `SHAPE_WITH_TEXT`, `STICKY`, `SLICE`, `SCRIPT`. | `packages/scene-graph/src/types.ts:142` | `NodeType` (enum, same variant names in `UpperCamelCase`) |
| Page | A top-level node of type `CANVAS`. "Page" in the UI, `CANVAS` in the file format. | `packages/scene-graph/src/types.ts:142` | `NodeType::Canvas` |
| Component / component set / instance | A reusable node, a group of its variants, and a placed copy that tracks it with overrides. | `packages/scene-graph/src/instances/` | `NodeType::{Component, ComponentSet, Instance}` |
| Fill | One paint layer of a node: `SOLID`, `GRADIENT_LINEAR`, `GRADIENT_RADIAL`, `GRADIENT_ANGULAR`, `GRADIENT_DIAMOND`, `MESH`, `IMAGE`, `VIDEO`, `PATTERN`, `NOISE`. | `packages/scene-graph/src/types.ts:231` | `Fill`, `FillType` |
| Stroke | A fill drawn along a node's outline, with weight, alignment and dashes. | `packages/scene-graph/src/types.ts:303` | `Stroke` |
| Effect | Shadow, blur, noise, texture or shader applied to a node. | `packages/scene-graph/src/types.ts:311` | `Effect` |
| Style run | A range of characters in a text node with its own text style. | `packages/scene-graph/src/types.ts:530` | `StyleRun` |
| Variable / collection / mode | A named design value, the group it belongs to, and one of the group's value sets (e.g. light, dark). | `packages/scene-graph/src/types.ts:1480`, `:1528` | `Variable`, `VariableCollection`, `VariableModeMap` |
| Auto layout | Figma-style flex or grid layout of a frame's children (`LayoutMode`: `NONE`, `HORIZONTAL`, `VERTICAL`, `GRID`). | `packages/scene-graph/src/types.ts:542`, `packages/core/src/layout.ts` | `LayoutMode` |
| Constraint | How a child moves or resizes when its non-auto-layout parent resizes: `MIN`, `CENTER`, `MAX`, `STRETCH`, `SCALE`. | `packages/scene-graph/src/types.ts:378` | `ConstraintType` |
| Color profile | The document's color space: `srgb` or `display-p3`. | `packages/scene-graph/src/types.ts:56` | `ColorProfile` |
| `.fig` | Figma's file format: a ZIP or raw archive holding a Kiwi-encoded, compressed message of node changes, plus images. Pairdraw reads and writes it. | `packages/kiwi`, `packages/fig` | crate `fig` (planned) |
| Kiwi | The binary schema and encoding `.fig` uses. | `packages/kiwi/src/schema-runtime/` | crate `kiwi` (planned) |
| Node change | One node's record inside a `.fig` message. | `packages/fig/src/node-change/` | `NodeChange` (planned) |
| `.pen` | Pencil.dev's JSON document format; Pairdraw reads and writes it. | `packages/pen` | crate `pen` (planned) |
| Design JSX | Pairdraw's JSX dialect that the `render` agent tool turns into layers. | `packages/design-jsx` | crate `design_jsx` (planned) |
| Editor | The object that owns a document, its selection, history and actions. | `packages/core/src/editor/create.ts:95` (`createEditor`) | `Editor` (planned) |
| Canvas tool | A tool on the toolbar that the person uses on the canvas (Select, Frame, Pen, Text, …). Not an agent tool. | `src/app/editor/toolbar/` | `CanvasTool` (planned) |
| Agent tool | An operation agents call through MCP, the CLI's `tool call`, or the chat (`render`, `export_image`, …). Not a canvas tool. | `packages/core/src/tools/schema.ts:62` (`ToolDef`) | `AgentTool` (planned) |
| Design memory | A document's allowed colors, fonts, sizes, spacing and radii; agent edits that break it are undone. | `packages/core/src/design-memory/` | `DesignMemory` (planned) |
| Front door | The Rust entry point (`rust/app`) that answers what is ported and hands the rest to the TypeScript original. | rust-anything | crate `app` |
| Fallback rate | The share of recorded cases the TypeScript original still answers through the front door. | rust-anything | — |
| Parity driver | A pure TS function that runs a JSON op script on a fresh `SceneGraph` and returns every result, the events in delivery order and the full final state; its Rust port is gated like any unit (ADR-027). | `rust/parity/scene-graph/core.ts` (`runGraphScript`, `runGraphScriptWith`) | `rust/shared/sg-script`; crate `sg-core-rs` for S1, one crate per slice |
| Slice | One step of the SceneGraph port (S1 core ... S7 undo), ordered by runtime imports; each adds driver ops. | `rust/research/scene-graph.md` | — |
| Shared crate | A plain Rust library under `rust/shared/` that several crates use: a mirrored npm library, JS runtime facts, or the Rust graph (ADR-021, ADR-026). | — | `rust/shared/<name>` |
| Extra ops | A slice driver's own ops, added to the S1 interpreter through one function that sees each op first and returns its encoded result or nothing. | `runGraphScriptWith(script, extraOps)` in `rust/parity/scene-graph/core.ts` | `sg_script::ExtraOps` |
| Journal | The events the Rust graph records for its caller to drain, in place of TS observers (ADR-028). | `graph.ts` `onNodeEvents`, `observeNodeChanges` | `Graph::drain` |
