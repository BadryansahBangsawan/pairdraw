# @pairdraw/mcp

The TypeScript MCP server and the `pairdraw-connect` companion. The package is not published from 1.0.0 on: the desktop app ships its own MCP server (`rust/mcp`), which needs neither npm nor Node.

This workspace stays for the code others build from: the web app and the CLI bundle parts of it, the web app's coding agents run `pairdraw-connect`, and the Rust server is checked against it.

- Setup and client configuration: https://github.com/BadryansahBangsawan/pairdraw/blob/main/packages/docs/programmable/mcp-server.md
- Coding agents in the browser (`pairdraw-connect`): https://github.com/BadryansahBangsawan/pairdraw/blob/v0.22.5/packages/docs/programmable/browser-agents.md
- Source and issues: https://github.com/BadryansahBangsawan/pairdraw

MIT License.
