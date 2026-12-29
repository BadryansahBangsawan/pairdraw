#!/usr/bin/env node
// Installed as `pairdraw-mcp` and `pairdraw-mcp-http`, the server programs this package held up to
// 0.22.5, so that a configuration that still starts one is told where the server is now. An MCP
// client reads stdout as protocol, so nothing may be written there.
process.stderr.write(
  'The Pairdraw MCP server left the @pairdraw/mcp npm package and ships in the desktop app: ' +
    'turn your client on there in Settings, AI assistants. ' +
    'https://pairdraw.dev/programmable/mcp-server\n'
)
process.exitCode = 1
