#!/usr/bin/env node
import { devAgentBridgeFromEnv } from '#mcp/agents/index'
import { resolveMCPRoot } from '#mcp/root'
import { MCP_VERSION, startServer } from '#mcp/server'
import { readToolPolicyFromEnv } from '#mcp/tool/policy'
import { stopDiscoveredServer } from '#mcp/transport/discovery'
import { resolveCORSOrigins } from '#mcp/transport/origins'

// Replaces a server a previous app version left running: the app starts the installed entry with
// the PID its own discovery file names, and this process stops it only when the file and the
// answering server agree (see stopDiscoveredServer).
const stopAt = process.argv.indexOf('--stop')
if (stopAt !== -1) {
  const pid = Number(process.argv[stopAt + 1])
  const stopped = Number.isSafeInteger(pid) && pid > 0 ? await stopDiscoveredServer(pid) : false
  process.exit(stopped ? 0 : 2)
}

if (process.argv.includes('--version')) {
  process.stdout.write(`${MCP_VERSION}\n`)
  process.exit(0)
}

if (process.argv.includes('--help') || process.argv.includes('-h')) {
  process.stdout.write(
    `pairdraw-mcp-http\n\n` +
      `Start the Pairdraw MCP server.\n\n` +
      `On macOS/Linux, the server listens on a Unix domain socket by default\n` +
      `with optional TCP for browser clients. On Windows, only TCP is available.\n\n` +
      `Options:\n` +
      `  --help, -h    Show this help message\n` +
      `  --version     Print the version\n\n` +
      `Environment variables:\n` +
      `  PORT                         TCP port (default: 7600, set to 0 to disable TCP)\n` +
      `  PAIRDRAW_MCP_SOCKET        Override Unix socket path (recorded in the discovery file)\n` +
      `  PAIRDRAW_MCP_DISCOVERY_PATH Override discovery file (mcp.json) location; defaults to the\n` +
      `                               platform path. Parent dir created 0o700. Mainly for test isolation.\n` +
      `  PAIRDRAW_MCP_TCP           Deprecated — TCP is controlled by PORT (>0 = on, 0 = off)\n` +
      `  PAIRDRAW_MCP_AUTH_TOKEN    Bearer token for MCP and RPC auth\n` +
      `  PAIRDRAW_MCP_ROOT          Allowed directory for file-scoped tools (default: home directory on Windows, current working directory elsewhere)\n` +
      `  PAIRDRAW_MCP_EVAL           Set to 1 to enable the eval tool\n` +
      `  PAIRDRAW_MCP_SESSION_IDLE_TIMEOUT_MS\n` +
      `                               Close sessions idle this long, in ms (default: 900000;\n` +
      `                               0 disables). An open GET/SSE stream is not activity.\n` +
      `  PAIRDRAW_MCP_DISABLED_TOOLS Comma-separated tool names to omit\n` +
      `  PAIRDRAW_MCP_SCOPE         "selection" to let clients read only the selected layers\n` +
      `                               (default: "document")\n` +
      `  PAIRDRAW_MCP_CORS_ORIGIN   Allowed CORS origins, comma-separated.\n` +
      `                               Defaults to the desktop app origin, since the app\n` +
      `                               webview is the only view that calls this server.\n` +
      `  PAIRDRAW_MCP_APP_TIMEOUT_MS  If set, close the server and remove its discovery\n` +
      `                               file after no app is attached for this many ms. The\n` +
      `                               grace period starts at startup and after disconnects.\n` +
      `                               Unset/0 disables it (default) — do not set this for\n` +
      `                               manual/CLI use, since nothing may ever register.\n` +
      `  PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE  Set to 1 to shut down when stdin closes, so a\n` +
      `                               parent that starts the server through a shell wrapper\n` +
      `                               can stop it by closing the pipe. Unset for manual/CLI use.\n` +
      `  PAIRDRAW_MCP_AGENTS        Set to 1, with the two variables below, to start the agent\n` +
      `                               bridge for one browser tab that the parent process gave\n` +
      `                               the same tokens, as \`bun run dev\` does; no pairing link.\n` +
      `                               The tokens are never written to the discovery file,\n` +
      `                               and the eval tool stays off.\n` +
      `  PAIRDRAW_MCP_AGENT_SESSION The tab's session token: 64 lowercase hex characters.\n` +
      `  PAIRDRAW_MCP_AGENT_TOKEN   The token the tab hands its agents, which reaches only\n` +
      `                               /mcp: 64 lowercase hex characters, not the session token.\n`
  )
  process.exit(0)
}

const rawPortText = (process.env.PORT ?? '7600').trim()
// Reject non-digit strings (including hex like "0x50" and partially-numeric like
// "7600abc") — Number.parseInt would silently parse these, masking misconfig.
if (!/^\d+$/.test(rawPortText)) {
  process.stderr.write(`Error: PORT must be an integer in 0–65535, got "${process.env.PORT}"\n`)
  process.exit(1)
}
const rawPort = Number.parseInt(rawPortText, 10)
// Validate PORT: must be an integer in 0–65535. 0 means "disable TCP".
if (rawPort < 0 || rawPort > 65535) {
  process.stderr.write(`Error: PORT must be an integer in 0–65535, got "${process.env.PORT}"\n`)
  process.exit(1)
}
const port = rawPort
// PAIRDRAW_MCP_TCP is accepted for backward compat but has no effect —
// the PORT value alone determines whether TCP is enabled (PORT=0 is the kill switch).
const withTcp = port > 0

const MAX_TIMEOUT_MS = 2_147_483_647

/** Read a millisecond timeout from the environment, exiting on an invalid value. */
function readTimeoutEnv(name: string): number | undefined {
  const text = process.env[name]?.trim()
  if (!text) return undefined
  const timeoutMs = Number(text)
  if (!/^\d+$/.test(text) || timeoutMs > MAX_TIMEOUT_MS) {
    process.stderr.write(
      `Error: ${name} must be an integer in 0–${MAX_TIMEOUT_MS}, got "${text}"\n`
    )
    process.exit(1)
  }
  return timeoutMs
}

const appAttachTimeoutMs = readTimeoutEnv('PAIRDRAW_MCP_APP_TIMEOUT_MS')
const sessionIdleTimeoutMs = readTimeoutEnv('PAIRDRAW_MCP_SESSION_IDLE_TIMEOUT_MS')

const toolPolicy = readToolPolicyFromEnv()

// The agent bridge starts programs, so a malformed session leaves it off rather than guessing.
const agents = devAgentBridgeFromEnv()
if (process.env.PAIRDRAW_MCP_AGENTS === '1' && !agents) {
  process.stderr.write(
    'Warning: PAIRDRAW_MCP_AGENTS=1 needs PAIRDRAW_MCP_AGENT_SESSION and ' +
      'PAIRDRAW_MCP_AGENT_TOKEN as two different 64-character lowercase hex tokens. ' +
      'Starting without the agent bridge.\n'
  )
}
// As in `pairdraw-connect`: agents reach `/mcp`, where eval would run any script they send.
if (agents && toolPolicy.allowEval) {
  process.stderr.write(
    'Warning: PAIRDRAW_MCP_EVAL=1 is ignored while the agent bridge is on ' +
      '(PAIRDRAW_MCP_AGENTS=1). Starting without the eval tool.\n'
  )
}

const handle = await startServer({
  httpPort: withTcp ? port : 0,
  withTcp,
  socketPath: process.env.PAIRDRAW_MCP_SOCKET?.trim() || null,
  enableEval: toolPolicy.allowEval && !agents,
  disabledTools: toolPolicy.disabledTools,
  scope: toolPolicy.scope,
  mcpRoot: resolveMCPRoot(process.env.PAIRDRAW_MCP_ROOT),
  // Auth token: undefined → auto-generate, empty string → disable auth,
  // non-empty → use trimmed value. Whitespace-only is rejected to prevent a
  // silent fallback to an auto-generated token when the operator intended to
  // set an explicit one.
  authToken: (() => {
    const raw = process.env.PAIRDRAW_MCP_AUTH_TOKEN
    if (raw === undefined) return undefined
    if (raw === '') return null
    const trimmed = raw.trim()
    if (!trimmed) {
      process.stderr.write(
        'Error: PAIRDRAW_MCP_AUTH_TOKEN is whitespace-only. Set a real token, or use an empty string to disable auth.\n'
      )
      process.exit(1)
    }
    return trimmed
  })(),
  corsOrigin: resolveCORSOrigins(process.env.PAIRDRAW_MCP_CORS_ORIGIN),
  appAttachTimeoutMs,
  // This process exists for the server it started, and resumed stdin keeps the event loop alive,
  // so a watchdog shutdown must end it rather than leave a process with no listeners.
  onAppAttachTimeout: () => process.exit(0),
  sessionIdleTimeoutMs,
  agents: agents ?? undefined
})

const readyMarker = process.env.PAIRDRAW_MCP_READY_MARKER
if (readyMarker && /^pairdraw-ready:[a-f0-9-]{36}$/.test(readyMarker)) {
  process.stderr.write(`${readyMarker}\n`)
}

process.stderr.write(`Pairdraw MCP server\n`)
if (handle.socketPath) process.stderr.write(`  Socket: ${handle.socketPath}\n`)
if (handle.httpPort) process.stderr.write(`  HTTP:   http://127.0.0.1:${handle.httpPort}\n`)

// Graceful shutdown on signals
const shutdown = async () => {
  process.stderr.write('\nShutting down MCP server...\n')
  await handle.close()
  process.exit(0)
}

process.on('SIGINT', () => void shutdown().catch(() => process.exit(1)))
process.on('SIGTERM', () => void shutdown().catch(() => process.exit(1)))

// A parent that started this server through a shell wrapper cannot always kill it directly
// (on Windows, ending `cmd /c` leaves the process it started running), but its end of the
// stdin pipe closes with it.
if (process.env.PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE === '1') {
  let stdinClosed = false
  const onStdinClosed = () => {
    if (stdinClosed) return
    stdinClosed = true
    void shutdown().catch(() => process.exit(1))
  }
  process.stdin.on('end', onStdinClosed)
  process.stdin.on('close', onStdinClosed)
  process.stdin.resume()
}
