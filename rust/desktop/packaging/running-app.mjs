// The app of a built package in a home folder of its own, and a client's session with its MCP program: what
// check-mcp.mjs and macos/check-dialog.mjs start from.
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { createInterface } from 'node:readline'

const WAIT_MS = 120_000
const windows = process.platform === 'win32'

// Short on macOS, where the app's socket lies below this and its path may hold 104 bytes.
export const home = mkdtempSync(join(windows ? tmpdir() : '/tmp', 'check-mcp-'))
const folders = {
  HOME: home,
  USERPROFILE: home,
  APPDATA: join(home, 'roaming'),
  LOCALAPPDATA: join(home, 'local'),
  XDG_DATA_HOME: join(home, 'share'),
  XDG_CONFIG_HOME: join(home, 'config'),
  XDG_RUNTIME_DIR: join(home, 'run')
}
for (const folder of Object.values(folders)) mkdirSync(folder, { recursive: true, mode: 0o700 })

async function freePort() {
  const server = createServer()
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const { port } = server.address()
  await new Promise((done) => server.close(done))
  return port
}

const env = { ...process.env, ...folders, PAIRDRAW_MCP_PORT: String(await freePort()) }

/** The files named `name` below the check's home. */
export function find(name, folder = home) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) return find(name, path)
    return entry.name === name ? [path] : []
  })
}

export async function until(what, read) {
  const end = Date.now() + WAIT_MS
  while (Date.now() < end) {
    const found = await read()
    if (found) return found
    await new Promise((done) => setTimeout(done, 200))
  }
  throw new Error(`no ${what} after ${WAIT_MS / 1000} s`)
}

/** The app with `document` open, and with everything it starts in one group that [stop] ends. */
export function start(app, document) {
  return spawn(app, [document], { env, detached: !windows, stdio: 'inherit' })
}

/** The copy of the MCP program the running app keeps for clients, once its server runs. */
export async function programForClients() {
  const program = windows ? 'pairdraw-mcp.exe' : 'pairdraw-mcp'
  const copy = await until('copy of the program for clients', () =>
    find(program).find((path) => basename(dirname(path)) === 'bin')
  )
  await until('running server (mcp.json)', () => find('mcp.json')[0])
  return copy
}

/** Removes the home folder, or says where it stays for a look at what failed. */
export function cleanUp(failed) {
  if (failed) console.log(`The check's folder stays at ${home}`)
  else rmSync(home, { recursive: true, force: true, maxRetries: 10 })
}

export function stop(child, signal = 'SIGKILL') {
  if (child.exitCode !== null || child.signalCode !== null) return
  // With everything it started, as an AppImage's runtime starts the app.
  if (windows) spawnSync('taskkill', ['/T', '/F', '/PID', String(child.pid)])
  else process.kill(-child.pid, signal)
}

/** A client connected to the program at `command`: `ask` sends one request, `close` ends the session. */
export async function connect(command) {
  const child = spawn(command, [], { env, stdio: ['pipe', 'pipe', 'inherit'] })
  const replies = new Map()
  createInterface({ input: child.stdout }).on('line', (line) => {
    const message = JSON.parse(line)
    replies.set(message.id, message)
  })
  const send = (message) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`)
  let last = 0
  const ask = async (method, params) => {
    const id = ++last
    send({ id, method, params })
    const reply = await until(`answer to ${method}`, () => replies.get(id))
    if (reply.error) throw new Error(`${method}: ${JSON.stringify(reply.error)}`)
    return reply.result
  }
  const close = () => child.kill()
  try {
    const hello = await ask('initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name: 'package-check', version: '1' }
    })
    send({ method: 'notifications/initialized' })
    return { hello, ask, close }
  } catch (error) {
    close()
    throw error
  }
}

/** The answers to `requests` in a session of their own, after the one to `initialize`. */
export async function session(command, requests) {
  const client = await connect(command)
  try {
    const results = [client.hello]
    for (const [method, params] of requests) results.push(await client.ask(method, params))
    return results
  } finally {
    client.close()
  }
}

/** The text of a tool's answer. */
export const textOf = (answer) => answer.content?.map((part) => part.text).join('') ?? ''

export const documents = ['tools/call', { name: 'list_documents', arguments: {} }]
