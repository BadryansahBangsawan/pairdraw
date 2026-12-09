# Spec: Pairdraw rewritten as a native Rust app

- **Goal:** a native Rust Pairdraw for macOS, Windows and Linux that opens, edits, renders and saves
  the same documents, answers the same CLI commands and serves the agent tools, verified case by
  case against the TypeScript app at `003ed1ce49` with `rust-anything`.
- **Not in it:** in-app AI chat, Cloud, web/PWA, embed, WebMCP, extensions, P2P, plugins, user-facing
  JavaScript, PPTX and draw.io export (`rust/DECISIONS.md` ADR-002 to ADR-008). Mermaid, Storybook
  export, video, Slides, the shader editor, script layers and the statuses UI come later; their data
  still loads, saves and renders.
- **Stack:** Slint UI, skia-safe with FreeType, taffy, one internal QuickJS for render, Tailwind and
  ELK, rmcp for MCP, wry for the built-in browser (ADR-012 to ADR-019).
- **Order:** leaf libraries → engine, CLI and MCP → renderer → native UI, with a checkpoint and the
  owner's review after each (`rust/MAP.md`).
- **Done for a unit:** `diff` N/N and `gate` pass with no loosening the owner did not approve.
- **Done for the app:** `app replay` 100%, `obligations --check` empty, `app lift` passed, every flow in
  `rust/parity/flows.md` passing, render parity within the owner's tolerances (ADR-020).
- **Files:** `.fig`/`.pen` content identical (ADR-014). No migration of recovery, drafts or settings (ADR-015).
- **Cutover:** the owner's decision. The TS code is not deleted before it.
