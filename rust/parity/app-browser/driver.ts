/**
 * Parity driver for the built-in browser's app logic (lane U7L, milestone 4).
 *
 * One async entry `runAppBrowserScript(script)` takes a JSON script and returns a JSON result.
 * Each op calls the TS function at `003ed1ce49` (or drives its module state), and
 * `rust/app-browser-rs/src/port.rs` implements the same script on `rust/shared/app-browser`.
 * `window.ts` runs against a scripted fake Tauri webview (`webview-loader.mjs`).
 */
import { toUint8Array } from 'js-base64'

import {
  acceptActResult,
  actError,
  BROWSER_ACTION_UNREADABLE,
  browserHost,
  prepareBrowserAct,
  type BrowserActInput,
} from '../../../src/app/browser/act'
import {
  browserNodeFailureEnglish,
  browserNodeFailureHeading,
  type BrowserNodeFailureCopy,
} from '../../../src/app/browser/node/failure'
import { importBrowserCapture } from '../../../src/app/browser/import'
import { applyElementMarkHover, hoverElementMark } from '../../../src/app/browser/mark'
import { pageTextPayload, readBrowserPageText } from '../../../src/app/browser/page-text'
import {
  acceptElementReading,
  acceptPageOutline,
  BROWSER_ELEMENT_MISSING,
} from '../../../src/app/browser/read'
import { placeBrowserScreenshot } from '../../../src/app/browser/shot'
import {
  BROWSER_DEVICES,
  browserState,
  browserToolbarOpen,
  currentDevice,
  markClosed,
  markLoadFailed,
  markNavigating,
  markPageLoaded,
  normalizeZoom,
  setDevice,
  setZoom,
} from '../../../src/app/browser/state'
import {
  browserAddressRequest,
  browserCaptureFailure,
  browserDeviceRequest,
  browserZoomRequest,
} from '../../../src/app/browser/toolbar'
import {
  browserToolCall,
  isBrowserToolCommand,
  runBrowserTool,
  type BrowserToolActions,
} from '../../../src/app/browser/tools'
import { browserDisplayURL, browserURLPolicy } from '../../../src/app/browser/url'
import {
  actInBrowser,
  captureBrowserElement,
  captureBrowserPage,
  closeBrowserWindow,
  goBack,
  goForward,
  listenForBrowserPage,
  markBrowserElement,
  navigateBrowserWindow,
  openBrowserWindow,
  readBrowserElement,
  readBrowserOutline,
  reloadBrowserWindow,
  screenshotBrowser,
  sizeBrowserWindow,
  watchBrowserWindow,
  zoomBrowserWindow,
} from '../../../src/app/browser/window'
import {
  createBrowserNodeFromPage,
  refreshBrowserNodeFromPage,
} from '../../../src/app/browser/node/apply'
import {
  browserNodeSession,
  createBrowserNode,
  refreshBrowserNode,
} from '../../../src/app/browser/node/command'
import {
  BROWSER_NODE_LOAD_TIMEOUT,
  BROWSER_SNAPSHOT_LOAD_MS,
  waitForBrowserPage,
} from '../../../src/app/browser/node/load'
import {
  browserNodeRefreshedTime,
  openBrowserNodePage,
  saveBrowserNodeAddress,
  saveBrowserNodePreset,
} from '../../../src/app/browser/node/panel'
import {
  browserNodeActionError,
  browserNodeAddress,
  browserNodeGate,
  browserNodePicture,
  browserNodePreset,
} from '../../../src/app/browser/node/picture'
import type {
  BrowserNodeActions,
  BrowserNodeOutcome,
  BrowserNodeRefreshActions,
  BrowserNodeSession,
} from '../../../src/app/browser/node/session'
import { readBrowserNode, withBrowserNode, type BrowserNodeRecord } from '@pairdraw/scene-graph/browser-node'
import { IS_TAURI } from '@/constants'
import {
  exposeAutomationRequests,
  exposeChatTransportOverride,
  exposeCollaborationActions,
  exposeShaderPlayback,
  installNavigationHooks,
  setPairdrawOpenFileHandler,
  setPairdrawStore,
} from '../../../src/app/browser/bridge'

type JsonObject = Record<string, unknown>

const SCRIPT_ERROR = '{"error":"invalid script"}'

function asObject(value: unknown): JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as JsonObject)
    : {}
}

function text(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value : fallback
}

function optText(value: unknown): string | undefined {
  return typeof value === 'string' ? value : undefined
}

function bool(value: unknown, fallback = false): boolean {
  return typeof value === 'boolean' ? value : fallback
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : []
}

function num(value: unknown): number {
  return typeof value === 'number' ? value : Number.NaN
}

function numberOrNull(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

function bytesFromList(value: unknown): Uint8Array {
  return Uint8Array.from(list(value).map((entry) => Number(entry)))
}

function bytesFromBase64(value: unknown): Uint8Array {
  return toUint8Array(text(value))
}

function withFixedDate<T>(value: number, run: () => T): T {
  const realDate = Date
  class FixedDate extends realDate {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(value)
      else super(...(args as [number]))
    }
    static now(): number {
      return value
    }
  }
  globalThis.Date = FixedDate as unknown as DateConstructor
  try {
    return run()
  } finally {
    globalThis.Date = realDate
  }
}

function capture(run: () => unknown): unknown {
  try {
    return { ok: true, value: run() }
  } catch (error) {
    return { ok: false, error: error instanceof Error ? error.message : String(error) }
  }
}

async function captureAsync(run: () => Promise<unknown>): Promise<unknown> {
  try {
    return { ok: true, value: await run() }
  } catch (error) {
    return { ok: false, error: error instanceof Error ? error.message : String(error) }
  }
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/// --- browser state --------------------------------------------------------------------------

function resetState(seed?: unknown): void {
  const s = asObject(seed)
  browserState.open = bool(s.open, false)
  browserState.url = typeof s.url === 'string' ? s.url : null
  browserState.title = text(s.title, '')
  browserState.loading = bool(s.loading, false)
  browserState.zoom = typeof s.zoom === 'number' && Number.isFinite(s.zoom)
    ? Math.trunc(s.zoom)
    : 100
  browserState.device = text(s.device, 'desktop')
}

function stateJson(): JsonObject {
  return {
    open: browserState.open,
    url: browserState.url,
    title: browserState.title,
    loading: browserState.loading,
    zoom: browserState.zoom,
    device: browserState.device,
  }
}

function deviceJson(device: (typeof BROWSER_DEVICES)[number]): JsonObject {
  return { id: device.id, width: device.width, height: device.height }
}

function runStateSteps(stepsValue: unknown): unknown[] {
  resetState()
  const results: unknown[] = []
  for (const raw of list(stepsValue)) {
    const step = asObject(raw)
    const kind = text(step.op)
    try {
      switch (kind) {
        case 'markNavigating':
          markNavigating(text(step.url))
          results.push(null)
          break
        case 'markPageLoaded':
          markPageLoaded({ url: text(step.url), title: text(step.title) })
          results.push(null)
          break
        case 'markLoadFailed':
          markLoadFailed()
          results.push(null)
          break
        case 'normalizeZoom':
          results.push(normalizeZoom(num(step.percent)))
          break
        case 'setZoom':
          setZoom(num(step.percent))
          results.push(null)
          break
        case 'setDevice':
          setDevice(text(step.id))
          results.push(null)
          break
        case 'currentDevice':
          results.push(deviceJson(currentDevice()))
          break
        case 'markClosed':
          markClosed()
          results.push(null)
          break
        case 'state':
          results.push(stateJson())
          break
        case 'toolbarOpen':
          results.push(browserToolbarOpen.value)
          break
        default:
          results.push({ error: `unknown op ${kind}` })
          break
      }
    } catch (error) {
      results.push({ error: errorMessage(error) })
    }
  }
  return results
}

/// --- fake webview ---------------------------------------------------------------------------

interface FakeReply {
  ok: boolean
  value?: unknown
  error?: string
}

function replySpec(value: unknown): FakeReply {
  const o = asObject(value)
  if (o.ok === false) {
    return { ok: false, error: text(o.error, 'error') }
  }
  return { ok: true, value: o.value === undefined ? null : o.value }
}

let webviewLog: unknown[] = []
let webviewReplies: unknown[] = []
let webviewListenReplies: JsonObject = {}
let webviewHandlers: Map<string, Set<(event: { payload: unknown }) => void>> = new Map()
let webviewListenEvents: JsonObject = {}
let webviewNavigateEvents: unknown[] = []
let webviewTimer: JsonObject = {}
let webviewTimerLog: (() => void) | null = null

function emitWebview(channel: string, payload: unknown): void {
  const handlers = webviewHandlers.get(channel)
  if (!handlers) return
  for (const handler of [...handlers]) {
    try {
      handler({ payload })
    } catch {
      // A listener that throws does not stop the emitter in Tauri.
    }
  }
}

function channelName(name: string): string {
  if (name === 'browser:page') return 'page'
  if (name === 'browser:closed') return 'closed'
  return name
}

const timerOriginals = {
  setTimeout: globalThis.setTimeout,
  clearTimeout: globalThis.clearTimeout,
}

function installTimersFromScript(scriptTimer: unknown): void {
  webviewTimer = asObject(scriptTimer)
  const begin = asObject(webviewTimer.begin)
  const pagePayloads = list(begin.pagePayloads)
  const timeout = bool(begin.timeout, false)
  let handle = 1
  const fakeSetTimeout = (callback: () => void, ms?: number): unknown => {
    webviewLog.push({ op: 'schedule', ms: typeof ms === 'number' ? ms : 0 })
    for (const payload of pagePayloads) emitWebview('page', payload)
    if (timeout) callback()
    return handle++
  }
  const fakeClearTimeout = (): void => {
    webviewLog.push({ op: 'clear' })
  }
  globalThis.setTimeout = fakeSetTimeout as unknown as typeof globalThis.setTimeout
  globalThis.clearTimeout = fakeClearTimeout as unknown as typeof globalThis.clearTimeout
  webviewTimerLog = () => {
    globalThis.setTimeout = timerOriginals.setTimeout
    globalThis.clearTimeout = timerOriginals.clearTimeout
  }
}

function restoreTimers(): void {
  if (webviewTimerLog) {
    webviewTimerLog()
    webviewTimerLog = null
  }
}

function invokeLogEntry(command: string, args: unknown): JsonObject {
  const a = asObject(args)
  switch (command) {
    case 'browser_open':
      return { op: 'open', url: text(a.url) }
    case 'browser_navigate':
      return { op: 'navigate', url: text(a.url) }
    case 'browser_back':
      return { op: 'back' }
    case 'browser_forward':
      return { op: 'forward' }
    case 'browser_reload':
      return { op: 'reload' }
    case 'browser_set_zoom':
      return { op: 'setZoom', percent: numberOrNull(a.percent) }
    case 'browser_set_device':
      return { op: 'setDevice', width: numberOrNull(a.width), height: numberOrNull(a.height) }
    case 'browser_close':
      return { op: 'close' }
    case 'browser_read_element':
      return {
        op: 'evaluate',
        request: { kind: 'readElement', selector: text(a.selector) },
      }
    case 'browser_read_outline':
      return { op: 'evaluate', request: { kind: 'readOutline' } }
    case 'browser_act':
      return {
        op: 'evaluate',
        request: {
          kind: 'act',
          input: {
            kind: text(a.kind),
            selector: text(a.selector),
            text: text(a.text),
            key: text(a.key),
            dx: numberOrNull(a.dx),
            dy: numberOrNull(a.dy),
          },
        },
      }
    case 'browser_mark_element':
      return {
        op: 'evaluate',
        request: { kind: 'markElement', selector: text(a.selector) },
      }
    case 'browser_capture_page':
      return { op: 'evaluate', request: { kind: 'capturePage' } }
    case 'browser_capture_element':
      return { op: 'evaluate', request: { kind: 'captureElement' } }
    case 'browser_page_text':
      return { op: 'evaluate', request: { kind: 'pageText' } }
    case 'browser_screenshot':
      return { op: 'screenshot', kind: text(a.kind) }
    default:
      return { op: 'unknown', command }
  }
}

function installWebview(script: JsonObject): void {
  webviewLog = []
  webviewReplies = list(script.replies)
  webviewListenReplies = asObject(script.listenReplies)
  webviewListenEvents = asObject(script.listenEvents)
  webviewNavigateEvents = list(script.navigateEvents)
  webviewHandlers = new Map()
  let replyIndex = 0
  const nextReply = (): FakeReply => {
    if (replyIndex < webviewReplies.length) {
      return replySpec(webviewReplies[replyIndex++])
    }
    return { ok: false, error: 'no scripted reply' }
  }
  globalThis.__pairdrawFakeInvoke = (command: string, args: unknown): Promise<unknown> => {
    webviewLog.push(invokeLogEntry(command, args))
    const reply = nextReply()
    if (command === 'browser_navigate') {
      for (const payload of webviewNavigateEvents) emitWebview('page', payload)
    }
    if (!reply.ok) return Promise.reject(new Error(reply.error ?? 'error'))
    return Promise.resolve(reply.value)
  }
  globalThis.__pairdrawFakeListen = (
    name: string,
    handler: (event: { payload: unknown }) => void
  ): Promise<() => void> => {
    const channel = channelName(name)
    webviewLog.push({ op: 'listen', channel })
    const spec = asObject(webviewListenReplies[channel])
    if (spec.ok === false) {
      return Promise.reject(new Error(text(spec.error, 'error')))
    }
    let set = webviewHandlers.get(channel)
    if (!set) {
      set = new Set()
      webviewHandlers.set(channel, set)
    }
    set.add(handler)
    for (const payload of list(webviewListenEvents[channel])) {
      handler({ payload })
    }
    return Promise.resolve(() => {
      webviewLog.push({ op: 'unlisten', channel })
      set?.delete(handler)
    })
  }
}

function installPaste(script: JsonObject, targetLog: unknown[] = webviewLog): void {
  const spec = asObject(script.paste)
  globalThis.__pairdrawFakePaste = (_editor: unknown, html: unknown): Promise<boolean> => {
    targetLog.push({ op: 'pasteWebClipboardHTML', html: text(html) })
    if (spec.ok === false) {
      return Promise.reject(new Error(text(spec.error, 'edit failed')))
    }
    return Promise.resolve(bool(spec.value, false))
  }
}

/// --- fake editor ----------------------------------------------------------------------------

interface FakeEditorSeed {
  pageId?: string
  nextId?: string
  nodes?: Array<{ id: string; pluginData?: unknown[]; fills?: unknown[] }>
}

function cloneJson<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

function makeEditor(seed: FakeEditorSeed, log: unknown[]) {
  const nodes = new Map<string, { id: string; pluginData: unknown[]; fills: unknown[] }>()
  for (const raw of seed.nodes ?? []) {
    const entry = asObject(raw)
    const id = text(entry.id)
    let pluginData: unknown[]
    if (entry.pluginData !== undefined) {
      pluginData = cloneJson(list(entry.pluginData))
    } else if (entry.record !== undefined) {
      pluginData = withBrowserNode(
        { pluginData: cloneJson(list(entry.extraPluginData)) } as never,
        entry.record as never
      ) as unknown as unknown[]
    } else {
      pluginData = []
    }
    nodes.set(id, {
      id,
      pluginData,
      fills: cloneJson(list(entry.fills)),
    })
  }
  const images = new Map<string, number[]>()
  const pageId = text(seed.pageId, 'page-1')
  let nextId = text(seed.nextId, 'created-1')
  const editor = {
    graph: {
      getNode(id: string) {
        log.push({ op: 'getNode', id })
        return nodes.get(id)
      },
      createNode(kind: string, parentId: string, props: JsonObject) {
        log.push({
          op: 'createNode',
          kind,
          parentId,
          props: cloneJson(props),
        })
        const id = nextId
        const node = {
          ...cloneJson(props),
          id,
          pluginData: cloneJson(list(props.pluginData)),
          fills: cloneJson(list(props.fills)),
        }
        nodes.set(id, node as { id: string; pluginData: unknown[]; fills: unknown[] })
        return node
      },
      updateNode(id: string, patch: JsonObject) {
        log.push({ op: 'updateNode', id, patch: cloneJson(patch) })
        const node = nodes.get(id)
        if (!node) return
        if ('width' in patch) (node as JsonObject).width = cloneJson(patch.width)
        if ('height' in patch) (node as JsonObject).height = cloneJson(patch.height)
        if ('fills' in patch) node.fills = cloneJson(list(patch.fills))
        if ('pluginData' in patch) node.pluginData = cloneJson(list(patch.pluginData))
      },
      images: {
        set(hash: string, bytes: Uint8Array) {
          const copy = Array.from(bytes)
          log.push({ op: 'storeImage', hash, bytes: copy })
          images.set(hash, copy)
        },
      },
    },
    state: {
      get currentPageId() {
        log.push({ op: 'currentPageId' })
        return pageId
      },
    },
    recordEdit(options: { label?: string }, run: () => unknown) {
      log.push({ op: 'recordEdit', label: text(options.label) })
      return run()
    },
    select(ids: string[]) {
      log.push({ op: 'select', ids: list(ids).map((id) => text(id)) })
    },
    updateNodeWithUndo(id: string, changes: JsonObject, label?: string) {
      log.push({
        op: 'updateNodeWithUndo',
        id,
        changes: cloneJson(changes),
        label: text(label, 'Update'),
      })
      const node = nodes.get(id)
      if (!node) return
      if ('pluginData' in changes) node.pluginData = cloneJson(list(changes.pluginData))
      if ('fills' in changes) node.fills = cloneJson(list(changes.fills))
      if ('width' in changes) (node as JsonObject).width = cloneJson(changes.width)
      if ('height' in changes) (node as JsonObject).height = cloneJson(changes.height)
    },
  }
  const snapshot = () =>
    [...nodes.values()].map((node) => ({
      id: node.id,
      pluginData: cloneJson(node.pluginData),
      fills: cloneJson(node.fills),
    }))
  return { editor, snapshot, images }
}

function makeCanvas(log: unknown[], script: JsonObject) {
  const placeError = text(script.placeError)
  return {
    async placeImageFiles(files: File[], x: number, y: number): Promise<void> {
      const entries = []
      for (const file of files) {
        entries.push({
          name: file.name,
          type: file.type,
          bytes: Array.from(new Uint8Array(await file.arrayBuffer())),
        })
      }
      log.push({ op: 'placeImageFiles', files: entries, x, y })
      if (placeError !== '') throw new Error(placeError)
    },
    placeStyledDocument() {
      return Promise.resolve([])
    },
  }
}

function sessionFrom(script: unknown): BrowserNodeSession {
  const s = asObject(script)
  return {
    desktop: bool(s.desktop, false),
    open: bool(s.open, false),
    url: typeof s.url === 'string' ? s.url : null,
    preset: text(s.preset, 'desktop'),
  }
}

function outcomeJson(outcome: BrowserNodeOutcome): JsonObject {
  return outcome.ok ? { ok: true, id: outcome.id } : { ok: false, error: outcome.error }
}

/// --- actions --------------------------------------------------------------------------------

function fakeNodeActions(script: JsonObject, log: unknown[]) {
  const spec = asObject(script.actions)
  const shot = asObject(spec.screenshot)
  const afterShot = spec.afterShot
  let seen = typeof spec.capturedAddress === 'string' ? spec.capturedAddress : null
  return {
    screenshot(): Promise<Uint8Array> {
      log.push({ op: 'screenshot' })
      if (typeof afterShot === 'string') seen = afterShot
      if (shot.ok === false) {
        return Promise.reject(new Error(text(shot.error, 'error')))
      }
      if (typeof shot.pngBase64 === 'string') {
        return Promise.resolve(bytesFromBase64(shot.pngBase64))
      }
      return Promise.resolve(bytesFromList(shot.png))
    },
    capturedAddress(): string | null {
      log.push({ op: 'capturedAddress', value: seen })
      return seen
    },
  }
}

function fakeRefreshActions(script: JsonObject, log: unknown[]) {
  const spec = asObject(script.actions)
  const base = fakeNodeActions(script, log)
  const nav = asObject(spec.navigate)
  const waitSpecValue = spec.wait
  const waitSpec = asObject(waitSpecValue)
  const armedSpec = asObject(waitSpec.armed)
  const doneSpec = asObject(waitSpec.done)
  const forbid = waitSpecValue === 'forbid' || waitSpecValue === undefined
  const wait = {
    armed: armedSpec.ok === false
      ? Promise.reject(new Error(text(armedSpec.error, 'error')))
      : Promise.resolve(undefined),
    begin() {
      log.push({ op: 'begin' })
    },
    done: doneSpec.ok === false
      ? Promise.reject(new Error(text(doneSpec.error, 'error')))
      : Promise.resolve(text(doneSpec.url)),
    cancel() {
      log.push({ op: 'cancel' })
    },
  }
  // Unhandled rejections from these promises before they are awaited must not kill the process.
  wait.armed.catch(() => undefined)
  wait.done.catch(() => undefined)
  const actions: BrowserNodeRefreshActions = {
    screenshot: base.screenshot,
    capturedAddress: base.capturedAddress,
    navigate(url: string): Promise<void> {
      log.push({ op: 'navigate', url })
      if (nav.ok === false) return Promise.reject(new Error(text(nav.error, 'error')))
      return Promise.resolve()
    },
    waitForLoad() {
      log.push({ op: 'waitForLoad' })
      if (forbid) throw new Error('refresh waited for a load without moving the page')
      return wait
    },
  }
  return actions
}

function fakeToolActions(script: JsonObject, log: unknown[]): BrowserToolActions {
  const spec = asObject(script.actions)
  const reply = (name: string): FakeReply => replySpec(spec[name])
  return {
    async navigate(url: string): Promise<void> {
      log.push({ op: 'navigate', url: typeof url === 'string' ? url : null })
      const r = reply('navigate')
      if (!r.ok) throw new Error(r.error ?? 'navigate')
    },
    async screenshot(kind: string): Promise<Uint8Array> {
      log.push({ op: 'screenshot', kind: typeof kind === 'string' ? kind : null })
      const r = reply('screenshot')
      if (!r.ok) throw new Error(r.error ?? 'screenshot')
      const value = asObject(r.value)
      if (typeof value.pngBase64 === 'string') return bytesFromBase64(value.pngBase64)
      return bytesFromList(value.png)
    },
    async captureElement(): Promise<string> {
      log.push({ op: 'captureElement' })
      const r = reply('captureElement')
      if (!r.ok) throw new Error(r.error ?? 'capture')
      return text(r.value)
    },
    async readElement(selector: string): Promise<string> {
      log.push({
        op: 'readElement',
        selector: typeof selector === 'string' ? selector : null,
      })
      const r = reply('readElement')
      if (!r.ok) throw new Error(r.error ?? 'read')
      return text(r.value)
    },
    async readOutline(): Promise<string> {
      log.push({ op: 'readOutline' })
      const r = reply('readOutline')
      if (!r.ok) throw new Error(r.error ?? 'outline')
      return text(r.value)
    },
  }
}

function actInputFromJson(value: unknown): BrowserActInput {
  const o = asObject(value)
  return {
    kind: text(o.kind) as BrowserActInput['kind'],
    selector: text(o.selector),
    text: text(o.text),
    key: text(o.key),
    dx: num(o.dx),
    dy: num(o.dy),
  }
}

function plain(value: unknown): unknown {
  if (value instanceof Uint8Array) return Array.from(value)
  if (Array.isArray(value)) return value.map(plain)
  if (value && typeof value === 'object') {
    const out: JsonObject = {}
    for (const [key, entry] of Object.entries(value as JsonObject)) {
      if (entry === undefined) continue
      out[key] = plain(entry)
    }
    return out
  }
  return value
}

function taggedFunction(id: number, result?: unknown): ((...args: unknown[]) => unknown) & {
  __id: number
} {
  const fn = (..._args: unknown[]) => result
  ;(fn as { __id?: number }).__id = id
  return fn as ((...args: unknown[]) => unknown) & { __id: number }
}

function collaborators(joinRoom: unknown) {
  const collab = {
    disconnect: taggedFunction(101),
    updateCursor: taggedFunction(102),
    updateSelection: taggedFunction(103),
    setLocalName: taggedFunction(104),
    remotePeers: { value: [] as unknown[] },
    shareCurrentDoc: () => undefined,
    state: { value: { status: 'idle' } },
  }
  return { collab, joinRoom }
}

function invokeWindowCall(name: string, script: JsonObject): Promise<unknown> {
  switch (name) {
    case 'open':
      return openBrowserWindow(text(script.url))
    case 'navigate':
      return navigateBrowserWindow(text(script.url))
    case 'back':
      return goBack()
    case 'forward':
      return goForward()
    case 'reload':
      return reloadBrowserWindow()
    case 'zoom':
      return zoomBrowserWindow(num(script.percent))
    case 'size':
      return sizeBrowserWindow(num(script.width), num(script.height))
    case 'close':
      return closeBrowserWindow()
    case 'capturePage':
      return captureBrowserPage()
    case 'captureElement':
      return captureBrowserElement()
    case 'screenshot':
      return screenshotBrowser(text(script.kind) as 'visible' | 'full' | 'element')
    case 'readElement':
      return readBrowserElement(text(script.selector))
    case 'readOutline':
      return readBrowserOutline()
    case 'markElement':
      return markBrowserElement(text(script.selector))
    case 'act':
      return actInBrowser(actInputFromJson(script.input))
    case 'readPageText':
      return readBrowserPageText()
    default:
      return Promise.reject(new Error(`unknown window call ${name}`))
  }
}

async function runScript(script: JsonObject): Promise<unknown> {
  const op = text(script.op)
  switch (op) {
    case 'urlPolicy': {
      const input = text(script.input)
      return browserURLPolicy(input)
    }
    case 'displayURL':
      return browserDisplayURL(text(script.url))
    case 'state':
      return runStateSteps(script.steps)
    case 'pageTextPayload':
      return pageTextPayload(script.value === undefined ? null : script.value)
    case 'acceptElementReading':
      return capture(() => acceptElementReading(text(script.raw)))
    case 'acceptPageOutline':
      return capture(() => acceptPageOutline(text(script.raw)))
    case 'acceptActResult':
      return capture(() => acceptActResult(text(script.raw)))
    case 'actError':
      return actError(text(script.code) as 'missing' | 'not_editable')
    case 'prepareBrowserAct':
      return prepareBrowserAct(actInputFromJson(script.input))
    case 'browserHost': {
      const url = typeof script.url === 'string' ? script.url : null
      return browserHost(url)
    }
    case 'placeScreenshot': {
      const log: unknown[] = []
      const canvas = makeCanvas(log, script)
      const png = bytesFromList(script.png)
      const outcome = await captureAsync(() =>
        placeBrowserScreenshot(canvas as never, png, text(script.name))
      )
      return { outcome, log }
    }
    case 'importCapture': {
      const log: unknown[] = []
      const canvas = makeCanvas(log, script)
      installPaste(script, log)
      const outcome = await captureAsync(() =>
        importBrowserCapture(canvas as never, text(script.html))
      )
      return { outcome, log }
    }
    case 'isToolCommand':
      return isBrowserToolCommand(text(script.command))
    case 'toolCall':
      return plain(
        browserToolCall(
          text(script.command),
          script.args === undefined ? null : script.args,
          bool(script.desktop),
          bool(script.open)
        )
      )
    case 'runTool': {
      const log: unknown[] = []
      const raw = asObject(script.call)
      const call = {
        command: text(raw.command),
        url: optText(raw.url),
        selector: optText(raw.selector),
        kind: optText(raw.kind),
      }
      const canvas = makeCanvas(log, script)
      installPaste(script, log)
      const actions = fakeToolActions(script, log)
      const outcome = await captureAsync(() =>
        runBrowserTool(canvas as never, call as never, actions)
      )
      return { outcome, log }
    }
    case 'markHover': {
      const log: unknown[] = []
      const errors = asObject(script.actionError)
      const actions = {
        async show(selector: string): Promise<void> {
          log.push({ op: 'show', selector })
          if (typeof errors.show === 'string') throw new Error(errors.show)
        },
        async clear(): Promise<void> {
          log.push({ op: 'clear' })
          if (typeof errors.clear === 'string') throw new Error(errors.clear)
        },
      }
      const rawMark = script.mark
      const mark =
        typeof rawMark === 'object' && rawMark !== null
          ? { url: text(asObject(rawMark).url), selector: text(asObject(rawMark).selector) }
          : null
      const pageObj = asObject(script.page)
      const page = {
        open: bool(pageObj.open),
        url: typeof pageObj.url === 'string' ? pageObj.url : null,
      }
      const outcome = await captureAsync(() =>
        applyElementMarkHover(mark, bool(script.on), page, actions)
      )
      return { outcome, log }
    }
    case 'hoverMark': {
      installWebview(script)
      resetState(script.state)
      const rawMark = script.mark
      const mark =
        typeof rawMark === 'object' && rawMark !== null
          ? { url: text(asObject(rawMark).url), selector: text(asObject(rawMark).selector) }
          : null
      const outcome = await captureAsync(() => hoverElementMark(mark, bool(script.on)))
      return { outcome, log: webviewLog, state: stateJson() }
    }
    case 'toolbarAddress':
      return browserAddressRequest(text(script.input), bool(script.desktop))
    case 'toolbarZoom':
      return browserZoomRequest(num(script.percent), bool(script.desktop))
    case 'toolbarDevice':
      return plain(browserDeviceRequest(text(script.id), bool(script.desktop)))
    case 'captureFailure':
      return browserCaptureFailure(new Error(text(script.detail)))
    case 'windowCall': {
      installWebview(script)
      installPaste(script)
      resetState(script.state)
      const outcome = await captureAsync(() =>
        invokeWindowCall(text(script.name), script)
      )
      return { outcome, log: webviewLog, state: stateJson() }
    }
    case 'listenPage': {
      installWebview(script)
      resetState(script.state)
      const received: unknown[] = []
      let stop: (() => void) | null = null
      const outcome = await captureAsync(async () => {
        stop = await listenForBrowserPage((payload) => {
          received.push({ received: payload })
        })
      })
      for (const payload of list(script.payloads)) {
        emitWebview('page', payload)
      }
      if (stop) {
        const stopper: () => void = stop
        stopper()
      }
      for (const payload of list(script.afterStop)) {
        emitWebview('page', payload)
      }
      return { outcome, received, log: webviewLog, state: stateJson() }
    }
    case 'watchWindow': {
      installWebview(script)
      resetState(script.state)
      let stop: (() => void) | null = null
      const outcome = await captureAsync(async () => {
        stop = await watchBrowserWindow()
      })
      for (const rawEvent of list(script.events)) {
        const event = asObject(rawEvent)
        const channel = text(event.channel, 'page')
        if (channel === 'closed') emitWebview('closed', null)
        else emitWebview('page', event.payload === undefined ? null : event.payload)
      }
      if (stop) {
        const stopper: () => void = stop
        stopper()
      }
      for (const rawEvent of list(script.afterStop)) {
        const event = asObject(rawEvent)
        const channel = text(event.channel, 'page')
        if (channel === 'closed') emitWebview('closed', null)
        else emitWebview('page', event.payload === undefined ? null : event.payload)
      }
      return { outcome, log: webviewLog, state: stateJson() }
    }
    case 'createFromPage': {
      const log: unknown[] = []
      const editorSeed = asObject(script.editor)
      const made = makeEditor(editorSeed as FakeEditorSeed, log)
      const actions = fakeNodeActions(script, log)
      const session = sessionFrom(script.session)
      const outcome = await createBrowserNodeFromPage(
        made.editor as never,
        session,
        actions as BrowserNodeActions,
        text(script.refreshedAt)
      )
      return { outcome: outcomeJson(outcome), log, nodes: made.snapshot() }
    }
    case 'refreshFromPage': {
      const log: unknown[] = []
      const editorSeed = asObject(script.editor)
      const made = makeEditor(editorSeed as FakeEditorSeed, log)
      const actions = fakeRefreshActions(script, log)
      const session = sessionFrom(script.session)
      const outcome = await refreshBrowserNodeFromPage(
        made.editor as never,
        text(script.nodeId),
        session,
        actions,
        text(script.refreshedAt)
      )
      return { outcome: outcomeJson(outcome), log, nodes: made.snapshot() }
    }
    case 'nodeFailureEnglish':
      return browserNodeFailureEnglish
    case 'nodeFailureHeading': {
      const copy = { ...browserNodeFailureEnglish } as unknown as JsonObject
      for (const [key, value] of Object.entries(asObject(script.overrides))) {
        if (typeof value === 'string' && key in copy) copy[key] = value
      }
      return browserNodeFailureHeading(
        text(script.code),
        copy as unknown as BrowserNodeFailureCopy
      )
    }
    case 'nodePicture': {
      const png =
        typeof script.pngBase64 === 'string'
          ? bytesFromBase64(script.pngBase64)
          : bytesFromList(script.png)
      const out = browserNodePicture(
        png,
        text(script.url),
        text(script.preset),
        text(script.refreshedAt)
      )
      return out.ok ? { ok: true, record: plain(out.record) } : { ok: false, error: out.error }
    }
    case 'nodeAddress': {
      const out = browserNodeAddress(text(script.input))
      return out.ok ? { ok: true, url: out.url } : { ok: false, error: out.error }
    }
    case 'nodeGate': {
      const session: BrowserNodeSession = {
        desktop: bool(asObject(script.session).desktop),
        open: bool(asObject(script.session).open),
        url: null,
        preset: 'desktop',
      }
      return browserNodeGate(session)
    }
    case 'nodePreset':
      return browserNodePreset(text(script.preset))
    case 'nodeActionError':
      return browserNodeActionError(new Error(text(script.message)))
    case 'session': {
      resetState(script.state)
      return plain(browserNodeSession())
    }
    case 'saveAddress': {
      const log: unknown[] = []
      const editorSeed = asObject(script.editor)
      const made = makeEditor(editorSeed as FakeEditorSeed, log)
      const outcome = saveBrowserNodeAddress(
        made.editor as never,
        text(script.nodeId),
        text(script.draft)
      )
      return { outcome: plain(outcome), log, nodes: made.snapshot() }
    }
    case 'savePreset': {
      const log: unknown[] = []
      resetState(script.state)
      const editorSeed = asObject(script.editor)
      const made = makeEditor(editorSeed as FakeEditorSeed, log)
      const resizeSpec = asObject(script.resize)
      const resize = (width: number, height: number): Promise<void> => {
        log.push({ op: 'resize', width, height })
        if (resizeSpec.ok === false) {
          return Promise.reject(new Error(text(resizeSpec.error, 'resize failed')))
        }
        return Promise.resolve()
      }
      const outcome = saveBrowserNodePreset(
        made.editor as never,
        text(script.nodeId),
        text(script.preset),
        resize
      )
      return { outcome: plain(outcome), log, nodes: made.snapshot(), state: stateJson() }
    }
    case 'openNodePage': {
      installWebview(script)
      resetState(script.state)
      const outcome = await openBrowserNodePage(text(script.url))
      return { outcome: plain(outcome), log: webviewLog, state: stateJson() }
    }
    case 'createNodeCommand': {
      installWebview(script)
      resetState(script.state)
      const log: unknown[] = []
      const made = makeEditor(asObject(script.editor) as FakeEditorSeed, log)
      const fixed =
        typeof script.nowMs === 'number' && Number.isFinite(script.nowMs) ? script.nowMs : 0
      const outcome = await withFixedDate(fixed, () =>
        createBrowserNode(made.editor as never)
      )
      return {
        outcome: outcomeJson(outcome),
        log: [...webviewLog, ...log],
        nodes: made.snapshot(),
        state: stateJson(),
      }
    }
    case 'refreshNodeCommand': {
      installWebview(script)
      resetState(script.state)
      installTimersFromScript(script.timer)
      const log: unknown[] = []
      const made = makeEditor(asObject(script.editor) as FakeEditorSeed, log)
      const fixed =
        typeof script.nowMs === 'number' && Number.isFinite(script.nowMs) ? script.nowMs : 0
      try {
        const outcome = await withFixedDate(fixed, () =>
          refreshBrowserNode(made.editor as never, text(script.nodeId))
        )
        return {
          outcome: outcomeJson(outcome),
          log: [...webviewLog, ...log],
          nodes: made.snapshot(),
          state: stateJson(),
        }
      } finally {
        restoreTimers()
      }
    }
    case 'waitForBrowserPage': {
      const deadlineMs = num(script.deadlineMs)
      const listenSpec = asObject(script.listen)
      const listenMode = text(listenSpec.mode, 'ok')
      const listenError = text(listenSpec.error, 'listen failed')
      let handler: (payload: unknown) => void = () => undefined
      let unsubscribeCalled = false
      const log: unknown[] = []
      const cleanupLog: unknown[] = []
      const stopListen = (): void => {
        unsubscribeCalled = true
        log.push({ op: 'unsubscribe' })
      }
      const scheduleMode = text(script.schedule, 'manual')
      let timerCallback: (() => void) | null = null
      let cleared = false
      const schedule = (onTime: () => void, ms: number): (() => void) => {
        log.push({ op: 'schedule', ms })
        if (scheduleMode === 'sync') {
          onTime()
          return () => {
            cleared = true
            log.push({ op: 'clear' })
          }
        }
        timerCallback = onTime
        return () => {
          cleared = true
          log.push({ op: 'clear' })
        }
      }
      let resolveListen: ((stop: () => void) => void) | null = null
      let rejectListen: ((error: Error) => void) | null = null
      const listen = (onPayload: (payload: unknown) => void): unknown => {
        handler = onPayload
        if (listenMode === 'throw') throw new Error(listenError)
        if (listenMode === 'reject') return Promise.reject(new Error(listenError))
        if (listenMode === 'deferred') {
          return new Promise((resolve, reject) => {
            resolveListen = resolve
            rejectListen = reject
            void cleanupLog
          })
        }
        return stopListen
      }
      const wait = waitForBrowserPage({
        listen: listen as never,
        deadlineMs,
        schedule,
      })
      const results: unknown[] = []
      const outcomes: { armed: string; done: string; doneValue?: string; error?: string } = {
        armed: 'pending',
        done: 'pending',
      }
      void wait.armed.then(
        () => {
          outcomes.armed = 'resolved'
          return undefined
        },
        (error: unknown) => {
          outcomes.armed = 'rejected'
          outcomes.error = errorMessage(error)
          return undefined
        }
      )
      void wait.done.then(
        (value: string) => {
          outcomes.done = 'resolved'
          outcomes.doneValue = value
          return undefined
        },
        (error: unknown) => {
          outcomes.done = 'rejected'
          if (outcomes.error === undefined) outcomes.error = errorMessage(error)
          return undefined
        }
      )
      await Promise.resolve()
      await Promise.resolve()
      for (const raw of list(script.steps)) {
        const step = asObject(raw)
        const kind = text(step.op)
        switch (kind) {
          case 'arm':
            results.push({
              armed: outcomes.armed,
              error: outcomes.armed === 'rejected' ? outcomes.error ?? null : null,
            })
            break
          case 'payload':
            handler(step.payload === undefined ? null : step.payload)
            await Promise.resolve()
            break
          case 'begin':
            wait.begin()
            await Promise.resolve()
            results.push(null)
            break
          case 'done':
            results.push({
              done: outcomes.done,
              value: outcomes.done === 'resolved' ? outcomes.doneValue ?? null : null,
              error: outcomes.done === 'rejected' ? outcomes.error ?? null : null,
            })
            break
          case 'cancel':
            wait.cancel()
            await Promise.resolve()
            results.push(null)
            break
          case 'timeout':
            if (timerCallback) timerCallback()
            await Promise.resolve()
            results.push(null)
            break
          case 'resolveListen':
            if (resolveListen) resolveListen(stopListen)
            await Promise.resolve()
            await Promise.resolve()
            results.push(null)
            break
          case 'rejectListen':
            if (rejectListen) rejectListen(new Error(text(step.error, 'listen failed')))
            await Promise.resolve()
            await Promise.resolve()
            results.push(null)
            break
          case 'state':
            results.push({
              unsubscribed: unsubscribeCalled,
              cleared,
              armed: outcomes.armed,
              done: outcomes.done,
            })
            break
          default:
            results.push({ error: `unknown op ${kind}` })
        }
      }
      return { results, outcomes, log }
    }
    case 'refreshedTime':
      return browserNodeRefreshedTime(text(script.iso))
    case 'bridgeHooks': {
      const hooks: { navigation?: unknown } = {}
      const installed: unknown[] = []
      const disposers: Array<() => void> = []
      const results: unknown[] = []
      for (const raw of list(script.steps)) {
        const step = asObject(raw)
        const kind = text(step.op)
        if (kind === 'install') {
          disposers.push(installNavigationHooks(hooks as never, num(step.id)))
          installed.push(hooks.navigation)
          results.push(null)
        } else if (kind === 'dispose') {
          const index = num(step.index)
          if (Number.isInteger(index) && index >= 0 && index < disposers.length) {
            disposers[index]?.()
          }
          results.push(null)
        } else if (kind === 'current') {
          const value = hooks.navigation
          if (value === undefined) {
            results.push(null)
          } else {
            const at = installed.findIndex((entry) => entry === value)
            results.push(at === -1 ? null : at)
          }
        } else {
          results.push({ error: `unknown op ${kind}` })
        }
      }
      return results
    }
    case 'bridgeWindow': {
      delete (window as unknown as { pairdraw?: unknown }).pairdraw
      const disposers: Array<() => void> = []
      const results: unknown[] = []
      for (const raw of list(script.steps)) {
        const step = asObject(raw)
        const kind = text(step.op)
        const api = (window as unknown as { pairdraw?: JsonObject }).pairdraw
        switch (kind) {
          case 'setOpenFile':
            setPairdrawOpenFileHandler(taggedFunction(Number(step.id), undefined) as never)
            results.push({
              openFile:
                ((window as unknown as { pairdraw?: { openFile?: { __id?: number } } }).pairdraw
                  ?.openFile?.__id) ?? null,
            })
            break
          case 'setChat':
            exposeChatTransportOverride(taggedFunction(Number(step.id)) as never)
            results.push({
              chat:
                ((window as unknown as { pairdraw?: { setChatTransport?: { __id?: number } } })
                  .pairdraw?.setChatTransport?.__id) ?? null,
            })
            break
          case 'getStore': {
            results.push(
              capture(() => {
                const getter = (window as unknown as { pairdraw?: { getStore?: () => { id?: number } } })
                  .pairdraw?.getStore
                if (!getter) return null
                const store = getter()
                return store && typeof store === 'object' && typeof store.id === 'number'
                  ? store.id
                  : null
              })
            )
            break
          }
          case 'setStore': {
            const store = { id: Number(step.id) }
            const dispose = setPairdrawStore(store as never)
            disposers.push(dispose)
            results.push({ disposer: typeof dispose })
            break
          }
          case 'disposeStore': {
            const index = num(step.index)
            if (Number.isInteger(index) && index >= 0 && index < disposers.length) {
              disposers[index]?.()
            }
            results.push(null)
            break
          }
          case 'setCollab': {
            const collabId = Number(step.collabId)
            const joinId = Number(step.joinId)
            const { collab } = collaborators(taggedFunction(joinId, true))
            const join = taggedFunction(joinId, true)
            ;(collab.disconnect as { __id?: number }).__id = collabId
            ;(collab.updateCursor as { __id?: number }).__id = collabId
            ;(collab.updateSelection as { __id?: number }).__id = collabId
            ;(collab.setLocalName as { __id?: number }).__id = collabId
            exposeCollaborationActions(collab as never, join as never)
            const hook = (
              window as unknown as {
                pairdraw?: {
                  test?: {
                    collab?: {
                      connect?: { __id?: number }
                      disconnect?: { __id?: number }
                      updateCursor?: { __id?: number }
                      updateSelection?: { __id?: number }
                      setLocalName?: { __id?: number }
                      peerCount?: () => number
                      peerSelections?: () => unknown[]
                      status?: () => string | null
                    }
                  }
                }
              }
            ).pairdraw?.test?.collab
            results.push(
              hook
                ? {
                    has: true,
                    connect: hook.connect?.__id ?? null,
                    disconnect: hook.disconnect?.__id ?? null,
                    updateCursor: hook.updateCursor?.__id ?? null,
                    updateSelection: hook.updateSelection?.__id ?? null,
                    setLocalName: hook.setLocalName?.__id ?? null,
                    peerCount: hook.peerCount ? hook.peerCount() : null,
                    peerSelections: hook.peerSelections ? hook.peerSelections() : null,
                    status: hook.status ? hook.status() : null,
                  }
                : { has: false }
            )
            break
          }
          case 'setAutomation': {
            exposeAutomationRequests(taggedFunction(Number(step.id)) as never)
            results.push({
              has:
                typeof (
                  window as unknown as { pairdraw?: { test?: { automation?: unknown } } }
                ).pairdraw?.test?.automation === 'function',
            })
            break
          }
          case 'setShader': {
            const dispose = exposeShaderPlayback({ __id: Number(step.id) } as never)
            disposers.push(dispose)
            results.push({
              has:
                typeof (
                  window as unknown as { pairdraw?: { test?: { shaderPlayback?: unknown } } }
                ).pairdraw?.test?.shaderPlayback === 'function',
            })
            break
          }
          case 'hasShader': {
            results.push({
              has:
                typeof (
                  window as unknown as { pairdraw?: { test?: { shaderPlayback?: unknown } } }
                ).pairdraw?.test?.shaderPlayback === 'function',
            })
            break
          }
          default:
            results.push({ error: `unknown op ${kind}` })
            break
        }
        void api
      }
      return results
    }
    default:
      return { error: 'unknown op' }
  }
}

export async function runAppBrowserScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return SCRIPT_ERROR
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return SCRIPT_ERROR
  }
  try {
    const result = await runScript(parsed as JsonObject)
    const out = JSON.stringify(plain(result))
    return out === undefined ? 'null' : out
  } catch (error) {
    return JSON.stringify({ error: errorMessage(error) })
  }
}
