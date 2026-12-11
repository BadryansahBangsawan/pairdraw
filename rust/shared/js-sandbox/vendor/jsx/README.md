# Vendored Design JSX render bundle

The sandbox runs the `render` path's JavaScript as the real TypeScript modules instead of a second
hand-written copy: `packages/design-jsx/src/transform.ts`, `elements.ts` (through
`buildComponent`'s element bindings), `mini-react.ts`, `tree.ts` and `render.ts`'s
`buildComponent`, bundled by esbuild with the `bun` export condition so workspace subpaths resolve
to their sources. The bundle transitively contains `sucrase` 3.35.1 and `acorn` 8.18.0 exactly as
installed under `packages/design-jsx/node_modules` and pinned by `bun.lock`:

- `__sucrase_transform` — sucrase's `transform` (its `dist/index.js`);
- `__acorn_parse` — acorn's `parse` (its `dist/acorn.js`).

`design-jsx-render.js.txt` is that bundle, and it exposes the modules as `globalThis.__design`.
`build.rs`-free: `refresh-jsx.sh` rebuilds it from the worktree, refuses any sucrase or acorn
version other than the pinned ones, copies the unmodified licenses and prints the checksum. The
bundled copy was made with esbuild 0.27.7 and has sha256:

```
a7cc885f733aa11c0dc8ddd742517c1f55b471c85f90124baf5929503dd7c5d8
```

The `.js.txt` suffix keeps editors, linters and format checks away from a generated 981 KB file.
