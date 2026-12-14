# Vendored PDF engine

`pdf.bundle.js.txt` is `jspdf@4.2.1` and `svg2pdf.js@2.8.1` bundled into one self-contained IIFE
by `refresh-pdf.sh`; the versions are the ones `bun.lock` pins (ADR-045). Nothing first-party runs
in it: the DOM svg2pdf draws through is built in Rust (`src/dom.rs`, exposing `__host_call` reads),
the page plan, page sizing, orientation, title and the font decisions are Rust (`src/plan.rs`,
`src/export.rs`, `src/fonts.rs`), and the clock and `Math.random` are pinned by the harness in
`src/harness.rs` with the same values the TS recorder pins in `rust/parity/pdf/capture.ts`.

`LICENSE-jspdf.txt` (Apache-2.0) and `LICENSE-svg2pdf.txt` (MIT) are the packages' own licences.
