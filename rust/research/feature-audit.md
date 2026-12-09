# Feature audit for the Rust rewrite

Research input for Phase 0 (plan `luminous-bubbling-star.md`, "Feature audit: first candidates").
Reference tree: worktree `rust-rewrite`, TS reference `003ed1ce49`. Evidence only; every guess is
labelled **guess**. Line counts are `wc -l` of git-tracked `.ts/.tsx/.vue/.rs` files with tests,
specs, stories and `testing/` folders excluded (method in Sources).

## Verdict summary

- **Scope measured:** `packages/` (without `packages/docs`), `src/`, `desktop/`, `extensions/` =
  **502,050** non-test lines (TS/Vue plus 12.3k Rust). Storybook stories (142 files, 12,444 lines)
  and repo tooling (`tools/`, 19.7k) are outside this number and are not ported in any case.
- **Recommended drop:** 10 areas, **114,372 lines** (23%). Biggest: in-app AI chat and agents
  45.8k, Cloud 40.0k, web-only surfaces 6.0k, P2P rooms 6.4k, built-in browser 5.1k.
- **Recommended later (not v1):** 4 areas, **4,891 lines** (script layers, shader editor, slides,
  statuses/variations UI). Their node data must still load, save and render (Semantic traps).
- **After trim:** ~387.7k lines in scope after drops, ~382.8k after drops plus "later".
- **MCP:** 578 real calls in 7 Claude Code sessions used **38 of 176** tools. Recommended v1 MCP
  surface: **71 tools** (38 used + 33 that the server instructions, the skill, or a kept core
  feature need); 27 dropped (15 with dropped features, 12 duplicates); 78 later; `eval` is a decision.
- **Cannot drop:** the Figma Plugin API (every Core tool executes against it), design-jsx and
  dom-css (`render`, `get_jsx`, `get_css`, `import_code`), the AI undo grouping in
  `src/app/ai/reply/run.ts` and the tool glue in `src/app/ai/tools/` (the MCP bridge imports both),
  and presence (agent cursors).
- The earlier figure "2533 calls, 57 tools used" (backlog note) does not reproduce; see "Usage
  evidence" for why (**hypothesis:** raw string hits, not deduplicated tool calls).

## Usage evidence

### Claude Code transcripts (all local)

- Scanned 261 `*.jsonl` under `~/.claude/projects/**` (subagent transcripts included by the
  recursive glob). Only assistant `tool_use` blocks named `mcp__pairdraw__*` counted, deduplicated
  by `tool_use.id` (forked/resumed sessions repeat the same block in several files; without
  deduplication the count is 979).
- **Result:** 578 calls, 38 distinct tools, 7 sessions, 2026-11-29 to 2026-12-08 (by day: 11-29
  58, 12-04 337, 12-05 140, 12-06 1, 12-07 3, 12-08 39).
- **Where the calls came from:** 343 calls in 6 sessions from external Claude Code (design work in
  other projects); **235 calls in 1 session from Pairdraw's own agent workspace**
  (`~/.claude/projects/-Users-...-pairdraw-agent-workspace`), i.e. the in-app chat driving Claude
  Code over ACP on 2026-12-04. Eleven other dev agent-workspace folders exist but hold no transcripts.
- **Why the old 2533 figure differs (hypothesis):** a raw grep for `"name":"mcp__pairdraw__` finds
  2,581 hits: 1,049 in `api-request-shape` records, 553 in `attachment` records (tool listings),
  401 in `api-request-blob` records and 578 in assistant messages. 2,581 is close to 2,533, so the
  earlier count most likely counted listings, not calls. Transcripts may also have been pruned
  since (the old range was 12-05..12-09; nothing local is newer than 12-08) — not proven.

| Tool | Calls | Sessions | In-app chat | External |
|---|---:|---:|---:|---:|
| export_image | 214 | 6 | 36 | 178 |
| set_reactions | 67 | 1 | 67 | 0 |
| render | 55 | 3 | 39 | 16 |
| set_image_fill | 39 | 1 | 0 | 39 |
| find_nodes | 32 | 3 | 25 | 7 |
| update_node | 26 | 2 | 3 | 23 |
| get_page_tree | 25 | 6 | 6 | 19 |
| list_documents | 18 | 7 | 1 | 17 |
| delete_node | 14 | 3 | 9 | 5 |
| import_svg | 9 | 3 | 7 | 2 |
| save_file | 9 | 4 | 1 | 8 |
| viewport_zoom_to_fit | 7 | 1 | 7 | 0 |
| get_jsx | 6 | 2 | 3 | 3 |
| batch_update | 6 | 2 | 5 | 1 |
| node_children | 6 | 1 | 6 | 0 |
| get_design_memory | 5 | 5 | 1 | 4 |
| read_skill | 4 | 2 | 0 | 4 |
| list_recent_files, list_available_fonts, get_font_status, get_behaviour, flatten_nodes | 3 each | 1–3 | | |
| describe, node_ancestors, boolean_subtract, export_svg, node_bounds | 2 each | 1 | | |
| new_document, get_style, activate_document, get_selection, list_fonts, page_bounds, get_reactions, select_nodes, analyze_typography, analyze_colors, set_fill | 1 each | 1 | | |

Top 4 tools = 65% of calls; `export_image` alone = 37%.

**Never called (138 of the 176 exposed, plus gated `eval`):** every other tool in
`packages/core/src/tools/**` and `packages/mcp/src/tool/**`, including all `browser_*` (7),
all `diff_*` (6), all `path_*` (5), all variable/collection tools, all comment tools, `query_nodes`,
`get_node`, `get_css`, `undo`/`redo`, `open_file`, `lint`, `export_pdf`, `export_html`,
`export_video`, image AI, `stock_photo`, `script`. Full per-tool list in "Minimum agent toolset".

### Other agents

- **omp** (`~/.omp/agent/sessions/**/*.jsonl`, 426 files, readable JSON): 0 Pairdraw MCP calls.
  `toolName` values are only built-ins (`bash` 38,401, `read`, `edit`, ...); no `mcp*` tool names.
- **agy** (`~/.gemini/antigravity-cli/conversations/*.db`, 406 SQLite files, protobuf step blobs):
  only approximate. Steps whose payload names exactly one `mcp_pairdraw_<tool>` were counted as
  calls: 27 steps in 4 conversations (list_documents 7, node_children 5, find_nodes 3, get_jsx 3,
  get_design_memory 2, list_available_fonts 2, node_tree 1, read_skill 1, list_recent_files 1,
  list_libraries 1, get_codegen_prompt 1). Per the backlog note these are the agy test sessions of
  2026-12-09; treat as test traffic, not real use.
- **Pairdraw CLI** in Claude Code Bash calls: `pairdraw tool` 6 and `pairdraw eval` 6, both in one
  session; no other subcommand.

### What the agent skill tells agents to use

- `skills/pairdraw/SKILL.md` (4,606 words) + `references/design-authoring.md` (3,512 words).
  89 of the 177 tool names appear in them; 64 of those 89 were never called.
- The skill's main non-MCP path is **`pairdraw eval` with the Figma Plugin API**
  (`SKILL.md:157-245`, variables `:27-29`, design memory via `pairdraw.checkDesignValues` `:241`).
- "Key tools for agents" (`SKILL.md:365-401`) promotes `query_nodes`, `get_jsx`, `diff_*`,
  `get_css`, `describe`, `batch_update`, `set_reactions`, fonts, tokens, exports, `import_code`,
  variations, `rescale`, image AI, viewport, `undo`/`redo`, `list_documents`.
- MCP server instructions (sent to every client) require `read_skill`, `list_documents`,
  `export_image`, `undo`/`redo`, `get_codegen_prompt`, `get_design_memory`.
- Used but never named in the skill: `set_image_fill`, `delete_node`, `flatten_nodes`,
  `node_children`, `node_ancestors`, `node_bounds`, `page_bounds`, `select_nodes`,
  `get_selection`, `boolean_subtract`, `list_available_fonts`, `get_font_status`, `analyze_typography`.

## Area table

Lines are measured in this tree unless marked "inv." (taken from `inventory.md`).

| Area | Folders | Lines | Evidence of use | Depends on / needed by | Rec. | Reason |
|---|---|---:|---|---|---|---|
| Renderer (retained) | `packages/core/src/canvas/` | 24,122 | every export_image/render call | needed by export, every screen | keep | core |
| Tiled renderer | `canvas/renderer/tiles/` | 1,104 | experimental | none outside renderer | **drop** | duplicate renderer; survivor = retained |
| Issue marks | `canvas/issues/` | 69 | gated off | — | **drop** | off in every build |
| Editor engine, scene graph, layout, text, vector | `core/src/{editor,layout*,text,vector}`, `packages/scene-graph` | 70.0k | all tools | everything | keep | core |
| Figma Plugin API | `core/src/figma-api/` | 12,034 | every MCP call goes through it | `ToolDef.execute(figma: FigmaAPI, …)` `packages/core/src/tools/schema.ts:73`; 48 tool files; CLI `eval`, `agent`, `session/open` | keep | the tool runtime, not only a plugin API |
| Pairdraw API | `core/src/pairdraw-api/` | 1,100 | via eval | eval scripts, skill | keep | small; skill documents it |
| Core tools | `core/src/tools/` | 15,833 | 38 tools used | MCP, CLI `tool call` | keep, trim | see toolset |
| Components/instances/variants/slots/behaviours | scene-graph + app | 11.6k inv. | get_behaviour 3 | `.fig` import | keep | Figma parity |
| Variables/modes, local styles | scene-graph, core | 12.8k + 1.3k inv. | 0 MCP calls; skill heavy | `.fig`, tokens, design memory | keep | core document data |
| Token I/O (5 places) | `core/io/formats/design-tokens` 4,680, `dom-css/src/tokens`, `scene-graph/token-sources` 165, `app/editor/tokens`, `core/tools/codegen` | ~6.8k inv. | 0 calls | sync_tokens, CLI `tokens` | keep engine, drop dup tool | survivor engine = `core/io/formats/design-tokens`; tool `sync_tokens` |
| Prototyping | `core/src/prototype` 2,734, `app/editor/prototype` 1,877 | 4,611 | set_reactions 67 (2nd most used) | uses `src/app/slides/letterbox` (`prototype/stage.ts:30`) | keep | heavily used |
| Prototype video export | `core/io/formats/video` | 772 | 0 calls | WebCodecs/ffmpeg | later | 3 encoders; no use |
| Comments | `app/comments` 2,282, `scene-graph/comments` 414 | 2,696 | 0 calls | stored in documents | keep (data), UI v1 | **decision O6** |
| Statuses | `app/editor/statuses`, `components/statuses`, `scene-graph/statuses` 267 | 749 + 267 | 0 calls | stored in documents | later (UI) | one of 5 note systems |
| Agent notes | `scene-graph/agent-notes` 76, `app/ai/notes` 280 | 356 | — | in-app chat | drop with chat | note system #4 |
| Design memory | `core/design-memory` 1,310, app 676, scene-graph 229 | 2,215 | get_design_memory in 5 of 7 sessions | MCP edit guard | keep | used every session |
| Lint / design check | `core/src/lint` 1,998, app design-check 1,660 | 3,658 | 0 calls | CLI `lint`, MCP `lint` | keep engine + CLI/MCP; panel later | one engine, three surfaces |
| Variations / AI explore | `app/editor/variations` 80, `scene-graph/variations` 648, `app/ai/explore` 265 | 993 | 0 calls | `exploreVariationsOf` uses chat (`app/editor/canvas/menu/actions.ts:8`) | later | no use |
| Connectors | `scene-graph/connectors` 1,780 | 1.8k+ | 0 calls | `.fig` FigJam data | keep (data) | must open files |
| FigJam / board | `scene-graph/{figjam,shape-with-text}` 1,134, `components/figjam` 170, `app/research` 406 | 1,710 | board creation off | "boards still open" (`src/constants.ts:19-20`) | keep read/render; drop research | new boards already off |
| Slides / Present | `app/slides`, `components/slides` | 1,170 | — | letterbox helper used by prototype | later | keep `letterbox` |
| User GLSL shaders | editor UI 789; render `canvas/shaders` + `scene-graph/shaders` ~1.4k | 2,233 | — | `.pen` shaders (`canvas/shaders/translate.ts:2`), Goodies | later (editor), keep (render) | files must render |
| Script layers | `app/code/script` 1,217, `scene-graph/script` 66, `core/tools/script` 71 | 1,354 | `script` tool 0 calls | JS sandbox; MCP bridge binds `bindScriptToolHost` (`src/app/automation/bridge/figma-factory.ts:12`) | later | needs embedded JS engine |
| Code panel | `src/app/code` (rest), code editor | ~4.0k | — | dom-css export, sandbox for live preview 749 | keep panel; sandbox later | **decision O5** |
| Icons, fonts | core icons 2,245; fonts ~1.1k TS + Rust | — | list_available_fonts/get_font_status/list_fonts used | SF Symbols, fontique | keep | used |
| `.fig` / Kiwi | `packages/fig` 18,657, `packages/kiwi` 2,928, `core/kiwi` 2,323, `core/io/formats/fig` 2,431 | 26,339 | primary format | everything | keep | 4 places is layering, not duplicate engines |
| `.pen` | `packages/pen` 5,307 | 5,307 | primary format | shaders, save | keep | |
| draw.io | `packages/drawio` 642, `core/io/formats/drawio` 1,979 | 2,621 | export gated off (`src/constants.ts:22-29`) | — | keep import, drop export | **decision O7** |
| Mermaid | `packages/mermaid` 1,014, core 481 | 1,495 | import_mermaid 0 calls | — | later | importer, no use |
| PPTX | `core/io/formats/pptx` | 938 | gated off in app, still in CLI | CLI `export` | **drop** | off in builds |
| SVG, raster, PDF | core io svg 3,829, raster 906, pdf 974 | 5,709 | export_image 214, import_svg 9, export_svg 2 | — | keep | PDF is `blocked` in analyze (dynamic code, jsPDF) |
| HTML/CSS import, codegen, design JSX | `packages/dom-css` 15,948, `packages/design-jsx` 9,668, `packages/emit` 522, core design-jsx 378 | 26,516 | render 55, get_jsx 6 | `render`, `get_jsx`, `get_css`, `import_code`, `export_html` | keep; Storybook export later | render is #3 tool |
| Storybook code export | `dom-css/src/export/{storybook,components}` | 4,818 | 0 | CLI `export storybook` (`packages/cli/src/commands/export/storybook/`) | later | 7+ dialects; HTML/Tailwind/JSX survive |
| Web capture + Chrome ext | `packages/web-capture` 2,215, `extensions/chrome` 631 | 2,846 | — | web build | **drop** | needs browser DOM |
| VS Code ext | `extensions/vscode` | 1,253 | unpublished | web build | **drop** | peripheral |
| App document I/O, recovery | `src/app/document` etc. | 6,190 | save_file 9 | IndexedDB recovery | keep | migrate recovery once (persistence research) |
| In-app AI chat + providers + ACP/Pi agents + external MCP client + usage | `src/app/ai/*` minus `tools/`,`reply/run`; `components/chat`; `integrations/mcp`; `packages/harness`; `packages/mcp/src/agents`; `connect.ts`; settings Models/Chat/AI setup/Prompts/Skills/Usage/MCP; CLI `agent`,`models`; `core/src/ai` | 45,807 | **235 calls in 1 session** (ACP Claude Code, 2026-12-04); external MCP is the main path (343 calls, 6 sessions) | MCP bridge needs only `ai/tools/*` and `ai/reply/run.ts` (`src/app/automation/bridge/tool-handlers.ts:5`, `file-handlers.ts:8`) | **drop** | **decision O1** (the one area with real use) |
| Desktop agent discovery / MCP installer | `desktop/src/agents` | 3,180 | — | ACP chat; installs Pairdraw MCP into clients | drop discovery, keep installer? | **decision O2** |
| MCP server | `packages/mcp` minus agents | 5,391 | all 578 calls | `src/app/automation` bridge 6,200 | keep | the main agent path |
| WebMCP | `app/automation/webmcp` | 257 | default off | browser only | **drop** | web-only |
| CLI | `packages/cli` minus agent | ~8.0k | 12 calls (tool, eval) | Core tools, figma-api, rpc | keep | headless path for agents and tests |
| Built-in browser + 3 browser vocabularies | `src/app/browser`, `components/browser`, `app/ai/browser`, `app/research`, `desktop/src/system/browser*` (4.1k Rust+JS), `mcp/src/tool/browser.ts`, `scene-graph/browser-node` | 5,100 | 0 browser_* calls | webview; wiring in `src/app/tabs/index.ts:10`, `src/app/shell/menu/files.ts:8` | **drop** | 0 use; needs a webview |
| Image AI, vectorize, stock photos | `app/editor/{image-ai,vectorize,photos}`, components, `core/tools/{image-ai,stock-photo}`, settings Media | 4,413 | 0 calls | BYOK keys | **drop** | 0 use, paid external services |
| Plugins | `app/plugins`, components, settings | 1,948 | — | plugin sandbox (JS runtime #4) | **drop** | needs JS engine; no use evidence |
| Cloud (server, client, portal, cloud storage) | `packages/cloud`, `src/app/cloud*`, `components/cloud*`, `views/cloud`, `integrations/storage/cloud`, home/settings cloud | 39,961 | no hosted endpoint by default | off-build swap exists (`tools/checks/cloud-off/src/modules.ts:6-23`) | **drop** | app already builds without it |
| P2P rooms + voice | `src/app/collab`, collab panels, voice | 6,406 | `COLLABORATION_INCLUDED=false` (`src/constants.ts:17`) | presence kept for agent cursors (`src/constants.ts:12-16`) | **drop** | off in builds |
| Presence | `src/app/presence`, components | 2,170 | agent cursors | MCP agents | keep | needed by agent UX |
| S3 / outbox sync | `integrations/storage/s3`, `app/storage/sync` | 1,863 | — | cloud or S3 | **drop** | peripheral |
| Embed mode | `app/embed`, components | 910 | — | web build | **drop** | web-only |
| Mobile HUD / drawer | `MobileDrawer.vue`, `MobileHud`, `mobile-hud`, mobile clipboard | 670 | — | web on phones | **drop** | desktop app |
| Goodies + demo | `app/goodies`, components, `app/demo` | 787 | — | shader presets, script examples, chat style kits (`src/app/goodies/actions.ts:1-4`) | **drop** | depends only on dropped/later areas |
| Vue SDK | `packages/vue` | 38,691 | — | the whole current UI | replace | not ported as an SDK; commands, menu model, controls are re-expressed in the Rust UI; i18n JSON (39.7k lines) reused as data |
| Settings | `src/app/settings`, `components/settings` | 12.7k | 15 sections | — | keep, shrink | ~8 sections lose their feature (Cloud, Models, Chat/AI setup, Prompts, Skills, Usage, MCP connections, Media, Plugins) |
| Home/tabs, shell, i18n, themes, diagnostics | various | ~20k | — | — | keep | shell of the app |
| Storybook | 142 stories | 12,444 | — | Vue | **drop** | Vue-only (outside scope total) |
| Docs site | `packages/docs` | 12.7k TS/Vue | — | — | stays VitePress | not ported (plan) |

## Minimum agent toolset

Rule: keep every tool that was called, unchanged in name, arguments and answers. Add only the tools
that the MCP server instructions or the skill workflow require, or that are the only agent access
to a kept core feature. Everything else is "later": the editor feature stays in the app, its MCP
wrapper waits until asked for.

**Keep, used (38, with calls):** export_image 214, set_reactions 67, render 55, set_image_fill 39,
find_nodes 32, update_node 26, get_page_tree 25, list_documents 18, delete_node 14, import_svg 9,
save_file 9, viewport_zoom_to_fit 7, get_jsx 6, batch_update 6, node_children 6,
get_design_memory 5, read_skill 4, list_recent_files 3, list_available_fonts 3, get_font_status 3,
get_behaviour 3, flatten_nodes 3, describe 2, node_ancestors 2, boolean_subtract 2, export_svg 2,
node_bounds 2, new_document 1, get_style 1, activate_document 1, get_selection 1, list_fonts 1,
page_bounds 1, get_reactions 1, select_nodes 1, analyze_typography 1, analyze_colors 1, set_fill 1.

**Keep, flow (33, 0 calls):** undo, redo, open_file, close_file, get_codegen_prompt (server
instructions); check_design_values, record_design_decision (design-memory flow, `SKILL.md:237-245`);
get_node, get_css, export_pdf, lint, lint_fix, diff_visual, import_code, sync_tokens (skill key
tools); list_pages, create_page, switch_page, reparent_node, set_layout, set_layout_child,
set_text_properties, set_stroke, set_radius, set_effects, create_instance, node_to_component,
list_variables, create_variable, set_variable, bind_variable, list_collections, create_collection
(only agent access to pages, auto layout, components and variables).

**Drop with a dropped feature (15):** browser_element, browser_load_page, browser_read_element,
browser_read_outline, browser_screenshot, browser_screenshot_to_canvas, browser_snapshot,
generate_image, remove_background, replace_background, generate_svg, vectorize_image, stock_photo,
get_settings, update_settings (**guess:** settings over MCP lose most of their targets once
settings shrink; owner may prefer "later").

**Duplicate → survivor (12 dropped):**

| Dropped | Survivor | Reason |
|---|---|---|
| query_nodes | find_nodes | find_nodes used 32×; XPath stays in CLI `query` |
| node_tree | get_page_tree / get_node | both used or flow; same data |
| diff_jsx | diff_create | line diff is a subset of the appliable patch |
| import_html | import_code | import_code also takes "HTML with CSS" (`SKILL.md` import_code bullet) |
| import_design_tokens | sync_tokens | sync_tokens reads DTCG plus CSS/Tailwind and remembers the link (`core/tools/codegen/token-sync.ts:75`) |
| create_component | node_to_component | node_to_component takes one or more (`structure/hierarchy.ts:76`) |
| node_move, node_resize, set_opacity, set_visible, set_text, rename_node | update_node | update_node already sets these (backlog #16); update_node used 26× |

Not merged on purpose: `update_node`/`batch_update` (both used), the three font tools (all used),
`node_children`/`node_ancestors`/`node_bounds`/`page_bounds` (all used). Merging tools into
action-parameter families (issue #16) changes argument shapes; that is a new feature and stays out
of the rewrite unless the owner says otherwise.

**Later (78):** add_comment, get_comments, reply_to_comment, resolve_comment, analyze_clusters,
analyze_overlaps, analyze_spacing, arrange, boolean_exclude, boolean_intersect, boolean_union,
calc, check_responsive, clone_node, combine_as_variants, create_connector, create_shape,
create_slice, create_slot, create_vector, delete_collection, delete_variable,
design_to_component_map, design_to_tokens, detach_instance, diff_apply, diff_changes, diff_create,
diff_show, export_html, export_video, expose_instance_swap, fetch_icons, find_empty_space,
find_variables, get_collection, get_components, get_current_page, get_variable, group_nodes,
import_mermaid, insert_icon, insert_library_component, list_libraries, node_bindings,
node_replace_with, path_flip, path_get, path_move, path_scale, path_set, replace_fonts,
replace_matching_properties, rescale, reset_override_fields, script, search_icons, set_behaviour,
set_blend, set_constraints, set_font, set_font_range, set_locked, set_minmax, set_rotation,
set_stroke_align, set_text_range_style, set_text_resize, token_drift, unbind_variable,
ungroup_node, viewport_get, viewport_set, create_variations, list_variations, pick_variation,
get_statuses, set_status.

**Decision:** `eval` (gated, `packages/mcp/src/stdio.ts:47`) — see O3.

Totals: 71 keep, 78 later, 27 drop, 1 decision = 177 (176 exposed + `eval`).

## Decisions for the owner

- **O1 In-app AI chat (45.8k lines):** it is the only drop candidate with real use (235 calls, one
  session). Recommend **drop**: external Claude Code/omp/agy over MCP carried 6 of 7 sessions, and
  the in-app path needs 14 providers, 3 backends and ACP inside the Rust app.
- **O2 MCP installer** (`desktop/src/agents/mcp_clients*`): recommend **keep only "install
  Pairdraw MCP into Claude Code/Codex config"** (small, makes the kept MCP path usable); drop agent
  discovery and ACP launch.
- **O3 JavaScript execution (`eval`, CLI `eval`, script layers, code-panel sandbox, plugins):** the
  skill teaches `pairdraw eval` as the main path, but real use is 6 CLI calls in one session and 0
  MCP calls. Recommend **drop plugins, script layers later, keep no JS engine in v1**, and rewrite
  the skill's eval sections to the kept MCP/CLI tools. Alternative (embed a JS engine such as
  QuickJS/Boa, **guess** on fit) only if the owner wants Figma-API scripting.
- **O4 MCP surface:** recommend the 71-tool v1 set above, names/args unchanged; #16 consolidation
  stays out of the rewrite.
- **O5 Code panel:** recommend **keep the panel's static code view (HTML/CSS/Tailwind/JSX), drop
  its live JS preview sandbox**.
- **O6 Five note systems:** recommend keep comments and design memory, statuses later, agent notes
  and annotations dropped with chat (**guess:** annotations live inside the chat/notes code; not
  separately measured).
- **O7 Importers:** recommend keep `.fig`, `.pen`, SVG, HTML/JSX (`import_code`), draw.io import;
  Mermaid later; draw.io export and PPTX dropped.
- **O8 Storybook code export (4.8k):** recommend later.
- **O9 Prototype video export:** recommend later (3 encoders, 0 use).

## Semantic traps and risks of dropping

- **Tools run on the Figma Plugin API.** `ToolDef.execute` takes `FigmaAPI`
  (`packages/core/src/tools/schema.ts:71-99`); 48 tool files import `figma-api`. Dropping `eval`
  drops only the JS sandbox (`packages/core/src/tools/analyze/eval/index.ts`), not the API surface
  the tools need in Rust.
- **Script layers in existing files.** `.fig` saves a `SCRIPT` node as a `FRAME` plus plugin data
  (`packages/fig/src/node-change/basics.ts:25`, `export/node.ts:1168-1169`); its output is
  materialized as ordinary children (`src/app/code/script/materialize.ts:1-4`). A Rust app without
  a JS engine should open, render and save SCRIPT nodes as frames with their last children, and must
  keep `source`/`inputs`/`bindings` byte-for-byte (`packages/scene-graph/src/script/schema.ts:30-36`).
  **Guess:** children are saved with the frame; verify with a fixture before relying on it.
- **Shader fills/effects** (`type: 'SHADER'`, `packages/scene-graph/src/types.ts:370`) come from
  `.pen` files (`packages/pen/src/{paints,effects}.ts`); dropping the shader editor must not drop
  GLSL→SkSL translation (`packages/core/src/canvas/shaders/translate.ts`) or the renderer path,
  or `.pen` documents render wrong. NOISE/TEXTURE effects are separate and kept.
- **FigJam nodes** (`STICKY`, `SHAPE_WITH_TEXT`, `CONNECTOR`) must still open and render: new boards
  are off but "boards still open" (`src/constants.ts:19-20`).
- **Browser nodes** are frames with a `browserNode` plugin-data snapshot
  (`packages/scene-graph/src/browser-node/model.ts:8-14`); keep the plugin data on round trip.
- **Plugin data and unknown fields** in general (`packages/scene-graph/src/plugin-data/`, 544 lines)
  must round-trip even when the feature that wrote them is gone.
- **Hidden couplings to clean when dropping:** MCP bridge imports AI undo grouping
  (`src/app/automation/bridge/tool-handlers.ts:5`) and the script tool host
  (`figma-factory.ts:12`); prototype stage uses the slides letterbox helper
  (`src/app/editor/prototype/stage.ts:30`); tabs and file menu call the browser bridge
  (`src/app/tabs/index.ts:10`, `src/app/shell/menu/files.ts:8`); keyboard registry imports chat
  (`src/app/shell/keyboard/registry.ts:15`).
- **Design memory guard** depends on knowing which surface made an edit (agent vs person,
  `SKILL.md:237`); with chat dropped, only MCP and CLI remain as agent surfaces.
- **Skill and docs drift:** the skill documents `eval`, browser tools, image AI, variations and
  WebMCP (`SKILL.md:157-245, 351-356, 365-401`); every dropped tool must leave the skill, or agents
  will call tools that no longer exist.
- **Recovery data** for dropped Cloud lives in IndexedDB `pairdraw-cloud-local`; a one-time
  migration at cutover may still need to read it (persistence research).

## Sources

- Inputs read: `scratchpad/inventory.md`, plan `luminous-bubbling-star.md` (Key facts, Feature
  audit), `scratchpad/analyze-summary.txt`, memory `pairdraw-backlog.md` (#16, #17).
- Tool list: `grep -rnE "^\s+name: '[a-z_]+'" packages/core/src/tools packages/mcp/src/tool` →
  180 hits, minus 3 non-tools (`name`, `pexels`, `unsplash`) = 177 (176 + `eval`); registry
  `packages/core/src/tools/registry/{core,extended,index}.ts`.
- Claude Code count: Python script reading every `~/.claude/projects/**/*.jsonl` line that contains
  `mcp__pairdraw__`, `json.loads`, keep `type == "assistant"`, iterate `message.content` blocks with
  `type == "tool_use"` and name prefix `mcp__pairdraw__`, deduplicate by block `id`, group by name,
  `sessionId`, timestamp day and project folder. Raw comparison: same files, count of regex
  `"name":"mcp__pairdraw__` per record `type`.
- omp: `grep -rhoE '"toolName":"[^"]*"'` over `~/.omp/agent/sessions`.
- agy: Python `sqlite3` read-only over each conversation DB, table `steps.step_payload`, regex
  `mcp_pairdraw_([a-z_]+)`, steps with exactly one distinct name counted (approximate).
- CLI use: same transcript walk over `Bash` tool_use inputs, regex `pairdraw <subcommand>`.
- Lines: `git ls-files -- '*.ts' '*.vue' '*.rs' '*.tsx'` minus paths matching
  `(^|/)tests?/|\.test\.|\.spec\.|\.stories\.|/testing/|__tests__`, `wc -l`-equivalent per file,
  summed per prefix; drop/later totals assign each file to at most one bucket.
- Code claims: cited inline as `path:line`.

DONE
