# Port rules

Behavior the port must keep exactly, learned from corrections. Every agent prompt rust-anything writes includes these rules. Edit them by hand, or add one with `rust-anything rules --add`.

- Keep the TypeScript behaviour at 003ed1ce49 exactly, bugs included; a fix comes only after gate passes, in its own commit, with the owner's yes (DECISIONS.md).
- Never loosen a verdict on your own: no tolerance flags, known-diffs, waivers, attests, bindings or size decisions without the owner's explicit yes for those cases.
- Layout runs on taffy with Yoga's semantics set explicitly on every node (flexShrink 0, relative position, no automatic min-content minimum, explicit direction propagation, explicit grid alignment, no pixel rounding as setPointScaleFactor(0)); collect every remaining difference per unit for the owner (ADR-012).
- Text shapes and rasterizes through FreeType: typefaces from FontMgr::custom_empty() registered in a TypefaceFontProvider, never the OS font manager, and no system font fallback the TS app does not have (ADR-013).
- .pen output is JSON as JavaScript's JSON.stringify writes it: JS number formatting (ryu-js, integers without .0, -0 as 0), V8 key order with integer-like keys first, and toFixed rounding as JS does (research/fig-format.md).
- A .fig save reuses the opened file's own Kiwi schema, and an opened file saved without changes keeps its original bytes (ADR-014).
- Recordings and tests use copies under rust/parity/fixtures with web fonts off and the MCP discovery file and socket pointed at nonexistent paths; never the owner's running app, real design files or settings.
- Node ids in recordings come from a fixed id session (packages/scene-graph/src/ids.ts), so cases are reproducible.
