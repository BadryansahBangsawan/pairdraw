# Docs site

Published VitePress site. `bun run docs:dev`, `bun run docs:build` for fast checks, and `bun run docs:build:production` for deployment output. `bun run check:docs` runs the integrity checks in `tools/checks/docs/` plus `check:authoring-reference`.

- Keep routes under `/getting-started`, `/overview/**`, `/user-guide/**`, `/programmable/**`, `/reference/**`, and `/development/**`, plus the top-level `/download`; do not recreate `/guide/**`. Preserve moves in `packages/docs/public/_redirects`.
- Link untranslated locale navigation to canonical English pages rather than adding placeholders.
- `packages/docs/development/roadmap.md` tracks product direction, Figma compatibility gaps, raw metadata coverage, and the code map. `packages/docs/development/testing.md` is the canonical testing architecture. Explanations that would bloat an `AGENTS.md` belong under `packages/docs/development/`.
- Component API data loaders share one `vue-component-meta` checker through `sharedChecker()` in `.vitepress/sdk/component-meta.ts`; VitePress evaluates each loader separately, so a checker per module meant one TypeScript program per page and about 7 GB of heap.
- SDK pages embed the demos colocated with `packages/vue` primitives, derive API tables from source and JSDoc with `vue-component-meta`, and process examples with Twoslash so imports and types stay aligned with the public package API. The docs Tailwind entry scans those demos.
- Generated authoring-reference copies under this site are checked, not edited; run `bun run generate:authoring-reference` (`packages/core/AGENTS.md`, Tools).
- CI runs documentation integrity and the docs build for docs-only changes, not engine, browser, Storybook, or native suites (`tools/AGENTS.md`).

## Site and landing

- Every colour, type size, radius and motion value of the site is in `.vitepress/theme/site.css`; `docs.css` gives them to the docs pages. The fonts are served from `theme/fonts/`. The approved drawings are in `docs/specs/pairdraw-redesign.fig`, page "Website".
- The landing (`.vitepress/theme/landing/`) is one canvas with six stops (`stops/`). `tour/` holds the camera, the dock, the map and what the wheel, keys, swipes and the address do. `site/` is the header, the sidebar's tools and the 404 page.
- Without JavaScript, on a phone and for a screen reader the stops stand below each other with the same words: a stop renders its text on the server and only adds behaviour in the browser. Everything that can be dragged has a keyboard way. With reduced motion the camera jumps.
- Stop 1 is a scripted demo and says so; `demo/fig.ts` writes the real `.fig` it gives away. Stop 5 opens a file through `files/open.ts` `openDesignFile`. The setup commands are tested against `programmable/mcp-server.md`.
- `.vitepress/viewer/` is what a dropped file opens in, over the page. It is fetched at the drop, never with the page: nothing else imports it, and its components are `.ce.vue` so their styles come with it. `site-viewer.wasm` is built from `rust/site-viewer` with `sh rust/site-viewer/build.sh` and committed, because the site builds without Rust; build it again after a change there. Nothing about a file may leave the tab: a new request while a file is open fails `viewer/tests` (build `viewer/tests/page`, then `bunx playwright test -c packages/docs/.vitepress/viewer/tests`). A layer reaches the page only as an SVG in an `<img>`, a name only as text.
- `playable/` is the example a docs page can be played with (`PlayCanvas.vue`), with its CSS, its JSX and the sentence for an agent.
- The download page (`landing/download/`) reads the latest stable release and any newer beta from GitHub when the site builds, with `GITHUB_TOKEN` or `GH_TOKEN` when set; a build that cannot reach GitHub says so and links to the releases.
- Copy lives in `landing/content/messages/`, one catalog per docs locale typed against `LandingMessages`, with `en.ts` as the source; change every catalog together.
- The site claims only what the native app keeps: no in-app chat, no Cloud (`rust/DECISIONS.md` ADR-002, ADR-003).
- The landing and the viewer are part of the root `tsconfig.json`, `bun run lint` and `bun run format`; its `#docs/*` imports resolve there to `.vitepress/*`.
