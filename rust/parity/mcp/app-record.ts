/**
 * Records the MCP transcripts that need the real app, against a real dev-server tab instead of
 * the in-process fake RPC server (`record.ts` `startFakeRPCServer`). Lane MCPREC.
 *
 * Boots `bun run dev` with a private HOME, a fixed dev token, a scratch discovery file and a
 * non-default automation port, opens the app in Chromium, opens a fixture document in a tab, and
 * sends every case's RPC to the tab's automation route. Replies are normalised (`doc-1`,
 * `Untitled`) so two runs are byte-identical, and the normalised values are the ones the Rust
 * host replays against.
 *
 *   bun rust/parity/mcp/app-record.ts --out <dir> --tools history
 */
import { spawn, type ChildProcess } from 'node:child_process'
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { chromium, type Browser } from '@playwright/test'

import { type CaseSpec, type FakeRPCContext, runCase } from './record.ts'

const REPO_ROOT = resolve(fileURLToPath(new URL('../../..', import.meta.url)))
const SCRATCH = join(REPO_ROOT, 'rust/target/lanes/lane-MCPREC-scratch')
const APP_URL = 'http://localhost:1420'
const DEV_TOKEN = 'mcp-recp-oracle-token'
const DEV_PORT = 7611
const FIXTURE = 'gold-preview.fig'
const PAGED = { document_id: 'doc-1' } as const

function argValue(flag: string, fallback: string | null): string | null {
  const index = process.argv.indexOf(flag)
  return index >= 0 ? (process.argv[index + 1] ?? null) : fallback
}

interface AppSession {
  ctx: FakeRPCContext
  identity: SessionIdentity
  close(): Promise<void>
}

async function waitForAutomation(): Promise<void> {
  const deadline = Date.now() + 180_000
  for (;;) {
    try {
      const response = await fetch(`http://127.0.0.1:${DEV_PORT}/rpc`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${DEV_TOKEN}`
        },
        body: JSON.stringify({ command: 'list_documents', args: {} })
      })
      if (response.ok) return
    } catch {
      // The dev server is still starting.
    }
    if (Date.now() > deadline) throw new Error('dev automation did not start')
    const { promise, resolve: wake } = Promise.withResolvers<void>()
    setTimeout(wake, 250)
    await promise
  }
}

async function waitForDevServer(server: ChildProcess): Promise<void> {
  const deadline = Date.now() + 180_000
  for (;;) {
    if (server.exitCode !== null) throw new Error(`bun run dev exited with ${server.exitCode}`)
    try {
      const response = await fetch(APP_URL, { redirect: 'manual' })
      if (response.status < 500) return
    } catch {
      // Still compiling.
    }
    if (Date.now() > deadline) throw new Error('dev server did not answer on port 1420')
    const { promise, resolve: wake } = Promise.withResolvers<void>()
    setTimeout(wake, 500)
    await promise
  }
}

interface AppDocument {
  id: string
  name: string
  current_page_id?: string
  pages?: { id: string; name: string }[]
}

async function listDocuments(rawSend: (body: unknown) => Promise<unknown>): Promise<AppDocument[] | undefined> {
  const reply = (await rawSend({ command: 'list_documents', args: {} })) as {
    result?: { documents?: AppDocument[] }
  }
  return reply.result?.documents
}

async function startAppSession(): Promise<{ session: AppSession; browser: Browser; server: ChildProcess }> {
  // Keep previously recorded outputs in the scratch folder; only the per-run session state resets.
  await rm(join(SCRATCH, 'home'), { recursive: true, force: true })
  await rm(join(SCRATCH, 'mcp.json'), { force: true })
  await rm(join(SCRATCH, 'mcp.sock'), { force: true })
  await mkdir(join(SCRATCH, 'home'), { recursive: true })
  const server = spawn('bun', ['run', 'dev'], {
    cwd: REPO_ROOT,
    env: {
      ...process.env,
      HOME: join(SCRATCH, 'home'),
      PAIRDRAW_DEV_TOKEN: DEV_TOKEN,
      PAIRDRAW_DEV_MCP_PORT: String(DEV_PORT),
      PAIRDRAW_MCP_DISCOVERY_PATH: join(SCRATCH, 'mcp.json'),
      PAIRDRAW_MCP_SOCKET: join(SCRATCH, 'mcp.sock'),
      NO_COLOR: '1'
    },
    stdio: 'ignore'
  })

  await waitForDevServer(server)
  const browser = await chromium.launch()
  const page = await browser.newPage()
  // The dev server has no fixture route; the e2e specs fulfil it from disk the same way.
  await page.route(`**/__fixtures/${FIXTURE}`, (route) =>
    route.fulfill({ path: join(REPO_ROOT, 'tests/fixtures', FIXTURE) })
  )
  await page.goto(`${APP_URL}/?test`, { waitUntil: 'domcontentloaded' })
  // The tab's modules exist only inside the browser; the recorder loads nothing from Node.
  await page.waitForFunction(
    async (tabsURL) => {
      try {
        const tabs: Record<string, unknown> = await import(tabsURL)
        return typeof tabs.getTabsSnapshot === 'function'
      } catch {
        return false
      }
    },
    '/src/app/tabs/index.ts',
    { timeout: 120_000 }
  )
  await page.evaluate(async ({ fixture, tabsURL }) => {
    const tabs = (await import(tabsURL)) as {
      openFileInNewTab(file: File): Promise<unknown>
      getTabsSnapshot(): { kind: string; store: { graph: { nodes: Map<string, unknown> } } }[]
    }
    const response = await fetch(`/__fixtures/${fixture}`)
    if (!response.ok) throw new Error(`fixture ${fixture}: ${response.status}`)
    await tabs.openFileInNewTab(new File([await response.arrayBuffer()], fixture))
  }, { fixture: FIXTURE, tabsURL: '/src/app/tabs/index.ts' })
  await page.waitForFunction(
    async (tabsURL) => {
      const tabs = (await import(tabsURL)) as {
        getTabsSnapshot(): { kind: string; store: { graph: { nodes: Map<string, unknown> } } }[]
      }
      const documents = tabs.getTabsSnapshot().filter((tab) => tab.kind === 'document')
      return documents.length > 0 && [...documents].every((tab) => tab.store.graph.nodes.size > 0)
    },
    '/src/app/tabs/index.ts',
    { timeout: 120_000 }
  )
  await waitForAutomation()

  const rawSend = async (body: unknown): Promise<unknown> => {
    const response = await fetch(`http://127.0.0.1:${DEV_PORT}/rpc`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${DEV_TOKEN}`
      },
      body: JSON.stringify(body)
    })
    return response.json()
  }
  const documents = (await listDocuments(rawSend)) ?? []
  const fixtureDoc = documents.find((doc) => doc.name === FIXTURE.replace(/\.fig$/, '')) ?? documents[0]
  if (!fixtureDoc) throw new Error('no document after the fixture opened')
  const realDocId = fixtureDoc.id
  const realPageId = fixtureDoc.current_page_id ?? '0:1'
  const realPageName = fixtureDoc.pages?.[0]?.name ?? 'Page 1'

  const requests: { command: string; args: Record<string, unknown> }[] = []
  const sendRPC: FakeRPCContext['sendRPC'] = async (body) => {
    const request = body as { command: string; args?: Record<string, unknown> }
    const args: Record<string, unknown> = { ...(request.args ?? {}) }
    args.agent ??= { session: 'oracle', kind: 'mcp', client: 'MCP' }
    // Always target the fixture tab: a session without an explicit document resolves whichever
    // tab happens to be active, which is not deterministic.
    if (args.document_id === undefined || args.document_id === 'doc-1') args.document_id = realDocId
    const normalised = { ...request, args: { ...args, document_id: args.document_id === realDocId ? 'doc-1' : args.document_id } }
    requests.push(normalised)
    return rawSend({ ...request, args })
  }

  const session: AppSession = {
    ctx: { requests, sendRPC, close: async () => {} },
    identity: {
      documentId: realDocId,
      documentName: fixtureDoc.name,
      pageId: realPageId,
      pageName: realPageName
    },
    close: async () => {
      await browser.close()
      server.kill('SIGTERM')
    }
  }
  return { session, browser, server }
}

interface SessionIdentity {
  documentId: string
  documentName: string
  pageId: string
  pageName: string
}

/** Session identity is random per run; both sides use these constants (see `session_target`). */
const NORMALISED: SessionIdentity = {
  documentId: 'doc-1',
  documentName: 'Untitled',
  pageId: '0:1',
  pageName: 'Page 1'
}

function normalise(value: unknown, identity: SessionIdentity): unknown {
  let text = JSON.stringify(value)
  for (const key of Object.keys(NORMALISED) as (keyof SessionIdentity)[]) {
    const from = identity[key]
    if (from === NORMALISED[key]) continue
    // Replies carry the JSON once more inside a text field, so both the raw and escaped forms
    // must be rewritten.
    for (const quote of ['"', '\\"']) {
      text = text.split(`${quote}${from}${quote}`).join(`${quote}${NORMALISED[key]}${quote}`)
    }
  }
  return JSON.parse(text) as unknown
}

function historyCases(): CaseSpec[] {
  const single = (name: string, args: Record<string, unknown>, extra: Partial<CaseSpec> = {}): CaseSpec => ({
    case: name,
    file: null,
    calls: [{ tool: 'history', args }],
    useRPC: true,
    ...extra
  })
  const cases: CaseSpec[] = [
    single('action_undo', { action: 'undo' }),
    single('action_redo', { action: 'redo' }),
    single('err_bad_action', { action: 'clear' }),
    single('err_missing_action', {}),
    single('err_extra_key', { action: 'undo', extra: 1 })
  ]
  const actions = ['undo', 'redo'] as const
  for (let i = 0; i < 20; i++) {
    cases.push(
      single(`rand_${i}`, {
        action: actions[i % 2]!,
        ...(i % 2 === 0 ? PAGED : {})
      })
    )
  }
  // `render` is the consolidated surface's layer-creating tool, so the seeded step exists on the
  // Rust host's empty replay session too (a raw `create_shape` is not an MCP tool).
  const seedRender = {
    command: 'tool',
    args: {
      name: 'render',
      args: { jsx: '<Frame name="Seeded" width={100} height={100} fill="#ffffff" />' }
    }
  }
  const seedUndo = { command: 'undo', args: {} as Record<string, unknown> }
  cases.push({ ...single('seed_create_undo', { action: 'undo' }), seed: [seedRender], case: 'seed_create_undo' })
  cases.push({ ...single('seed_create_redo', { action: 'redo' }), seed: [seedRender, seedUndo], case: 'seed_create_redo' })
  return cases
}

async function main(): Promise<void> {
  const outDir = resolve(argValue('--out', join(SCRATCH, 'out')) as string)
  const { session, browser, server } = await startAppSession()
  await mkdir(outDir, { recursive: true })
  try {
    const lines: string[] = []
    for (const spec of historyCases()) {
      const line = await runCase(spec, SCRATCH, session.ctx)
      const normalised = normalise(line, session.identity) as typeof line
      lines.push(JSON.stringify(normalised))
    }
    await writeFile(join(outDir, 'history.jsonl'), `${lines.join('\n')}\n`, 'utf8')
    console.log(`Recorded ${lines.length} history cases into ${outDir}`)
  } finally {
    await browser.close()
    server.kill('SIGTERM')
  }
}

await main()
