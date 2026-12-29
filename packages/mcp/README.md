# @pairdraw/mcp

`pairdraw-connect`, the companion that runs coding agents for the Pairdraw web app. It starts Pairdraw's MCP server with an agent bridge on your computer and prints a link that pairs the browser tab:

```sh
npx -p @pairdraw/mcp pairdraw-connect
```

`pairdraw-connect --help` lists its options.

**Looking for the MCP server for Claude Code, Codex, or another client?** It ships in the Pairdraw desktop app and is no longer in this package. Turn your client on in the app under **Settings, AI assistants**. From 1.0.0 on, `pairdraw-mcp` and `pairdraw-mcp-http` from this package only say so on stderr and exit with an error.

- MCP server setup: https://github.com/BadryansahBangsawan/pairdraw/blob/main/packages/docs/programmable/mcp-server.md
- Coding agents in the browser: https://github.com/BadryansahBangsawan/pairdraw/blob/v0.22.5/packages/docs/programmable/browser-agents.md
- Source and issues: https://github.com/BadryansahBangsawan/pairdraw

MIT License.
