---
title: Open by design
description: "Pairdraw's ground rules: no MCP call caps, no account, no seats, local files, MIT, and your own agent and key. Copy-paste setup for Claude Code, Codex, Cursor, agy, and Pi."
---

# Open by design

This page states the rules Pairdraw is built on, so you can check them against the tool you use today.

| | Pairdraw | What it means in practice |
| --- | --- | --- |
| MCP call caps | None | An agent can read, edit, and re-read as often as the task needs. Your provider's rate limit is the only meter ([MCP server](/programmable/mcp-server)). |
| Account | None | Nothing to sign in to, and no document upload. A local document never leaves the machine ([README](https://github.com/BadryansahBangsawan/pairdraw#readme)). |
| Seats | None | Everyone who opens the app runs the whole editor. |
| Agent | Yours | Claude Code, Codex, Cursor, agy, Pi, or anything that speaks MCP. Pairdraw has no chat of its own. |
| Key | Yours | Your agent brings its own model and key, and the image tools use your own key; no markup and no credit pool. |
| Files | Local | `.fig` and `.pen` files on disk, opened and saved without a server. |
| Licence | MIT | Editor, CLI, and packages ([LICENSE](https://github.com/BadryansahBangsawan/pairdraw/blob/main/LICENSE)). |

None of this is a trial tier. The same editor is what you get with no account.

## Setup

The server ships with the app: register it with the agent you use. The app must be open with a document loaded, because the server talks to the running editor. Every client starts the program the app keeps in its data folder; replace `/full/path/to/pairdraw-mcp` below with [its full path](/programmable/mcp-server#program).

### Claude Code

```sh
claude mcp add --scope user pairdraw -- "/full/path/to/pairdraw-mcp"
```

### Codex

```sh
codex mcp add pairdraw -- "/full/path/to/pairdraw-mcp"
```

That writes `~/.codex/config.toml`, where the entry can also be added by hand:

```toml
[mcp_servers.pairdraw]
command = "/full/path/to/pairdraw-mcp"
```

### Cursor

Add the server to `~/.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

### Pi

Add the server to `~/.omp/agent/mcp.json`, or to the folder named by `PI_CODING_AGENT_DIR` when it is set:

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Restart or reload the agent after a change. **Settings → AI assistants**, under **Use Pairdraw from**, can write these entries for you and keeps a `.pairdraw.bak` copy of each file it edits ([client setup](/programmable/mcp-server#client-setup)).

## Teach the agent the editor

```sh
npx skills add BadryansahBangsawan/pairdraw
```

The skill covers the CLI, the MCP tools, and design JSX. Clients that cannot install skills read the same text from the server with `read_skill` ([design skill](/programmable/mcp-server#design-skill)).

## What you run yourself

- **The server.** The app runs it on this computer. `pairdraw-mcp` connects stdio clients to it, and other clients use its HTTP address ([MCP server](/programmable/mcp-server)).
- **The model bill.** Pairdraw adds nothing on top of what your provider charges.
