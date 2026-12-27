# Getting Started

Pairdraw is a design editor that runs on your computer. It opens and saves `.fig` and `.pen` files, needs no account, and lets the coding agent you already use draw in the document you have open.

## Download Desktop App

The [download page](/download) lists the files of the latest release for macOS, Windows and Linux, with your own system in front.

The macOS build is not signed or notarized yet, so macOS blocks its first launch: right-click Pairdraw in Applications and choose **Open**, or allow it in **System Settings → Privacy & Security**. Each release lists a `SHA256SUMS` file to check downloads against.

Pairdraw does not update itself. Install the next release from the download page.

## System Requirements

On a Mac, Pairdraw needs macOS 13 Ventura or later. The download page names what Windows and Linux need.

The canvas, the panels, and the menus are native: there is no web view to keep up to date. Only the [built-in browser](/user-guide/browser) shows web pages, and it runs on macOS.

## First Steps

1. On [Home](/user-guide/home), choose **New**, or **Open** a `.fig` or `.pen` file.
2. Press <kbd>F</kbd> and drag to draw a frame. <kbd>⌘</kbd><kbd>K</kbd> (<kbd>Ctrl</kbd> + <kbd>K</kbd> on Windows and Linux) finds every command, page, and layer by name.
3. Choose **Plug in an agent** to let Claude Code, Codex, Gemini, Cursor, or omp draw with you ([MCP server](/programmable/mcp-server)).

**File → Open the Tour** opens a document that shows the tools on real layers.

## Building from Source

The app is written in Rust. Its source is in [`rust/desktop`](https://github.com/BadryansahBangsawan/pairdraw/tree/main/rust/desktop), and the canvas renderer, the file formats, and the MCP server are the crates beside it.

The [CLI](/reference/cli), the npm [MCP package](/programmable/mcp-server), the [Vue SDK](/programmable/sdk/), and this website are a [Bun](https://bun.sh/) workspace in the same repository:

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
bun run build:packages
```

| Command                         | Description                                         |
| ------------------------------- | --------------------------------------------------- |
| `bun run build:packages`        | Build the packages in `packages/`                   |
| `bun run check`                 | Lint, type checks, and repository checks            |
| `bun run test:unit`             | Unit tests (bun:test)                               |
| `bun run docs:dev`              | Documentation dev server                            |
| `bun run docs:build`            | Build documentation locally (fast validation build) |
| `bun run docs:build:production` | Build deployable documentation, including LLM files |

See [Contributing](/development/contributing) before you open a pull request.
