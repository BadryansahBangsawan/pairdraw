# Spec: the consolidated MCP surface of the Rust app (milestone 2, row 2.3)

Status: **approved by the owner** (2026-12-11, ADR-033). Row 2.4 builds on it (ADR-005). Evidence and the full tool tables: `rust/research/mcp-rust.md`.

- **Goal:** the Rust app serves 38 v1 MCP tools (15 unchanged, 20 action families, 3 compositions; first counted as 37, which missed `update_node`) that replace the 84 old tools in v1 scope (71
  audit set, 7 `browser_*`, 6 image AI), with 6 later families for the 78 later tools. The table is
  `research/mcp-rust.md`, "Draft consolidated surface".
- **Since then:** two tools the web app never had, `ask_person` and `notes` (ADR-072), make 40. `notes` also takes over
  `get_comments`, `reply_to_comment` and `resolve_comment`.
- **Proof:** every new tool is defined as old TS tool calls. A TS shim over `ALL_TOOLS` (Valibot
  schemas for the new tools plus a dispatch table) records transcripts at `003ed1ce49`; the Rust
  server must match them byte for byte (`tools/list`, results, argument-error text). The three
  compositions' failure paths and the new instructions text are owner-approved cases.
- **Shape:** the MCP server runs inside the app (axum on `mcp.sock` 0600, TCP `127.0.0.1:7600` on
  Windows; `/health`, `/rpc`, `/mcp` on rmcp `=3.12.1` with a hand-written tool table, not its
  macros). `pairdraw-mcp` is a small Rust stdio binary holding the manifest, so `initialize` and
  `tools/list` answer with the app closed, and forwarding calls to `/rpc`. Discovery file, token,
  modes, `/rpc` body, scope, disabled tools, root checks and the 135 s bridge timeout stay as today.
  Each call is one message to the editor state owner and one undo entry.
- **Not in it:** agents, in-app chat, WebMCP, the webview bridge, `/files`, the app-attach
  watchdog (ADR-002, ADR-003, ADR-008).

## The six open questions, with the lead's recommendation

| # | Question | Recommendation | Why |
|---|---|---|---|
| 1 | Approve the draft names, families and action words; old names as aliases for one release? | Approve the draft as written; **no aliases** in `tools/list`. Saved disabled-tools lists and selection scope map old names to `(tool, action)` once on load. | Clients reread `tools/list` every session; aliases would double the surface the consolidation removes. The mapping keeps users' settings. |
| 2 | `update_node` (extended), `set_text`, `set_appearance`: roll back or apply partially on failure? | **Roll back the whole call** in one undo group and return the failing old call's error. | One call = one undo entry and one design-memory refusal, as today; partial state is what agents handle worst. |
| 3 | `export_image` alone beside `export(format)`, or one `export` tool? | Keep the draft: `export_image` unchanged, `export(format: svg\|pdf)` beside it. | `export_image` is the most-used tool; renaming it breaks every agent prompt that names it. |
| 4 | How `pairdraw-mcp` reaches PATH | Ship the binary inside the app bundle; the app's MCP installer (kept by ADR-008) links it onto PATH, as it already writes client configs. | The Rust app has no Node, so the npm route would add a second distribution to maintain. |
| 5 | `get_settings`/`update_settings` over MCP | Leave out of v1; add as a later family if an agent needs them. | The audit found no agent use; settings writes from an agent are a risk with no recorded need. |
| 6 | Annotations of mixed read/write families | Families with any write action are `destructiveHint: true`; pure read families (`get_node`, `get_code`, `analyze`, `fonts`) stay `readOnlyHint: true`. No split. | Safe default, no extra tools; clients prompt for reads only in mixed families. |

## Done

`pairdraw-mcp` and the in-app server replay every recorded transcript of the shim, the approved
failure cases pass, and `rust-anything gate` passes for each MCP crate. Open: the Rust CLI has no app
mode yet, and the app's `/rpc` answers "Unported" to `info`, `tree`, `find` and the other commands of
the old CLI (`rust/HANDOFF.md`, state on 2026-12-26).
