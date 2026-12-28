/**
 * Records what the TypeScript CLI (`packages/cli`) prints for the commands in `cases/*.json`, for
 * `recorded.rs`. Each group is a list of `{ args, stdin?, app?, files? }`; `app` is what the running
 * app answers, one reply for each request the command sends, and `files` the files of `{out}` to
 * keep as text. `minted` marks output with IDs and times the process makes, whose changing part is left
 * out, and `quiet` a command whose stderr is a stack of the font library's own, which is not kept.
 * The answers go to `cases/<group>.jsonl`, with the requests the app got.
 *
 * `PAIRDRAW_ROOT` names a checkout with `node_modules` when this one has none:
 *
 *     bun rust/app/tests/record.ts [group...]
 */
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const HERE = import.meta.dirname
const CWD = resolve(HERE, '..')
const ROOT = process.env.PAIRDRAW_ROOT ?? resolve(HERE, '../../..')

interface Case {
  args: string[]
  stdin?: string
  app?: { status?: number; body: unknown }[]
  files?: string[]
  minted?: boolean
  quiet?: boolean
}

async function record({ args, stdin, app, files, minted, quiet }: Case) {
  const folder = mkdtempSync(join(tmpdir(), 'pairdraw-record-'))
  const requests: unknown[] = []
  const replies = [...(app ?? [])]
  const server = app
    ? Bun.serve({
        port: 0,
        hostname: '127.0.0.1',
        async fetch(request) {
          requests.push(await request.json())
          const reply = replies.shift() ?? { status: 500, body: { error: 'no reply left' } }
          return Response.json(reply.body, { status: reply.status ?? 200 })
        }
      })
    : null
  const discovery = join(folder, 'mcp.json')
  if (server)
    writeFileSync(
      discovery,
      JSON.stringify({
        pid: process.pid,
        socketPath: null,
        httpPort: server.port,
        authRequired: true,
        authToken: 'recorded',
        version: '0.22.5',
        startedAt: '2026-01-01T00:00:00.000Z'
      })
    )
  const run = Bun.spawn(
    [
      'bun',
      '--preload',
      join(ROOT, 'rust/parity/fonts-hermetic.ts'),
      join(ROOT, 'packages/cli/src/index.ts'),
      ...args.map((arg) => arg.replaceAll('{out}', folder))
    ],
    {
      cwd: CWD,
      env: { ...process.env, HOME: folder, NO_COLOR: '1', PAIRDRAW_MCP_DISCOVERY_PATH: discovery },
      stdin: new TextEncoder().encode((stdin ?? '').replaceAll('{out}', folder)),
      stdout: 'pipe',
      stderr: 'pipe'
    }
  )
  const [stdout, stderr, status] = await Promise.all([
    new Response(run.stdout).text(),
    new Response(run.stderr).text(),
    run.exited
  ])
  await server?.stop(true)
  const written = files?.map((name) => [name, readFileSync(join(folder, name), 'utf8')] as const)
  rmSync(folder, { recursive: true, force: true })
  const plain = (text: string) => {
    const shown = text.replaceAll(folder, '{out}')
    if (!minted) return shown
    return shown
      .replace(/\b[cr]_[0-9a-f]{16}\b/g, '{comment}')
      .replace(/\b\d{4}-\d\d-\d\dT[\d:.]+Z/g, '{now}')
      .replace(/\b\d+(?=:\d+\b)/g, '{session}')
  }
  return {
    args,
    ...(stdin === undefined ? {} : { stdin }),
    ...(app ? { app, requests } : {}),
    ...(written ? { files: Object.fromEntries(written) } : {}),
    status,
    stdout: plain(stdout),
    ...(minted ? { minted } : {}),
    stderr: quiet ? null : plain(stderr)
  }
}

const asked = process.argv.slice(2)
const groups = readdirSync(join(HERE, 'cases'))
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.slice(0, -'.json'.length))
  .filter((name) => asked.length === 0 || asked.includes(name))
for (const group of groups) {
  const cases = JSON.parse(readFileSync(join(HERE, 'cases', `${group}.json`), 'utf8')) as Case[]
  const lines: string[] = []
  const left = cases.entries()
  const worker = async () => {
    for (const [index, one] of left) lines[index] = JSON.stringify(await record(one))
  }
  await Promise.all(Array.from({ length: 4 }, worker))
  writeFileSync(join(HERE, 'cases', `${group}.jsonl`), `${lines.join('\n')}\n`)
  console.log(`${group}: ${lines.length}`)
}
