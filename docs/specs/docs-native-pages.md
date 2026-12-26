# Docs pages for the native app

**Goal:** the website goes live together with the native app, so a reader finds only what that app does. **Status:** in work
since 2026-12-26 on `rust/rewrite`. The landing and the download page were done with the redesign.

Sources: ADR-002 to ADR-008 and ADR-066 (`rust/DECISIONS.md`), `menu::REMOVED` (`rust/desktop/src/menu.rs`), the shortcut
catalogue (`rust/shared/ui-commands/src/keymap.rs`), Settings (`rust/desktop/src/shell/settings.rs`), the tools
(`rust/mcp-cases/manifest.json`).

## Pages that go

Each gets a redirect in `packages/docs/public/_redirects`, for English and every translation, and leaves the sidebars.

| Page | Why | Goes to |
|---|---|---|
| `programmable/ai-chat` | no chat in the app (ADR-002) | `programmable/coding-agents` |
| `programmable/byok-provider-compatibility` | the chat's providers (ADR-002) | `programmable/coding-agents` |
| `programmable/collaboration` | no Cloud, no rooms (ADR-003) | `programmable/coding-agents` |
| `programmable/cli/agents` | the CLI loses `agent` and `models` (ADR-002) | `programmable/coding-agents` |
| `programmable/browser-agents` | WebMCP and the web app (ADR-003) | `programmable/mcp-server` |
| `programmable/embed` | embed mode (ADR-003) | `programmable/sdk/` |
| `programmable/vscode` | the extension (ADR-003) | `programmable/coding-agents` |
| `user-guide/pairdraw-cloud`, `reference/self-hosting-cloud` | no Cloud (ADR-003) | `overview/open-by-design` |
| `user-guide/cloud-storage` | no online storage (ADR-006) | `user-guide/home` |
| `user-guide/plugins` | plugins (ADR-004) | `programmable/` |
| `user-guide/script-layers` | later (ADR-004, ADR-007) | `overview/features` |
| `user-guide/slides`, `user-guide/shader-mode`, `user-guide/statuses`, `user-guide/variations` | later (ADR-007) | `overview/features` |
| `user-guide/agent-notes` | went with the chat (ADR-008) | `user-guide/comments` |
| `user-guide/research` | a tool of the chat (ADR-002) | `user-guide/browser` |

## Pages that change

- [ ] Overview: `getting-started`, `overview/*`
- [ ] User guide, around the app: `index`, `home`, `settings`, `windows`, `canvas-navigation`, `selection-and-manipulation`, `context-menu`, `layers-and-pages`
- [ ] User guide, drawing: `drawing-shapes`, `text-editing`, `pen-tool`, `vector-edit`, `auto-layout`, `icons`, `photos`, `browser`, `page-snapshots`
- [ ] User guide, systems: `components`, `variables`, `design-system`, `checking-designs`, `comments`, `playing-a-prototype`, `exporting`
- [ ] Reference: `keyboard-shortcuts`, `figma-compatibility`, `file-format`, `node-types`, `scene-graph`, `dom-css-mapping`
- [ ] Programmable: `index`, `coding-agents`, `mcp-server`, `web-capture`, `jsx-renderer`, `native-api`, `cli/*`, `reference/cli`
- [ ] Translations (de, es, fr, it, pl, ru) no longer promise what is gone

## Pages that stay

- `programmable/sdk/**`: the Vue SDK is still published.
- `development/**`: describes the TypeScript code, which stays in the repository.
- `reference/design-authoring`: generated from Core.

## Done when

- [ ] No page of the lists above names a dropped feature as present, and no link to a removed page stays
- [ ] Every shortcut and every Settings path in the guide exists in the native app (checked by script)
- [ ] `check:docs`, `docs:build`, `lint` and the docs tests pass
