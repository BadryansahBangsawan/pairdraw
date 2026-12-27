# Docs pages for the native app

**Goal:** a reader of the website's documentation finds only what the native app (`rust/`) does.
**Scope:** `packages/docs/**` except the landing page and `packages/docs/.vitepress/viewer/`.
**Rule:** a claim about the app stays when the native code or its parity record proves it; otherwise it goes, or is listed
under "Open" below.

## Proof used

| Short name | Where |
|---|---|
| ADR-002 … ADR-070 | `rust/DECISIONS.md` |
| Removed commands | `menu::REMOVED` (ADR-066), `rust/desktop/tests/clean.rs` |
| Menus and keys | `rust/shared/ui-commands/src/{schema_data,registry,keymap}.rs`, `rust/desktop/src/shell/keymap.rs` |
| Settings | `rust/desktop/src/shell/settings.rs`, `rust/desktop/src/shell/settings/` |
| Panels | `rust/parity/surfaces-panels.md` (164 of 164 present, with place and test) |
| Editor | `rust/parity/surfaces-editor.md` (111 of 115 present, with place and test) |
| Tools | `rust/mcp-cases/manifest.json` (39 tools), `rust/mcp/host/src/host.rs`, `rust/desktop/src/mcp.rs` |

## Removed pages

Each gets a line in `packages/docs/public/_redirects` (translated copies too) and leaves the sidebars.

| Page | Goes to | Proof |
|---|---|---|
| `user-guide/agent-notes` | `user-guide/design-system` | ADR-008: "Notes for AI" goes, design memory stays |
| `user-guide/statuses` | `user-guide/layers-and-pages` | ADR-007 |
| `user-guide/variations` | `user-guide/components` | ADR-007 |
| `user-guide/slides` | `user-guide/playing-a-prototype` | ADR-007, ADR-066 (`present`) |
| `user-guide/shader-mode` | `user-guide/drawing-shapes` | ADR-007, ADR-066 (`view-shader-mode`) |
| `user-guide/script-layers` | `programmable/cli/scripting` | ADR-004, ADR-007, ADR-066 (`insert-script`) |
| `user-guide/plugins` | `programmable/mcp-server` | ADR-004 |
| `user-guide/research` | `user-guide/browser` | works through the in-app chat, ADR-002 |
| `user-guide/pairdraw-cloud` | `overview/privacy` | ADR-003 |
| `user-guide/cloud-storage` | `user-guide/home` | ADR-003, ADR-006, ADR-066 (`save-to`) |
| `programmable/ai-chat` (and 6 translations) | `programmable/mcp-server` | ADR-002 |
| `programmable/coding-agents` | `programmable/mcp-server` | the launcher inside the app goes, ADR-002, ADR-008 |
| `programmable/browser-agents` | `programmable/mcp-server` | ADR-002, ADR-003 |
| `programmable/byok-provider-compatibility` | `programmable/mcp-server` | ADR-002 |
| `programmable/collaboration` (and 6 translations) | `programmable/mcp-server` | ADR-003; agent presence is described there |
| `programmable/embed` | `programmable/sdk/` | ADR-003 |
| `programmable/vscode` | `programmable/mcp-server` | ADR-003 |
| `programmable/web-capture` | `user-guide/browser` | ADR-003 names web capture with the extensions |
| `programmable/cli/agents` | `programmable/mcp-server` | ADR-002: the CLI loses `agent` |
| `reference/self-hosting-cloud` | `overview/privacy` | ADR-003 |

## Pages that change

| Page | Dropped feature or old screen it names | What happens | Proof |
|---|---|---|---|
| `getting-started` | web app, browser and WebView requirements, Tauri build | rewrite | ADR-003; `rust/desktop/packaging/macos/`, `Cargo.toml` |
| `overview/features` | script layers, Goodies, sidebar tabs, live JSX, plugins, live CLI, 177 tools | rewrite | ADR-002 to ADR-008, ADR-068 |
| `overview/privacy` | AI chat, ACP agents, Cloud, storage, Settings → Usage | shorten | ADR-002, ADR-003; `settings/log.rs`, `settings/images.rs`, `settings/fonts.rs` |
| `overview/open-by-design` | built-in chat, Cloud, Settings → MCP | shorten | ADR-002, ADR-003; `settings/assistants.rs` |
| `overview/comparison` | Tauri and TypeScript architecture, Cloud, plugins, 142 tools | rewrite of the Pairdraw side | `rust/` crates, ADR-003, ADR-005 |
| `overview/comparison-{paper,figma,pen-dev}` | chat, WebMCP, Cloud, web capture, video export | shorten | ADR-002, ADR-003, ADR-007 |
| `user-guide/index` | links to removed pages | shorten | list above |
| `user-guide/home` | old Home with prompt and cards | rewrite | `shell/home*.rs`, `ui/samples/home.slint` |
| `user-guide/settings` | old Settings pages | rewrite | Settings |
| `user-guide/windows` | cloud links, browser windows | shorten | `shell/windows.rs` |
| `user-guide/canvas-navigation` | side panels, tiled renderer, other people's cursors | rewrite in part | ADR-006, ADR-066, ADR-068; Editor |
| `user-guide/layers-and-pages` | sidebar tabs, chat column, phone layout, statuses | rewrite | `ui/frame.slint`, ADR-007, ADR-068 |
| `user-guide/context-menu` | old order, sticky prompts | rewrite | `shell/context_menu.rs` |
| `user-guide/checking-designs` | Lint tab, Fix with AI | rewrite | `shell/design_check.rs` |
| `user-guide/comments` | Fix with agent, cloud threads | rewrite | `shell/comments.rs` |
| `user-guide/browser`, `page-snapshots` | chat attachments, all platforms | shorten | `src/browser.rs` (macOS only), `shell/u7.rs` |
| `user-guide/photos`, `icons` | old settings names, chat, SF Symbols | shorten | `settings/images.rs`; no SF Symbols in `rust/` |
| `user-guide/exporting` | video, Storybook, browser download, live preview | shorten | ADR-007; `shell/export_card.rs`, Panels |
| `user-guide/playing-a-prototype` | video export, Present, panel names | shorten | ADR-007; `shell/prototype.rs`, `ui/samples/preview.slint` |
| `user-guide/{drawing-shapes,text-editing,components,variables,auto-layout,selection-and-manipulation,design-system}` | shader fills, remote libraries, chat, old settings names | shorten | ADR-003, ADR-007; Panels, Settings |
| `programmable/index` | chat, collaboration, web links, URL scheme | rewrite | ADR-002, ADR-003; no `CFBundleURLTypes` in `Info.plist` |
| `programmable/mcp-server` | WebMCP, 177 tools, old settings | rewrite | Tools; ADR-003, ADR-005; `settings/assistants.rs` |
| `programmable/native-api`, `jsx-renderer` | chat | shorten | ADR-002 |
| `programmable/cli/app-control` | commands the app does not answer, `models` | shorten | `rust/desktop/src/mcp.rs`, `host.rs` ("Unported") |
| `programmable/cli/{inspecting,exporting,analyzing,scripting,comparing}` | "omit the file" for the running app, chat | shorten | as above |
| `reference/cli` | the same, `models` | shorten | as above |
| `reference/keyboard-shortcuts` | removed keys, fixed keys | rewrite | Menus and keys; `shell/settings/shortcuts.rs` |
| `reference/figma-compatibility` | chat, Cloud, Present, old settings names | shorten | ADR-002, ADR-003, ADR-007 |
| `reference/design-authoring` | generated from Core | keep | `bun run generate` output; names no dropped screen |
| `development/ai-chat`, `development/cloud` | inside of the TypeScript app | keep, with a line that says so | brief, point 4 |
| `development/{architecture,tech-stack,roadmap}` | inside of the TypeScript app | keep; correct what is false, fix links | brief, point 4; ADR-001 |
| `download`, `index` | landing page | keep, not part of this work | brief, limits |

Pages not named here (`user-guide/pen-tool`, `user-guide/vector-edit`, `programmable/cli/{check,git}`, `reference/{node-types,scene-graph,dom-css-mapping,file-format}`,
the SDK pages and the other pages under `development/`) describe the editor engine, a published package or the TypeScript code
and name no dropped screen.

## Translated pages

de, es, fr, it, pl and ru carry the same pages as English for `getting-started`, `overview/{features,comparison}`, the user
guide, `programmable/{index,jsx-renderer,cli/*}` and `reference/figma-compatibility`. They lose the same passages. No
translated page is added.
