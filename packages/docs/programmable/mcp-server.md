---
title: MCP Server
description: Connect Claude Code, Codex, VS Code Copilot, Antigravity, Hermes Agent, Cursor, and other MCP clients to Pairdraw for AI-assisted design inspection and editing.
---

# MCP Server

Pairdraw includes an MCP (Model Context Protocol) server that lets AI coding tools — Claude Code, Codex, GitHub Copilot in VS Code, Antigravity, Hermes Agent, Cursor, Windsurf, etc. — read and change the document you have open. The server runs inside the app, on this computer only. [Coding agents](./coding-agents) shows what you see on the canvas while an agent works.

Two transports: **stdio** for MCP clients, and **Streamable HTTP** for scripts. On macOS and Linux, stdio clients reach the app through a private Unix domain socket and fall back to localhost TCP; Windows uses TCP.

## What agents may do {#tool-access-settings}

**Settings → AI assistants → Allowed actions** lists every tool in groups: read the design, change layers, components and variables, export files, open and create documents, read web pages, and use paid image services. Turn off a group or a single action, or search for one. **Allow all** turns everything on again.

The page also holds the folder agents can open and save in, which is your home folder until you choose another, and **Require a secret token**, which is on by default. Restart the server from the page to use a change, then connect your agents again.

## Share only the selection {#selection-scope}

Turn on **Only see the layers I select** in **Settings → AI assistants** to let MCP clients read only the layers you select. Clients then get `selection` (reading it), `get_node`, `get_code` (as CSS), `get_page_tree`, `describe`, and `export_image`, and no tools that edit, open files, or list documents. Every node a call names must be a selected layer or inside one. `export_image` returns the image but cannot write it to a file. With nothing selected, calls fail and ask the user to select layers.

The server enforces this on every call it sends to the app, including `POST /rpc` and stdio clients, so a client cannot widen it. A stdio client can also limit itself while the server shares the whole document: set `PAIRDRAW_MCP_SCOPE=selection` for it.

## The program clients start {#program}

There is nothing to install: the server ships with Pairdraw. Every package holds the program stdio clients start, `pairdraw-mcp`, and the app keeps a copy of it in its data folder, renewed each time the app opens:

| System  | Program                                                                  |
| ------- | ------------------------------------------------------------------------ |
| macOS   | `~/Library/Application Support/engineer.badry.pairdraw/bin/pairdraw-mcp` |
| Linux   | `~/.local/share/engineer.badry.pairdraw/bin/pairdraw-mcp`                |
| Windows | `%LOCALAPPDATA%\engineer.badry.pairdraw\bin\pairdraw-mcp.exe`            |

Name that copy in a client's configuration. Its path stays the same when the app is updated or moved, also for an AppImage, whose own folder changes at every start. Pre-release builds use `engineer.badry.pairdraw.native` in place of `engineer.badry.pairdraw`.

From 1.0.0 the `@pairdraw/mcp` npm package holds no MCP server: it is published only for `pairdraw-connect`, which runs coding agents for the web version of Pairdraw, and its old `pairdraw-mcp` and `pairdraw-mcp-http` commands say where the server is and stop with an error. When an entry still starts the package, the switch of that client in **Settings → AI assistants** shows as off with a note, and turning it on points the entry at the app's program.

## Stdio (Claude Code, Codex, VS Code, etc.)

The stdio program finds the running app by itself. Make sure Pairdraw is open with a document: while it is closed, the program still connects, and each tool call answers that the app is not running.

Every client below starts that program. In the examples, replace `/full/path/to/pairdraw-mcp` with the path above, written in full, without `~` or `%LOCALAPPDATA%`; in JSON and TOML strings, double each backslash of a Windows path. **Copy** in **Settings → AI assistants** copies the path. Name the server `pairdraw` so tool names and the examples here match.

### Set up from the app {#client-setup}

The app can write the entry for you. Open **Settings → AI assistants** and, under **Use Pairdraw from**, turn on each app you use: Claude Code, Claude Desktop, Codex, Gemini CLI, OpenCode, Kiro, Cursor, VS Code, agy, or omp. Turning a switch on adds a `pairdraw` entry that starts the app's program to that app's own config file, the file this page names for it; turning it off removes the entry again. Everything else in the file, including comments and formatting, stays as it was, and before its first change the app keeps a copy of the file next to it with `.pairdraw.bak` appended to the name.

| App            | File                                                                          |
| -------------- | ----------------------------------------------------------------------------- |
| Claude Code    | `~/.claude.json` (in `CLAUDE_CONFIG_DIR` when set)                            |
| Claude Desktop | `claude_desktop_config.json` in Claude's settings folder                      |
| Codex          | `~/.codex/config.toml` (in `CODEX_HOME` when set)                             |
| Gemini CLI     | `~/.gemini/settings.json`                                                     |
| OpenCode       | `~/.config/opencode/opencode.json`, or `opencode.jsonc` when only that exists |
| Kiro           | `~/.kiro/settings/mcp.json`                                                   |
| Cursor         | `~/.cursor/mcp.json`                                                          |
| VS Code        | `mcp.json` in your user profile                                               |
| agy            | `~/.gemini/config/mcp_config.json`                                            |
| omp            | `~/.omp/agent/mcp.json` (in `PI_CODING_AGENT_DIR` when set)                   |

An app shows as not found until its settings folder exists, so run it once first. A switch stays locked when the file has syntax errors, or when the entry was written by hand in a form the app does not rewrite, such as a Codex inline table, or Codex keeps all its servers in one inline `mcp_servers = { … }` table; edit the file yourself in those cases. The app checks each write and refuses one that would change anything in the file beyond that entry. Restart the app, or reload its MCP servers, after a change.

### Claude Code

Register the server with Claude Code:

```sh
# Pairdraw → Settings → AI assistants
claude mcp add --scope user pairdraw -- "/full/path/to/pairdraw-mcp"
```

Check the connection:

```sh
claude mcp list
```

Claude Code asks before using each MCP tool unless you allow the server's tools. To auto-approve Pairdraw tools only, add this to `~/.claude/settings.json`:

```json
{
  "permissions": {
    "allow": ["mcp__pairdraw__*"]
  }
}
```

This is narrower than `--permission-mode bypassPermissions`, which skips prompts for every tool. You can also approve tools interactively from Claude's prompt by choosing “Yes, and don't ask again”.

Example prompt:

```text
Use the pairdraw MCP server to inspect the current page and create a small hero section on the canvas.
```

Type `/mcp__pairdraw__design` to load the [design skill](#design-skill) into the conversation, or mention `@pairdraw:pairdraw://skills/pairdraw/SKILL.md` to attach it.

### Codex

Register the server with the Codex CLI:

```sh
codex mcp add pairdraw -- "/full/path/to/pairdraw-mcp"
```

This writes the entry to `~/.codex/config.toml`, where you can also add it by hand:

```toml
[mcp_servers.pairdraw]
command = "/full/path/to/pairdraw-mcp"
```

Run `/mcp` in Codex to check the connection. The Codex IDE extension reads the same file. Codex follows the server's instructions, which tell it to call `read_skill` before designing.

### GitHub Copilot in VS Code

Add the server to the workspace's `.vscode/mcp.json`. VS Code uses a `servers` key, not `mcpServers`:

```json
{
  "servers": {
    "pairdraw": {
      "type": "stdio",
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

To add it to your user profile instead, run:

```sh
code --add-mcp '{"name":"pairdraw","type":"stdio","command":"/full/path/to/pairdraw-mcp"}'
```

Start the server from the `mcp.json` editor or with **MCP: List Servers**, then use the tools from Copilot Chat in agent mode. Type `/pairdraw.design` to load the [design skill](#design-skill), or attach its files from **Add Context** → **MCP Resources**.

### Antigravity

In the Agent panel, open the **…** menu and choose **MCP Servers** → **Manage MCP Servers** → **View raw config**. Add the server to `mcp_config.json` and save:

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Keep any servers already in the file. Refresh the list in **Manage MCP Servers** to connect.

### Hermes Agent

Add the server under `mcp_servers` in `~/.hermes/config.yaml`:

```yaml
mcp_servers:
  pairdraw:
    command: '/full/path/to/pairdraw-mcp'
```

Run `/reload-mcp` in a running session, or start a new one. Hermes also offers the server's resources and prompts as tools, so the agent can read the [design skill](#design-skill) through `read_skill` or the resources.

### Other MCP clients

Add to your MCP config (for example `.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

## HTTP

While the app runs, its server also listens on `http://127.0.0.1:7600`. Under **Another app**, **Settings → AI assistants** shows the address and copies it.

- `GET /health` — server and app status; never returns the token.
- `POST /mcp` — MCP Streamable HTTP. Sessions use the `mcp-session-id` header.
- `POST /rpc` — single calls from scripts, as the [CLI](./cli/app-control) makes them.

Security defaults:

- TCP binds to `127.0.0.1` only. When another program already uses port 7600, the settings page says so.
- `/mcp` and `/rpc` need `Authorization: Bearer <token>`. The app makes the token and keeps it in a private file, `mcp.json`, next to the socket; on macOS both are in `~/Library/Application Support/Pairdraw`. Only your user can read them.
- File operations stay inside the folder set in **Settings → AI assistants** and refuse links that lead out of it.

## Workflow

1. **Discover targets** — call `list_documents` first when more than one document or page may be open. It returns `document_id` and page IDs.
2. **Open** — `document` with action `open` for a `.fig` or `.pen` file, `new` for a blank canvas, or `recent` to list recently opened files.
3. **Read** — `get_page_tree`, `find_nodes`, `get_node`, `describe`, `get_code`
4. **Create** — `render` (JSX), `import` (SVG, HTML, or JSX), `component`
5. **Change** — `update_node`, `set_appearance`, `set_text`, `set_layout`, `batch_update`, `reparent_node`, `delete_node`
6. **Check** — `export_image` to look at the result, `lint` for problems
7. **Save** — `document` with action `save`
8. **Close** — `document` with action `close`. With unsaved changes it fails unless `unsaved` is `"save"` or `"discard"`; it never prompts in the app.

`history` steps back through the agent's own changes. Each call that edits is one undo step.

Each session keeps the document it edits, also after the person switches tabs. When that document has been closed, calls fail until the session calls `list_documents` and passes `document_id`, or opens or creates a document.

Most tools accept optional `document_id` and `page_id` fields. Pass them explicitly instead of relying on the visible tab and page.

## AI Agent Skill

Teach your AI coding agent to use Pairdraw:

```sh
npx skills add BadryansahBangsawan/pairdraw
```

Works with Claude Code, Cursor, Windsurf, Codex, and any agent that supports [skills](https://skills.sh).

### Design skill over MCP {#design-skill}

Clients that cannot install skills read the same skill from the server, which holds the copy it was released with:

- **Instructions** — when a client connects, the server tells it to read the skill before designing.
- **`read_skill` tool** — returns `SKILL.md`, or with `path: "references/design-authoring.md"` the JSX reference for `render`. It works in every client that supports tools.
- **Resources** — `pairdraw://skills/pairdraw/SKILL.md` and `pairdraw://skills/pairdraw/references/design-authoring.md`, as Markdown.
- **`design` prompt** — loads both files into the conversation, with an optional `task` such as `a pricing page`. Clients show it as a slash command.

## Tools

The app offers 40 tools. A tool with several actions takes the action as an argument.

### Documents

| Tool             | What it does                                                                     |
| ---------------- | -------------------------------------------------------------------------------- |
| `list_documents` | The open documents with their pages                                              |
| `document`       | `open`, `new`, `save`, `close`, or `activate` a document, or list `recent` files |
| `page`           | `list`, `create`, or `switch` pages, or get the `bounds` of one                  |
| `history`        | `undo` or `redo` the newest change an agent or the CLI made                      |

### Read

| Tool            | What it does                                                                                            |
| --------------- | ------------------------------------------------------------------------------------------------------- |
| `get_page_tree` | The layers of a page: id, type, name, size, and text                                                    |
| `find_nodes`    | Layers by name or type                                                                                  |
| `get_node`      | One layer: all of its properties, or its `bounds`, `ancestors`, `children`, `reactions`, or `behaviour` |
| `describe`      | What layers are and how they are built, in words                                                        |
| `get_code`      | A layer as JSX or CSS                                                                                   |
| `selection`     | `get` the selected layers, or `set` them                                                                |
| `viewport`      | Bring layers into view                                                                                  |
| `fonts`         | The fonts a document uses, is missing, or could use                                                     |

### Create and change

| Tool             | What it does                                                     |
| ---------------- | ---------------------------------------------------------------- |
| `render`         | Draw layers from JSX                                             |
| `import`         | Turn SVG, HTML, or JSX into layers                               |
| `update_node`    | Position, size, and other properties of a layer                  |
| `batch_update`   | Many changes in one step, all or nothing                         |
| `set_text`       | Text and how it is set                                           |
| `set_appearance` | Fill, stroke, and effects                                        |
| `set_image_fill` | A picture as a fill                                              |
| `set_layout`     | Auto layout of a frame                                           |
| `set_reactions`  | Prototype connections of a layer                                 |
| `combine`        | `union`, `subtract`, `intersect`, `exclude`, or `flatten` layers |
| `reparent_node`  | Move a layer into another                                        |
| `delete_node`    | Delete a layer                                                   |

### Components, variables, and rules

| Tool            | What it does                                                                      |
| --------------- | --------------------------------------------------------------------------------- |
| `component`     | Make a component, or an instance of one                                           |
| `variables`     | List, create, set, and bind variables, and their collections                      |
| `tokens`        | Keep variables and a token file in step                                           |
| `design_memory` | Read the document's design rules, check values against them, or record a decision |

### Check and compare

| Tool      | What it does                                 |
| --------- | -------------------------------------------- |
| `lint`    | Problems of a design, and their safe fixes   |
| `analyze` | The colors or the typography in use          |
| `diff`    | A picture of what differs between two layers |

### Export

| Tool           | What it does                  |
| -------------- | ----------------------------- |
| `export_image` | Layers as PNG, JPG, or WEBP   |
| `export`       | Layers or pages as SVG or PDF |

### Guidance

| Tool                 | What it does                            |
| -------------------- | --------------------------------------- |
| `read_skill`         | The design skill                        |
| `get_style`          | Visual directions to design in          |
| `get_codegen_prompt` | How to turn a design into frontend code |

### Browser, images, and the person

| Tool         | What it does                                                                                              |
| ------------ | --------------------------------------------------------------------------------------------------------- |
| `browser`    | Load a page in the [built-in browser](/user-guide/browser), read it, or bring it onto the canvas          |
| `image_ai`   | Generate or edit images with your own key, vectorize one, or find a [stock photo](/user-guide/photos)     |
| `ask_person` | Ask the person one question [on the canvas](./coding-agents#answer-on-the-canvas) and wait for the answer |
| `notes`      | List the [notes left for the agent](./coding-agents#leave-it-a-note), `reply` to one, or mark it `done`   |
