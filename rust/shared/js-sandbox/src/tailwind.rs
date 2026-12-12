//! tailwindcss 4.3.3's `compile` (the version `packages/dom-css` installs), the third-party
//! compiler ADR-019 runs in the sandbox. The stylesheets it imports (`index`, `theme`,
//! `preflight`, `utilities`) are bundled as text; the tree → `DesignDocument` step is Rust.

pub const BUNDLE: &str = include_str!("../vendor/tailwind/tailwind.js.txt");
