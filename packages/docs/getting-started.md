# Getting Started

## Download Desktop App

The [download page](/download) lists the files of the latest release, with your own system in front.

The macOS build is not signed or notarized yet, so macOS blocks its first launch: right-click Pairdraw in Applications and choose **Open**, or allow it in **System Settings → Privacy & Security**. Each release lists a `SHA256SUMS` file to check downloads against.

The **About** item, in the application menu on macOS, shows the installed version. Install a newer release from the download page.

## System Requirements

| Platform | Requirement               |
| -------- | ------------------------- |
| macOS    | macOS 13 Ventura or later |

## Building from Source

### Prerequisites

- [Bun](https://bun.sh/) (package manager and runtime)
- [Rust](https://rustup.rs/) (for the desktop app only)

## Installation

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Development Server

```sh
bun run dev
```

Opens the web-based editor, whose code the Vue SDK is built from, at `http://localhost:1420`.

## Available Scripts

| Command                         | Description                                         |
| ------------------------------- | --------------------------------------------------- |
| `bun run dev`                   | Dev server with HMR                                 |
| `bun run build`                 | Production build                                    |
| `bun run check`                 | Lint (oxlint) + typecheck (TypeScript 7)            |
| `bun run test`                  | E2E visual regression (Playwright)                  |
| `bun run test:update`           | Regenerate screenshot baselines                     |
| `bun run test:unit`             | Unit tests (bun:test)                               |
| `bun run docs:dev`              | Documentation dev server                            |
| `bun run docs:build`            | Build documentation locally (fast validation build) |
| `bun run docs:build:production` | Build deployable documentation, including LLM files |

## Desktop App

The desktop app is written in Rust, with a Slint interface and native Skia drawing; its source is in `rust/`. It builds against a rust-skia checkout in `rust/target/skia-src`, which a fresh clone does not have.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # App icons, needed once
sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

The last command puts a built program into **Pairdraw Native.app** in `<folder>`, with an ad-hoc signature.
