# Pairdraw

[![MIT license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![npm](https://img.shields.io/npm/v/@pairdraw/cli?label=%40pairdraw%2Fcli)](https://www.npmjs.com/package/@pairdraw/cli)

Open-source design editor for the desktop. Opens `.fig` and `.pen` design files, and lets the coding agent you already use draw with you on the canvas.

> **Status:** Active development. Usable today, with some rough edges as features evolve.

**[Download](https://github.com/BadryansahBangsawan/pairdraw/releases/latest)** · [Documentation](https://pairdraw.dev) · [Roadmap](packages/docs/development/roadmap.md)

## Installation

Download Pairdraw from the [releases page](https://github.com/BadryansahBangsawan/pairdraw/releases/latest): for macOS 13 or later, Windows 10 or later, and Linux from Ubuntu 22.04 on, each for both processor families ([packages and system requirements](packages/docs/getting-started.md#system-requirements)). The builds are not signed yet. macOS blocks the first launch until you allow it in **System Settings → Privacy & Security**, and Windows SmartScreen warns.

Pairdraw sends no usage data: no daily ping, analytics, or usage statistics. The [privacy page](packages/docs/overview/privacy.md) lists what the app connects to and when.

## What it does

- **Opens `.fig` and `.pen` files** — read and write native Figma files, open Pencil documents, and copy and paste layers between Figma and Pairdraw; draw.io and HTML files open as designs too
- **Your coding agent draws with you** — Claude Code, Codex, Gemini, Cursor, omp, or any MCP client works in the document you have open, with its own pointer on the canvas. Follow it, answer its questions, pause it, and undo any step ([Coding agents](packages/docs/programmable/coding-agents.md))
- **Components, variants, and variables** — reusable components with instances and overrides, slots, and design tokens with modes
- **Auto layout and CSS Grid** — gap, padding, alignment, and track sizing
- **Prototypes** — interactions that navigate, open overlays, or set variables, with instant, dissolve, or Smart animate transitions ([Playing a prototype](packages/docs/user-guide/playing-a-prototype.md))
- **Design check** — low contrast, small touch targets, unbound colors, and off-scale spacing, each with its fix ([Checking designs](packages/docs/user-guide/checking-designs.md))
- **Built-in browser** — import a web page or one element of it as layers, or place a screenshot on the canvas ([Browser](packages/docs/user-guide/browser.md))
- **Design to code** — the selection as HTML, JSX, React, or Vue, with CSS or Tailwind
- **A native app** — written in Rust, drawn with Skia, and works offline
- **CLI and Vue SDK** — inspect, lint, export, convert, and script design files from the terminal, or build your own editor on the web ([SDK docs](packages/docs/programmable/sdk/index.md))

## CLI

```sh
npm install -g @pairdraw/cli
# or: bun add -g @pairdraw/cli
```

### Inspect design files

Browse node trees, search by name or type, dig into properties — all without opening the editor:

```sh
pairdraw tree design.fig
pairdraw find design.pen --type TEXT
pairdraw node design.fig --id 1:23
pairdraw info design.fig
```

```
[0] [page] "Getting started" (0:46566)
  [0] [section] "" (0:46567)
    [0] [frame] "Body" (0:46568)
      [0] [frame] "Introduction" (0:46569)
        [0] [frame] "Introduction Card" (0:46570)
          [0] [frame] "Guidance" (0:46571)
```

### Query with XPath

Find nodes by type, attributes, and structure:

```sh
pairdraw query design.fig "//FRAME[@width < 300]"  # Frames under 300px
pairdraw query design.fig "//SECTION//TEXT"        # Text inside sections
```

### Export, convert, and import

Render to PNG, JPG, WEBP, SVG, PDF, PPTX, draw.io, HTML, JSX, Storybook stories, or `.fig`, convert between `.fig`, `.pen`, and draw.io, and turn HTML/CSS, or React and JSX with Tailwind classes, into editable layers:

```sh
pairdraw export design.fig                  # PNG
pairdraw export design.fig -f jpg -s 2      # JPG at 2x
pairdraw export design.fig -f tailwind-jsx  # Tailwind JSX
pairdraw export design.fig -f storybook     # Storybook stories per component
pairdraw convert design.pen -o design.fig   # Between document formats (.fig, .pen, .drawio)
pairdraw import card.html --css card.css    # HTML/CSS → editable .fig
pairdraw import hero.tsx                    # React/JSX + Tailwind → editable .fig
```

### Lint and analyze

Catch naming, layout, and accessibility issues, and audit a design system's real palette, type scale, spacing, and repeated components:

```sh
pairdraw lint design.fig --preset strict  # Naming, layout, accessibility
pairdraw analyze colors design.fig        # Also typography, spacing, clusters
pairdraw variables design.fig             # Variables and collections
```

```
#1d1b20  ██████████████████████████████ 17155×
#49454f  ██████████████████████████████ 9814×
#ffffff  ██████████████████████████████ 8620×
#6750a4  ██████████████████████████████ 3967×
```

### Script with the Figma Plugin API

`eval` runs JavaScript against the document with Figma's Plugin API; `-w` writes the result back:

```sh
pairdraw eval design.fig -c "figma.currentPage.selection.forEach(n => n.opacity = 0.5)" -w
```

### Control the running app

These commands act on the app while it is open:

```sh
pairdraw documents list                       # Also open, new, save, close, activate
pairdraw undo                                 # Undo the newest automation change
pairdraw settings set appearance.theme light  # Change editor settings
```

Every command supports `--json`. See the [CLI reference](packages/docs/reference/cli.md) for all commands and options.

## Agents & MCP

Pairdraw has no chat of its own: the agent you already use draws in the app, under your own subscription. The MCP server ships with the app, so there is nothing to install: choose **Agents → Plug in an agent** in the left panel, or turn your client on in **Settings → AI assistants**.

To set one up by hand, use the [full path of the program](packages/docs/programmable/mcp-server.md#program) the app keeps in its data folder:

```sh
claude mcp add --scope user pairdraw -- "/full/path/to/pairdraw-mcp"
```

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

[MCP server](packages/docs/programmable/mcp-server.md) lists the 40 tools, the setup of each client, and what agents may do.

### [AI agent skill](skills/pairdraw/SKILL.md)

Teach your AI coding agent to use Pairdraw — inspect designs, export assets, analyze tokens, modify .fig files:

```sh
npx skills add BadryansahBangsawan/pairdraw
```

Works with Claude Code, Cursor, Windsurf, Codex, and any agent that supports [skills](https://skills.sh).

For documentation-aware agents, building the VitePress docs in `packages/docs` generates `llms.txt`, `llms-full.txt`, and per-page Markdown files.

## Why

Figma is a closed platform that resists programmatic access: its MCP server still only offers a beta that writes to the canvas through `use_figma`, and automation outside the Plugin API breaks when it ships a point release. Your design files are in a proprietary binary format that only its software can fully read.

Pairdraw is the alternative: open source (MIT), local-first, no seat or usage-based billing, works with any MCP client, and reads and writes `.fig` files you own.

See the [roadmap](packages/docs/development/roadmap.md) for product direction and current Figma compatibility gaps.

## Community

- **[Issues](https://github.com/BadryansahBangsawan/pairdraw/issues)** — reproducible bugs, questions, and feature proposals; report security problems through a [private advisory](https://github.com/BadryansahBangsawan/pairdraw/security/advisories/new)

## Contributing

```sh
bun install
cargo test --release --manifest-path rust/desktop/Cargo.toml  # Desktop app
```

[CONTRIBUTING.md](CONTRIBUTING.md) covers setup, quality gates, pull requests, and commits. [AGENTS.md](AGENTS.md) maps the repository and links the guide inside each package. [Getting started](packages/docs/getting-started.md#desktop-app) says what the desktop app needs to build.

### Tech stack

| Part        | Tech                                           |
| ----------- | ---------------------------------------------- |
| Desktop app | Rust, Slint, Skia, taffy (flex and CSS Grid)   |
| File format | Kiwi binary + Zstd + ZIP                       |
| CLI         | TypeScript, with CanvasKit and Yoga as WASM    |
| Vue SDK     | Vue 3, Reka UI                                 |
| MCP         | A Rust server in the app, an npm stdio program |

## License

Pairdraw is MIT licensed (see [LICENSE](./LICENSE)), except Pairdraw Cloud, which is licensed under the [Apache License 2.0](./LICENSES/Apache-2.0.txt). [`REUSE.toml`](./REUSE.toml) lists the exact paths.
