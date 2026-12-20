/**
 * Parity driver for the MCP installer (lane U5M, milestone 4).
 *
 * One async entry `runMcpInstallScript(script)` takes a JSON script and returns a JSON result.
 * Each op calls the TS function at `003ed1ce49`; `rust/mcp-install-rs/src/port.rs` implements the
 * same script on `rust/mcp/install`.
 *
 * File writes only ever go to a fresh folder under the OS temp folder (never the real home).
 */
import { spawnSync } from 'node:child_process'
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync
} from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join, resolve, sep } from 'node:path'

import { MCP_CLIENTS } from '../../../src/app/automation/mcp/clients/catalog'
import type { MCPClient, MCPClientID } from '../../../src/app/automation/mcp/clients/catalog'
import { editEntry, inspectEntry } from '../../../src/app/automation/mcp/clients/entry'
import type { MCPClientConfigStore } from '../../../src/app/automation/mcp/clients/service'
import { inspectClient, setClientEntry } from '../../../src/app/automation/mcp/clients/service'
import { removeNestedMember, setNestedMember } from '../../../src/app/automation/mcp/clients/json/edit'
import { parseJSONTree, treeValue } from '../../../src/app/automation/mcp/clients/json/tree'
import {
  appendServerTable,
  removeServerTables,
  scanServer
} from '../../../src/app/automation/mcp/clients/toml'
import { installWithNpm } from '../../../packages/mcp/src/agents/install'

type JsonObject = Record<string, unknown>

function clientOf(id: unknown): MCPClient {
  const found = MCP_CLIENTS.find((item) => item.id === (id as MCPClientID))
  if (!found) throw new Error(`no ${String(id)}`)
  return found
}

interface FakeFile {
  installed: boolean
  content: string | null
}

function fakeStore(script: JsonObject) {
  const files: Record<string, FakeFile> = {}
  const inputFiles = (script.files ?? {}) as Record<string, Partial<FakeFile>>
  for (const [id, file] of Object.entries(inputFiles)) {
    files[id] = {
      installed: Boolean(file.installed),
      content: typeof file.content === 'string' ? file.content : null
    }
  }
  const writes: { client: string; content: string }[] = []
  let interfere =
    script.interfere && typeof script.interfere === 'object'
      ? (script.interfere as { client: string; content: string | null })
      : undefined
  const store: MCPClientConfigStore = {
    read: async (id) => {
      if (script.readBad === true) return script.readValue
      const file = files[id]
      if (!file) throw new Error(typeof script.readError === 'string' ? script.readError : 'unreadable')
      return { displayPath: `~/${id}`, installed: file.installed, content: file.content }
    },
    write: async (id, _enabled, content, expected) => {
      if (typeof script.writeError === 'string') throw new Error(script.writeError)
      const file = files[id]
      if (!file) throw new Error('write-failed')
      if (interfere && interfere.client === id) {
        file.content = interfere.content
        interfere = undefined
      }
      if (file.content !== expected) throw new Error('changed')
      const backup = file.content === null ? null : `~/${id}.pairdraw.bak`
      file.content = content
      writes.push({ client: id, content })
      if (script.writeBad === true) return script.writeValue
      return { backup }
    }
  }
  return { store, files, writes }
}

/** The loader flags of this process, without an inline `-e` script the child must not rerun. */
function loaderArgs(argv: string[]): string[] {
  const out: string[] = []
  for (let index = 0; index < argv.length; index++) {
    const arg = argv[index] ?? ''
    if (arg.startsWith('--conditions=') || arg.startsWith('--import=') || arg.startsWith('--loader=')) {
      out.push(arg)
    } else if ((arg === '--import' || arg === '--loader') && index + 1 < argv.length) {
      out.push(arg, argv[index + 1] ?? '')
      index++
    }
  }
  return out
}

function runInstallCommand(script: JsonObject): string {
  const temp = mkdtempSync(join(tmpdir(), 'pairdraw-mcp-install-'))
  try {
    const scenario = join(temp, 'scenario')
    mkdirSync(scenario)
    const entries = Array.isArray(script.entries)
      ? (script.entries as { path?: unknown; content?: unknown; dir?: unknown }[])
      : []
    for (const entry of entries) {
      if (typeof entry.path !== 'string') continue
      const target = resolve(scenario, entry.path)
      if (target !== scenario && !target.startsWith(scenario + sep)) {
        throw new Error('entry outside temp folder')
      }
      if (entry.dir === true) {
        mkdirSync(target, { recursive: true })
      } else {
        mkdirSync(dirname(target), { recursive: true })
        writeFileSync(target, typeof entry.content === 'string' ? entry.content : '')
      }
    }
    const cwd = typeof script.cwd === 'string' ? resolve(scenario, script.cwd) : scenario
    mkdirSync(cwd, { recursive: true })
    const runner = join(temp, 'run-install-command.mjs')
    const moduleUrl = new URL(
      '../../../packages/mcp/src/server/install-command.ts',
      import.meta.url
    ).href
    // A fresh child process gives each scenario its own install-command module, whose memoized
    // promise and process.cwd() would otherwise be fixed by the first case. The module loads
    // before chdir so Node's own loader never reads a scenario's broken package.json.
    writeFileSync(
      runner,
      `const mod = await import(process.argv[2])\nprocess.chdir(process.argv[4])\nconsole.log(await mod.mcpInstallCommand(process.argv[3]))\n`
    )
    const env: NodeJS.ProcessEnv = { ...process.env }
    if (typeof script.userAgent === 'string') env.npm_config_user_agent = script.userAgent
    else delete env.npm_config_user_agent
    const child = spawnSync(
      process.execPath,
      [
        ...loaderArgs(process.execArgv),
        runner,
        moduleUrl,
        String(script.version ?? '0.0.0'),
        cwd
      ],
      { cwd: temp, env, encoding: 'utf8' }
    )
    if (child.status !== 0) {
      throw new Error(`install command child failed: ${child.stderr ?? ''}`)
    }
    const lines = (child.stdout ?? '')
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line.length > 0)
    return lines[lines.length - 1] ?? ''
  } finally {
    rmSync(temp, { recursive: true, force: true })
  }
}

function shellQuote(text: string): string {
  return `'${text.replaceAll("'", "'\\''")}'`
}

async function runInstallWithNpm(script: JsonObject): Promise<unknown> {
  const temp = mkdtempSync(join(tmpdir(), 'pairdraw-mcp-npm-'))
  try {
    const bin = join(temp, 'bin')
    const work = join(temp, 'work')
    mkdirSync(bin)
    mkdirSync(work)
    const argsFile = join(temp, 'args.txt')
    const mode = typeof script.mode === 'string' ? script.mode : 'success'
    if (mode !== 'missing') {
      const scriptPath = join(bin, 'npm')
      if (mode === 'spawn-fail') {
        writeFileSync(scriptPath, '#!/pairdraw/no-such-interpreter\n')
      } else {
        const code = mode === 'fail' ? 3 : 0
        writeFileSync(
          scriptPath,
          [
            '#!/bin/sh',
            '{',
            "  printf 'cwd=%s\\n' \"$PWD\"",
            "  printf 'path=%s\\n' \"$PATH\"",
            "  printf 'command=%s\\n' \"$0\"",
            '  for arg in "$@"; do printf \'arg=%s\\n\' "$arg"; done',
            `} > ${shellQuote(argsFile)}`,
            `exit ${code}`,
            ''
          ].join('\n')
        )
      }
      chmodSync(scriptPath, 0o755)
    }
    const packageName =
      typeof script.packageName === 'string' ? script.packageName : '@pairdraw/mcp'
    let ok = true
    let name: string | null = null
    let message: string | null = null
    try {
      await installWithNpm(packageName, bin, work)
    } catch (error) {
      ok = false
      if (typeof error === 'object' && error !== null) {
        if ('name' in error && typeof error.name === 'string') name = error.name
        if ('message' in error && typeof error.message === 'string') message = error.message
      } else {
        message = String(error)
      }
    }
    let command: string | null = null
    let cwdMatched: boolean | null = null
    let pathMatched: boolean | null = null
    let args: string[] | null = null
    if (existsSync(argsFile)) {
      const lines = readFileSync(argsFile, 'utf8').split('\n')
      const value = (prefix: string): string | null => {
        const line = lines.find((item) => item.startsWith(prefix))
        return line === undefined ? null : line.slice(prefix.length)
      }
      const cwd = value('cwd=')
      const pathEnv = value('path=')
      const commandPath = value('command=')
      command = commandPath === null ? null : basename(commandPath)
      cwdMatched = cwd === null ? null : realpathSync(cwd) === realpathSync(work)
      pathMatched = pathEnv === null ? null : pathEnv === bin
      args = lines
        .filter((item) => item.startsWith('arg='))
        .map((item) => item.slice(4))
    }
    return { ok, name, message, command, cwdMatched, pathMatched, args }
  } finally {
    rmSync(temp, { recursive: true, force: true })
  }
}

async function runScript(script: JsonObject): Promise<unknown> {
  switch (script.op) {
    case 'clients':
      return MCP_CLIENTS
    case 'inspectEntry':
      return inspectEntry(clientOf(script.client), (script.text as string | null) ?? null)
    case 'editEntry':
      return editEntry(clientOf(script.client), (script.text as string | null) ?? null, Boolean(script.enabled))
    case 'jsonValue': {
      const tree = parseJSONTree(script.text as string)
      return { parsed: tree !== null, value: tree ? treeValue(tree) : null }
    }
    case 'setNestedMember':
      return setNestedMember(
        script.text as string,
        script.container as string,
        script.key as string,
        script.value
      )
    case 'removeNestedMember':
      return removeNestedMember(
        script.text as string,
        script.container as string,
        script.key as string
      )
    case 'scanServer': {
      const scan = scanServer(script.text as string, script.name as string)
      return {
        blocks: scan.blocks,
        command: scan.command ?? null,
        table: scan.table,
        otherForm: scan.otherForm,
        inlineServers: scan.inlineServers,
        headers: scan.headers
      }
    }
    case 'removeServerTables':
      return removeServerTables(
        script.text as string,
        scanServer(script.text as string, script.name as string)
      )
    case 'appendServerTable':
      return appendServerTable(script.text as string, script.name as string, script.command as string)
    case 'inspectClient': {
      const { store } = fakeStore(script)
      return inspectClient(store, clientOf(script.client))
    }
    case 'setClientEntry': {
      const { store, files, writes } = fakeStore(script)
      const change = await setClientEntry(store, clientOf(script.client), Boolean(script.enabled))
      return { change, writes, files }
    }
    case 'installCommand':
      return runInstallCommand(script)
    case 'installWithNpm':
      return runInstallWithNpm(script)
    default:
      return { error: 'unknown op' }
  }
}

export async function runMcpInstallScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const out = JSON.stringify(await runScript(parsed as JsonObject))
    return out === undefined ? 'null' : out
  } catch (error) {
    const message =
      typeof error === 'object' && error !== null && 'message' in error
        ? String(error.message)
        : String(error)
    return JSON.stringify({ error: message })
  }
}
