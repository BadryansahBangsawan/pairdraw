# Vendored Design JSX transform bundle

The QuickJS sandbox runs only the third-party transform: sucrase 3.35.1 and acorn 8.18.0 exactly
as installed under `packages/design-jsx/node_modules` and pinned by `bun.lock`. The bundle exposes
them as `globalThis.__sucrase = { transform, parse }`; nothing from `packages/design-jsx` or
`packages/scene-graph` is bundled.

Everything else is Rust in `rust/shared/js-sandbox/src`:

- `design_jsx.rs` — the transform adapter (expression/fragment/statements attempts, line offsets
  and error wording), HTML-comment stripping, the component's evaluation source, the host
  `h`/`fragment`, and the element-tree resolution (`resolveToTree`'s function components, depth
  guard, fragment inlining and text normalization);
- `jsx_helpers.rs` — the 23 authoring helpers (`solid`, `gradient`, `dropShadow`, `noise`,
  `defineVars`, `property`, `ref`, …) as host functions, over `sg-color`/`sg-shaders`;
- `jsx_baked.rs` — the element bindings, Reka aliases and helper names read from the installed
  sources when the bundle is built.

`design-jsx-render.js.txt` is the 725,170-byte bundle (esbuild 0.27.7) and has sha256:

```
4b3864a2c745a742277d01ee0c236814a2a79aed8ea34cca3c5f471503b0ddae
```

`refresh-jsx.sh` rebuilds it from the worktree, refuses any sucrase or acorn version other than
the pinned ones, regenerates `src/jsx_baked.rs`, copies the unmodified licenses and prints the
checksum. The `.js.txt` suffix keeps editors, linters and format checks away from the generated
file.
