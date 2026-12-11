# MCP server in Rust, and a draft consolidated tool surface

Research input for the MCP wave. Reference tree: worktree `rust-rewrite`, TS reference
`003ed1ce49` (ADR-011). Owner decisions in force: ADR-002 (no in-app chat), ADR-003 (no web build,
no WebMCP), ADR-004 (no `eval`), ADR-005 (consolidate the tools, each new tool defined as old TS
tool calls), ADR-006 (browser and image AI stay), ADR-008 (the MCP installer stays). Every guess is
labelled **guess**; "not verified" means I could not confirm it from source or docs.

## Question

1. Can rmcp (the official Rust MCP SDK) replace `@modelcontextprotocol/server` 2.0.0, and what
   would a recorded `initialize` / `tools/list` / `tools/call` transcript show differently?
2. Where does MCP live in a Rust app with no webview editor, keeping the discovery file, socket and
   token that clients depend on, with tools running on the editor's state owner?
3. A draft consolidated tool surface, each new tool mapped to old tool calls.
4. How to record the oracle for each old tool, headless or with the app.
5. Crates, versions, architecture, and the steps to approval and verification.

## Verdict

- **SDK: rmcp `=3.12.1`** (crates.io, published 2026-12-02; edition 2024, MSRV 1.88), features
  `server`, `transport-io`, `transport-streamable-http-server`. Use its protocol layer and
  transports, but **not** its `#[tool]` macros, `ToolRouter` or schemars schemas: the tool list,
  JSON Schemas, result text and error text must be byte-identical to the recorded TS transcripts,
  and the router sorts tools by name and words errors differently (Semantic traps). Implement
  `ServerHandler::list_tools` / `call_tool` by hand over a data-driven tool table. Pin
  `serde_json` with `preserve_order` (key order of every result). Confidence: **medium-high** for
  fit (read in the crate source), **medium** for transcript parity until a recorded diff runs.
- **Architecture:** the MCP server runs **inside the Rust app process**: axum 0.8 on the Unix
  socket (`mcp.sock`, mode 0600) and on `127.0.0.1:7600`, routes `/health`, `/rpc`, `/mcp`
  (rmcp `StreamableHttpService`, JSON responses, session mode). `pairdraw-mcp` stays the command
  every client config names; it becomes a **small Rust stdio binary** that is itself an rmcp
  server holding the tool manifest (so `initialize` and `tools/list` answer with the app closed,
  as today) and forwards each call to the app's `/rpc` over the socket with the discovery-file
  token. Every tool call is a message to the **editor state owner** (the Slint event-loop thread,
  through `slint::invoke_from_event_loop`, or a dedicated editor actor thread if the UI wave picks
  one) answered over a oneshot channel. Confidence: **medium**.
- **Consolidated surface (DRAFT for the owner):** 38 v1 tools replacing the 84 old tools in v1
  scope (71 audit set + 7 `browser_*` + 6 image AI kept by ADR-006), plus 6 "later" families for
  the 78 later tools; #16's target was about 45. 35 are unchanged tools or action dispatches where
  every call ≡ exactly one old call. 3 (`update_node` with its new fields, `set_text`,
  `set_appearance`) are multi-call compositions whose **failure path is not expressible** as old
  calls (partial apply vs rollback) and need owner-approved cases, as do the new argument-error
  texts and the rewritten server instructions. The
  most-used names stay unchanged: `export_image`, `set_reactions`, `render`, `set_image_fill`,
  `find_nodes`, `update_node`, `get_page_tree`, `list_documents`, `delete_node`.
- **Oracle:** write the consolidated surface once as a **TS shim over the old tools** (a scratch
  harness: Valibot schemas for the new tools + a dispatch table calling `ALL_TOOLS`), record
  transcripts through it against `003ed1ce49`, and make Rust match them. That turns ADR-005's
  rule into running code and gives TS-generated argument-error text for the new schemas.

## Evidence: the TS server today

### Processes and transports

| Piece | What it does | Where |
|---|---|---|
| `pairdraw-mcp-http` | Node HTTP server spawned by the desktop app (`PORT=7600`, `PAIRDRAW_MCP_TCP=1`, token, root, disabled tools, scope, 30 s app-attach watchdog) | `src/app/automation/mcp/spawn.ts:676-695`, `packages/mcp/src/server.ts:386-459` |
| Unix socket | `<platformDir>/mcp.sock`, chmod 0600 after listen; TCP only on Windows | `packages/mcp/src/server/lifecycle.ts:55-134`, `transport/paths.ts:28-31,164-166` |
| Discovery file | `mcp.json` in `~/Library/Application Support/Pairdraw` (macOS), `%LOCALAPPDATA%\Pairdraw` (Windows), `$XDG_RUNTIME_DIR/pairdraw` or `~/.pairdraw` (Linux); dir 0700, file 0600 written atomically; fields `pid, socketPath, httpPort, authRequired, authToken, version, startedAt, disabledTools, scope`; readers drop it when `pid` is dead; `PAIRDRAW_MCP_DISCOVERY_PATH` overrides | `transport/discovery.ts:19-98`, `transport/paths.ts:46-70,135-145` |
| Token | 32 hex chars from `randomBytes(16)` unless given; `Authorization: Bearer` on `/rpc`, `/files`, `/mcp` (`/mcp` also takes `x-mcp-token`); SHA-256 + `timingSafeEqual` compare | `server.ts:143-146`, `auth.ts:1-21`, `server/http-app.ts:82-116` |
| Routes | `/health` (status `ok`/`no_app`, version, installCommand, authRequired, tool descriptors when authorized), `/rpc` (JSON body forwarded to the app, 502 on failure), `/files/*` (webview file access), `/mcp` (streamable HTTP, 10-session cap, 503 with `Retry-After: 5`, 404 unknown session, 405 other methods), WebSocket upgrade for the webview bridge | `server/http-app.ts:68-172`, `server/origin.ts:31-53` |
| HTTP sessions | One `McpServer` per session, `WebStandardStreamableHTTPServerTransport({ enableJsonResponse: true })`, UUID ids, 15 min idle expiry, evict idle sessions ≥ 2 min at the cap | `server/sessions.ts:55-75,194-265,291-323` |
| `pairdraw-mcp` (stdio) | What every installed client runs. A **full McpServer in its own process**: builds `tools/list`, instructions, skill resources and prompt locally; each `tools/call` is POSTed to `/rpc` over the socket (TCP fallback), token re-read from the discovery file; 135 s timeout; with no app, calls fail with the fixed "STOP and tell the user" text | `packages/mcp/src/stdio.ts:45-119`, `stdio/bridge.ts:17-24,35-189` |
| Execution | Server → WebSocket → webview `handleTool` → `runEditorTool` on the editor store; reply `{ok, result}` or `{ok:false, error}` when the result has a string `error` | `src/app/automation/bridge/tool-handlers.ts:21-107`, `bridge/tool-reply.ts:11-19` |

Client configs written by the installer name only the command `pairdraw-mcp` with no args or env
(`desktop/src/agents/mcp_clients/entry.rs:12-14,32-47`; files per client in
`desktop/src/agents/mcp_clients.rs:94-183`, 10 clients incl. Claude Code, Codex, agy, omp). So
the **binary name and its stdio behaviour are the client contract**; the HTTP server is reached
only through it and the CLI.

### Tool registration and wire shapes (TS)

- SDK: `@modelcontextprotocol/server` **2.0.0** (`packages/mcp/package.json:82`, `bun.lock:1633`),
  core 2.0.0. `@modelcontextprotocol/sdk` 1.30.0 in the lockfile belongs to other dependencies
  (`bun.lock:1631`), not the server.
- Server identity `{ name: "pairdraw", version: <package version 0.22.5> }` and per-session
  instructions (`server/sessions.ts:201-204`, `stdio.ts:96-105`, `package.json:3`).
- `initialize`: the SDK echoes the client's version if it is one of `2025-11-25, 2025-06-18,
  2025-03-26, 2024-11-05, 2024-10-07`, otherwise answers `2025-11-25`; reply carries
  `capabilities`, `serverInfo`, `instructions` (`@modelcontextprotocol/core` 2.0.0
  `src/constants.ts` as embedded in `dist/auth-CfDMXiII.cjs:32-34`; server
  `dist/mcp-DXXb3Vv3.mjs:1013-1027`). The SDK also knows the 2026-07-28 "modern" era
  (`server/discover`), installed only by its own HTTP entry (`mcp-DXXb3Vv3.mjs:650-660,733`);
  whether `WebStandardStreamableHTTPServerTransport` as Pairdraw uses it serves 2026-07-28 is
  **not verified**.
- Capabilities: registering tools, resources and prompts advertises `tools.listChanged`,
  `resources.listChanged`, `prompts.listChanged` = true (`mcp-DXXb3Vv3.mjs:1379,1497,1550`).
  Every session registers the skill as resources `pairdraw://skills/pairdraw/<path>` and the
  prompt `design` (`skill/register.ts:50-77`, `skill/content.ts:7,38-40`).
- `tools/list` entries: `name`, `description`, `inputSchema` (Valibot → JSON Schema draft-2020-12
  via `@valibot/to-json-schema` `toStandardJsonSchema`, the SDK forcing a `type: "object"` root),
  `annotations: { readOnlyHint, destructiveHint }`, `_meta: { "pairdraw/capabilities": [...] }`;
  undefined `title/icons/execution` drop out (`tool/registration.ts:97-102,139-171`;
  `mcp-DXXb3Vv3.mjs:1380-1392`; target constant `src-CX2iR2pK.mjs:5280-5318`). Order: Core tools
  in `ALL_TOOLS` order, then the app commands, then `browser_*` (`registration.ts:173-555`).
  Every Core tool's schema is a strict object plus optional `document_id`, `page_id`
  (`registration.ts:35-42,178`).
- `tools/call` success: `{ content: [{ type: "text", text: JSON.stringify(data, null, 2) }] }`, no
  `isError`, no `structuredContent` (`result.ts:17-32`). Over 900,000 bytes it becomes an error
  (`result.ts:9-15`).
- Image results (any result with `base64` and `mimeType` starting `image/`): a text block
  `Image from "<tool>": <compact JSON of the other fields>` then `{ type: "image", data, mimeType }`
  (`registration.ts:213-238`, `result.ts:35-42`). PDF stays base64 inside JSON.
- File outputs (`export_svg`, `get_jsx`, `export_image`, `export_pdf`, `export_video` with `path`)
  are written by the MCP process inside `PAIRDRAW_MCP_ROOT`, answering `{ written, byteLength }`
  (`tool/output.ts:226-243,316-336`).
- Tool failure: `{ content: [{ type: "text", text: JSON.stringify({ error }) }], isError: true }`
  (`result.ts:44-47`).
- Argument errors: the SDK's own validation is disabled (`registration.ts:147-154`); the handler
  runs `parseToolArgs`, whose throw escapes the callback, so the SDK wraps it as
  `{ content: [{ type: "text", text: "<raw message>" }], isError: true }` — **raw text, not the
  `{"error":…}` JSON** of other failures (`registration.ts:163-166`, `mcp-DXXb3Vv3.mjs:1399-1407`).
  Message format `Invalid arguments for <tool>:\n× <problem>\n  → at <path>`
  (`packages/core/src/tools/schema.ts:137-265`).
- Unknown tool: JSON-RPC error `-32602` `Tool <name> not found` (`mcp-DXXb3Vv3.mjs:1396`).

## Evidence: rmcp 3.12.1

Read from the crate source downloaded from crates.io (`rmcp-3.12.1.crate`).

| Topic | rmcp 3.12.1 | Source |
|---|---|---|
| Version | 3.12.1, 2026-12-02 (3.12.0 2026-11-26, 3.11.0 2026-11-17: about weekly releases) | crates.io API `/api/v1/crates/rmcp` |
| Edition / MSRV | 2024 / 1.88 | `Cargo.toml:13-14` |
| stdio server | `transport-io`; `rmcp::transport::stdio()` (tokio stdin/stdout) | `Cargo.toml` features; `src/transport/io.rs:20-22` |
| Streamable HTTP server | `transport-streamable-http-server`: tower `StreamableHttpService`, config `json_response`, `legacy_session_mode`, `allowed_hosts` (loopback by default), `allowed_origins`, `max_request_body_bytes`, `sse_keep_alive`, optional `SessionStore` | `src/transport/streamable_http_server/tower.rs:217-320` |
| Unix-socket HTTP server | Not a feature of rmcp; as a tower service it can sit behind axum/hyper on a `UnixListener` (**guess**, not run) | — |
| Protocol versions | `KNOWN_VERSIONS = 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25, 2026-07-28`; `LATEST = 2026-07-28` (no `initialize`; `server/discover`) | `src/model.rs:156-210` |
| Negotiation | Echo if requested has `initialize` and is supported; else `get_info().protocol_version` if it has `initialize`; else the newest supported with `initialize` | `src/service/server.rs:478-508,690-720` |
| Schemas | `Tool.input_schema: Arc<JsonObject>` is plain JSON, so hand-written or recorded schemas work; macros use schemars 1.0 draft 2020-12 | `src/model/tool.rs:17-39`; `src/handler/server/common.rs:17-46`; `Cargo.toml:957-959` |
| Results | `CallToolResult::success` sets `isError: false`; `structured()` adds compact `value.to_string()` text plus `structuredContent`; `resultType` stripped for legacy peers; `Content::image(data, mime)` | `src/model.rs:4270-4400,1027`; `src/model/content.rs:284` |
| Router | `ToolRouter` stores a `HashMap`, `list_all` sorts by name; unknown tool → `invalid_params("tool not found")`; routes can be added, removed, disabled at runtime (`new_dyn`) | `src/handler/server/router/tool.rs:185-200,325-331,436-472,566-590` |
| Server identity default | `Implementation::from_build_env()` = crate name `rmcp` and rmcp's version unless overridden | `src/model.rs:1595-1611,1722-1730` |

## Transcript differences a recording would show (TS 2.0.0 vs rmcp defaults)

Each must be closed in the Rust code before the MCP gate; none needs an rmcp patch.

| # | Message | TS today | rmcp default | Fix in Rust |
|---|---|---|---|---|
| 1 | `initialize.serverInfo` | `pairdraw` / `0.22.5` | `rmcp` / `3.12.1` | set `Implementation { name: "pairdraw", version }` |
| 2 | `initialize.protocolVersion` for `2024-10-07` | echoed | falls back to `2025-11-25` | **not verified** whether rmcp accepts a custom version string in `supported_protocol_versions`; else document the change (no known client sends it) |
| 3 | `initialize.protocolVersion` for an unknown or `2026-07-28` request | `2025-11-25` (2026-07-28 over HTTP not verified) | `2025-11-25` over `initialize` if `get_info` keeps a handshake version; 2026-07-28 stateless requests served | restrict `supported_protocol_versions` to the TS list for v1 |
| 4 | `capabilities` | tools/resources/prompts each `{ listChanged: true }` | only what `get_info` sets | set all three |
| 5 | `instructions` | text from `skill/instructions.ts:62-80` | none | port the function; its text changes with the new surface (see traps) |
| 6 | `tools/list` order | registration order | sorted by name if `ToolRouter` is used | own `list_tools` over an ordered table |
| 7 | `inputSchema` | Valibot draft-2020-12 output | schemars output (`$schema`, `title`, `format: "double"`, nullable optionals) | ship schemas as recorded JSON data, not derived |
| 8 | Success result | no `isError` | `success()` writes `isError: false` | build `CallToolResult` with `is_error: None` |
| 9 | Result text | 2-space pretty JSON, insertion key order | `to_string()` compact; `serde_json::Map` sorted unless `preserve_order` | `to_string_pretty` + `preserve_order`; JS number printing (see traps) |
| 10 | Image facts text | compact `JSON.stringify` of remaining fields | — | same serializer rules, compact |
| 11 | Tool failure | `{"error":"…"}` text, `isError: true` | — | same |
| 12 | Argument error | raw `Invalid arguments for …` text, `isError: true` | serde error via `Parameters<T>` | port `parseToolArgs` formatting incl. Valibot default messages |
| 13 | Unknown tool | JSON-RPC `-32602` `Tool X not found` | `-32602` `tool not found` | own `call_tool` |
| 14 | HTTP refusals | `{"error":"Unauthorized"}` 401, session cap 503 text + `Retry-After: 5`, 404 `MCP session not found`, 400 `Missing MCP session id`, 405 with `Allow` | rmcp's own bodies (**not verified**) | axum layer answers these before the rmcp service |
| 15 | HTTP `Host` check | none (origin guard only, `server/origin.ts`) | loopback hosts only | keep loopback list incl. `localhost` (socket clients send `Host: localhost`, **guess**) |
| 16 | `notifications/tools/list_changed` | sent to HTTP sessions when the app connects/disconnects (`server.ts:243`, `sessions.ts:142-150`) | — | in-process server never loses its app; send only when Tool access settings change (behaviour change, small) |

## Architecture for the Rust app

```
Claude Code / Codex / agy / omp ──stdio──► pairdraw-mcp (Rust, rmcp stdio server, manifest)
                                              │ POST /rpc  Bearer <token from mcp.json>
                                              ▼ Unix socket mcp.sock (TCP 127.0.0.1:7600 on Windows)
pairdraw CLI (app mode) ───────────────────► Rust app: axum { /health, /rpc, /mcp(rmcp) }
HTTP MCP clients ───────────────────────────►      │ ToolCall { name, args, target, agent }
                                                   ▼ oneshot reply
                                            editor state owner (event-loop thread or actor)
```

- **In-process server.** No separate `pairdraw-mcp-http` process: the app owns the listeners,
  writes `mcp.json` with the same fields and modes, removes it and the socket on exit, and checks
  a live socket before replacing it (`lifecycle.ts:80-134,218-240`). The app-attach watchdog,
  `/files/*`, the WebSocket bridge, CORS for the webview, the companion/agent bridge and WebMCP
  have no job in a native app and go (ADR-003, ADR-008).
- **Keep:** discovery path and schema, 0700/0600 modes, 32-hex token and constant-time compare,
  `PAIRDRAW_MCP_*` variables the stdio binary reads (`stdio.ts:22-58`), the `/rpc` body
  `{ command, args }` and reply `{ ok, result, target, error }` (the CLI's app mode depends on it,
  `packages/cli/tests/commands/app.test.ts:42-102`), selection scope (`tool/scope.ts:12-72`),
  disabled tools, the MCP root path checks (`tool/output.ts`), the 135 s bridge timeout and the
  disconnected text (`stdio/bridge.ts:17-24`).
- **Why the stdio binary keeps the manifest:** today a client that starts before the app still
  gets `initialize` and `tools/list` (built locally, `stdio.ts:96-113`), and only calls fail. A
  byte-pipe bridge to `/mcp` would fail `initialize` when the app is closed. Build the manifest
  (names, descriptions, schemas, annotations, instructions, skill files) into a small crate shared
  by the app and the binary, so both answer `tools/list` identically.
- **Distribution (open):** clients run `pairdraw-mcp` from PATH, installed today by
  `npm install -g @pairdraw/mcp` (`entry.rs:13-14`). The Rust binary must land on PATH under that
  name: bundled with the app plus a PATH link made by the installer, or the npm package shipping
  prebuilt binaries.
- **Thread model.** One state owner. A tool call becomes a `Send` message carrying JSON args and a
  `tokio::sync::oneshot::Sender`. With Slint (current UI pick, `research/ui-framework.md` revised
  verdict), `slint::invoke_from_event_loop(impl FnOnce() + Send + 'static)` queues it onto the
  event-loop thread (docs.rs `slint` 1.19.1, `fn.invoke_from_event_loop`). Calls run one at a time
  in arrival order, which keeps today's rule that a read sent during a write waits for it
  (`server.ts:213-239`). Long work (export rendering, `diff_visual`, image AI network calls) takes
  a snapshot on the owner and finishes off-thread, re-entering the owner to apply results. Each
  call records one undo entry labelled by its agent session, as `runEditorTool` does
  (`src/app/ai/tools/runner.ts:114-232`, kept by ADR-002). The tokio runtime for axum/rmcp runs
  on its own threads and never touches editor state.
- **Cancellation:** `notifications/cancelled` → rmcp `RequestContext.ct` → a flag the tool checks,
  matching the `AbortSignal` passed today (`registration.ts:203`, `schema.ts:72`).

## Draft consolidated surface (DRAFT — needs the owner's approval)

Rules used: start from the v1 scope (71 audit tools + 7 `browser_*` + 6 image AI = 84, the audit's
two settings tools excluded as in `feature-audit.md`); follow issue #16's families; keep the top
names. Every tool still takes optional `document_id` and `page_id`, passed through unchanged.
"≡" means: the Rust result for these args must equal the recorded TS result of that call sequence.
**1:1** = exactly one old call, so result and errors come straight from the recording. **Multi**
= several old calls; flagged ones need owner-approved cases for the failure path.

### Unchanged names (15)

| New tool | ≡ old | Kind |
|---|---|---|
| `list_documents()` | `list_documents()` | 1:1 |
| `read_skill(path?)` | `read_skill(path)` | 1:1 |
| `get_codegen_prompt()` | `get_codegen_prompt()` | 1:1 |
| `get_style(id?, query?, appearance?)` | `get_style(...)` | 1:1 |
| `get_page_tree(depth?, root_id?, node_types?)` | `get_page_tree(...)` | 1:1 |
| `find_nodes(name?, type?)` | `find_nodes(...)` | 1:1 |
| `describe(id?, ids?, depth?, grid?)` | `describe(...)` | 1:1 |
| `render(jsx, replace_id?, parent_id?, insert_index?, x?, y?)` | `render(...)` | 1:1 |
| `batch_update(operations)` | `batch_update(operations)` (props unchanged, stays all-or-nothing) | 1:1 |
| `set_image_fill(id, image_data?, url?, scale_mode?)` | `set_image_fill(...)` | 1:1 |
| `set_reactions(id, reactions)` | `set_reactions(...)` | 1:1 |
| `delete_node(id)` | `delete_node(id)` | 1:1 |
| `export_image(ids?, path?, format?, quality?, scale?, maxEdge?)` | `export_image(...)` | 1:1 |
| `reparent_node(id, parent_id)` | `reparent_node(...)` | 1:1 |
| `set_layout(id, ...)` | `set_layout(...)` (kept on its own: container props differ from child props) | 1:1 |

`update_node` keeps its name and arguments; the extra fields it gains are the composition below.

### Action families (1:1 per action) (20)

| New tool | Action → old call |
|---|---|
| `document(action, path?, unsaved?)` | `open`→`open_file(path)`; `new`→`new_document(path?)`; `close`→`close_file(unsaved?, path?)`; `save`→`save_file(path?)`; `activate`→`activate_document()` (needs `document_id`); `recent`→`list_recent_files()` |
| `history(action)` | `undo`→`undo()`; `redo`→`redo()` |
| `get_node(id, view?, depth?, include_text_runs?)` | `node` (default)→`get_node(id, depth?, include_text_runs?)`; `bounds`→`node_bounds(id)`; `ancestors`→`node_ancestors(id, depth?)`; `children`→`node_children(id)`; `reactions`→`get_reactions(id)`; `behaviour`→`get_behaviour(id)`; later `bindings`→`node_bindings(id)` |
| `get_code(format, id?, ids?, depth?, max_bytes?, path?)` | `jsx`→`get_jsx(id, path?)`; `css`→`get_css(id?, ids?, depth?, max_bytes?)`; later `html`→`export_html(...)` |
| `selection(action, ids?, depth?)` | `get`→`get_selection(depth?)`; `set`→`select_nodes(ids)` |
| `page(action, name?, page?)` | `list`→`list_pages()`; `create`→`create_page(name)`; `switch`→`switch_page(page)`; `bounds`→`page_bounds()`; later `current`→`get_current_page()` |
| `viewport(action, ids?, x?, y?, zoom?)` | `zoom_to_fit`→`viewport_zoom_to_fit(ids)`; later `get`→`viewport_get()`, `set`→`viewport_set(x,y,zoom)` |
| `combine(op, ids)` | `union|subtract|intersect|exclude`→`boolean_<op>(ids)`; `flatten`→`flatten_nodes(ids)`; later `group`→`group_nodes(ids)`, `ungroup`→`ungroup_node(id)` |
| `import(format, source, name?, color?, css?, language?, tailwind?, parent_id?, x?, y?)` | `svg`→`import_svg(svg: source, name?, color?, parent_id?, x?, y?)`; `code`→`import_code(code: source, css?, language?, tailwind?, parent_id?, x?, y?)`; later `mermaid`→`import_mermaid(mermaid: source, ...)` |
| `export(format, ids?, path?, ...)` | `svg`→`export_svg(ids?, path?)`; `pdf`→`export_pdf(ids?, path?, mode?, page_ids?, embed_fonts?)`; later `html`, `video` |
| `component(action, ids?, component_id?, x?, y?)` | `create`→`node_to_component(ids)`; `instance`→`create_instance(component_id, x?, y?)`; later `variants`, `detach`, `slot`, `swap`, `reset_overrides`, `library_list`, `library_insert`, `list` |
| `variables(action, ...)` | `list`→`list_variables(type?)`; `create`→`create_variable(name, type, collection_id, value?)`; `set`→`set_variable(id, mode, value)`; `bind`→`bind_variable(node_id, field, variable_id)`; `list_collections`→`list_collections()`; `create_collection`→`create_collection(name)`; later `get`, `find`, `delete`, `unbind`, `get_collection`, `delete_collection` |
| `fonts(action, family?, scope?)` | `status`→`get_font_status()`; `list`→`list_fonts(family?, scope?)`; `available`→`list_available_fonts(family?)` |
| `analyze(kind, ...)` | `colors`→`analyze_colors(limit?, show_similar?, threshold?)`; `typography`→`analyze_typography(limit?, group_by?)`; later `spacing`, `clusters`, `overlaps` |
| `lint(fix?, ids?, preset?, rules?, limit?, suggestions?)` | `fix` false→`lint(ids?, preset?, rules?, limit?)`; `fix` true→`lint_fix(ids?, preset?, rules?, suggestions?)` |
| `design_memory(action, ...)` | `get`→`get_design_memory()`; `check`→`check_design_values(colors?, fonts?, font_sizes?, spacing?, radius?)`; `record`→`record_design_decision(text, example_node_id?)` |
| `diff(mode, from, to, ...)` | `visual`→`diff_visual(from, to, scale?, maxEdge?, threshold?)`; later `tree`→`diff_create`, `show`, `apply`, `changes` |
| `tokens(action, files, ...)` | `sync`→`sync_tokens(files, conflicts?, limit?)`; later `export`→`design_to_tokens`, `drift`→`token_drift` |
| `browser(action, ...)` | `load`→`browser_load_page`; `screenshot`→`browser_screenshot`; `element`→`browser_element`; `read_element`→`browser_read_element`; `read_outline`→`browser_read_outline`; `screenshot_to_canvas`→`browser_screenshot_to_canvas`; `snapshot`→`browser_snapshot` (each with its own args) |
| `image_ai(action, ...)` | `generate`→`generate_image`; `generate_svg`→`generate_svg`; `remove_background`→`remove_background(id)`; `replace_background`→`replace_background(id, prompt)`; `vectorize`→`vectorize_image(id)`; `stock_photo`→`stock_photo(requests)` |

The action argument names (`action`, `view`, `format`, `op`, `kind`, `mode`) follow what each old
family already used where one existed; one shared name (`action` everywhere) is the simpler
alternative if the owner prefers it.

### Multi-call compositions (3 tools) and other non-old behaviour — FLAGGED

| New tool | ≡ old sequence (fixed order) | Not expressible as old calls |
|---|---|---|
| `update_node(id, <update_node fields>, sizing_horizontal?, sizing_vertical?, grow?, align_self?, positioning?, radius?{top_left,…}, ...)` | `update_node(id, core fields)` then, if any child-layout field, `set_layout_child(id, …)` then, if `radius`, `set_radius(id, …)` | Old `update_node` is one atomic property edit (`sync/properties`); the sequence is not. A failure in step 2 leaves step 1 applied unless Rust rolls back. Result: last call's result (owner to confirm). With only old fields it is 1:1. |
| `set_text(id, content?, align_horizontal?, align_vertical?, auto_resize?, direction?, text_decoration?, hyperlink?, font_features?)` | `update_node(id, text: content)` then `set_text_properties(id, …)`; later `set_font`, `set_font_range`, `set_text_range_style` | same partial-apply question; font loading happens per call |
| `set_appearance(id, fill?{color,color_end,gradient}, stroke?{color,weight,align}, effect?{type,color,offset_x,offset_y,radius,spread})` | `set_fill(id, …)` then `set_stroke(id, …)` then `set_effects(id, …)` | same; also design-memory refusal undoes only the refused call today (`server instructions`, `runner.ts:194-197`) |
| New argument-error text for every new schema | none of the old calls produce `Invalid arguments for document: …` | generate it from the TS shim's Valibot schemas through the same `parseToolArgs` (`schema.ts:137`), so it is still TS output, but it is new behaviour the owner should see once |
| New `instructions` text and `read_skill` content naming new tools | none | rewrite `skill/instructions.ts` and `skills/pairdraw` (ADR-004 already requires the skill rewrite); owner approves the text |

Recommendation for the flagged three: run the sequence inside one undo group and **roll the whole
call back on the first failure**, returning that failure. Success path ≡ the old sequence
(recorded); failure path = "document equals before the call" + the failing old call's error,
written as owner-approved cases.

### Later families (cover the 78 later tools; not in v1)

`comments(action)` (4), `icons(action: search|fetch|insert)` (3), `path(action: get|set|scale|flip|move)` (5),
`create(kind: shape|vector|slice|connector)` (4), `layout_tools(action: arrange|rescale|find_empty_space|calc)` (4),
`replace(kind: fonts|properties)` (2); the rest attach as later actions to the families above
(`component`, `variables`, `page`, `viewport`, `analyze`, `diff`, `tokens`, `export`, `get_node`,
`combine`), plus `set_behaviour`, `set_constraints`, `set_minmax`, `set_rotation`, `set_blend`,
`set_locked`, `set_stroke_align`, `set_text_resize` as later `update_node` fields,
`create_variations/list_variations/pick_variation/get_statuses/set_status` and `script` per ADR-007.

### Count

v1: 15 unchanged + 20 families + 3 compositions (`update_node`, `set_text`, `set_appearance`;
the 15-row table does not list `update_node`) → **38 distinct v1 tools** (corrected 2026-12-11 by
the MCP oracle, whose manifest holds 38), plus 6 later families → about 44, near #16's
"about 45". All 38 used tools stay reachable: 13 keep their exact name and arguments
(`export_image`, `set_reactions`, `render`, `set_image_fill`, `find_nodes`, `update_node`,
`get_page_tree`, `list_documents`, `delete_node`, `batch_update`, `describe`, `read_skill`,
`get_style`); the other 25 move behind an action (or, for `set_fill`, into `set_appearance`) with
their old arguments unchanged.

## How to record the oracle

- **Headless (157 Core tools):** `pairdraw tool call <tool> <file> --args-file - --json` runs any
  tool in `CLI_TOOLS` (= MCP-exposed Core tools, `packages/cli/src/session/tools.ts:8-17`) against
  a file in-process (`packages/cli/src/commands/tool.ts:94-160`). Two traps: the CLI defaults
  design memory to `warn` while MCP uses `refuse` (`tool.ts:111-134`,
  `bridge/tool-handlers.ts:65-67`), so record with `--enforce-design-memory`; and the CLI's output
  is the tool result, not the MCP envelope, so the envelope (pretty JSON, image split, error JSON,
  size limit) is recorded once separately through the stdio server.
- **Sequences:** multi-call cases need state between calls: use `pairdraw shell <file>` with piped
  lines (non-TTY mode, `packages/cli/src/commands/shell.ts:100`) or chain `tool call … --output`
  files. Better: the TS shim harness calls `ALL_TOOLS` through `runHeadlessTool`
  (`packages/cli/src/tool-data.ts:106`) in one process and writes one transcript per case.
- **Fonts offline:** `tests/helpers/fonts/offline.ts` is a Bun test preload that turns off web
  font providers; a CLI subprocess does not load it. Run the recorder under `bun test` with that
  preload, or `bun --preload tests/helpers/fonts/offline.ts …` (flag behaviour for `bun run` with
  a script **not verified**).
- **Need the app (no file mode):** the 13 app commands (`list_documents`, `save_file`,
  `open_file`, `list_recent_files`, `new_document`, `close_file`, `activate_document`, `undo`,
  `redo`, settings ×2 — `read_skill` and `get_codegen_prompt` answer without it) and the 7
  `browser_*` tools (desktop window). Headless but environment-bound, so record with fixed stubs:
  image AI and `stock_photo` (network, keys), `set_image_fill` with `url`, `list_available_fonts`
  (system/web fonts), icons (network). `get_selection`, `select_nodes`, `viewport_*` run headless
  against an in-memory selection/viewport (**not verified** whether that equals the app's
  answers).
- **Recording app commands:** two layers. (a) The MCP-layer contract (argument checks, path
  checks inside the root, result wrapping such as `{ saved: true, path }`,
  `registration.ts:248-493`) with a fake `/rpc` server and a temp discovery file, the pattern in
  `packages/cli/tests/commands/app.test.ts:42-102` (it records what is sent and returns canned
  replies). (b) The app's real answers (document lists, undo refusal when the newest change is the
  user's) from an isolated dev app driven through `pairdraw-mcp`, per the memory note on isolated
  desktop builds; these are fewer cases and are best written as owner-approved cases with the
  recorded TS replies attached.

## Semantic traps for the port

- **Argument errors are raw text, tool errors are JSON** (`registration.ts:163-166` vs
  `result.ts:44-47`). A port that unifies them changes every error transcript.
- **Valibot default messages** ("Invalid type: Expected string but received 5", picklist and
  strict-object wording) are part of the error text (`schema.ts:174-265`); port the messages, not
  serde's.
- **Union branch choice** in errors picks the branch with the fewest issues
  (`schema.ts:207-224`); `batch_update.operations` accepts an array or a JSON string
  (`structure/batch.ts:117-123`) and its error text differs by branch.
- **JSON printing:** insertion key order (needs `serde_json` `preserve_order`), JS number text
  (`1` not `1.0`, `1e21` thresholds, `-0` printed as `0`), non-ASCII left unescaped, lone
  surrogates escaped by `JSON.stringify` but rejected by Rust `String`.
- **Size limit counts UTF-8 bytes of the pretty text** (900,000, `result.ts:9-31`); an image's
  limit counts Base64 bytes (`registration.ts:220-232`).
- **`execution.mutation` decides annotations and deadlines:** `readOnlyHint` = read,
  `destructiveHint` = write; `sync/properties` counts as write (`manifest.ts:6-28`,
  `schema.ts:266-268`). A consolidated tool mixing read and write actions (e.g. `document`,
  `selection`, `variables`) must pick one annotation; `destructiveHint: true` for the family is
  the safe choice but changes how clients prompt for read actions.
- **Selection scope keys on tool names** (`tool/scope.ts:12-19`: `get_selection`, `get_node`,
  `get_css`, `get_page_tree`, `describe`, `export_image`). Under the new names it must key on
  (tool, action): `selection:get`, `get_node:node`, `get_code:css`.
- **Disabled tools and Tool access settings key on old names** (`tool/policy.ts:11-15`, discovery
  `disabledTools`); users' saved lists need a mapping or a reset.
- **Undo entries:** today one entry per call (`runner.ts:114-125`); a composition must make one
  entry, or `history(undo)` steps back only part of a call.
- **Design memory refuses and undoes per call** (`runner.ts:194-197`, server instructions); in a
  composition the refusal of step 2 must also undo step 1 if the call is atomic.
- **Server instructions name tools** (`skill/instructions.ts:40-54`: `list_documents`,
  `export_image`, `undo`, `get_codegen_prompt`, `get_design_memory`, `new_document`,
  `open_file`); they must be regenerated for the new names, and Codex shows only the first 512
  characters (`instructions.ts:56-61`).
- **`save_file`/`open_file`/`new_document`/`list_recent_files` depend on `PAIRDRAW_MCP_ROOT`:**
  without a root, `open_file`, `new_document` and `list_recent_files` are not listed
  (`registration.ts:309-404`), and `save_file`'s schema loses `path` (`registration.ts:270-284`).
  `document`'s action list must vary the same way.
- **File outputs are written by the MCP process**, not the tool (`tool/output.ts:316-336`): with
  the in-process server this moves into the app, still confined to the root with symlink checks.
- **Timeouts:** 20 s reads, 120 s writes and long tools, 135 s bridge (`server.ts:96-105`,
  `stdio/bridge.ts:17-19`); keep the bridge's 135 s so a slow render is not reported as failed and
  then applied.
- **Agent presence:** each call carries `agent { session, kind, client }` and the client name from
  `initialize.clientInfo` (`registration.ts:117-136`); agent cursors are kept (ADR-002), so the
  stdio binary must forward its session id and client name in `/rpc` args as today.

## Open questions for the owner

1. Approve the draft surface (names, families, action words) or name changes. Should old names stay
   as aliases for one release (issue #16 asks the same)?
2. Flagged compositions (`update_node` extended, `set_text`, `set_appearance`): roll back the whole
   call on failure (recommended) or apply partially like the old sequence?
3. `export_image` alone plus `export(format)` beside it (draft), or one `export` tool?
4. How `pairdraw-mcp` reaches PATH for the Rust app: installer link from the app bundle, or the
   npm package with prebuilt binaries?
5. Keep `get_settings`/`update_settings` over MCP (audit dropped them as a guess)?
6. Family annotation: mark mixed read/write families `destructiveHint: true`, or split read and
   write families (more tools)?

## Sources

- crates.io API, rmcp versions: https://crates.io/api/v1/crates/rmcp (read 2026-12-09; max stable 3.12.1, 2026-12-02)
- rmcp 3.12.1 crate source: https://crates.io/api/v1/crates/rmcp/3.12.1/download — `Cargo.toml`, `src/model.rs`, `src/model/tool.rs`, `src/model/content.rs`, `src/service/server.rs`, `src/handler/server.rs`, `src/handler/server/common.rs`, `src/handler/server/router/tool.rs`, `src/transport/io.rs`, `src/transport/streamable_http_server/tower.rs` (lines cited above)
- Slint 1.19.1 `invoke_from_event_loop`: https://docs.rs/slint/1.19.1/slint/fn.invoke_from_event_loop.html
- `@modelcontextprotocol/server` 2.0.0 and `@modelcontextprotocol/core` 2.0.0 as installed in `node_modules/.bun/` (dist files cited above); versions in `bun.lock:1627,1633`
- Pairdraw at `003ed1ce49`: `packages/mcp/src/**`, `src/app/automation/**`, `packages/core/src/tools/schema.ts`, `packages/core/src/tools/structure/batch.ts`, `packages/cli/src/commands/tool.ts`, `packages/cli/src/session/tools.ts`, `packages/cli/tests/commands/app.test.ts`, `tests/helpers/fonts/offline.ts`, `desktop/src/agents/mcp_clients.rs`, `desktop/src/agents/mcp_clients/entry.rs`, `desktop/src/agents/mcp.rs` (paths:lines cited inline)
- Tool inventory: the 157 MCP-exposed Core tools with execution kind and argument names, listed from `ALL_TOOLS` with `isToolExposed(def, 'mcp')`
- Issue #16: `gh issue view 16 --repo BadryansahBangsawan/pairdraw` (the `mine` remote), "feat(mcp): consolidate the tool surface from 176 tools to about 45", open. The `origin` remote (`open-pencil/open-pencil`) #16 is an unrelated merged PR ("Port 40+ figma-use tools").
- `rust/research/feature-audit.md` (Minimum agent toolset, Decisions), `rust/DECISIONS.md` ADR-002…ADR-011, `rust/research/ui-framework.md` (revised verdict)

DONE
