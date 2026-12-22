import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { canonicalDump, type NodeDetail, type RawDocument, type TreeEntry } from './dump'
import { playwrightModifier, tinykeysToPlaywright, toPlaywrightKey } from './keys'
import type { Checkpoint, Flow, Modifier, PointerAction, Step, Viewport } from './schema'

const BOOT_WAIT_MS = 60_000

/**
 * The app's test API and store surface the interpreter reads. `src/global.d.ts` owns the app's
 * typing; the flow harness lives outside the app's tsconfig project, so it names what it uses.
 */
interface FlowStore {
  state: {
    panX: number
    panY: number
    zoom: number
    pageColor: { r: number; g: number; b: number; a: number }
    selectedIds: Set<string>
    currentPageId: string
    documentName?: string
    preparation: unknown
  }
  graph: {
    nodes: { size: number }
    getPages(): Array<{ childIds: string[] }>
    getNode?: (
      id: string
    ) =>
      | {
          styleRuns?: unknown
          variableModes?: Record<string, string>
          prototypeReactions?: unknown[]
        }
      | undefined
    variableCollections?: Map<string, { name: string; modes?: Array<{ modeId: string; name: string }> }>
  }
  renderer?: { ck: unknown } | null
  setPageColor(color: { r: number; g: number; b: number; a: number }): void
  markDocumentSaved(): void
  requestRepaint(): void
  saveFigFileAs(): Promise<unknown>
  exportSelection(scale: number, format: string): Promise<unknown>
}

interface FlowWindow {
  pairdraw?: {
    getStore?: () => FlowStore
    test?: { navigation?: { waitForSettlement?: () => Promise<void> } }
  }
  showSaveFilePicker?: unknown
  /** Origin-private files the `save` step wrote, keyed by their recorded name. */
  __pairdrawFlowHandles?: Record<string, FileSystemFileHandle>
  /** The pinned flow clock and its deterministic offset while the flow writes files. */
  __pairdrawClock?: { offsetMs: number }
  /** The real Math.random while a write or export runs with a seeded generator. */
  __pairdrawRealRandom?: () => number
  /** The real Worker while a fig write runs on the main thread with the pinned clock. */
  __pairdrawRealWorker?: unknown
  /** The flow's fixed id session, read by the scene-graph ids module before the app boots. */
  __pairdrawFlowIdSession?: number
}

type AriaRole = Parameters<Page['getByRole']>[0]

/** Waits for the editor to be ready, as `CanvasHelper.waitForInit` does with the panel closed. */
export async function waitForEditor(page: Page): Promise<void> {
  await page
    .getByTestId('canvas-element')
    .and(page.locator('[data-ready="1"]'))
    .waitFor({ timeout: BOOT_WAIT_MS })
  await page.getByTestId('canvas-loading').waitFor({ state: 'hidden', timeout: BOOT_WAIT_MS })
  await page.locator('#loader').waitFor({ state: 'detached', timeout: BOOT_WAIT_MS })
  await useLightPage(page)
}

/**
 * Canvas specs draw on Figma's light page (`tests/helpers/canvas.ts` `useLightPage`): the app runs
 * in its dark theme, where a fresh document starts on Figma's dark page, so a fresh document is
 * switched back and marked saved.
 */
async function useLightPage(page: Page): Promise<void> {
  await page.evaluate(() => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) return
    const pages = store.graph.getPages()
    const [first] = pages
    const darkDefault = 0x1e / 255
    const { r, g, b } = store.state.pageColor
    const fresh =
      pages.length === 1 &&
      first.childIds.length === 0 &&
      [r, g, b].every((c) => c === darkDefault)
    if (!fresh) return
    store.setPageColor({ r: 0.96, g: 0.96, b: 0.96, a: 1 })
    store.markDocumentSaved()
  })
}

/**
 * Pins the id session (`packages/scene-graph/src/ids.ts`) to the flow's session. The module is
 * loaded by its Vite URL, the same module instance the app imported, so every id the app mints
 * after this carries the fixed session. A static import cannot work: the module must load inside
 * the page's own module graph.
 */
async function fixIdSession(page: Page, sessionId: number): Promise<void> {
  const applied = await page.evaluate(async (id) => {
    const moduleUrl = '/packages/scene-graph/src/ids.ts'
    const ids = (await import(/* @vite-ignore */ moduleUrl)) as {
      setIdSession?: (session: number) => number
    }
    if (typeof ids.setIdSession !== 'function') return false
    ids.setIdSession(id)
    return true
  }, sessionId)
  if (!applied) throw new Error('setIdSession is not reachable at /packages/scene-graph/src/ids.ts')
}

async function setViewport(page: Page, viewport: Viewport): Promise<void> {
  await page.evaluate(
    ({ pan, zoom }) => {
      const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
      const store = api.pairdraw?.getStore?.()
      if (!store) throw new Error('Pairdraw store not initialized')
      store.state.panX = pan[0]
      store.state.panY = pan[1]
      store.state.zoom = zoom
      store.requestRepaint()
    },
    { pan: viewport.pan, zoom: viewport.zoom }
  )
}

/** Two animation frames; the canvas has drawn the last step's state. */
async function settle(page: Page): Promise<void> {
  await page.evaluate(() => new Promise(requestAnimationFrame))
  await page.evaluate(() => new Promise(requestAnimationFrame))
}

/** Maps a scene point to page pixels through the app's current viewport, as `screenPositionOf` does. */
async function sceneToScreen(page: Page, point: [number, number]): Promise<{ x: number; y: number }> {
  return page.evaluate(([sx, sy]) => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const canvas = document.querySelector('[data-test-id="scene-canvas-element"]')
    if (!canvas) throw new Error('scene canvas not found')
    const box = canvas.getBoundingClientRect()
    const { panX, panY, zoom } = store.state
    return {
      x: Math.round(box.x + panX + sx * zoom),
      y: Math.round(box.y + panY + sy * zoom)
    }
  }, point)
}

async function withModifiers(page: Page, mods: Modifier[] | undefined, run: () => Promise<void>): Promise<void> {
  const held = (mods ?? []).map(playwrightModifier)
  for (const modifier of held) await page.keyboard.down(modifier)
  try {
    await run()
  } finally {
    for (const modifier of [...held].reverse()) await page.keyboard.up(modifier)
  }
}

async function runPointer(page: Page, action: PointerAction): Promise<void> {
  if ('click' in action) {
    const point = await sceneToScreen(page, action.click)
    const button = action.button ?? 'left'
    await withModifiers(page, action.mods, async () => {
      await page.mouse.move(point.x, point.y)
      await page.mouse.down({ button })
      await page.mouse.up({ button })
    })
    return
  }
  if ('doubleClick' in action) {
    const point = await sceneToScreen(page, action.doubleClick)
    await withModifiers(page, action.mods, async () => {
      await page.mouse.dblclick(point.x, point.y)
    })
    return
  }
  if ('drag' in action) {
    const from = await sceneToScreen(page, action.drag[0])
    const to = await sceneToScreen(page, action.drag[1])
    await withModifiers(page, action.mods, async () => {
      await page.mouse.move(from.x, from.y)
      await page.mouse.down()
      await page.mouse.move(to.x, to.y, { steps: action.steps ?? 10 })
      await page.mouse.up()
    })
    return
  }
  if ('move' in action) {
    const point = await sceneToScreen(page, action.move)
    await page.mouse.move(point.x, point.y)
    return
  }
  const point = await sceneToScreen(page, action.wheel.at)
  await withModifiers(page, action.wheel.mods, async () => {
    await page.mouse.move(point.x, point.y)
    await page.mouse.wheel(action.wheel.dx, action.wheel.dy)
  })
}

/**
 * Runs an `EditorCommandId` the way the keyboard does: through its registered keybinding. The
 * metadata module is loaded by its Vite URL inside the page, which a static import cannot reach.
 */
async function runCommand(page: Page, command: string): Promise<void> {
  const keybinding = await page.evaluate(async (id) => {
    const moduleUrl = '/packages/vue/src/editor/commands/registry.ts'
    const registry = (await import(/* @vite-ignore */ moduleUrl)) as {
      EDITOR_COMMAND_METADATA: Record<string, { keybinding?: string | string[] }>
    }
    const entry = registry.EDITOR_COMMAND_METADATA[id]
    if (!entry) throw new Error(`Unknown editor command "${id}"`)
    const binding = entry.keybinding
    return Array.isArray(binding) ? binding[0] : binding
  }, command)
  if (!keybinding) {
    throw new Error(`Editor command "${command}" has no keybinding; use a menu step instead`)
  }
  await page.keyboard.press(tinykeysToPlaywright(keybinding))
}

async function runMenu(page: Page, path: string[]): Promise<void> {
  const [top, ...rest] = path
  await page.getByTestId('app-main-menu').click()
  await page.getByRole('menuitem', { name: top, exact: true }).click()
  await page.getByRole('menu', { name: top, exact: true }).waitFor({ state: 'visible' })
  for (const label of rest) {
    const item = page.getByRole('menuitem', { name: label, exact: true })
    if ((await item.count()) > 0) {
      await item.click()
      continue
    }
    // Reka UI renders checkbox entries (checkable menu items) as `menuitemcheckbox`.
    await page.getByRole('menuitemcheckbox', { name: label, exact: true }).click()
  }
}

async function runField(page: Page, field: { region: string; label: string; value: string | number }): Promise<void> {
  const region = page.getByRole('region', { name: field.region, exact: true })
  const control = region.getByLabel(field.label, { exact: true }).first()
  if (await control.evaluate((element) => element.matches('input, textarea, [contenteditable="true"]'))) {
    await control.fill(String(field.value))
    await control.press('Enter')
    await control.blur()
    return
  }
  // A composite number field exposes a role=spinbutton root and turns into an input when clicked.
  await control.click()
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.type(String(field.value))
  await page.keyboard.press('Enter')
  await control.blur()
}

/** Runs a store download (save or export) and returns its bytes. */
async function captureDownload(page: Page, trigger: () => Promise<void>): Promise<Buffer> {
  const downloadPromise = page.waitForEvent('download')
  await trigger()
  const download = await downloadPromise
  const path = await download.path()
  if (!path) throw new Error(`download ${download.suggestedFilename()} has no file path`)
  return readFile(path)
}

/**
 * Installs the flow's fixed clock once a file write or export happens, so archive, meta and PDF
 * timestamps are deterministic. It stays installed for the rest of the flow: the file watcher
 * compares Date.now() with the app's last write time, and a real clock after a pinned write would
 * mistake the app's own autosave for an outside change. `wait` steps advance its offset instead.
 */
async function installClock(page: Page): Promise<void> {
  await page.evaluate(() => {
    const api = window as unknown as FlowWindow
    if (api.__pairdrawClock) return
    api.__pairdrawClock = { offsetMs: 0 }
    const RealDate = Date
    const base = Date.UTC(2026, 0, 1)
    const FixedDate = function (this: unknown, ...args: unknown[]): Date {
      const now = base + (api.__pairdrawClock?.offsetMs ?? 0)
      if (!(this instanceof FixedDate)) return new RealDate(now).toString() as unknown as Date
      if (args.length === 0) return new RealDate(now)
      return new (RealDate as unknown as new (...values: unknown[]) => Date)(...args)
    } as unknown as DateConstructor
    FixedDate.now = () => base + (api.__pairdrawClock?.offsetMs ?? 0)
    FixedDate.parse = RealDate.parse
    FixedDate.UTC = RealDate.UTC
    FixedDate.prototype = RealDate.prototype
    window.Date = FixedDate
  })
}

async function advanceClock(page: Page, millis: number): Promise<void> {
  await page.evaluate((amount) => {
    const api = window as unknown as FlowWindow
    if (api.__pairdrawClock) api.__pairdrawClock.offsetMs += amount
  }, millis)
}

async function withFixedClock<T>(page: Page, run: () => Promise<T>): Promise<T> {
  await installClock(page)
  await page.evaluate(() => {
    const api = window as unknown as FlowWindow
    if (!api.__pairdrawRealRandom) {
      api.__pairdrawRealRandom = Math.random
      let seed = 1
      Math.random = () => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
        return seed / 4294967296
      }
    }
    // The fig archive worker has its own Date; zipping on the main thread keeps the pinned clock.
    if (api.__pairdrawRealWorker === undefined) {
      api.__pairdrawRealWorker = window.Worker
      ;(window as unknown as { Worker: unknown }).Worker = undefined
    }
  })
  try {
    return await run()
  } finally {
    await page.evaluate(() => {
      const api = window as unknown as FlowWindow
      if (api.__pairdrawRealRandom) {
        Math.random = api.__pairdrawRealRandom
        api.__pairdrawRealRandom = undefined
      }
      if (api.__pairdrawRealWorker !== undefined) {
        ;(window as unknown as { Worker: unknown }).Worker = api.__pairdrawRealWorker
        api.__pairdrawRealWorker = undefined
      }
    })
  }
}

/** Decodes an origin-private file handle's bytes in the page, as Base64. */
async function handleBytes(page: Page, fileName: string): Promise<Buffer | null> {
  const base64 = await page.evaluate(async (name) => {
    const api = window as unknown as FlowWindow
    const handle = api.__pairdrawFlowHandles?.[name]
    if (!handle) return null
    const bytes = new Uint8Array(await (await handle.getFile()).arrayBuffer())
    let binary = ''
    for (const byte of bytes) binary += String.fromCharCode(byte)
    return btoa(binary)
  }, fileName)
  return base64 === null ? null : Buffer.from(base64, 'base64')
}

/** Writes the current bytes of every saved file handle into the recording's files folder. */
async function refreshHandles(context: StepContext): Promise<void> {
  const names = await context.page.evaluate(() =>
    Object.keys((window as unknown as FlowWindow).__pairdrawFlowHandles ?? {})
  )
  for (const name of names) {
    const bytes = await handleBytes(context.page, name)
    if (bytes === null) continue
    await mkdir(join(context.outDir, 'files'), { recursive: true })
    await writeFile(join(context.outDir, 'files', name), bytes)
    context.written.add(name)
  }
}

/** Saves the document through a File System Access handle so autosave and watching follow it. */
async function saveToHandle(context: StepContext, fileName: string): Promise<void> {
  const base64 = await context.page.evaluate(async (name) => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const root = await navigator.storage.getDirectory()
    const handle = await root.getFileHandle(name, { create: true })
    api.__pairdrawFlowHandles ??= {}
    api.__pairdrawFlowHandles[name] = handle
    const original = api.showSaveFilePicker
    api.showSaveFilePicker = async () => handle
    try {
      const saved = await store.saveFigFileAs()
      if (!saved) throw new Error(`saveFigFileAs wrote nothing for ${name}`)
    } finally {
      api.showSaveFilePicker = original
    }
    const bytes = new Uint8Array(await (await handle.getFile()).arrayBuffer())
    let binary = ''
    for (const byte of bytes) binary += String.fromCharCode(byte)
    return btoa(binary)
  }, fileName)
  await mkdir(join(context.outDir, 'files'), { recursive: true })
  await writeFile(join(context.outDir, 'files', fileName), Buffer.from(base64, 'base64'))
  context.written.add(fileName)
}

async function runSave(context: StepContext, fileName: string): Promise<void> {
  const hasHandleFs = await context.page.evaluate(
    () => typeof navigator !== 'undefined' && typeof navigator.storage?.getDirectory === 'function'
  )
  if (hasHandleFs) {
    await withFixedClock(context.page, () => saveToHandle(context, fileName))
    return
  }
  const bytes = await withFixedClock(context.page, () =>
    captureDownload(context.page, async () => {
    await context.page.evaluate(async (name) => {
      const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
      // No native picker in the browser test: the prompt names the file, and the app downloads it.
      api.showSaveFilePicker = undefined
      window.prompt = () => name
      const store = api.pairdraw?.getStore?.()
      if (!store) throw new Error('Pairdraw store not initialized')
      await store.saveFigFileAs()
    }, fileName)
    })
  )
  await mkdir(join(context.outDir, 'files'), { recursive: true })
  await writeFile(join(context.outDir, 'files', fileName), bytes)
  context.written.add(fileName)
}

async function runOutside(context: StepContext, fileName: string, from: string): Promise<void> {
  const bytes = await readFile(join(context.outDir, 'files', from))
  const data = bytes.toString('base64')
  await context.page.evaluate(
    async ({ name, payload }) => {
      const api = window as unknown as FlowWindow
      const handle = api.__pairdrawFlowHandles?.[name]
      if (!handle) throw new Error(`no saved file handle named ${name}`)
      const binary = atob(payload)
      const content = new Uint8Array(binary.length)
      for (let i = 0; i < binary.length; i++) content[i] = binary.charCodeAt(i)
      const writable = await handle.createWritable()
      await writable.write(content)
      await writable.close()
    },
    { name: fileName, payload: data }
  )
}

async function fileContents(page: Page): Promise<Record<string, string> | null> {
  return page.evaluate(async () => {
    const api = window as unknown as FlowWindow
    const contents: Record<string, string> = {}
    try {
      for (const [name, handle] of Object.entries(api.__pairdrawFlowHandles ?? {})) {
        const bytes = new Uint8Array(await (await handle.getFile()).arrayBuffer())
        let binary = ''
        for (const byte of bytes) binary += String.fromCharCode(byte)
        contents[name] = btoa(binary)
      }
    } catch {
      // A file mid-write cannot be read yet; the caller polls again.
      return null
    }
    return contents
  })
}

async function runWindow(page: Page, kind: 'blur' | 'hide'): Promise<void> {
  let before = await fileContents(page)
  while (before === null) {
    await page.waitForTimeout(25)
    before = await fileContents(page)
  }
  await withFixedClock(page, async () => {
    await page.evaluate((mode) => {
      if (mode === 'blur') {
        window.dispatchEvent(new Event('blur'))
        return
      }
      Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' })
      document.dispatchEvent(new Event('visibilitychange'))
    }, kind)
    if (Object.keys(before).length === 0) {
      await page.waitForTimeout(150)
      return
    }
    const deadline = Date.now() + 10_000
    while (Date.now() < deadline) {
      const now = await fileContents(page)
      if (now !== null) {
        const changed = Object.entries(before).some(([name, bytes]) => now[name] !== bytes)
        if (changed) return
      }
      await page.waitForTimeout(50)
    }
    throw new Error(`window ${kind}: no open saved file was written within 10s`)
  })
}

async function nodeCount(page: Page): Promise<number> {
  return page.evaluate(() => {
    const api = window as unknown as FlowWindow
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    return store.graph.nodes.size
  })
}

async function runPlace(
  page: Page,
  spec: { name: string; mime: string; content?: string; base64?: string }
): Promise<void> {
  const before = await nodeCount(page)
  const buffer =
    spec.base64 !== undefined ? Buffer.from(spec.base64, 'base64') : Buffer.from(spec.content ?? '', 'utf8')
  const chooserPromise = page.waitForEvent('filechooser')
  await page.getByRole('button', { name: 'Place image…', exact: true }).click()
  const chooser = await chooserPromise
  await chooser.setFiles({ name: spec.name, mimeType: spec.mime, buffer })
  await page.waitForFunction(
    (count) => {
      const api = window as unknown as FlowWindow
      const store = api.pairdraw?.getStore?.()
      return !!store && store.graph.nodes.size > count
    },
    before,
    { timeout: 15_000 }
  )
}

async function runPaste(
  page: Page,
  spec: { text?: string; html?: string; copied?: boolean }
): Promise<void> {
  const before = await nodeCount(page)
  await page.evaluate(
    async ({ text, html, copied }) => {
      const data = new DataTransfer()
      if (copied) {
        // Loaded by its Vite URL: a static import would resolve in Node, not the page's module graph.
        const memory = (await import(/* @vite-ignore */ '/src/app/editor/clipboard/memory.ts')) as {
          getInMemoryClipboardHTML: () => string
        }
        const htmlText = memory.getInMemoryClipboardHTML()
        if (!htmlText) throw new Error('paste: nothing was copied in the app')
        data.setData('text/html', htmlText)
      }
      if (html !== null) data.setData('text/html', html)
      if (text !== null) data.setData('text/plain', text)
      window.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true })
      )
    },
    { text: spec.text ?? null, html: spec.html ?? null, copied: spec.copied === true }
  )
  await page.waitForFunction(
    (count) => {
      const api = window as unknown as FlowWindow
      const store = api.pairdraw?.getStore?.()
      return !!store && store.graph.nodes.size > count
    },
    before,
    { timeout: 15_000 }
  )
}

async function runRoute(
  page: Page,
  spec: { url: string; status?: number; contentType?: string; body?: string; bodyBase64?: string }
): Promise<void> {
  const body =
    spec.bodyBase64 !== undefined ? Buffer.from(spec.bodyBase64, 'base64') : (spec.body ?? '')
  await page.route(spec.url, async (route) => {
    await route.fulfill({
      status: spec.status ?? 200,
      contentType: spec.contentType ?? 'application/json',
      body
    })
  })
}

function elementLocator(
  page: Page,
  target: { role: string; label: string; nth?: number }
): Locator {
  const matches = page.getByRole(target.role as AriaRole, { name: target.label, exact: true })
  return target.nth === undefined ? matches.first() : matches.nth(target.nth)
}

async function runDragStep(
  page: Page,
  spec: {
    from: { role: string; label: string; nth?: number }
    to: { role: string; label: string; nth?: number }
    at?: [number, number]
  }
): Promise<void> {
  const from = elementLocator(page, spec.from)
  const to = elementLocator(page, spec.to)
  await from.dragTo(to, spec.at ? { targetPosition: { x: spec.at[0], y: spec.at[1] } } : {})
}

async function reopenFile(page: Page, name: string, bytes: Buffer): Promise<void> {
  const base64 = bytes.toString('base64')
  await page.evaluate(
    async ({ fileName, data }) => {
      const binary = atob(data)
      const content = new Uint8Array(binary.length)
      for (let i = 0; i < binary.length; i++) content[i] = binary.charCodeAt(i)
      const tabsUrl = '/src/app/tabs/index.ts'
      const tabs = (await import(/* @vite-ignore */ tabsUrl)) as {
        openFileInNewTab: (file: File) => Promise<unknown>
      }
      await tabs.openFileInNewTab(new File([content], fileName))
    },
    { fileName: name, data: base64 }
  )
  await page.waitForFunction(
    (expected) => {
      const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
      const store = api.pairdraw?.getStore?.()
      if (!store) return false
      const base = expected.replace(/\.[^.]+$/, '')
      return store.state.documentName === base && store.graph.nodes.size > 0 && !store.state.preparation
    },
    name,
    { timeout: 30_000 }
  )
}

/**
 * Reads `tree --json` and `node --json` from the live app through the same RPC commands the CLI
 * runs (`executeRPCCommand`), loaded in the page by its Vite URL.
 */
async function documentSnapshot(page: Page): Promise<RawDocument> {
  return page.evaluate(async () => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const rpcUrl = '/packages/core/src/rpc/index.ts'
    const rpc = (await import(/* @vite-ignore */ rpcUrl)) as {
      executeRPCCommand: (graph: unknown, name: string, args: unknown) => unknown
    }
    const result = rpc.executeRPCCommand(store.graph, 'tree', {
      page_id: store.state.currentPageId
    }) as {
      page: { id: string; name: string; type: string }
      children: TreeEntry[]
    }
    // Reaction ids are bookkeeping, not content; drop them so the dump matches across ports.
    const stripIds = (value: unknown): unknown => {
      if (Array.isArray(value)) return value.map(stripIds)
      if (typeof value === 'object' && value !== null) {
        const out: Record<string, unknown> = {}
        for (const [key, item] of Object.entries(value)) {
          if (key === 'id' || item === undefined) continue
          out[key] = stripIds(item)
        }
        return out
      }
      return value
    }
    const nodes: NodeDetail[] = []
    const walk = (entries: TreeEntry[]): void => {
      for (const entry of entries) {
        const detail = rpc.executeRPCCommand(store.graph, 'node', { id: entry.id }) as NodeDetail
        // `node --json` omits character style runs; the flow dump compares them for range edits.
        const source = store.graph.getNode?.(entry.id)
        if (Array.isArray(source?.styleRuns) && source.styleRuns.length > 0) {
          detail.styleRuns = source.styleRuns
        }
        // `node --json` omits the variable modes; attach them by collection and mode name.
        const modes = source?.variableModes
        if (modes && Object.keys(modes).length > 0) {
          const named: Record<string, string> = {}
          for (const [collectionId, modeId] of Object.entries(modes)) {
            const collection = store.graph.variableCollections?.get(collectionId)
            const mode = collection?.modes?.find((entryMode) => entryMode.modeId === modeId)
            named[collection?.name ?? collectionId] = mode?.name ?? modeId
          }
          detail.variableModes = named
        }
        // `node --json` omits prototype interactions; attach them without reaction ids.
        if (Array.isArray(source?.prototypeReactions) && source.prototypeReactions.length > 0) {
          detail.prototypeReactions = stripIds(source.prototypeReactions)
        }
        nodes.push(detail)
        if (entry.children) walk(entry.children)
      }
    }
    walk(result.children)
    // Comments live on the document node's plugin data, outside tree/node; reduce them stably.
    // Loaded by its Vite URL: a static import would resolve in Node, not the page's module graph.
    const commentsModule = (await import(
      /* @vite-ignore */ '/packages/scene-graph/src/comments/document.ts'
    )) as {
      readComments: (graph: unknown) => Array<{
        pageId: string
        nodeId?: string | null
        x: number
        y: number
        offsetX?: number
        offsetY?: number
        resolved?: boolean
        text: string
        replies?: Array<{ text: string; deleted?: boolean }>
      }>
    }
    const comments = commentsModule.readComments(store.graph).map((thread) => ({
      pageId: thread.pageId,
      nodeId: thread.nodeId ?? null,
      x: thread.x,
      y: thread.y,
      offsetX: thread.offsetX ?? 0,
      offsetY: thread.offsetY ?? 0,
      resolved: thread.resolved === true,
      text: thread.text,
      replies: (thread.replies ?? []).filter((reply) => !reply.deleted).map((reply) => reply.text)
    }))
    return {
      page: result.page,
      tree: result.children,
      nodes,
      selection: [...store.state.selectedIds],
      ...(comments.length > 0 ? { comments } : {})
    }
  })
}

/**
 * The renderer's CPU raster of the visible canvas (`renderRegionToImage`), not a browser
 * screenshot: the same CPU path ADR-061 compares with the native renderer. The visible scene
 * bounds come from the canvas element's CSS size, the view's pan and zoom, and the flow's device
 * scale factor; the image omits DOM chrome and overlays.
 */
async function captureCanvas(page: Page, deviceScale: number): Promise<Buffer> {
  await settle(page)
  const base64 = await page.evaluate(async (scale) => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    if (!store.renderer) throw new Error('Pairdraw renderer not initialized')
    const canvas = document.querySelector('[data-test-id="scene-canvas-element"]')
    if (!canvas) throw new Error('scene canvas not found')
    const box = canvas.getBoundingClientRect()
    const { panX, panY, zoom, pageColor, currentPageId } = store.state
    const bounds = {
      minX: -panX / zoom,
      minY: -panY / zoom,
      maxX: (box.width - panX) / zoom,
      maxY: (box.height - panY) / zoom
    }
    // Loaded by its Vite URL: a static import would resolve in Node, not the page's module graph.
    const raster = (await import(/* @vite-ignore */ '/packages/core/src/io/formats/raster/index.ts')) as {
      renderRegionToImage: (
        ck: unknown,
        graph: unknown,
        pageId: string,
        bounds: { minX: number; minY: number; maxX: number; maxY: number },
        scale: number,
        options: { pageColor: unknown }
      ) => Promise<Uint8Array | null>
    }
    const bytes = await raster.renderRegionToImage(
      store.renderer.ck,
      store.graph,
      currentPageId,
      bounds,
      scale * zoom,
      { pageColor }
    )
    if (!bytes) throw new Error('renderRegionToImage produced no image')
    let binary = ''
    for (const byte of bytes) binary += String.fromCharCode(byte)
    return btoa(binary)
  }, deviceScale)
  return Buffer.from(base64, 'base64')
}

interface StepContext {
  page: Page
  outDir: string
  scale: number
  counts: Record<Checkpoint, number>
  written: Set<string>
  pageUrl?: string
}

async function expectCheckpoints(context: StepContext, checkpoints: Checkpoint[]): Promise<void> {
  const { page, outDir, scale, counts, written } = context
  for (const checkpoint of checkpoints) {
    if (checkpoint === 'doc') {
      await settle(page)
      const raw = await documentSnapshot(page)
      const index = ++counts.doc
      await writeFile(join(outDir, `doc-${index}.json`), canonicalDump(raw))
    } else if (checkpoint === 'canvas') {
      const index = ++counts.canvas
      await writeFile(join(outDir, `canvas-${index}.png`), await captureCanvas(page, scale))
    } else {
      counts.file++
      if (written.size === 0) throw new Error('expect: file before any save or export wrote a file')
      await refreshHandles(context)
    }
  }
}

async function executeStep(context: StepContext, step: Step): Promise<void> {
  const { page, outDir } = context
  if ('key' in step) {
    await page.keyboard.press(toPlaywrightKey(step.key))
  } else if ('pointer' in step) {
    await runPointer(page, step.pointer)
  } else if ('command' in step) {
    await runCommand(page, step.command)
  } else if ('menu' in step) {
    await runMenu(page, step.menu)
  } else if ('field' in step) {
    const val =
      typeof step.field.value === 'string' && context.pageUrl
        ? step.field.value.replaceAll('$PAGE_URL', context.pageUrl)
        : step.field.value
    await runField(page, { ...step.field, value: val })
  } else if ('scrub' in step) {
    const box = await elementLocator(page, step.scrub).boundingBox()
    if (!box) throw new Error(`scrub: ${step.scrub.role} "${step.scrub.label}" is not visible`)
    const x = Math.round(box.x + box.width / 2)
    const y = Math.round(box.y + box.height / 2)
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + step.scrub.dx, y)
    await page.mouse.up()
  } else if ('click' in step) {
    const scope = step.click.region
      ? page.getByRole('region', { name: step.click.region, exact: true })
      : page
    const role = step.click.role as AriaRole
    const control =
      step.click.text === undefined
        ? scope.getByRole(role, { name: step.click.label, exact: true })
        : scope.getByRole(role).filter({ hasText: new RegExp(`^\\s*${step.click.text}\\s*$`) })
    const target = step.click.nth === undefined ? control.first() : control.nth(step.click.nth)
    if (step.click.saveAs) {
      const fileName = step.click.saveAs
      const bytes = await withFixedClock(page, () =>
        captureDownload(page, async () => {
          await page.evaluate((name) => {
            const api = window as unknown as FlowWindow
            api.showSaveFilePicker = undefined
            window.prompt = () => name
          }, fileName)
          await (step.click.double ? target.dblclick() : target.click())
        })
      )
      await mkdir(join(outDir, 'files'), { recursive: true })
      await writeFile(join(outDir, 'files', fileName), bytes)
      context.written.add(fileName)
    } else {
      await (step.click.double ? target.dblclick() : target.click())
    }
  } else if ('drag' in step) {
    await runDragStep(page, step.drag)
  } else if ('place' in step) {
    await runPlace(page, step.place)
  } else if ('paste' in step) {
    await runPaste(page, step.paste)
  } else if ('outside' in step) {
    await runOutside(context, step.outside.file, step.outside.from)
  } else if ('window' in step) {
    await runWindow(page, step.window)
  } else if ('route' in step) {
    await runRoute(page, step.route)
  } else if ('type' in step) {
    const text = context.pageUrl ? step.type.replaceAll('$PAGE_URL', context.pageUrl) : step.type
    await page.keyboard.type(text)
  } else if ('save' in step) {
    await runSave(context, step.save.as)
  } else if ('reopen' in step) {
    const bytes = await readFile(join(outDir, 'files', step.reopen))
    await reopenFile(page, step.reopen, bytes)
  } else if ('export' in step) {
    const bytes = await withFixedClock(page, () =>
      captureDownload(page, async () => {
        await page.evaluate(
          async ({ format, scale }) => {
            const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
            const store = api.pairdraw?.getStore?.()
            if (!store) throw new Error('Pairdraw store not initialized')
            // The File System Access save dialog never resolves in headless Chromium; download instead.
            api.showSaveFilePicker = undefined
            await store.exportSelection(scale, format)
          },
          { format: step.export.format, scale: step.export.scale ?? 1 }
        )
      })
    )
    const name = step.export.as ?? `export.${step.export.format}`
    await mkdir(join(outDir, 'files'), { recursive: true })
    await writeFile(join(outDir, 'files', name), bytes)
    context.written.add(name)
  } else if ('wait' in step) {
    if (step.wait === 'render') {
      await settle(page)
    } else if (step.wait === 'autosave') {
      await advanceClock(page, 3500)
      await withFixedClock(page, async () => {
        await page.waitForTimeout(3500)
        await settle(page)
      })
    } else if (step.wait === 'settle') {
      const settled = await page.evaluate(async () => {
        const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
        const navigation = api.pairdraw?.test?.navigation
        if (typeof navigation?.waitForSettlement !== 'function') return false
        await navigation.waitForSettlement()
        return true
      })
      if (!settled) await settle(page)
    } else {
      await advanceClock(page, step.wait)
      await page.waitForTimeout(step.wait)
    }
  } else {
    const checkpoints = Array.isArray(step.expect) ? step.expect : [step.expect]
    await expectCheckpoints(context, checkpoints)
  }
}

/** Boots the flow's page, runs its steps and writes its checkpoints into `outDir`. */
export async function runFlow(
  page: Page,
  flow: Flow,
  outDir: string,
  pageUrl?: string
): Promise<void> {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })

  const url = flow.chrome ? '/?test&no-rulers' : '/?test&no-chrome&no-rulers'
  await page.addInitScript((session) => {
    ;(window as unknown as FlowWindow).__pairdrawFlowIdSession = session
  }, flow.id_session)
  await page.goto(url, { waitUntil: 'domcontentloaded' })
  await waitForEditor(page)

  if (flow.fixture !== 'empty') {
    const fixturePath = resolve(import.meta.dirname, '../../fixtures', flow.fixture)
    const bytes = await readFile(fixturePath)
    await reopenFile(page, flow.fixture.split('/').at(-1) ?? flow.fixture, bytes)
  }

  await fixIdSession(page, flow.id_session)
  await setViewport(page, flow.viewport)

  await mkdir(outDir, { recursive: true })
  const context: StepContext = {
    page,
    outDir,
    scale: flow.viewport.scale,
    counts: { doc: 0, canvas: 0, file: 0 },
    written: new Set<string>(),
    pageUrl
  }

  for (const [index, step] of flow.steps.entries()) {
    try {
      await executeStep(context, step)
      await settle(page)
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error)
      throw new Error(`${flow.id} step ${index + 1} (${JSON.stringify(step)}): ${detail}`, { cause: error })
    }
  }

  if (errors.length > 0) {
    throw new Error(`${flow.id}: browser errors:\n${errors.join('\n')}`)
  }
}

