// Checks the MCP program of a built package as a client meets it:
//
//   node check-mcp.mjs <the package's app program> <document to open>
//
// Opens the app in a home folder of its own, waits for the copy of the MCP program it keeps for
// clients, and asks that copy, over stdio, for `initialize`, `tools/list` and the open documents.
// Then it closes the app and asks again: the answer must say that the app is not running.
// On Linux, run it where a window can open (xvfb-run, dbus-run-session).
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { basename, dirname, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'

const WAIT_MS = 120_000
const windows = process.platform === 'win32'

const [app, document] = process.argv.slice(2).map((path) => resolve(path))
if (!app || !document) throw new Error('usage: node check-mcp.mjs <app program> <document>')

// Short on macOS, where the app's socket lies below this and its path may hold 104 bytes.
const home = mkdtempSync(join(windows ? tmpdir() : '/tmp', 'check-mcp-'))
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
function find(name, folder = home) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) return find(name, path)
    return entry.name === name ? [path] : []
  })
}

async function until(what, read) {
  const end = Date.now() + WAIT_MS
  while (Date.now() < end) {
    const found = read()
    if (found) return found
    await new Promise((done) => setTimeout(done, 200))
  }
  throw new Error(`no ${what} after ${WAIT_MS / 1000} s`)
}

function stop(child) {
  if (child.exitCode !== null || child.signalCode !== null) return
  // With everything it started, as an AppImage's runtime starts the app.
  if (windows) spawnSync('taskkill', ['/T', '/F', '/PID', String(child.pid)])
  else process.kill(-child.pid, 'SIGKILL')
}

/** A client's session with the program at `command`. */
async function session(command, requests) {
  const child = spawn(command, [], { env, stdio: ['pipe', 'pipe', 'inherit'] })
  const replies = new Map()
  createInterface({ input: child.stdout }).on('line', (line) => {
    const message = JSON.parse(line)
    replies.set(message.id, message)
  })
  const send = (message) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`)
  const ask = async (id, method, params) => {
    send({ id, method, params })
    const reply = await until(`answer to ${method}`, () => replies.get(id))
    if (reply.error) throw new Error(`${method}: ${JSON.stringify(reply.error)}`)
    return reply.result
  }
  try {
    const hello = await ask(1, 'initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name: 'package-check', version: '1' }
    })
    send({ method: 'notifications/initialized' })
    const results = [hello]
    for (const [index, [method, params]] of requests.entries()) {
      results.push(await ask(index + 2, method, params))
    }
    return results
  } finally {
    child.kill()
  }
}

const documents = ['tools/call', { name: 'list_documents', arguments: {} }]
const running = spawn(app, [document], { env, detached: !windows, stdio: 'inherit' })
let failed = true
try {
  const program = windows ? 'pairdraw-mcp.exe' : 'pairdraw-mcp'
  const copy = await until('copy of the program for clients', () =>
    find(program).find((path) => basename(dirname(path)) === 'bin')
  )
  await until('running server (mcp.json)', () => find('mcp.json')[0])
  if (!existsSync(copy)) throw new Error(`no program at ${copy}`)

  const [hello, listed, open] = await session(copy, [['tools/list', {}], documents])
  if (!hello.serverInfo?.name) throw new Error('initialize names no server')
  if (!listed.tools?.some((tool) => tool.name === 'list_documents')) {
    throw new Error('tools/list lists no list_documents')
  }
  const said = open.content?.map((part) => part.text).join('') ?? ''
  if (open.isError || !said.includes(basename(document, '.fig'))) {
    throw new Error(`list_documents does not name the open document: ${said}`)
  }
  console.log(`${copy}: ${listed.tools.length} tools, and the running app answered`)

  stop(running)
  const [, closed] = await session(copy, [documents])
  const answer = closed.content?.map((part) => part.text).join('') ?? ''
  if (!closed.isError || !answer.includes('not running')) {
    throw new Error(`with the app closed the answer was: ${answer}`)
  }
  console.log('With the app closed, the program says that the app is not running')
  failed = false
} finally {
  stop(running)
  if (failed) console.log(`The check's folder stays at ${home}`)
  else rmSync(home, { recursive: true, force: true, maxRetries: 10 })
}
process.exit(failed ? 1 : 0)
