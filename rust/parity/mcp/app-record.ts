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
import { copyFile, mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { chromium, type Browser, type Page } from '@playwright/test'

import { type CaseSpec, type FakeRPCContext, type TranscriptLine, runCase } from './record.ts'

const REPO_ROOT = resolve(fileURLToPath(new URL('../../..', import.meta.url)))
const SCRATCH = join(REPO_ROOT, 'rust/target/lanes/lane-MCPREC-scratch')
// `PAIRDRAW_RECORD_APP_PORT` moves the dev server off 1420 when another dev server holds it.
const APP_PORT = Number(process.env.PAIRDRAW_RECORD_APP_PORT ?? 1420)
const APP_URL = `http://localhost:${APP_PORT}`
const DEV_TOKEN = 'mcp-recp-oracle-token'
const DEV_PORT = 7611
/** The MCP root document cases record against (the suffix transcripts.rs maps to its temp root). */
const DOC_ROOT = join(REPO_ROOT, 'rust/target/lanes/lane-MCPA-scratch/mcp-root')
const FIXTURE = 'gold-preview.fig'
const MEMORY_FIXTURE = 'pencil-memory.fig'
const MEMORY_FIXTURE_FILE = 'rust/parity/fixtures/pencil-memory.fig'
const FIXTURE_FILE = 'tests/fixtures/gold-preview.fig'
/** Where each fixture the sessions open lives, relative to the repository. */
const FIXTURE_FILES: Record<string, string> = {
  [FIXTURE]: FIXTURE_FILE,
  [MEMORY_FIXTURE]: MEMORY_FIXTURE_FILE
}
// Nodes of the gold-preview fixture the label and refusal cases touch; they are committed and stable.
const VECTOR_A = '1:3468'
const VECTOR_B = '1:3469'
const GROUP_ID = '1:3462'
const FRAME_ID = '1:3465'
const VARIABLE_ID = '1:3'
const VARIABLE_MODE = '38448:0'
const RECT_ID = '1:3463'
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
    if (Date.now() > deadline) throw new Error(`dev server did not answer on port ${APP_PORT}`)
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

async function startAppSession(
  fixture: string | null = FIXTURE,
  documentMode = false
): Promise<{
  session: AppSession
  browser: Browser
  page: Page
  server: ChildProcess
  waitForRpc: () => Promise<void>
  setDocumentId: (id: string) => void
  rawSend: (body: unknown) => Promise<unknown>
}> {
  // Keep previously recorded outputs in the scratch folder; only the per-run session state resets.
  await rm(join(SCRATCH, 'home'), { recursive: true, force: true })
  await rm(join(SCRATCH, 'mcp.json'), { force: true })
  await rm(join(SCRATCH, 'mcp.sock'), { force: true })
  await mkdir(join(SCRATCH, 'home'), { recursive: true })
  const server = spawn('bun', ['run', 'dev', '--port', String(APP_PORT)], {
    cwd: REPO_ROOT,
    env: {
      ...process.env,
      HOME: join(SCRATCH, 'home'),
      PAIRDRAW_DEV_TOKEN: DEV_TOKEN,
      PAIRDRAW_DEV_MCP_PORT: String(DEV_PORT),
      PAIRDRAW_DEV_ORIGIN: APP_URL,
      PAIRDRAW_MCP_DISCOVERY_PATH: join(SCRATCH, 'mcp.json'),
      PAIRDRAW_MCP_SOCKET: join(SCRATCH, 'mcp.sock'),
      NO_COLOR: '1'
    },
    stdio: 'ignore'
  })

  await waitForDevServer(server)
  // A shell outside the macOS GUI bootstrap namespace cannot start Chromium's child processes
  // (`bootstrap_check_in ... MachPortRendezvousServer` fails); `PAIRDRAW_RECORD_CHROMIUM` names a
  // browser to run as one process instead. There the app's `enumerateDevices()` call kills the
  // browser while it starts the video capture service, so capture uses Chromium's fake devices,
  // which no recorded reply reads.
  const overridden = process.env.PAIRDRAW_RECORD_CHROMIUM
  const browser = await chromium.launch({
    ...(overridden ? { executablePath: overridden } : {}),
    args: overridden
      ? ['--no-sandbox', '--disable-gpu', '--single-process', '--use-fake-device-for-media-stream']
      : []
  })
  const page = await browser.newPage()
  // The dev server has no fixture route; the e2e specs fulfil it from disk the same way.
  if (fixture) {
    await page.route(`**/__fixtures/${fixture}`, (route) =>
      route.fulfill({ path: join(REPO_ROOT, FIXTURE_FILES[fixture] ?? `tests/fixtures/${fixture}`) })
    )
  }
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
  if (fixture) {
    // A dev server still settling reloads the page under an evaluate; retry until it holds.
    for (let attempt = 1; ; attempt++) {
      try {
        await page.waitForFunction(
          async (tabsURL) => {
            try {
              const tabs: Record<string, unknown> = await import(tabsURL)
              return typeof tabs.openFileInNewTab === 'function'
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
            getTabsSnapshot(): { kind: string }[]
          }
          const response = await fetch(`/__fixtures/${fixture}`)
          if (!response.ok) throw new Error(`fixture ${fixture}: ${response.status}`)
          await tabs.openFileInNewTab(new File([await response.arrayBuffer()], fixture))
        }, { fixture, tabsURL: '/src/app/tabs/index.ts' })
        break
      } catch (error) {
        if (attempt >= 5) throw error
        await page.waitForTimeout(3_000)
      }
    }
  }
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
  const documents = documentMode ? [] : ((await listDocuments(rawSend)) ?? [])
  const fixtureDoc = documentMode
    ? undefined
    : (documents.find((doc) => doc.name === fixture?.replace(/\.fig$/, '')) ?? documents[0])
  if (!fixtureDoc && !documentMode) throw new Error('no document after the fixture opened')
  const realDocId = fixtureDoc?.id ?? ''
  const realPageId = fixtureDoc?.current_page_id ?? '0:1'
  const realPageName = fixtureDoc?.pages?.[0]?.name ?? 'Page 1'
  let documentId = realDocId
  const setDocumentId = (id: string) => {
    documentId = id
  }

  const requests: { command: string; args: Record<string, unknown> }[] = []
  const sendRPC: FakeRPCContext['sendRPC'] = async (body) => {
    const request = body as { command: string; args?: Record<string, unknown> }
    const args: Record<string, unknown> = { ...request.args }
    args.agent ??= { session: 'oracle', kind: 'mcp', client: 'MCP' }
    if (documentMode) {
      // Only the explicit document id the tool call carried is mapped to this case's document.
      if (args.document_id === 'doc-1') args.document_id = documentId
    } else {
      // Always target the fixture tab: a session without an explicit document resolves whichever
      // tab happens to be active, which is not deterministic.
      if (args.document_id === undefined || args.document_id === 'doc-1') args.document_id = realDocId
    }
    const normalised = {
      ...request,
      args: { ...args, document_id: args.document_id === documentId ? 'doc-1' : args.document_id }
    }
    requests.push(normalised)
    return rawSend({ ...request, args })
  }

  /** Waits out a dev-server reload: the tab reconnects to the automation socket on its own. */
  const waitForRpc = async (): Promise<void> => {
    for (let attempt = 0; attempt < 30; attempt++) {
      const reply = (await rawSend({ command: 'list_documents', args: {} })) as { ok?: boolean }
      if (reply?.ok !== false) return
      await page.waitForTimeout(2_000)
    }
    throw new Error('the app did not come back after a reload')
  }

  const session: AppSession = {
    ctx: {
      requests,
      sendRPC,
      close: async () => {},
      onSeedReply: (request, reply) => {
        const body = reply as { ok?: boolean; error?: string }
        // A seed prepares the state a case observes; one the app refused leaves the case empty.
        if (body?.ok === false) {
          const name = (request.args as { name?: string })?.name ?? request.command
          throw new Error(`seed ${name} ${JSON.stringify(request.args).slice(0, 300)} failed: ${body.error}`)
        }
      }
    },
    identity: {
      documentId: realDocId,
      documentName: fixtureDoc?.name ?? 'Untitled',
      pageId: realPageId,
      pageName: realPageName
    },
    close: async () => {
      await browser.close()
      server.kill('SIGTERM')
    }
  }
  return { session, browser, page, server, waitForRpc, setDocumentId, rawSend }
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

function historyCases(page: Page): CaseSpec[] {
  const clearStack = [
    ...Array.from({ length: 6 }, () => ({ command: 'undo', args: {} as Record<string, unknown> })),
    { command: 'tool', args: { name: 'switch_page', args: { page: 'Page 1' } } }
  ]
  const single = (name: string, args: Record<string, unknown>, extra: Partial<CaseSpec> = {}): CaseSpec => ({
    case: name,
    file: null,
    calls: [{ tool: 'history', args }],
    useRPC: true,
    ...extra,
    seed: [...clearStack, ...(extra.seed ?? [])]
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

  // Which step a consolidated write records: the app labels it with the core tool that ran
  // (`atomic-tool.ts`, the runner), not the consolidated surface name. The write is a seed, so
  // its reply (with generated ids) never enters the transcript; the undo reply's label is proof.
  const fixtureCase = (name: string, seed: { command: string; args: Record<string, unknown> }[], extra: Partial<CaseSpec> = {}) =>
    single(name, { action: 'undo' }, { file: FIXTURE_FILE, seed, ...extra })
  const toolSeed = (name: string, args: Record<string, unknown>) => ({ command: 'tool', args: { name, args } })
  const labels: [string, { command: string; args: Record<string, unknown> }[]][] = [
    ['label_boolean_union', [toolSeed('boolean_union', { ids: [VECTOR_A, VECTOR_B] })]],
    ['label_boolean_subtract', [toolSeed('boolean_subtract', { ids: [VECTOR_A, VECTOR_B] })]],
    ['label_boolean_intersect', [toolSeed('boolean_intersect', { ids: [VECTOR_A, VECTOR_B] })]],
    ['label_boolean_exclude', [toolSeed('boolean_exclude', { ids: [VECTOR_A, VECTOR_B] })]],
    ['label_flatten_nodes', [toolSeed('flatten_nodes', { ids: [GROUP_ID] })]],
    ['label_node_to_component', [toolSeed('node_to_component', { ids: [FRAME_ID] })]],
    ['label_create_variable', [toolSeed('create_variable', { type: 'COLOR', name: 'Oracle Color', collection_id: '1:2', value: '#123456' })]],
    ['label_set_variable', [toolSeed('set_variable', { id: VARIABLE_ID, mode: VARIABLE_MODE, value: '#000000' })]],
    ['label_bind_variable', [toolSeed('bind_variable', { node_id: RECT_ID, field: 'fills/0/color', variable_id: VARIABLE_ID })]],
    ['label_create_collection', [toolSeed('create_collection', { name: 'Oracle' })]],
    ['label_sync_tokens', [toolSeed('sync_tokens', { files: [{ path: 'oracle.css', text: ':root { --oracle-color: #123456; }' }] })]],
    ['label_lint_fix', [toolSeed('lint_fix', {})]],
    // Creating a page changes the current page even after its undo; it runs last.
    ['label_create_page', [toolSeed('create_page', { name: 'Oracle Page' })]]
  ]
  for (const [name, seed] of labels) cases.push(fixtureCase(name, seed))

  // A document id that names no tab: the RPC layer refuses before the history handler runs.
  cases.push({
    ...single('refuse_unknown_document', { action: 'undo', document_id: 'missing-doc-1' }, { file: FIXTURE_FILE }),
    useRPC: true
  })

  // An editor-made step on top: the person nudges the selection, so automation must refuse.
  cases.push(
    fixtureCase('refuse_editor_step', [toolSeed('select_nodes', { ids: [FRAME_ID] })], {
      ui: { editorStep: 'Nudge' },
      onSeedSent: async () => {
        // The person nudges the selection; the step commits after the keys pause
        // (`NUDGE_COMMIT_DELAY`, 300 ms). Focus can land elsewhere, so prove the state.
        for (let attempt = 0; attempt < 10; attempt++) {
          await page.keyboard.press('ArrowRight')
          await page.waitForTimeout(700)
          const label = await editorUndoLabel(page)
          if (label === 'Nudge') return
        }
        throw new Error(`the nudge step did not settle: ${await editorUndoLabel(page)}`)
      }
    })
  )
  // Vector edit mode is open: the history refuses until the person finishes editing.
  cases.push(
    fixtureCase('refuse_vector_edit', [toolSeed('select_nodes', { ids: [VECTOR_A] })], {
      ui: { vectorEdit: true },
      onSeedSent: async () => {
        // Enter opens the selected vector's path; prove the edit mode opened.
        for (let attempt = 0; attempt < 10; attempt++) {
          await page.keyboard.press('Enter')
          await page.waitForTimeout(400)
          if (await inVectorEdit(page)) return
        }
        throw new Error('vector edit mode did not open')
      }
    })
  )
  return cases
}

/** The top undo label of the fixture tab, as the editor shows it. */
async function editorUndoLabel(page: Page): Promise<string | null> {
  return page.evaluate(async (tabsURL) => {
    const tabs = (await import(tabsURL)) as {
      getTabsSnapshot(): {
        kind: string
        store: { undo: { undoLabel: string | null } }
      }[]
    }
    const tab = tabs.getTabsSnapshot().find((candidate) => candidate.kind === 'document')
    return tab?.store.undo.undoLabel ?? null
  }, '/src/app/tabs/index.ts')
}

async function inVectorEdit(page: Page): Promise<boolean> {
  return page.evaluate(async (tabsURL) => {
    const tabs = (await import(tabsURL)) as {
      getTabsSnapshot(): { kind: string; store: { state: { nodeEditState: unknown } } }[]
    }
    const tab = tabs.getTabsSnapshot().find((candidate) => candidate.kind === 'document')
    return tab?.store.state.nodeEditState != null
  }, '/src/app/tabs/index.ts')
}

/** Moves the fixture back to a state no case's keys left behind. */
async function resetAfterCase(page: Page, spec: CaseSpec): Promise<void> {
  if (spec.case === 'refuse_editor_step') {
    await page.keyboard.press('Meta+z')
    await page.waitForTimeout(400)
  } else if (spec.case === 'refuse_vector_edit') {
    await page.keyboard.press('Escape')
    await page.waitForTimeout(400)
  }
}

/**
 * The cases the Rust host's ported tools are judged by: the document summary, and the undo
 * labels of the core tools the consolidated `design_memory` record and `set_appearance` fill run
 * (`record_design_decision`, `set_fill`). The `label_` cases seed the core tool; the
 * `action_record_undo` and `appearance_fill_undo` cases call the consolidated tool, which the
 * shim sends to the app as its one core step (`ShimRuntime.app`).
 */
function portCases(kind: 'gold' | 'memory'): CaseSpec[] {
  const undo = [{ tool: 'history', args: { action: 'undo' } }]
  const toolSeed = (name: string, args: Record<string, unknown>) => ({ command: 'tool', args: { name, args } })
  if (kind === 'memory')
    return [
      {
        case: 'label_record_design_decision',
        file: MEMORY_FIXTURE_FILE,
        calls: undo,
        useRPC: true,
        seed: [toolSeed('record_design_decision', { text: 'Cards use 16 px padding.' })]
      },
      {
        case: 'action_record_undo',
        file: MEMORY_FIXTURE_FILE,
        calls: [
          { tool: 'design_memory', args: { action: 'record', text: 'Cards use 16 px padding.' } },
          ...undo
        ],
        useRPC: true,
        app: true
      }
    ]
  return [
    {
      case: 'valid_default',
      file: FIXTURE_FILE,
      calls: [{ tool: 'list_documents', args: {} }],
      useRPC: true
    },
    {
      case: 'label_set_fill',
      file: FIXTURE_FILE,
      calls: undo,
      useRPC: true,
      seed: [toolSeed('set_fill', { id: RECT_ID, color: '#ff0000' })]
    },
    {
      case: 'appearance_fill_undo',
      file: FIXTURE_FILE,
      calls: [{ tool: 'set_appearance', args: { id: RECT_ID, fill: { color: '#ff0000' } } }, ...undo],
      useRPC: true,
      app: true
    }
  ]
}

async function recordSession(
  fixture: string,
  build: (page: Page) => CaseSpec[]
): Promise<string[]> {
  const { session, browser, page, server, waitForRpc } = await startAppSession(fixture)
  try {
    const record = async (): Promise<string[]> => {
      const lines: string[] = []
      for (const spec of build(page)) {
        console.error(`case ${spec.case}`)
        let line: TranscriptLine | null = null
        for (let attempt = 1; attempt <= 6; attempt++) {
          try {
            const candidate = await runCase(spec, SCRATCH, session.ctx)
            // A reload or crash mid-case records a reply no app produced.
            if (JSON.stringify(candidate.replies).includes('Browser disconnected')) {
              throw new Error('the app disconnected')
            }
            line = candidate
            break
          } catch (error) {
            if (attempt === 6) throw error
            await waitForRpc()
            await page.waitForTimeout(2_000)
          }
        }
        if (!line) throw new Error(`case ${spec.case}: no attempt ran`)
        await resetAfterCase(page, spec)
        const normalised = normalise(line, session.identity) as TranscriptLine
        lines.push(JSON.stringify(normalised))
      }
      return lines
    }
    const lines = await record()
    if (process.argv.includes('--repeat')) {
      const again = await record()
      if (JSON.stringify(again) !== JSON.stringify(lines)) {
        const differ = lines.findIndex((line, index) => line !== again[index])
        throw new Error(
          `the repeated run differs from the first at case ${JSON.parse(lines[differ] ?? '{}').case ?? differ}`
        )
      }
      console.error('repeat identical')
    }
    return lines
  } finally {
    await browser.close()
    server.kill('SIGTERM')
    if (server.exitCode === null) {
      const exited = Promise.withResolvers<void>()
      const timer = setTimeout(() => exited.resolve(), 5_000)
      server.once('exit', () => {
        clearTimeout(timer)
        exited.resolve()
      })
      await exited.promise
    }
  }
}

/** The document tool cases, recorded on the real app from one blank Untitled document tab per case. */
function documentCases(): CaseSpec[] {
  const single = (
    caseName: string,
    args: Record<string, unknown>,
    extra: Partial<CaseSpec> = {}
  ): CaseSpec => ({
    case: caseName,
    file: null,
    calls: [{ tool: 'document', args }],
    useRPC: true,
    ...extra
  })
  return [
    single('action_open', { action: 'open', path: 'design.fig' }),
    single('action_new', { action: 'new', path: 'new-doc.fig' }),
    single('action_save', { action: 'save', path: 'saved.fig' }),
    single('action_close', { action: 'close', unsaved: 'discard' }),
    single('action_activate', { action: 'activate', document_id: 'doc-1' }),
    single('action_recent', { action: 'recent' }),
    single('err_open_missing_path', { action: 'open' }),
    single('err_open_outside_root', { action: 'open', path: '../../etc/passwd' }),
    single('err_activate_missing_id', { action: 'activate' }),
    single('err_no_fs_open', { action: 'open', path: 'design.fig' }, { filesystemEnabled: false, useMcpRoot: false }),
    single('err_bad_action', { action: 'bogus' }),
    single('rand_0', { action: 'activate', document_id: 'doc-1' }),
    single('rand_1', { action: 'activate', document_id: 'doc-1' }),
    single('rand_2', { action: 'activate', document_id: 'doc-1' }),
    single('rand_3', { action: 'recent' }),
    single('rand_4', { action: 'activate', document_id: 'doc-1' }),
    single('rand_5', { action: 'open', path: 'sub/doc_5.fig' }),
    single('rand_6', { action: 'close' }),
    single('rand_7', { action: 'save', path: 'sub/save_7.fig' }),
    single('rand_8', { action: 'recent' }),
    single('rand_9', { action: 'new', path: 'sub/new_9.fig' }),
    single('rand_10', { action: 'open', path: 'sub/doc_10.fig' }),
    single('rand_11', { action: 'open', path: 'sub/doc_11.fig' }),
    single('rand_12', { action: 'new' }),
    single('rand_13', { action: 'new', path: 'sub/new_13.fig' }),
    single('rand_14', { action: 'new' }),
    single('rand_15', { action: 'recent' }),
    single('rand_16', { action: 'recent' }),
    single('rand_17', { action: 'open', path: 'sub/doc_17.fig' }),
    single('rand_18', { action: 'open', path: 'sub/doc_18.fig' }),
    single('rand_19', { action: 'new', path: 'sub/new_19.fig' })
  ]
}

function normaliseDocumentLine(
  value: unknown,
  identity: SessionIdentity,
  displayId: string
): unknown {
  let text = JSON.stringify(value)
  const mappings: [string, string][] = [
    [identity.documentId, displayId],
    [identity.pageId, '0:1'],
    [identity.pageName, 'Page 1']
  ]
  for (const [from, to] of mappings) {
    if (!from || from === to) continue
    for (const quote of ['"', '\\"']) {
      text = text.split(`${quote}${from}${quote}`).join(`${quote}${to}${quote}`)
    }
  }
  return JSON.parse(text) as unknown
}

async function resetDocumentState(
  page: Page,
  rawSend: (body: unknown) => Promise<unknown>,
  setDocumentId: (id: string) => void
): Promise<SessionIdentity> {
  await rm(DOC_ROOT, { recursive: true, force: true })
  await mkdir(join(DOC_ROOT, 'sub'), { recursive: true })
  const fixturePath = join(REPO_ROOT, 'tests/fixtures/gold-preview.fig')
  await copyFile(fixturePath, join(DOC_ROOT, 'design.fig'))
  for (const name of ['doc_5.fig', 'doc_10.fig', 'doc_11.fig', 'doc_17.fig', 'doc_18.fig']) {
    await copyFile(fixturePath, join(DOC_ROOT, 'sub', name))
  }
  await page.evaluate(async () => {
    const tabs = (await import('/src/app/tabs/index.ts')) as {
      getTabsSnapshot(): { id: string; kind: string }[]
      closeTab(tabId: string, unsaved?: 'save' | 'discard', options?: { keepCopies?: boolean }): Promise<void>
      replaceTabs(next: unknown[]): void
      createTab(store?: unknown, initialGraph?: unknown, options?: { active?: boolean }): unknown
    }
    for (const tab of tabs.getTabsSnapshot()) {
      if (tab.kind !== 'home') await tabs.closeTab(tab.id, 'discard', { keepCopies: true })
    }
    tabs.replaceTabs([])
    tabs.createTab(undefined, undefined, { active: true })
    const sessionDocument = (await import('/src/app/automation/bridge/session-document.ts')) as {
      forgetSessionDocument(sessionId: string): void
    }
    for (const id of ['oracle', 'anonymous', 'CLI']) sessionDocument.forgetSessionDocument(id)
    const recent = (await import('/src/app/recent-files/store.ts')) as {
      recentDocuments: { value: unknown[] }
    }
    recent.recentDocuments.value = []
  })
  const docs = (await listDocuments(rawSend)) ?? []
  const active = docs.find((doc) => doc.active) ?? docs[0]
  if (!active) throw new Error('no active document after reset')
  setDocumentId(active.id)
  return {
    documentId: active.id,
    documentName: active.name,
    pageId: active.current_page_id ?? '0:1',
    pageName: active.pages?.find((page) => page.id === active.current_page_id)?.name ?? 'Page 1'
  }
}

async function recordDocumentSession(): Promise<string[]> {
  const { session, browser, page, server, waitForRpc, setDocumentId, rawSend } = await startAppSession(null, true)
  try {
    const lines: string[] = []
    for (const spec of documentCases()) {
      console.error(`document case ${spec.case}`)
      let line: TranscriptLine | null = null
      for (let attempt = 1; attempt <= 6; attempt++) {
        try {
          const base = await resetDocumentState(page, rawSend, setDocumentId)
          const candidate = await runCase(spec, DOC_ROOT, session.ctx)
          if (JSON.stringify(candidate.replies).includes('Browser disconnected')) {
            throw new Error('the app disconnected')
          }
          const docs = (await listDocuments(rawSend)) ?? []
          const active = docs.find((doc) => doc.active) ?? docs[0]
          const identity: SessionIdentity = active
            ? {
                documentId: active.id,
                documentName: active.name,
                pageId: active.current_page_id ?? '0:1',
                pageName:
                  active.pages?.find((page) => page.id === active.current_page_id)?.name ?? 'Page 1'
              }
            : base
          const displayId = identity.documentId === base.documentId ? 'doc-1' : 'doc-2'
          line = normaliseDocumentLine(candidate, identity, displayId) as TranscriptLine
          break
        } catch (error) {
          if (attempt === 6) throw error
          await waitForRpc()
          await page.waitForTimeout(2_000)
        }
      }
      if (!line) throw new Error(`document case ${spec.case}: no attempt ran`)
      lines.push(JSON.stringify(line))
    }
    return lines
  } finally {
    await browser.close()
    server.kill('SIGTERM')
    if (server.exitCode === null) {
      const exited = Promise.withResolvers<void>()
      const timer = setTimeout(() => exited.resolve(), 5_000)
      server.once('exit', () => {
        clearTimeout(timer)
        exited.resolve()
      })
      await exited.promise
    }
  }
}

async function main(): Promise<void> {
  const outDir = resolve(argValue('--out', join(SCRATCH, 'out')) as string)
  await mkdir(outDir, { recursive: true })
  if (process.argv.includes('--document-only')) {
    const document = await recordDocumentSession()
    await writeFile(join(outDir, 'document.jsonl'), `${document.join('\n')}\n`, 'utf8')
    console.log(`Recorded ${document.length} document cases into ${outDir}`)
    return
  }
  const history = await recordSession(FIXTURE, historyCases)
  await writeFile(join(outDir, 'history.jsonl'), `${history.join('\n')}\n`, 'utf8')
  console.log(`Recorded ${history.length} history cases into ${outDir}`)
  if (process.argv.includes('--history-only')) return
  const memory = await recordSession(MEMORY_FIXTURE, () => portCases('memory'))
  await writeFile(join(outDir, 'history-memory.jsonl'), `${memory.join('\n')}\n`, 'utf8')
  console.log(`Recorded ${memory.length} design memory history cases into ${outDir}`)
  const gold = await recordSession(FIXTURE, () => portCases('gold'))
  await writeFile(join(outDir, 'gold-new.jsonl'), `${gold.join('\n')}\n`, 'utf8')
  console.log(`Recorded ${gold.length} port cases into ${outDir}`)
  const document = await recordDocumentSession()
  await writeFile(join(outDir, 'document.jsonl'), `${document.join('\n')}\n`, 'utf8')
  console.log(`Recorded ${document.length} document cases into ${outDir}`)
}

await main()
