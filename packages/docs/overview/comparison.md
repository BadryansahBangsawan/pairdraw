# Pairdraw vs Penpot: Architecture & Performance Comparison

Why compare? Pairdraw exists because closed design platforms control what's possible. Understanding architectural differences shows what an open, local-first alternative can do differently.

Other comparisons, kept to facts checked on 2026-11-25: [Pairdraw vs Paper](/overview/comparison-paper), [vs Figma](/overview/comparison-figma), [vs pen.dev](/overview/comparison-pen-dev). The ground rules behind them are on [Open by design](/overview/open-by-design).

::: info Penpot's WASM renderer
Penpot 2.x includes a Rust/Skia WASM renderer (`render-wasm/v1`) that can be enabled via server flags or the `?wasm=true` URL parameter. The old SVG renderer remains the default. This page covers both.
:::

## 1. Architecture

### Pairdraw: Monolithic Client

```
┌─────────────────────────────────┐
│        Pairdraw (Rust)          │
│  ┌───────────────────────────┐  │
│  │  Slint interface          │  │
│  │  ┌─────────┐ ┌──────────┐ │  │
│  │  │ Editor  │ │  Kiwi    │ │  │
│  │  │         │ │  Codec   │ │  │
│  │  └────┬────┘ └──────────┘ │  │
│  │  ┌────▼────────────────┐  │  │
│  │  │  Scene graph        │  │  │
│  │  └────┬────────────────┘  │  │
│  │  ┌────▼────┐ ┌──────────┐ │  │
│  │  │  Skia   │ │  taffy   │ │  │
│  │  │ (native)│ │  layout  │ │  │
│  │  └─────────┘ └──────────┘ │  │
│  └───────────────────────────┘  │
└─────────────────────────────────┘
```

**Everything in one process.** No server, no database, no Docker. The scene graph is a Rust structure in memory, drawn with native Skia and laid out with taffy.

### Penpot: Distributed Client-Server

```
┌───────────────────────────────────────────────────────┐
│                    Docker Compose                      │
│  ┌──────────────┐  ┌─────────────┐  ┌──────────────┐ │
│  │   Frontend    │  │   Backend   │  │   Exporter   │ │
│  │  ClojureScript│  │   Clojure   │  │  (Chromium)  │ │
│  │  shadow-cljs  │  │   JVM       │  │              │ │
│  │  ┌─────────┐ │  │  ┌────────┐ │  └──────────────┘ │
│  │  │render-  │ │  │  │Postgres│ │                    │
│  │  │wasm     │ │  │  │Valkey  │ │  ┌──────────────┐ │
│  │  │(Rust→   │ │  │  │ MinIO  │ │  │   MCP        │ │
│  │  │ Skia    │ │  │  └────────┘ │  │   Server     │ │
│  │  │ WASM)   │ │  │             │  └──────────────┘ │
│  │  └─────────┘ │  │             │                    │
│  └──────────────┘  └─────────────┘                    │
└───────────────────────────────────────────────────────┘
```

**5+ services minimum.** PostgreSQL for persistence, Redis (Valkey) for pub/sub and caching, MinIO for asset storage, a JVM backend, a Node.js exporter (headless Chromium for server-side rendering), plus the ClojureScript frontend. Dev setup requires Docker Compose with custom networking.

### Verdict: Architecture

Pairdraw's single-process architecture eliminates:

- Network latency between frontend and backend
- Serialization/deserialization overhead at service boundaries
- Container orchestration complexity
- Database query overhead for every operation

Penpot's architecture is optimized for **multi-user server-hosted deployments**. Pairdraw is optimized for **instant local performance**.

## 2. Rendering Pipeline

### Pairdraw: Rust → native Skia

- The renderer calls Skia from Rust and draws into a GPU texture that the interface shows
- No JavaScript or WebAssembly boundary, and no serialization to render

### Penpot: JS (compiled from CLJS) → Rust WASM → Skia

Penpot 2.x includes a Rust/Skia WASM renderer (`render-wasm/v1`), opt-in via server flags or `?wasm=true`. When enabled, shapes are rendered through:

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

When disabled (default), shapes render as an SVG DOM tree via React/Reagent — each shape is a DOM element.

- **1 boundary crossing** (JS → WASM) — with explicit serialization overhead: UUIDs split to 4×u32, transforms to 6×f32, fills/strokes binary-packed, base props batched into a 104-byte struct per shape
- Tile-based rendering system with interest areas
- 11 separate render surfaces (fills, strokes, shadows, etc.)
- Global mutable state via `unsafe { STATE.as_mut() }` pattern
- 22,000 LOC Rust render engine

Penpot's tile system (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) pre-renders tiles around the viewport and caches textures (up to 1024 entries).

### Verdict: Rendering

Both projects draw with Skia. Pairdraw calls it natively from Rust. Penpot decomposes ClojureScript data into binary-packed structs, writes them to WASM linear memory, and renders through a 22,000 LOC Rust engine. When WASM is disabled (default), Penpot renders shapes as an SVG DOM tree. Penpot's tile system may win on extremely large canvases (100K+ shapes) where only a small viewport is visible — but the overhead is significant.

## 3. Scene Graph & Data Model

### **Pairdraw**

- A Rust scene graph keyed by node id
- GUIDs match Figma's `sessionID:localID` format
- Direct property access — no indirection layers

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Data spread across `common/` (49,600 LOC of .cljc)
- Separate geometry modules for flex layout (~6 files), grid layout (~5 files), constraints, bounds, corners, effects
- Runtime schema validation (Malli)
- Data must cross CLJS→Rust boundary for rendering

### Verdict: Data Model

Pairdraw reads and writes Figma's Kiwi schema directly. Penpot maintains its own type system across Clojure/ClojureScript/Rust, requiring manual sync between all three.

## 4. Layout Engine

### Pairdraw: taffy

Flexbox and CSS Grid through the taffy library, in process.

### Penpot: Dual Implementation

1. **ClojureScript** (common): `flex_layout/` (6 files), `grid_layout/` (5+ files) — custom implementations
2. **Rust WASM**: `flex_layout.rs` (741 LOC), `grid_layout.rs` (843 LOC) — reimplemented from scratch

Penpot maintains **two independent layout engines** (CLJS and Rust) that must produce identical results.

### Verdict: Layout

Pairdraw delegates layout to a library (taffy). Penpot maintains ~3,000+ LOC of custom layout code duplicated across two languages.

## 5. File Format & Figma Compatibility

### **Pairdraw**

- **Native Kiwi binary format** — same serialization as Figma uses internally
- Direct `.fig` file import and export through the Kiwi codec
- Figma clipboard paste support (reads Figma's Kiwi binary from the clipboard)
- Kiwi codec covers Figma's multiplayer message schema (Pairdraw does not connect to Figma's servers)

### Penpot

- **ZIP archive** (`.penpot` files) containing JSON manifests, per-file JSON data, binary assets, and thumbnails (v3 format)
- SVG used for default rendering and export (opt-in WASM renderer available)
- No native `.fig` import
- Three format versions (v1 legacy Transit, v2, v3 JSON-in-ZIP) with migration system

### Verdict: File Format

Pairdraw has a significant advantage — it can read Figma files natively and even paste Figma clipboard data. Penpot requires manual export/import and cannot open `.fig` files.

## 6. State Management & Undo

### **Pairdraw**

Inverse-command undo: each entry holds what is needed to apply and reverse one change. Batch support for multi-step operations.

### Penpot

State management uses Potok (a Redux-like library for ClojureScript atoms). Events implement `UpdateEvent` (pure state→state) or `WatchEvent` (side effects via RxJS). Undo stores inverse change vectors (max 50 entries), with transactions to group rapid changes and auto-expiry after 20 seconds.

### Verdict: State

Pairdraw's approach is simpler and lower overhead. Penpot's approach is more suitable for collaboration (changes are serializable), but at the cost of complexity.

## 7. Developer Experience

| Metric                     | Pairdraw                                   | Penpot                                       |
| -------------------------- | ------------------------------------------ | -------------------------------------------- |
| Dev setup                  | Rust toolchain and a rust-skia checkout    | Docker Compose + JVM + Node + Rust toolchain |
| Type checking              | Rust compiler                              | Runtime (Malli schemas)                      |
| Build                      | Cargo                                      | JVM startup + CLJS compile + Rust WASM       |
| Desktop                    | Native app (Rust, Slint)                   | N/A (browser-only)                           |

## 8. Performance Characteristics

These are structural differences, not benchmarks: neither editor has been measured side by side.

| Scenario           | Pairdraw                           | Penpot                                     |
| ------------------ | ---------------------------------- | ------------------------------------------ |
| Cold start         | Start the app                      | Start the server, then the client and WASM |
| Operation path     | In-process                         | Network round trip to the backend          |
| Render frame       | Direct Skia call                   | CLJS→JS→WASM FFI→Skia                      |
| Processes to run   | The desktop app                    | JVM + Postgres + Valkey + browser          |
| Offline capability | Full (local-first)                 | None (server-dependent)                    |

## 9. What Penpot Does Better

1. **Server-side collaboration** — centralized multi-user editing with WebSockets, user accounts, and access control, proven at scale (Pairdraw has no live collaboration)
2. **Plugin system** — full plugin API with sandboxed execution and an ecosystem of plugins (Pairdraw has no plugins)
3. **Self-hosting** — Docker-based deployment for teams (Pairdraw has no server)
4. **Maturity** — years of production usage, battle-tested at scale

## 10. Scripting & Extensibility

Pairdraw's MCP server gives your coding agent **39 tools** for the documents open in the app, over stdio and HTTP, and a CLI inspects and exports files from the terminal. Penpot has a plugin system with sandboxed execution but no headless scripting API or MCP integration.

## Summary

| Dimension                   | Winner       | Why                                                        |
| --------------------------- | ------------ | ---------------------------------------------------------- |
| **Architecture simplicity** | **Pairdraw** | Single process vs 5+ services                              |
| **Rendering performance**   | **Pairdraw** | Native Skia vs SVG DOM (default) or binary-packed WASM     |
| **Code maintainability**    | **Pairdraw** | One process vs services across 4+ languages                |
| **Figma compatibility**     | **Pairdraw** | Native Kiwi codec vs no .fig support                       |
| **Desktop experience**      | **Pairdraw** | Native app vs browser-only                                 |
| **Layout engine**           | **Pairdraw** | A library (taffy) vs custom dual implementation            |
| **Collaboration**           | Penpot       | Server-based with access control; Pairdraw has none        |
| **Self-hosting**            | Penpot       | Docker-ready; Pairdraw has no server                       |
| **Ecosystem maturity**      | Penpot       | Years of production vs early stage                         |

Pairdraw is architecturally leaner — one native process, Figma-compatible by design. Penpot is a full-stack platform with ~299K LOC across Clojure, ClojureScript, Rust, and SCSS, plus a Docker service fleet, real-time collaboration, and a plugin ecosystem; **Pairdraw** has **39 MCP tools** for your own coding agent, SVG and PDF export, and a native desktop app.
