# Vendored Design JSX render bundle

The sandbox runs only the transform and the evaluation runtime, never Pairdraw's renderer: the JSX
is transformed by `packages/design-jsx/src/transform.ts` (sucrase/acorn) and evaluated with
`mini-react.ts`, `tree.ts`'s `resolveToTree` and `helpers.ts`'s design helpers. The element
bindings and Reka aliases `buildComponent` needs are read from the installed sources when the
bundle is built and baked in as literals, so `elements.ts`, its schemas and the own-layer renderers
(and `render.ts`, `renderer.ts`) are not in the bundle. The bundle transitively contains `sucrase` 3.35.1 and `acorn` 8.18.0 exactly as
installed under `packages/design-jsx/node_modules` and pinned by `bun.lock`:

- `__sucrase_transform` — sucrase's `transform` (its `dist/index.js`);
- `__acorn_parse` — acorn's `parse` (its `dist/acorn.js`).

`design-jsx-render.js.txt` is that bundle, and it exposes the modules as `globalThis.__design`.
`build.rs`-free: `refresh-jsx.sh` rebuilds it from the worktree, refuses any sucrase or acorn
version other than the pinned ones, copies the unmodified licenses and prints the checksum. The
bundled copy was made with esbuild 0.27.7 and has sha256:

```
a9fbe85d0fd4737675fed1746f00f13d41e0bceab711466e7c96b7c1a092d496
```

The `.js.txt` suffix keeps editors, linters and format checks away from a generated 907 KB file.
