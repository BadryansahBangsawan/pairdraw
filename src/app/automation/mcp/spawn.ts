import { promiseTimeout } from '@vueuse/core'
import { compact } from 'es-toolkit/array'
import * as v from 'valibot'

import { AUTOMATION_HTTP_PORT } from '@pairdraw/core/constants'
import {
  parseToolDescriptor,
  serializeDisabledTools,
  type ToolDescriptor
} from '@pairdraw/mcp/tools'
import { randomHex } from '@pairdraw/scene-graph/random'

import { companion, type CompanionConnection } from '@/app/automation/companion/connection'
import { recordMCPServerExit } from '@/app/diagnostics/events'
import { createDeferred } from '@/app/runtime/deferred'
import { APP_VERSION } from '@/app/runtime/version'
import { decodeTauriStderr } from '@/app/shell/ui'
import { resolvePlatformCommand, resolveScopedCommand } from '@/app/tauri/command'
import { isTauri } from '@/app/tauri/env'
import { APP_NAME } from '@/constants'

import { DEV_MCP_RESTART_PATH, type DevMCPConfiguration } from './dev-control'
import {
  classifySpawnFailure,
  mcpFailure,
  MCP_EXECUTABLE,
  MCP_INSTALL_COMMAND,
  MCP_INSTALL_TARGET,
  MCP_PACKAGE_NAME,
  MCPStartupError,
  type MCPFailure
} from './failure'
import {
  disabledMCPTools,
  mcpAuthenticationEnabled,
  mcpRootDirectory,
  mcpScope
} from './preferences'

export interface AutomationHealth {
  status: 'ok' | 'no_app'
  version?: string
  authRequired?: boolean
  discoveryPath?: string
  tools?: ToolDescriptor[]
  /** The server tells the app when an agent opens a session, so a chat can wait for its agent. */
  agentSessionEvents?: boolean
}

export interface AutomationServerHandle {
  disconnect: () => void | Promise<void>
  authToken: string | null
  managed: boolean
}

function localAutomationHTTPURL(): string {
  if (
    import.meta.env.DEV &&
    typeof __PAIRDRAW_LOCAL_AUTOMATION_HTTP_URL__ === 'string' &&
    __PAIRDRAW_LOCAL_AUTOMATION_HTTP_URL__
  ) {
    return __PAIRDRAW_LOCAL_AUTOMATION_HTTP_URL__
  }
  return `http://127.0.0.1:${AUTOMATION_HTTP_PORT}`
}

/** The MCP server the app uses: a paired companion's, or the local one. */
export function automationHTTPURL(
  connection: Pick<CompanionConnection, 'connected' | 'url'> = companion
): string {
  return connection.connected() ? connection.url() : localAutomationHTTPURL()
}

export function getMCPServerURL(): string {
  return `${automationHTTPURL()}/mcp`
}

/** Where the app's automation bridge connects: a paired companion, or the local server. */
export function getAutomationSocketURL(): string {
  return companion.connected()
    ? companion.url().replace(/^http/, 'ws')
    : __PAIRDRAW_LOCAL_AUTOMATION_URL__
}

const DEV_AUTOMATION_AUTH_TOKEN =
  import.meta.env.DEV && typeof __PAIRDRAW_LOCAL_AUTOMATION_TOKEN__ === 'string'
    ? __PAIRDRAW_LOCAL_AUTOMATION_TOKEN__
    : null
const noop = () => undefined
const MAX_STARTUP_STDERR_LENGTH = 8_192

interface MCPLookup {
  available: boolean
  path: string | null
  searched: string[]
}
// While no app is attached, the spawned server waits this long for a register
// or reconnect before closing itself and removing its discovery file. This
// prevents a server that outlives a crashed/reloaded app from squatting the
// port forever while still allowing brief renderer reloads (issue #488).
const MCP_APP_ATTACH_TIMEOUT_MS = 30_000
// A server started from a cold npm shim can take longer than a few seconds to answer (14.8 s on
// a Windows VM, issue #1167). The app waits this long for it, leaving the rest of the attach
// grace above for the app to connect once it does.
const MCP_STARTUP_HEALTH_DEADLINE_MS = MCP_APP_ATTACH_TIMEOUT_MS - 10_000

/** Delays used while a spawned server comes up; tests shorten them. */
export interface MCPStartupTiming {
  /** How long to watch for the child exiting before polling its health. */
  earlyExitMs: number
  /** Delay before each of the health polls after spawning. */
  healthPollMs: number
  /** How long to keep polling while the child runs before giving up on it. */
  healthDeadlineMs?: number
}
const DEFAULT_STARTUP_TIMING: MCPStartupTiming = { earlyExitMs: 250, healthPollMs: 1000 }

let runtimeAutomationAuthToken: string | null = DEV_AUTOMATION_AUTH_TOKEN
let runtimeAutomationStartupError: Error | null = null
let runtimeAutomationStartupFailure: MCPFailure | null = null
let runtimeAutomationHealthFailure: MCPFailure | null = null

export function getAutomationStartupFailure(): MCPFailure | null {
  return runtimeAutomationStartupFailure
}

/** Why the most recent health probe failed. */
export function getAutomationHealthFailure(): MCPFailure | null {
  return runtimeAutomationHealthFailure
}

function toError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error))
}

function missingMCPError(searched: string[] = []): Error {
  return new MCPStartupError(
    `MCP automation is not installed. Install ${MCP_INSTALL_TARGET} globally with your package manager, then restart ${APP_NAME}.`,
    searched.length > 0
      ? mcpFailure('not-installed', searched.join(', '))
      : mcpFailure('not-installed')
  )
}

function rememberStartupError(error: unknown): null {
  runtimeAutomationStartupError = toError(error)
  runtimeAutomationStartupFailure = classifySpawnFailure(error)
  return null
}

/** The discovery-file fields the app reads; the MCP package validates the whole file. */
const discoveryInfoSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.looseObject({
    pid: v.pipe(v.number(), v.integer(), v.minValue(1)),
    version: v.string(),
    httpPort: v.pipe(v.number(), v.integer(), v.minValue(0), v.maxValue(65535)),
    authToken: v.optional(v.nullable(v.string()))
  })
)

/** The server a discovery file names, and how to reach it. */
interface ServerDiscovery {
  pid: number
  version: string
  httpPort: number
  authToken: string | null
}

/**
 * Reads the server's PID, version, port, and auth token from the MCP discovery file via Tauri's
 * FS plugin. The discovery file path is computed locally (not from the /health endpoint) to
 * prevent an unauthenticated /health response from directing file reads to an attacker-controlled
 * path.
 */
async function readDiscovery(discoveryPath: string): Promise<ServerDiscovery | null> {
  try {
    const { readTextFile } = await import('@tauri-apps/plugin-fs')
    const parsed = v.safeParse(discoveryInfoSchema, await readTextFile(discoveryPath))
    if (!parsed.success) return null
    return {
      pid: parsed.output.pid,
      version: parsed.output.version,
      httpPort: parsed.output.httpPort,
      authToken: parsed.output.authToken ?? null
    }
  } catch {
    return null
  }
}

/** Check whether the discovery file exists on disk. */
async function discoveryFileExists(discoveryPath: string): Promise<boolean> {
  try {
    const { exists } = await import('@tauri-apps/plugin-fs')
    return await exists(discoveryPath)
  } catch {
    return false
  }
}

/**
 * Computes the expected MCP discovery file path using the same platform
 * logic as the server's getDiscoveryPath(), but via Tauri APIs since we
 * run in the browser. This avoids trusting the unauthenticated /health
 * endpoint's discoveryPath field.
 */
async function computeExpectedDiscoveryPath(): Promise<string> {
  const { homeDir, join } = await import('@tauri-apps/api/path')
  const home = await homeDir()
  if (!home) throw new Error('homeDir() returned an empty string')

  const isMac = navigator.platform.includes('Mac')
  const isWindows = navigator.platform.includes('Win')
  // Must match the server's getPlatformDir() in packages/mcp/src/transport/paths.ts.
  // On Windows, LOCALAPPDATA usually equals <home>\AppData\Local, so this fallback
  // matches the server's path in the common case. When it doesn't (custom
  // LOCALAPPDATA), resolveDiscoveryPath() falls back to the /health endpoint.
  if (isMac) {
    return join(home, 'Library', 'Application Support', 'Pairdraw', 'mcp.json')
  }
  if (isWindows) {
    return join(home, 'AppData', 'Local', 'Pairdraw', 'mcp.json')
  }
  // Linux: $XDG_RUNTIME_DIR/pairdraw/mcp.json or ~/.pairdraw/mcp.json.
  // In Tauri we don't have direct env access, so we use the home-directory
  // fallback. The server may use XDG_RUNTIME_DIR if set — when the paths
  // differ, resolveDiscoveryPath() falls back to the /health endpoint.
  return join(home, '.pairdraw', 'mcp.json')
}

/**
 * Resolves the discovery path to use for reading the auth token.
 *
 * Prefers the locally-computed path from `computeExpectedDiscoveryPath()` for
 * security. When the server-reported `healthDiscoveryPath` (from the
 * unauthenticated `/health` endpoint) differs, logs a warning and falls back
 * to the server-reported path as a compatibility measure.
 *
 * Security tradeoff: the `/health` endpoint is unauthenticated, so a
 * compromised server could redirect us to a malicious path. This is mitigated
 * by the fact that the server is on localhost and was spawned by us. The
 * fallback exists because local computation can be wrong (e.g., XDG_RUNTIME_DIR
 * mismatches on Linux where the server uses `$XDG_RUNTIME_DIR/pairdraw` but
 * the local computation falls back to `~/.pairdraw`).
 */
async function resolveDiscoveryPath(healthDiscoveryPath?: string): Promise<string> {
  const expected = await computeExpectedDiscoveryPath()
  if (healthDiscoveryPath && healthDiscoveryPath !== expected) {
    const localExists = await discoveryFileExists(expected)
    if (!localExists) {
      // Validate the server-reported path before accepting it. The /health
      // endpoint is unauthenticated, so we only accept paths within the
      // user's home directory ending in mcp.json.
      const { homeDir } = await import('@tauri-apps/api/path')
      const home = await homeDir()
      const sep = home.includes('\\') ? '\\' : '/'
      const hasTraversal = healthDiscoveryPath.split(/[\\/]/).some((segment) => segment === '..')
      const isSafe =
        healthDiscoveryPath.endsWith('mcp.json') &&
        !hasTraversal &&
        healthDiscoveryPath.startsWith(home + sep)
      if (isSafe) {
        console.warn(
          `[MCP] Server discovery path "${healthDiscoveryPath}" differs from expected "${expected}" ` +
            'and local path does not exist. Using server-reported path (server is on localhost).'
        )
        return healthDiscoveryPath
      }
    }
  }
  return expected
}

interface AutomationHealthRecord {
  status?: unknown
  version?: unknown
  installCommand?: unknown
  authRequired?: unknown
  discoveryPath?: unknown
  tools?: unknown
  agentSessionEvents?: unknown
}

function isAutomationHealthRecord(value: unknown): value is AutomationHealthRecord {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function optionalString(value: unknown): string | null | undefined {
  if (value === undefined) return undefined
  return typeof value === 'string' ? value : null
}

function optionalBoolean(value: unknown): boolean | null | undefined {
  if (value === undefined) return undefined
  return typeof value === 'boolean' ? value : null
}

function parseToolDescriptors(value: unknown): ToolDescriptor[] | null | undefined {
  if (value === undefined) return undefined
  if (!Array.isArray(value)) return null
  const descriptors: ToolDescriptor[] = []
  for (const candidate of value) {
    const descriptor = parseToolDescriptor(candidate)
    if (!descriptor) return null
    descriptors.push(descriptor)
  }
  return descriptors
}

function parseAutomationHealth(value: unknown): AutomationHealth | null {
  if (!isAutomationHealthRecord(value)) return null
  if (value.status !== 'ok' && value.status !== 'no_app') return null
  const version = optionalString(value.version)
  const authRequired = optionalBoolean(value.authRequired)
  const discoveryPath = optionalString(value.discoveryPath)
  const tools = parseToolDescriptors(value.tools)
  const agentSessionEvents = optionalBoolean(value.agentSessionEvents)
  if (
    version === null ||
    authRequired === null ||
    discoveryPath === null ||
    tools === null ||
    agentSessionEvents === null
  ) {
    return null
  }
  const health: AutomationHealth = { status: value.status }
  if (version !== undefined) health.version = version
  if (authRequired !== undefined) health.authRequired = authRequired
  if (discoveryPath !== undefined) health.discoveryPath = discoveryPath
  if (tools !== undefined) health.tools = tools
  if (agentSessionEvents !== undefined) health.agentSessionEvents = agentSessionEvents
  return health
}

export async function readAutomationHealth(
  authToken: string | null = runtimeAutomationAuthToken
): Promise<AutomationHealth | null> {
  try {
    const headers = authToken ? { Authorization: `Bearer ${authToken}` } : undefined
    const res = await fetch(`${automationHTTPURL()}/health`, {
      headers,
      signal: AbortSignal.timeout(1000)
    })
    if (!res.ok) {
      // A running server that refuses our token needs a new token; any other
      // status means we are not talking to the server we expect.
      const rejectsCredentials = res.status === 401 || res.status === 403
      runtimeAutomationHealthFailure = rejectsCredentials
        ? mcpFailure('rejected', `HTTP ${res.status}`)
        : mcpFailure('malformed', `HTTP ${res.status}`)
      return null
    }
    const health = parseAutomationHealth(await res.json())
    if (!health) {
      runtimeAutomationHealthFailure = mcpFailure('malformed', `HTTP ${res.status}`)
      return null
    }
    runtimeAutomationHealthFailure = null
    return health
  } catch {
    runtimeAutomationHealthFailure = mcpFailure('unreachable', automationHTTPURL())
    return null
  }
}

/**
 * Returns the major.minor portion of a semver string (e.g. "0.5.1" → "0.5").
 * Returns null if the string is not parseable as semver.
 */
function parseMajorMinor(version: string): string | null {
  const match = version.match(/^(\d+)\.(\d+)/)
  return match ? `${match[1]}.${match[2]}` : null
}

/** How long to wait for a killed child to exit before a restart starts its replacement. */
const CHILD_EXIT_WAIT_MS = 2_000
/** How long the installed entry may take to stop the server a previous app version left running. */
const STOP_COMMAND_TIMEOUT_MS = 8_000
/** How long to wait for a stopped server's port to stop answering. */
const STOP_WAIT_MS = 5_000

function isCompatibleMCPVersion(health: AutomationHealth): boolean {
  const runningMajorMinor = health.version ? parseMajorMinor(health.version) : null
  const oursMajorMinor = parseMajorMinor(APP_VERSION)
  return !oursMajorMinor || runningMajorMinor === oursMajorMinor
}

function assertCompatibleMCPVersion(health: AutomationHealth): void {
  if (isCompatibleMCPVersion(health)) return
  const runningVersion = health.version ? `v${health.version}` : 'an older version'
  // The running server's own install command names its own version, so the fix always
  // comes from this app's version.
  throw new MCPStartupError(
    `${APP_NAME} desktop v${APP_VERSION} requires ${MCP_PACKAGE_NAME} v${parseMajorMinor(APP_VERSION)}.x ` +
      `(major.minor compatibility), but the running MCP server is ${runningVersion}. ` +
      `Run: ${MCP_INSTALL_COMMAND}, then restart the MCP server.`,
    mcpFailure('outdated', health.version)
  )
}

/**
 * Stops a server found through Pairdraw's own discovery file by starting the installed entry
 * with `--stop <pid>`. That entry stops the PID only when the discovery file names it and the
 * server at the file's port reports the file's version, so an unrelated process is never killed.
 */
async function stopExistingServer(
  discovery: ServerDiscovery,
  discoveryPath: string
): Promise<boolean> {
  try {
    const { Command } = await import('@tauri-apps/plugin-shell')
    const resolved = resolveScopedCommand('pairdraw-mcp-http-stop', MCP_EXECUTABLE, [
      '--stop',
      String(discovery.pid)
    ])
    const command = Command.create(resolved.command, resolved.args, {
      env: {
        PAIRDRAW_MCP_DISCOVERY_PATH: discoveryPath,
        // On Windows the stop entry runs under `cmd /c`; killing the wrapper closes this pipe,
        // and the entry exits on it even when an old copy ignores `--stop`.
        PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE: '1'
      }
    })
    const { promise: closed, resolve: exited } = createDeferred<number | null>()
    command.on('close', (event) => exited(event.code))
    const child = await command.spawn()
    const code = await Promise.race([
      closed,
      promiseTimeout(STOP_COMMAND_TIMEOUT_MS).then(() => 'timeout' as const)
    ])
    if (code === 'timeout') {
      await child.kill().catch(() => undefined)
      return false
    }
    return code === 0
  } catch {
    return false
  }
}

/** Waits, bounded, until the replaced server's port stops answering health. */
async function waitForServerStop(): Promise<void> {
  const deadline = Date.now() + STOP_WAIT_MS
  while (Date.now() < deadline) {
    if (!(await readAutomationHealth())) return
    await promiseTimeout(100)
  }
}

/**
 * The server already running at the app's port, if it answered health. A restart replaces it
 * with the installed version even when it still matches, and a launch replaces one left by a
 * previous app version; either way it is stopped through its own discovery file first.
 */
async function readExistingServerHandle(
  replaceExisting = false
): Promise<AutomationServerHandle | null> {
  const expectedDiscoveryPath = await computeExpectedDiscoveryPath()
  if (!(await discoveryFileExists(expectedDiscoveryPath))) return null

  const health = await readAutomationHealth()
  if (!health) return null
  // A restart always replaces the running server, and a launch replaces one left by a previous
  // app version even when only the patch differs: the app ships one exact companion version.
  const outdated = health.version !== APP_VERSION
  if (replaceExisting || outdated) {
    const discovery = await readDiscovery(expectedDiscoveryPath)
    // Only an entry naming the port and version that answered can be the server to stop; a
    // stale file, such as a socket-only one, may name a PID the OS reused for another process.
    const identified =
      discovery?.httpPort === AUTOMATION_HTTP_PORT && discovery.version === health.version
    if (identified && (await stopExistingServer(discovery, expectedDiscoveryPath))) {
      await waitForServerStop()
      return null
    }
    // Keeping the old server would answer as the new version; report the failure instead. A
    // server from a previous version is what the automatic update replaces, so it reads as
    // outdated until the update succeeds, not as a red error while the update runs.
    const running = health.version ? `v${health.version}` : 'an older version'
    if (health.version !== APP_VERSION) {
      throw new MCPStartupError(
        `Could not stop the ${running} MCP server running at ${automationHTTPURL()}, so the ` +
          `installed v${APP_VERSION} could not start yet; the app updates it and retries.`,
        mcpFailure('outdated', health.version)
      )
    }
    throw new MCPStartupError(
      `Could not stop the MCP server v${APP_VERSION} running at ${automationHTTPURL()}. ` +
        `Kill it and restart ${APP_NAME}.`,
      mcpFailure('restart-exhausted', health.version)
    )
  }
  const discoveryPath = await resolveDiscoveryPath(health.discoveryPath)
  const token = (await readDiscovery(discoveryPath))?.authToken ?? null
  if (health.authRequired && !token) {
    throw new Error(
      'MCP server requires authentication but the discovery token could not be read. ' +
        'Ensure the discovery file is accessible and contains an auth token.'
    )
  }
  runtimeAutomationAuthToken = token
  return { disconnect: noop, authToken: token, managed: false }
}

async function pollHealth(
  attempts: number,
  delayMs: number,
  authToken: string | null = runtimeAutomationAuthToken
): Promise<AutomationHealth | null> {
  for (let attempt = 0; attempt < attempts; attempt++) {
    await promiseTimeout(delayMs)
    const health = await readAutomationHealth(authToken)
    if (health) return health
  }
  return null
}

/**
 * Polls a server the app just started for as long as it runs, up to a deadline, so a slow start
 * is not mistaken for a failed one. Resolves to null when the deadline passes or the child exits.
 */
async function waitForHealth(
  deadlineMs: number,
  delayMs: number,
  authToken: string | null,
  childClosed: Promise<unknown>
): Promise<AutomationHealth | null> {
  const exited = childClosed.then(() => 'exited' as const)
  const giveUpAt = Date.now() + deadlineMs
  const deadline = promiseTimeout(deadlineMs).then(() => 'deadline' as const)
  for (;;) {
    const remainingMs = giveUpAt - Date.now()
    if (remainingMs <= 0) return null
    const woke = await Promise.race([
      promiseTimeout(Math.min(delayMs, remainingMs)).then(() => 'waited' as const),
      deadline,
      exited
    ])
    if (woke !== 'waited') return null
    // A probe still running at the deadline does not count.
    const health = await Promise.race([readAutomationHealth(authToken), deadline, exited])
    // An answer from a server whose process already ended does not count.
    if (health === 'deadline' || health === 'exited') return null
    if (health) return health
  }
}

export async function getAutomationAuthToken(): Promise<string | null> {
  // Agents reach a paired companion's MCP server with a token that starts no programs.
  const companionToken = companion.agentToken()
  if (companionToken) return companionToken
  if (runtimeAutomationAuthToken) return runtimeAutomationAuthToken
  const health = await readAutomationHealth()
  if (!health) {
    if (runtimeAutomationStartupError) throw runtimeAutomationStartupError
    throw new Error(
      'MCP server is not reachable. Ensure the desktop app is running and the MCP server has started.'
    )
  }
  assertCompatibleMCPVersion(health)
  const discoveryPath = await resolveDiscoveryPath(health.discoveryPath)
  const token = (await readDiscovery(discoveryPath))?.authToken ?? null
  if (health.authRequired && !token) {
    throw new Error(
      'MCP server requires authentication but the discovery token could not be read. ' +
        'Ensure the discovery file is accessible and contains an auth token.'
    )
  }
  // When token is null and auth is not required, verify the discovery file
  // actually exists. A missing file means the server hasn't finished starting
  // (discovery file is written after listeners are up). Without this check,
  // we'd return null (meaning "auth disabled") when the server isn't ready
  // yet, causing ACP sessions to proceed without auth.
  if (!token && !health.authRequired) {
    const fileExists = await discoveryFileExists(discoveryPath)
    if (!fileExists) {
      throw new Error(
        `MCP server not yet ready — discovery file not found at ${discoveryPath}. ` +
          'Wait for the server to finish starting and try again.'
      )
    }
  }
  runtimeAutomationAuthToken = token
  return runtimeAutomationAuthToken
}

async function configureDevMCP(): Promise<AutomationServerHandle> {
  if (!DEV_AUTOMATION_AUTH_TOKEN) throw new Error('MCP development control token is unavailable')
  const configuration: DevMCPConfiguration = {
    authenticationEnabled: mcpAuthenticationEnabled.value,
    rootDirectory: mcpRootDirectory.value,
    disabledTools: [...disabledMCPTools.value],
    scope: mcpScope()
  }
  const response = await fetch(DEV_MCP_RESTART_PATH, {
    method: 'POST',
    headers: {
      Authorization: `Bearer ${DEV_AUTOMATION_AUTH_TOKEN}`,
      'Content-Type': 'application/json'
    },
    body: JSON.stringify(configuration)
  })
  if (!response.ok) {
    throw new MCPStartupError(
      `Failed to configure development MCP server (${response.status})`,
      mcpFailure('unknown', `HTTP ${response.status}`)
    )
  }
  const authToken = configuration.authenticationEnabled ? DEV_AUTOMATION_AUTH_TOKEN : null
  const health = await pollHealth(10, 250, authToken)
  if (!health)
    throw new MCPStartupError(
      'Development MCP server did not become healthy',
      mcpFailure('timeout', `${localAutomationHTTPURL()}/health`)
    )
  runtimeAutomationAuthToken = authToken
  return { disconnect: noop, authToken, managed: true }
}

function exitedStartupError(
  message: string,
  event: { code: number | null; signal: number | null },
  stderr: string
): MCPStartupError {
  const details = stderr.trim()
  return new MCPStartupError(
    `${message} (code ${event.code ?? 'null'}, signal ${event.signal ?? 'null'})${details ? `: ${details}` : '.'}`,
    mcpFailure(
      'exited',
      compact([`code=${event.code ?? 'null'}`, `signal=${event.signal ?? 'null'}`, details]).join(
        ' '
      )
    )
  )
}

/**
 * The server of a companion the tab paired with through a link, which already runs and keeps its
 * own settings. Null otherwise, and for the session `bun run dev` gave the tab (`adopt`): that
 * server is the development one, which still takes the root, tools, scope, and auth settings.
 */
export function pairedCompanionServer(
  connection: Pick<CompanionConnection, 'state' | 'token'> = companion
): AutomationServerHandle | null {
  const token = connection.token()
  if (!token || connection.state.dev) return null
  return { disconnect: noop, authToken: token, managed: false }
}

async function startMCPIfNeeded(
  timing: MCPStartupTiming,
  replaceExisting: boolean
): Promise<AutomationServerHandle | null> {
  runtimeAutomationStartupError = null
  runtimeAutomationStartupFailure = null
  const paired = pairedCompanionServer()
  if (paired) return paired
  if (import.meta.env.DEV) return configureDevMCP()
  if (!isTauri()) return null

  const existing = await readExistingServerHandle(replaceExisting)
  if (existing) {
    return existing
  }

  const { invoke } = await import('@tauri-apps/api/core')
  const lookup = await invoke<MCPLookup>('mcp_lookup')
  if (!lookup.available) return rememberStartupError(missingMCPError(lookup.searched))

  const authToken = mcpAuthenticationEnabled.value ? randomHex(32) : null
  // Cache only after MCP startup is confirmed healthy.

  const { Command } = await import('@tauri-apps/plugin-shell')
  // Scope file tools to the configured root, defaulting to the user's home.
  // The app bundle directory (Tauri executableDir) is read-only and cannot be
  // used as a safe fallback for open_file, save_file, or export tools.
  const mcpRoot = mcpRootDirectory.value.trim() || (await resolveTauriHomeDir())
  const resolved = resolvePlatformCommand(MCP_EXECUTABLE)
  const command = Command.create(resolved.command, resolved.args, {
    env: {
      PORT: String(AUTOMATION_HTTP_PORT),
      PAIRDRAW_MCP_AUTH_TOKEN: authToken ?? '',
      PAIRDRAW_MCP_CORS_ORIGIN: window.location.origin,
      PAIRDRAW_MCP_TCP: '1',
      PAIRDRAW_MCP_ROOT: mcpRoot,
      PAIRDRAW_MCP_APP_TIMEOUT_MS: String(MCP_APP_ATTACH_TIMEOUT_MS),
      // Killing the shell wrapper on Windows leaves the server it started running; the app's end
      // of the pipe closes with it, and the server exits on that.
      PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE: '1',
      PAIRDRAW_MCP_DISABLED_TOOLS: serializeDisabledTools(disabledMCPTools.value),
      PAIRDRAW_MCP_SCOPE: mcpScope()
    }
  })

  let startupStderr = ''
  command.stderr.on('data', (raw: Uint8Array | number[] | string) => {
    if (startupStderr.length >= MAX_STARTUP_STDERR_LENGTH) return
    startupStderr += decodeTauriStderr(raw).slice(
      0,
      MAX_STARTUP_STDERR_LENGTH - startupStderr.length
    )
  })

  let spawnedToken: string | null = null
  /** Whether the app asked for this exit, such as when restarting or stopping the server. */
  let stopping = false
  /** Whether this child answered health, so a later exit is the server going away. */
  let started = false
  let child: Awaited<ReturnType<typeof command.spawn>>
  const childClosed = new Promise<{ code: number | null; signal: number | null }>((resolve) => {
    command.on('close', (event) => {
      resolve(event)
      if (spawnedToken && runtimeAutomationAuthToken === spawnedToken) {
        runtimeAutomationAuthToken = null
      }
      // Without this, nothing records why the app's server went away: it cleans up its socket
      // and discovery file, so a later investigation has no exit code or signal to start from.
      if (started) {
        recordMCPServerExit({ code: event.code, signal: event.signal, intentional: stopping })
      }
    })
  })

  try {
    child = await command.spawn()
  } catch (error) {
    return rememberStartupError(error)
  }
  const earlyExit = await Promise.race([
    childClosed,
    promiseTimeout(timing.earlyExitMs).then(() => null)
  ])
  if (earlyExit) {
    return rememberStartupError(
      exitedStartupError('MCP server exited before startup completed', earlyExit, startupStderr)
    )
  }
  const health = await waitForHealth(
    timing.healthDeadlineMs ?? MCP_STARTUP_HEALTH_DEADLINE_MS,
    timing.healthPollMs,
    authToken,
    childClosed
  )

  if (health) {
    try {
      assertCompatibleMCPVersion(health)
      const discoveryPath = await resolveDiscoveryPath(health.discoveryPath)
      const discovered = (await readDiscovery(discoveryPath))?.authToken ?? null
      const token = health.authRequired ? (discovered ?? authToken) : null
      spawnedToken = token
      runtimeAutomationAuthToken = token
      runtimeAutomationStartupError = null
      runtimeAutomationStartupFailure = null
      started = true
      return {
        disconnect: async () => {
          stopping = true
          await child.kill().catch((e) => {
            console.error('[MCP] Failed to kill server:', e)
          })
          // A restart starts the next server on the same port, so wait, bounded, until this one
          // has really exited instead of reading its discovery file while it shuts down.
          await Promise.race([
            childClosed,
            promiseTimeout(CHILD_EXIT_WAIT_MS).catch(() => undefined)
          ])
          if (runtimeAutomationAuthToken === token) {
            runtimeAutomationAuthToken = null
          }
        },
        authToken: token,
        managed: true
      }
    } catch (err) {
      await child.kill().catch(() => undefined)
      runtimeAutomationAuthToken = null
      throw err
    }
  }

  // A child that exited while the app waited for it is a crash, not a slow start.
  const exitedWhileWaiting = await Promise.race([childClosed, Promise.resolve(null)])
  try {
    await child.kill().catch(() => undefined)
  } finally {
    runtimeAutomationAuthToken = null
  }
  if (exitedWhileWaiting) {
    return rememberStartupError(
      exitedStartupError('MCP server exited before it answered', exitedWhileWaiting, startupStderr)
    )
  }
  return rememberStartupError(
    new MCPStartupError(
      `MCP server did not become healthy within the startup timeout${startupStderr.trim() ? `: ${startupStderr.trim()}` : '.'}`,
      mcpFailure('timeout', startupStderr)
    )
  )
}

export async function spawnMCPIfNeeded(
  timing: MCPStartupTiming = DEFAULT_STARTUP_TIMING,
  { replaceExisting = false }: { replaceExisting?: boolean } = {}
): Promise<AutomationServerHandle | null> {
  try {
    return await startMCPIfNeeded(timing, replaceExisting)
  } catch (error) {
    return rememberStartupError(error)
  }
}

/**
 * Returns the user's home directory. Used as the default PAIRDRAW_MCP_ROOT
 * so file-scoped tools operate on paths inside ~, which is writable and
 * matches user expectations. Throws if the Tauri path plugin is unavailable
 * — this function is only invoked under !import.meta.env.DEV && isTauri(),
 * so the Tauri path plugin should always succeed. A silent fallback to '/'
 * would defeat path scoping in resolveSafePath, and process.cwd() is
 * unpredictable and may also be too broad.
 */
async function resolveTauriHomeDir(): Promise<string> {
  try {
    const { homeDir } = await import('@tauri-apps/api/path')
    const dir = await homeDir()
    if (!dir) {
      throw new Error('homeDir() returned an empty string')
    }
    return dir
  } catch (e) {
    throw new Error(
      'Failed to resolve home directory for MCP root. ' +
        'The MCP server requires a home directory to scope file operations. ' +
        (e instanceof Error ? e.message : String(e))
    )
  }
}
