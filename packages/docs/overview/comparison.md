# Pairdraw vs Penpot: Architecture & Performance Comparison

Why compare? Pairdraw exists because closed design platforms control what's possible. Understanding architectural differences shows what an open, local-first alternative can do differently.

Other comparisons, kept to facts checked on 2026-11-25: [Pairdraw vs Paper](/overview/comparison-paper), [vs Figma](/overview/comparison-figma), [vs pen.dev](/overview/comparison-pen-dev). The ground rules behind them are on [Open by design](/overview/open-by-design).

::: info Penpot's WASM renderer
Penpot 2.x includes a Rust/Skia WASM renderer (`render-wasm/v1`) that can be enabled via server flags or the `?wasm=true` URL parameter. The old SVG renderer remains the default. This page covers both.
:::

## 1. Architecture

### Pairdraw: One Native Program

Pairdraw is a desktop app written in Rust. One program holds the document, lays it out, draws it with Skia on the graphics card, reads and writes the files, and runs the MCP server that coding agents connect to. There is no server, no database, and no web view behind the canvas.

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

Penpot's architecture is optimized for **multi-user server-hosted deployments**. Pairdraw is optimized for **local work**: an edit never waits for a network or a database, and there is nothing to deploy.

## 2. Rendering Pipeline

### Pairdraw: Rust → Skia

The scene graph and the renderer are Rust in the same program, so a frame is drawn by calling Skia directly. Nothing is packed or copied to another runtime first.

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

- **1 boundary crossing** (JS → WASM), same as Pairdraw — but with explicit serialization overhead: UUIDs split to 4×u32, transforms to 6×f32, fills/strokes binary-packed, base props batched into a 104-byte struct per shape
- Tile-based rendering system with interest areas
- 11 separate render surfaces (fills, strokes, shadows, etc.)
- Global mutable state via `unsafe { STATE.as_mut() }` pattern
- 22,000 LOC Rust render engine

Penpot's tile system (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) pre-renders tiles around the viewport and caches textures (up to 1024 entries).

### Verdict: Rendering

Both projects can draw with Skia. Penpot reaches it from a browser through WebAssembly, or draws SVG by default; Pairdraw calls it natively. These are structural differences, not benchmarks: neither editor has been measured side by side.

## 3. Layout Engine

Pairdraw lays out flexbox and CSS Grid with the algorithm of Yoga, the library React Native uses. Penpot maintains two layout engines of its own, one in ClojureScript and one in Rust, that must produce identical results.

## 4. File Format & Figma Compatibility

### **Pairdraw**

- **Native Kiwi binary format** — same serialization as Figma uses internally
- Opens and saves `.fig` files directly, and `.pen` files too
- Figma clipboard paste support (reads Figma's Kiwi binary from the clipboard)

### Penpot

- **ZIP archive** (`.penpot` files) containing JSON manifests, per-file JSON data, binary assets, and thumbnails (v3 format)
- SVG used for default rendering and export (opt-in WASM renderer available)
- No native `.fig` import
- Three format versions (v1 legacy Transit, v2, v3 JSON-in-ZIP) with migration system

### Verdict: File Format

Pairdraw has a significant advantage — it can read Figma files natively and even paste Figma clipboard data. Penpot requires manual export/import and cannot open `.fig` files.

## 5. Running It

| Scenario           | Pairdraw           | Penpot                                     |
| ------------------ | ------------------ | ------------------------------------------ |
| Cold start         | Start the app      | Start the server, then the client and WASM |
| Operation path     | In-process         | Network round trip to the backend          |
| Processes to run   | The desktop app    | JVM + Postgres + Valkey + browser          |
| Offline capability | Full (local-first) | None (server-dependent)                    |
| Languages          | Rust               | Clojure, ClojureScript, Rust, JS, SQL      |

## 6. What Penpot Does Better

1. **Collaboration** — centralized multi-user editing with WebSockets, user accounts, and access control, proven at scale. Pairdraw has no live editing with other people
2. **Works in a browser** — nothing to install for the people who join
3. **Plugin system** — full plugin API with sandboxed execution and an ecosystem of plugins. Pairdraw has no plugins
4. **Self-hosting** — Docker-based deployment for teams
5. **Maturity** — years of production usage, battle-tested at scale

## 7. Agents and Scripting

Coding agents work in the open document through Pairdraw's [MCP server](/programmable/mcp-server), whose 39 tools read, draw, change, check, and export designs. For files, the [CLI](/reference/cli) inspects, exports, and compares, and its [`eval` command](/programmable/cli/scripting) runs scripts written against a Figma-compatible Plugin API without the app.

## Summary

| Dimension                   | Winner       | Why                                                   |
| --------------------------- | ------------ | ----------------------------------------------------- |
| **Architecture simplicity** | **Pairdraw** | One program vs 5+ services                            |
| **Figma compatibility**     | **Pairdraw** | Native Kiwi codec vs no .fig support                  |
| **Desktop experience**      | **Pairdraw** | Native app vs browser-only                            |
| **Offline work**            | **Pairdraw** | Local files vs a server                               |
| **Collaboration**           | Penpot       | Server-based with access control vs no live editing   |
| **Self-hosting**            | Penpot       | Docker-ready vs nothing to host                       |
| **Ecosystem maturity**      | Penpot       | Years of production vs early stage                    |
