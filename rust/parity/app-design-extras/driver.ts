/**
 * Parity driver for the app logic of design check and design tokens (lane U3L, milestone 4).
 *
 * One async entry `runAppDesignExtrasScript(script)` takes a JSON script and returns a JSON
 * result. Each op calls the TS function at `003ed1ce49`; `rust/app-design-extras-rs/src/port.rs`
 * executes the same script on `rust/shared/app-design-extras`. Platform modules (toasts, pickers,
 * file IO, watcher, clipboard, tabs, IndexedDB, the fig page-pending check) are stubbed through
 * `design-loader.mjs` and recorded in `globalThis.__designTest.log`.
 */
import { unzipSync, zipSync, strFromU8, strToU8 } from 'fflate'
import { nextTick, reactive } from 'vue'

import { designCheckMessages } from '../../../packages/vue/src/i18n/messages/design-check.ts'
import { panelMessages } from '../../../packages/vue/src/i18n/messages/panels.ts'
import { readTokenSources, tokenSourcesPluginData } from '../../../packages/scene-graph/src/token-sources/index.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { NodeType } from '../../../packages/scene-graph/src/types.ts'
import { patchTokenStylesheet, syncTokenStylesheet } from '../../../packages/core/src/io/formats/design-tokens/css/sync.ts'
import { importTokensIntoGraph } from '../../../packages/core/src/io/formats/design-tokens/apply.ts'
import { createEditor } from '../../../packages/core/src/editor/create.ts'
import { appPreferences } from '../../../src/app/settings/preferences/store.ts'
import {
  issueAction,
  issueAllowance,
  issueDetail,
  issueSwatch,
  ruleHelp,
  ruleTitle
} from '../../../src/app/editor/design-check/format.ts'
import {
  DESIGN_ISSUE_SEVERITIES,
  countIssues,
  groupIssuesByRule,
  highlightForIssue,
  issuesWithin,
  toDesignIssues
} from '../../../src/app/editor/design-check/issues.ts'
import { createPageChecks, pageOf } from '../../../src/app/editor/design-check/pages.ts'
import { createDesignCheck } from '../../../src/app/editor/design-check/session.ts'
import {
  CONDITION_KINDS,
  changeConditionKind,
  isAutomaticCondition,
  modeConditionCSS,
  parseModeCondition
} from '../../../src/app/editor/tokens/conditions.ts'
import { createTokenCopy, issueSubject } from '../../../src/app/editor/tokens/copy.ts'
import { cssExpressionPreview } from '../../../src/app/editor/tokens/css-expression.ts'
import {
  isWritableLink,
  restoreTokenCSSLink,
  setTokenCSSLink,
  tokenCSSDrift,
  tokenCSSLink,
  tokenDriftKey,
  unlinkTokenCSS,
  watchTokenCSS,
  applyTokenCSSReview,
  recordTokenCSSLink,
  resyncTokenCSS,
  pushTokenCSS
} from '../../../src/app/editor/tokens/css-sync.ts'
import {
  DESIGN_TOKEN_FILE_ACCEPT,
  exportDesignTokenArchive,
  isDesignTokenFileName,
  readDesignTokenFiles
} from '../../../src/app/editor/tokens/design-tokens.ts'
import {
  importTokenFiles,
  openVariablesDialog,
  pendingTokenImport
} from '../../../src/app/editor/tokens/dialog.ts'
import { featureLabel } from '../../../src/app/editor/tokens/feature-label.ts'
import { followLinkedTokenCSS, markTokenCSSLinked } from '../../../src/app/editor/tokens/follow.ts'
import {
  forgetTokenSourceLocation,
  readTokenSourceLocation,
  tokenSourceLocationKey,
  writeTokenSourceLocation
} from '../../../src/app/editor/tokens/locations.ts'
import * as model from '../../../src/app/editor/tokens/model.ts'
import { SCOPES_BY_TYPE } from '../../../src/app/editor/tokens/scopes.ts'
import { parseTokenEditorText, tokenEditorText } from '../../../src/app/editor/tokens/value-editor.ts'

type JsonObject = Record<string, unknown>

interface TestState {
  log: {
    toasts: { kind: string; message: string }[]
    copies: string[]
    copied: { label: string; text: string }[]
    saves: { bytes: number[]; fileName: string; format: string; ext: string; mime: string; downloadName: string | null }[]
    downloads: { bytes: number[]; name: string; mime: string }[]
    watcherStart: number
    watcherStop: number
    watchers: unknown[]
  }
  config: Record<string, unknown>
}

const testState = () => (globalThis as unknown as { __designTest: TestState }).__designTest

function resetStubs(config: Record<string, unknown> = {}) {
  ;(globalThis as unknown as { __designTest: TestState }).__designTest = {
    log: {
      toasts: [],
      copies: [],
      copied: [],
      saves: [],
      downloads: [],
      watcherStart: 0,
      watcherStop: 0,
      watchers: []
    },
    config
  }
}

const text = (value: unknown, fallback = ''): string => (typeof value === 'string' ? value : fallback)
const bool = (value: unknown, fallback = false): boolean =>
  typeof value === 'boolean' ? value : fallback
const num = (value: unknown, fallback = 0): number => (typeof value === 'number' ? value : fallback)
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : [])
const record = (value: unknown): JsonObject =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as JsonObject) : {}

const messages = () => designCheckMessages.get()
const panels = () => panelMessages.get()

// --- graph fixtures --------------------------------------------------------------------------

const NODE_TYPES: Record<string, true> = {
  BOOLEAN_OPERATION: true,
  CANVAS: true,
  COMPONENT: true,
  COMPONENT_SET: true,
  CONNECTOR: true,
  ELLIPSE: true,
  FRAME: true,
  GROUP: true,
  INSTANCE: true,
  LINE: true,
  POLYGON: true,
  RECTANGLE: true,
  ROUNDED_RECTANGLE: true,
  SCRIPT: true,
  SECTION: true,
  SHAPE_WITH_TEXT: true,
  SLICE: true,
  STAR: true,
  STICKY: true,
  TEXT: true,
  VECTOR: true
}

function buildGraph(spec: JsonObject): SceneGraph {
  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  for (const pageName of list(spec.pages)) graph.addPage(text(pageName))
  const pages = graph.getPages()
  const nodes = list(spec.nodes).map(record)
  const accepted: { id: string; node: JsonObject; parent: string | null }[] = []
  const ids = new Set<string>()
  for (const node of nodes) {
    if (typeof node.id !== 'string' || node.id === '' || ids.has(node.id)) continue
    const parent = resolveParent(node.parent, pages, ids)
    if (parent === undefined) continue
    const rawType = text(node.type, 'FRAME')
    const type = Object.hasOwn(NODE_TYPES, rawType) ? rawType : 'FRAME'
    graph.createNodeWithId(node.id, type as NodeType, parent, {})
    ids.add(node.id)
    accepted.push({ id: node.id, node, parent })
  }
  for (const { id, node } of accepted) {
    const fields: Record<string, unknown> = {}
    if (typeof node.name === 'string') fields.name = node.name
    if (typeof node.visible === 'boolean') fields.visible = node.visible
    if (typeof node.fontSize === 'number') fields.fontSize = node.fontSize
    if (typeof node.width === 'number') fields.width = node.width
    if (typeof node.height === 'number') fields.height = node.height
    if (Object.keys(fields).length > 0) graph.updateNode(id, fields as never)
  }
  for (const collection of list(spec.collections)) graph.addCollection(record(collection) as never)
  for (const variable of list(spec.variables)) graph.addVariable(record(variable) as never)
  if (Array.isArray(spec.tokenSources)) {
    graph.updateNode(graph.rootId, {
      pluginData: tokenSourcesPluginData(graph, list(spec.tokenSources) as never)
    } as never)
  }
  return graph
}

function resolveParent(
  parent: unknown,
  pages: ReturnType<SceneGraph['getPages']>,
  ids: Set<string>
): string | null | undefined {
  if (parent === null || parent === undefined) return null
  const name = text(parent)
  if (name.startsWith('$page')) {
    const index = Number.parseInt(name.slice(5), 10)
    const page = pages[index]
    return page ? page.id : undefined
  }
  return ids.has(name) ? name : undefined
}

function pageRef(graph: SceneGraph, value: unknown): string {
  const name = text(value)
  if (name.startsWith('$page')) {
    const index = Number.parseInt(name.slice(5), 10)
    return graph.getPages()[index]?.id ?? ''
  }
  return name
}

function variableOf(graph: SceneGraph, id: unknown) {
  const variable = graph.variables.get(text(id))
  if (!variable) throw new Error(`missing variable ${text(id)}`)
  return variable
}

function collectionOf(graph: SceneGraph, id: unknown) {
  const collection = graph.variableCollections.get(text(id))
  if (!collection) throw new Error(`missing collection ${text(id)}`)
  return collection
}

// --- fake timers -----------------------------------------------------------------------------

interface FakeClock {
  timers: Map<number, () => void>
  install(): void
  uninstall(): void
  fire(): number
}

function fakeClock(): FakeClock {
  const timers = new Map<number, () => void>()
  let next = 1
  const realSet = globalThis.setTimeout
  const realClear = globalThis.clearTimeout
  return {
    timers,
    install() {
      ;(globalThis as unknown as { setTimeout: unknown }).setTimeout = ((fn: () => void) => {
        const id = next++
        timers.set(id, fn)
        return id
      }) as unknown
      ;(globalThis as unknown as { clearTimeout: unknown }).clearTimeout = ((id: number) => {
        timers.delete(id)
      }) as unknown
    },
    uninstall() {
      ;(globalThis as unknown as { setTimeout: unknown }).setTimeout = realSet
      ;(globalThis as unknown as { clearTimeout: unknown }).clearTimeout = realClear
    },
    fire(): number {
      let fired = 0
      for (const [id, fn] of [...timers.entries()]) {
        if (!timers.has(id)) continue
        timers.delete(id)
        fired += 1
        fn()
      }
      return fired
    }
  }
}

const nativeSetTimeout = globalThis.setTimeout.bind(globalThis)

const settle = async () => {
  for (let i = 0; i < 6; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

/** Lets a fire-and-forget async action (`followLinkedTokenCSS`) finish its dynamic import. */
const settleImport = async () => {
  for (let i = 0; i < 3; i++) {
    await new Promise((resolve) => nativeSetTimeout(resolve, 0))
    await settle()
  }
}

// --- pages.ts --------------------------------------------------------------------------------

function runPageChecks(script: JsonObject) {
  resetStubs()
  const graph = buildGraph(record(script.graph))
  const clock = fakeClock()
  clock.install()
  try {
    let current = pageRef(graph, script.currentPageId ?? '$page0')
    let busy = false
    const pending = new Set<string>(list(script.pending).map((id) => pageRef(graph, id)))
    const checks: Record<string, unknown[]> = {}
    for (const [key, value] of Object.entries(record(script.checks))) {
      checks[pageRef(graph, key)] = list(value)
    }
    const delays = script.delays === undefined ? undefined : record(script.delays)
    const pages = createPageChecks({
      graph: () => graph,
      currentPageId: () => current,
      isPending: (id) => pending.has(id),
      isBusy: () => busy,
      check: (id) => (checks[id] ?? []) as never,
      delays: delays
        ? { idle: num(delays.idle), step: num(delays.step) }
        : undefined
    })
    const observations: unknown[] = []
    for (const rawAction of list(script.actions)) {
      const action = record(rawAction)
      switch (text(action.action)) {
        case 'setCurrentPage':
          current = pageRef(graph, action.pageId)
          break
        case 'setPending':
          pending.clear()
          for (const id of list(action.pending)) pending.add(pageRef(graph, id))
          break
        case 'setBusy':
          busy = bool(action.busy)
          break
        case 'report':
          pages.report(pageRef(graph, action.pageId), list(action.issues) as never)
          break
        case 'fresh': {
          const value = pages.fresh(pageRef(graph, action.pageId))
          observations.push({ op: 'fresh', value: value ?? null })
          break
        }
        case 'invalidate':
          pages.invalidate(action.pageId === null ? null : pageRef(graph, action.pageId))
          break
        case 'invalidateAll':
          pages.invalidateAll()
          break
        case 'start':
          pages.start()
          break
        case 'stop':
          pages.stop()
          break
        case 'fire':
          observations.push({ op: 'fire', fired: clock.fire() })
          break
        case 'queued':
          observations.push({ op: 'queued', value: [...pages.queued.value] })
          break
        case 'notLoaded':
          observations.push({ op: 'notLoaded', value: [...pages.notLoaded.value] })
          break
      }
    }
    return {
      active: pages.active.value,
      results: [...pages.results.value.entries()],
      observations
    }
  } finally {
    clock.uninstall()
  }
}

// --- session.ts ------------------------------------------------------------------------------

async function runDesignCheck(script: JsonObject) {
  resetStubs()
  const graph = buildGraph(record(script.graph))
  const pages = graph.getPages()
  const state = reactive({
    currentPageId: script.currentPageId === undefined ? pages[0]?.id ?? '' : pageRef(graph, script.currentPageId),
    sceneVersion: 0
  })
  let interactive = false
  let fixCount = 0
  let useRealFixes = false
  let realEditor: ReturnType<typeof createEditor> | null = null
  const log = {
    highlights: [] as unknown[],
    switched: [] as string[],
    selected: [] as string[],
    revealed: [] as string[],
    fixes: [] as unknown[]
  }
  const listeners: Record<string, Set<() => void>> = {}
  const editor = {
    graph,
    isInteractiveEditing: () => interactive,
    setDesignIssueHighlight: (highlight: unknown) => {
      log.highlights.push(highlight)
    },
    onEditorEvent: (name: string, callback: () => void) => {
      const set = (listeners[name] ??= new Set())
      set.add(callback)
      return () => set.delete(callback)
    },
    switchPage: async (pageId: string) => {
      log.switched.push(pageId)
      state.currentPageId = pageId
    },
    select: (ids: readonly string[]) => {
      log.selected = [...ids]
    },
    revealNodes: (ids: readonly string[]) => {
      log.revealed = [...ids]
    },
    applyLintFixes: (requests: readonly unknown[]) => {
      log.fixes.push(requests)
      if (useRealFixes) {
        realEditor ??= createEditor({ graph })
        return realEditor.applyLintFixes(requests as never)
      }
      return fixCount
    }
  }
  const prefs = record(script.preferences)
  const savedPreferences = appPreferences.value
  appPreferences.value = {
    ...appPreferences.value,
    designCheck: {
      preset: (text(prefs.preset, 'recommended') as never),
      disabledRules: list(prefs.disabledRules).map(String)
    }
  }
  const clock = fakeClock()
  clock.install()
  try {
    const check = createDesignCheck(editor as never, state as never)
    const holders: (() => void)[] = []
    for (const rawAction of list(script.actions)) {
      const action = record(rawAction)
      switch (text(action.action)) {
        case 'setPanelVisible':
          check.panelVisible.value = bool(action.visible)
          break
        case 'holdChecks':
          holders.push(check.holdChecks())
          break
        case 'releaseChecks':
          holders[num(action.index)]?.()
          break
        case 'setDocumentScope':
          check.documentScope.value = bool(action.on)
          break
        case 'setPreferences':
          appPreferences.value = {
            ...appPreferences.value,
            designCheck: {
              preset: text(action.preset, 'recommended') as never,
              disabledRules: list(action.disabledRules).map(String)
            }
          }
          break
        case 'setCurrentPage':
          state.currentPageId = pageRef(graph, action.pageId)
          break
        case 'sceneChanged':
          state.sceneVersion += 1
          break
        case 'checkNow':
          check.checkNow()
          break
        case 'highlight':
          check.highlightIssue((action.issue ?? null) as never)
          break
        case 'openIssue': {
          const issue = { ...record(action.issue) }
          if (typeof issue.pageId === 'string') issue.pageId = pageRef(graph, issue.pageId)
          await check.openIssue(issue as never)
          break
        }
        case 'applyFixes':
          if ('count' in action) {
            fixCount = num(action.count)
            useRealFixes = false
          } else {
            useRealFixes = true
          }
          check.applyFixes(list(action.requests) as never)
          break
        case 'undo':
          realEditor ??= createEditor({ graph })
          realEditor.undoAction()
          break
        case 'redo':
          realEditor ??= createEditor({ graph })
          realEditor.redoAction()
          break
        case 'holdForAgent':
          check.holdForAgent(bool(action.editing))
          break
        case 'graphReplaced':
          for (const callback of [...(listeners['graph:replaced'] ?? [])]) callback()
          break
        case 'updateNode':
          graph.updateNode(text(action.id), { name: text(action.name) } as never)
          break
        case 'deleteNode':
          graph.deleteNode(text(action.id))
          break
        case 'setInteractive':
          interactive = bool(action.value)
          break
        case 'fire':
          clock.fire()
          break
        case 'dispose':
          check.dispose()
          break
      }
      await settle()
    }
    return {
      snapshot: check.snapshot.value
        ? { pageId: check.snapshot.value.pageId, issues: check.snapshot.value.issues }
        : null,
      enabled: check.enabled.value,
      panelVisible: check.panelVisible.value,
      documentScope: check.documentScope.value,
      focusedIssueId: check.focusedIssueId.value,
      pages: {
        active: check.pages.active.value,
        results: [...check.pages.results.value.entries()],
        queued: [...check.pages.queued.value],
        notLoaded: [...check.pages.notLoaded.value]
      },
      log
    }
  } finally {
    clock.uninstall()
    appPreferences.value = savedPreferences
  }
}

// --- css-sync.ts -----------------------------------------------------------------------------

function linkView(link: ReturnType<typeof tokenCSSLink>['value']) {
  if (!link) return null
  return {
    id: link.id,
    name: link.name,
    path: link.path ?? null,
    handle: link.handle ? ((link.handle as unknown as { id: string }).id ?? 'handle') : null,
    text: link.text,
    watching: link.watching
  }
}

async function runCssSync(script: JsonObject) {
  resetStubs({ hasTab: script.hasTab === undefined ? true : bool(script.hasTab) })
  const graph = buildGraph(record(script.graph))
  const handles: Record<string, string> = {}
  for (const [key, value] of Object.entries(record(script.handles))) handles[key] = text(value)
  const writeErrors = record(script.writeErrors)
  const readErrors = record(script.readErrors)
  const handleObjects: Record<string, unknown> = {}
  for (const id of Object.keys(handles)) {
    handleObjects[id] = {
      id,
      getFile: async () => ({
        text: async () => {
          const error = text(readErrors[id])
          if (error) throw new Error(error)
          return handles[id]
        }
      }),
      createWritable: async () => ({
        write: async () => {
          const error = text(writeErrors[id])
          if (error) {
            const thrown = new Error(
              error === 'NotAllowedError' || error === 'SecurityError' ? 'refused' : error
            )
            if (error === 'NotAllowedError' || error === 'SecurityError') thrown.name = error
            throw thrown
          }
        },
        close: async () => {}
      })
    }
  }
  const documentPath = script.documentPath === undefined ? undefined : text(script.documentPath)
  const tsEditor = script.realEditor === true ? createEditor({ graph }) : null
  const store = {
    graph,
    state: {},
    getDocumentFilePath: () => documentPath,
    unlinkTokenSource: (id: string) => {
      if (tsEditor) {
        tsEditor.unlinkTokenSource(id)
        return
      }
      const sources = readTokenSources(graph)
      if (!sources.some((source) => source.id === id)) return
      const kept = sources.filter((source) => source.id !== id)
      graph.updateNode(graph.rootId, {
        pluginData: tokenSourcesPluginData(graph, kept)
      } as never)
    },
    onPreparationEvent: () => () => {},
    onDispose: () => () => {},
    syncDesignTokens: (plans: unknown[], record: (graph: SceneGraph) => unknown[]) => {
      if (tsEditor) return tsEditor.syncDesignTokens(plans as never, record as never)
      const pageId = graph.getPages()[0]?.id ?? graph.rootId
      const results = plans.map((plan) => importTokensIntoGraph(graph, pageId, plan as never))
      graph.updateNode(graph.rootId, {
        pluginData: tokenSourcesPluginData(graph, record(graph) as never)
      } as never)
      return results
    }
  }
  const observations: unknown[] = []
  for (const rawAction of list(script.actions)) {
    const action = record(rawAction)
    switch (text(action.action)) {
      case 'setLink': {
        const handleId = action.handle === undefined || action.handle === null ? undefined : text(action.handle)
        setTokenCSSLink(store as never, {
          id: text(action.id),
          name: text(action.name, 'tokens.css'),
          ...(action.path === undefined || action.path === null ? {} : { path: text(action.path) }),
          ...(handleId === undefined ? {} : { handle: handleObjects[handleId] }),
          text: action.text === undefined ? (handleId ? handles[handleId] ?? '' : '') : text(action.text),
          watching: bool(action.watching)
        })
        break
      }
      case 'setNull':
        setTokenCSSLink(store as never, null)
        break
      case 'refreshLinkText': {
        const link = tokenCSSLink(store).value
        const handleId = link?.handle ? (link.handle as unknown as { id: string }).id : undefined
        if (link && handleId) link.text = handles[handleId] ?? ''
        break
      }
      case 'drift': {
        const drift = await tokenCSSDrift(store as never, { reread: bool(action.reread) })
        observations.push({ op: 'drift', value: drift ?? null })
        break
      }
      case 'unlink':
        unlinkTokenCSS(store as never)
        break
      case 'writeLocation': {
        const sourceId = text(action.sourceId)
        const handleId = action.handle === undefined || action.handle === null ? undefined : text(action.handle)
        await writeTokenSourceLocation({
          key: tokenSourceLocationKey(graph.rootId, sourceId),
          ...(action.path === undefined || action.path === null ? {} : { path: text(action.path) }),
          ...(handleId === undefined ? {} : { handle: handleObjects[handleId] }),
          watching: bool(action.watching)
        })
        break
      }
      case 'restore':
        await restoreTokenCSSLink(store as never)
        break
      case 'watch':
        await watchTokenCSS(store as never, bool(action.watching))
        break
      case 'applyReview': {
        const choices = new Map<string, string>(
          Object.entries(record(action.choices)).map(([key, value]) => [key, text(value)])
        )
        const value = await applyTokenCSSReview(store as never, choices as never)
        observations.push({ op: 'applyReview', value: value ?? null })
        break
      }
      case 'recordLink':
        await recordTokenCSSLink(store as never)
        observations.push({ op: 'recordLink' })
        break
      case 'resync': {
        const value = await resyncTokenCSS(store as never)
        observations.push({ op: 'resync', value: value ?? null })
        break
      }
      case 'push': {
        const value = await pushTokenCSS(store as never)
        observations.push({ op: 'push', value: value ?? null })
        break
      }
      case 'diskChanged': {
        const watchers = (testState().log as unknown as {
          watchers?: { onDiskChange?: () => void }[]
        }).watchers
        watchers?.at(-1)?.onDiskChange?.()
        await settleImport()
        observations.push({ op: 'diskChanged' })
        break
      }
      case 'setHandle':
        handles[text(action.handle)] = text(action.text)
        break
      case 'undo':
        tsEditor?.undoAction()
        observations.push({ op: 'undo' })
        break
      case 'redo':
        tsEditor?.redoAction()
        observations.push({ op: 'redo' })
        break
    }
  }
  const result: Record<string, unknown> = {
    link: linkView(tokenCSSLink(store).value),
    observations,
    toasts: testState().log.toasts,
    watch: { start: testState().log.watcherStart, stop: testState().log.watcherStop },
    sources: readTokenSources(graph)
  }
  if (script.reportGraph === true) {
    result.variables = Object.fromEntries(
      [...graph.variables].map(([id, variable]) => [id, variable.valuesByMode])
    )
  }
  return result
}

async function runFollow(script: JsonObject) {
  resetStubs({ hasTab: true })
  const graph = buildGraph(record(script.graph))
  const handles: Record<string, string> = {}
  for (const [key, value] of Object.entries(record(script.handles))) handles[key] = text(value)
  const handleObjects: Record<string, unknown> = {}
  for (const id of Object.keys(handles)) {
    handleObjects[id] = {
      id,
      getFile: async () => ({ text: async () => handles[id] }),
      createWritable: async () => ({ write: async () => {}, close: async () => {} })
    }
  }
  const listeners: ((result: unknown) => void)[] = []
  const disposers: (() => void)[] = []
  const documentPath = script.documentPath === undefined ? undefined : text(script.documentPath)
  const tsEditor = script.realEditor === true ? createEditor({ graph }) : null
  const store = {
    graph,
    state: {},
    getDocumentFilePath: () => documentPath,
    unlinkTokenSource: (id: string) => {
      if (tsEditor) {
        tsEditor.unlinkTokenSource(id)
        return
      }
      const sources = readTokenSources(graph)
      if (!sources.some((source) => source.id === id)) return
      graph.updateNode(graph.rootId, {
        pluginData: tokenSourcesPluginData(graph, sources.filter((source) => source.id !== id))
      } as never)
    },
    onPreparationEvent: (_name: string, callback: (result: unknown) => void) => {
      listeners.push(callback)
    },
    onDispose: (callback: () => void) => {
      disposers.push(callback)
    }
  }
  if (bool(script.markLinked)) markTokenCSSLinked(store as never)
  followLinkedTokenCSS(store as never)
  for (const rawAction of list(script.actions)) {
    const action = record(rawAction)
    switch (text(action.action)) {
      case 'finish':
        for (const listener of listeners) listener({ status: text(action.status), kind: text(action.kind) })
        await settleImport()
        break
      case 'dispose':
        for (const disposer of disposers) disposer()
        await settleImport()
        break
      case 'writeLocation': {
        const sourceId = text(action.sourceId)
        const handleId = action.handle === undefined || action.handle === null ? undefined : text(action.handle)
        await writeTokenSourceLocation({
          key: tokenSourceLocationKey(graph.rootId, sourceId),
          ...(action.path === undefined || action.path === null ? {} : { path: text(action.path) }),
          ...(handleId === undefined ? {} : { handle: handleObjects[handleId] }),
          watching: bool(action.watching)
        })
        break
      }
    }
  }
  return {
    link: linkView(tokenCSSLink(store).value),
    sources: readTokenSources(graph),
    toasts: testState().log.toasts
  }
}

// --- value editor formula seam ---------------------------------------------------------------

function formulaSeam(script: JsonObject) {
  const parsed = record(script.parseResults)
  return {
    candidates: [],
    parse: (_modeId: string, source: string) => {
      const found = parsed[source]
      if (found !== undefined) return record(found) as never
      return { value: source, resolved: source }
    },
    format: (value: unknown): string => {
      if (typeof value === 'string') return `"${value}"`
      if (typeof value === 'number') return String(value)
      if (typeof value === 'boolean') return String(value)
      if (value && typeof value === 'object') {
        const data = value as JsonObject
        if (typeof data.aliasId === 'string') return `{${data.aliasId}}`
        if (typeof data.r === 'number') return 'color'
        return 'object'
      }
      return String(value)
    },
    reference: (id: string) => id
  }
}

// --- ops -------------------------------------------------------------------------------------

async function runScript(script: JsonObject): Promise<unknown> {
  switch (text(script.op)) {
    // --- design-check/format.ts ------------------------------------------------------------
    case 'ruleTitle':
      return ruleTitle(text(script.ruleId), messages() as never)
    case 'ruleHelp':
      return ruleHelp(text(script.ruleId), messages() as never)
    case 'issueDetail':
      return issueDetail(record(script.issue) as never, messages() as never)
    case 'issueSwatch':
      return issueSwatch(record(script.issue) as never)
    case 'issueAllowance':
      return issueAllowance(record(script.issue) as never)
    case 'issueAction':
      return issueAction(record(script.issue) as never, messages() as never)

    // --- design-check/issues.ts ------------------------------------------------------------
    case 'designIssueSeverities':
      return [...DESIGN_ISSUE_SEVERITIES]
    case 'toDesignIssues':
      return toDesignIssues(list(script.messages) as never, text(script.pageId))
    case 'countIssues':
      return countIssues(list(script.issues) as never)
    case 'groupIssuesByRule':
      return groupIssuesByRule(list(script.issues) as never)
    case 'issuesWithin': {
      const graph = buildGraph(record(script.graph))
      return issuesWithin(
        list(script.issues) as never,
        graph,
        new Set(list(script.rootIds).map(String))
      )
    }
    case 'highlightForIssue':
      return highlightForIssue(record(script.issue) as never)

    // --- design-check/pages.ts -------------------------------------------------------------
    case 'pageOf': {
      const graph = buildGraph(record(script.graph))
      const nodeId = script.nodeId === undefined || script.nodeId === null ? script.nodeId : text(script.nodeId)
      return pageOf(graph, nodeId as never) ?? null
    }
    case 'pageChecks':
      return runPageChecks(script)

    // --- design-check/session.ts -----------------------------------------------------------
    case 'designCheck':
      return runDesignCheck(script)

    // --- tokens/conditions.ts --------------------------------------------------------------
    case 'conditionKinds':
      return [...CONDITION_KINDS]
    case 'parseModeCondition':
      return parseModeCondition(
        script.condition === undefined || script.condition === null ? undefined : text(script.condition)
      )
    case 'modeConditionCSS': {
      const value = modeConditionCSS(record(script.condition) as never)
      return value ?? null
    }
    case 'changeConditionKind':
      return changeConditionKind(record(script.current) as never, text(script.kind) as never)
    case 'isAutomaticCondition':
      return isAutomaticCondition(record(script.condition) as never)

    // --- tokens/copy.ts --------------------------------------------------------------------
    case 'issueSubject': {
      const graph = buildGraph(record(script.graph))
      return issueSubject({ graph } as never, record(script.issue) as never)
    }
    case 'copyTokens': {
      resetStubs({ copyError: script.copyError })
      const graph = buildGraph(record(script.graph))
      const store = { graph, state: {} }
      await createTokenCopy(store as never)(text(script.format) as never)
      return {
        copies: testState().log.copies,
        copied: testState().log.copied,
        toasts: testState().log.toasts
      }
    }

    // --- tokens/css-expression.ts ----------------------------------------------------------
    case 'cssExpressionPreview': {
      const tokens = new Map<string, string>(
        list(script.tokens).map((pair) => {
          const entry = list(pair)
          return [text(entry[0]), text(entry[1])] as const
        })
      )
      const table = record(script.measure)
      const measure = (property: string, css: string, variables: ReadonlyMap<string, string>) => {
        const key = JSON.stringify([property, css, [...variables.entries()]])
        return key in table ? String(table[key]) : ''
      }
      return (
        cssExpressionPreview(text(script.css), text(script.unit) as never, tokens, measure) ?? null
      )
    }

    // --- tokens/design-tokens.ts -----------------------------------------------------------
    case 'designTokenAccept':
      return DESIGN_TOKEN_FILE_ACCEPT
    case 'isDesignTokenFileName':
      return isDesignTokenFileName(text(script.name))
    case 'exportDesignTokenArchive': {
      resetStubs()
      const graph = buildGraph(record(script.graph))
      const store = { graph, state: { documentName: text(script.documentName) } }
      await exportDesignTokenArchive(store as never)
      const save = testState().log.saves[0]
      const entries = save
        ? Object.entries(unzipSync(new Uint8Array(save.bytes)))
            .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
            .map(([path, bytes]) => [path, strFromU8(bytes)])
        : []
      return {
        saved: save
          ? {
              fileName: save.fileName,
              format: save.format,
              ext: save.ext,
              mime: save.mime,
              downloadName: save.downloadName
            }
          : null,
        entries,
        toasts: testState().log.toasts
      }
    }
    case 'readDesignTokenFiles': {
      const files = list(script.files).map((rawFile) => {
        const file = record(rawFile)
        const name = text(file.name)
        const relative = text(file.webkitRelativePath)
        if (Array.isArray(file.zipEntries)) {
          const entries: Record<string, Uint8Array> = {}
          for (const entry of list(file.zipEntries)) {
            const pair = list(entry)
            entries[text(pair[0])] = strToU8(text(pair[1]))
          }
          const bytes = zipSync(entries)
          return {
            name,
            webkitRelativePath: relative,
            arrayBuffer: async () => bytes.buffer,
            text: async () => ''
          }
        }
        const bytes = strToU8(text(file.text))
        return {
          name,
          webkitRelativePath: relative,
          arrayBuffer: async () => bytes.buffer,
          text: async () => text(file.text)
        }
      })
      return readDesignTokenFiles(files as never)
    }

    // --- tokens/dialog.ts ------------------------------------------------------------------
    case 'variablesDialog': {
      const store = { state: { variablesOpen: false } }
      for (const rawAction of list(script.actions)) {
        const action = record(rawAction)
        if (text(action.action) === 'open') openVariablesDialog(store as never)
        if (text(action.action) === 'import') {
          importTokenFiles(store as never, list(action.files).map(String) as never)
        }
      }
      const pending = pendingTokenImport(store as never).value
      return {
        variablesOpen: store.state.variablesOpen,
        pending: pending ? pending.map(String) : null
      }
    }

    // --- tokens/feature-label.ts -----------------------------------------------------------
    case 'featureLabel':
      return featureLabel(panels() as never, text(script.tag))

    // --- tokens/follow.ts ------------------------------------------------------------------
    case 'follow':
      return runFollow(script)

    // --- tokens/locations.ts ---------------------------------------------------------------
    case 'tokenSourceLocationKey':
      return tokenSourceLocationKey(text(script.documentId), text(script.sourceId))
    case 'locations': {
      const observations: unknown[] = []
      for (const rawAction of list(script.actions)) {
        const action = record(rawAction)
        switch (text(action.action)) {
          case 'write':
            await writeTokenSourceLocation({
              key: text(action.key),
              ...(action.path === undefined || action.path === null ? {} : { path: text(action.path) }),
              ...(action.handle === undefined || action.handle === null
                ? {}
                : { handle: { id: text(action.handle) } as never }),
              watching: bool(action.watching)
            })
            break
          case 'read': {
            const location = await readTokenSourceLocation(text(action.key))
            observations.push({
              op: 'read',
              value: location
                ? {
                    key: location.key,
                    path: location.path ?? null,
                    handle: location.handle ? ((location.handle as unknown as { id: string }).id ?? 'handle') : null,
                    watching: location.watching
                  }
                : null
            })
            break
          }
          case 'forget':
            await forgetTokenSourceLocation(text(action.key))
            break
        }
      }
      return observations
    }

    // --- tokens/model.ts -------------------------------------------------------------------
    case 'tokenGroups': {
      const graph = buildGraph(record(script.graph))
      const collection = collectionOf(graph, script.collectionId)
      const variables = Array.isArray(script.variableIds)
        ? list(script.variableIds).map((id) => variableOf(graph, id))
        : graph.getVariablesForCollection(collection.id)
      return model.tokenGroups(graph, collection, variables)
    }
    case 'modeConditionPlaceholder': {
      const graph = buildGraph(record(script.graph))
      return model.modeConditionPlaceholder(collectionOf(graph, script.collectionId), text(script.modeId)) ?? null
    }
    case 'modeAttributeText': {
      const graph = buildGraph(record(script.graph))
      return model.modeAttributeText(collectionOf(graph, script.collectionId), text(script.modeId))
    }
    case 'parseTokenValueText': {
      const graph = buildGraph(record(script.graph))
      const value = model.parseTokenValueText(variableOf(graph, script.variableId), text(script.text))
      return value === undefined ? null : value
    }
    case 'tokenValueText': {
      const graph = buildGraph(record(script.graph))
      return model.tokenValueText(
        variableOf(graph, script.variableId),
        script.value === undefined ? undefined : (script.value as never)
      )
    }
    case 'searchTokenIds': {
      const graph = buildGraph(record(script.graph))
      const collection = collectionOf(graph, script.collectionId)
      const variables = Array.isArray(script.variableIds)
        ? list(script.variableIds).map((id) => variableOf(graph, id))
        : graph.getVariablesForCollection(collection.id)
      const rows = model.tokenGroups(graph, collection, variables)
        .flatMap((group) => group.rows)
        .map((row) => ({ ...row, variable: row.variable }))
      const matched = model.searchTokenIds(rows as never, text(script.query))
      return matched ? [...matched] : null
    }
    case 'groupTree': {
      const groups = list(script.groups).map((rawGroup) => {
        const group = record(rawGroup)
        return { path: text(group.path), rows: Array.from({ length: num(group.count) }, () => ({})) }
      })
      return model.groupTree(groups as never)
    }
    case 'inGroup':
      return model.inGroup(text(script.path), text(script.group))
    case 'nameInGroup':
      return model.nameInGroup(text(script.name), text(script.group))
    case 'reorderedVariableIds':
      return model.reorderedVariableIds(
        list(script.order).map(String),
        list(script.visible).map(String),
        text(script.sourceId),
        num(script.targetIndex)
      )
    case 'referencePillName':
      return model.referencePillName(text(script.name))
    case 'cssReferenceCandidates': {
      const graph = buildGraph(record(script.graph))
      return model.cssReferenceCandidates(graph, variableOf(graph, script.variableId))
    }
    case 'aliasCandidates': {
      const graph = buildGraph(record(script.graph))
      return model.aliasCandidates(graph, variableOf(graph, script.variableId))
    }
    case 'formulaCandidates': {
      const graph = buildGraph(record(script.graph))
      return model.formulaCandidates(graph, variableOf(graph, script.variableId))
    }

    // --- tokens/scopes.ts ------------------------------------------------------------------
    case 'scopesByType':
      return {
        COLOR: [...SCOPES_BY_TYPE.COLOR],
        FLOAT: [...SCOPES_BY_TYPE.FLOAT],
        STRING: [...SCOPES_BY_TYPE.STRING],
        BOOLEAN: [...SCOPES_BY_TYPE.BOOLEAN]
      }

    // --- tokens/value-editor.ts ------------------------------------------------------------
    case 'tokenEditorText': {
      const graph = buildGraph(record(script.graph))
      return tokenEditorText(
        variableOf(graph, script.variableId),
        text(script.modeId),
        formulaSeam(script) as never
      )
    }
    case 'parseTokenEditorText': {
      const graph = buildGraph(record(script.graph))
      return parseTokenEditorText(
        variableOf(graph, script.variableId),
        text(script.modeId),
        text(script.source),
        formulaSeam(script) as never
      )
    }

    // --- core io/formats/design-tokens/css/sync.ts (carried in app-design-extras) ----------
    case 'patchTokenStylesheet': {
      const graph = buildGraph(record(script.graph))
      return patchTokenStylesheet(graph, text(script.source), text(script.generated))
    }
    case 'syncTokenStylesheet': {
      const graph = buildGraph(record(script.graph))
      return syncTokenStylesheet(graph, text(script.source))
    }

    // --- tokens/css-sync.ts ----------------------------------------------------------------
    case 'isWritableLink': {
      const link = record(script.link)
      const path = link.path === undefined || link.path === null ? undefined : text(link.path)
      const handle = link.handle === undefined || link.handle === null ? undefined : text(link.handle)
      return isWritableLink({
        id: 'l',
        name: 'tokens.css',
        ...(path === undefined ? {} : { path }),
        ...(handle === undefined ? {} : { handle: { id: handle } as never }),
        text: '',
        watching: false
      })
    }
    case 'tokenDriftKey':
      return tokenDriftKey(record(script.drift) as never)
    case 'cssSync':
      return runCssSync(script)

    default:
      return { error: 'unknown op' }
  }
}

const FIXED_NOW = 1767225600000
process.env.RUST_ANYTHING_NOW_MS ??= String(FIXED_NOW)

function withFixedDate<T>(run: () => Promise<T>): Promise<T> {
  const Original = globalThis.Date
  class FixedDate extends Original {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(FIXED_NOW)
      else super(...(args as []))
    }
    static now(): number {
      return FIXED_NOW
    }
  }
  Object.defineProperty(globalThis, 'Date', { value: FixedDate, configurable: true, writable: true })
  return run().finally(() => {
    Object.defineProperty(globalThis, 'Date', {
      value: Original,
      configurable: true,
      writable: true
    })
  })
}

export async function runAppDesignExtrasScript(script: string): Promise<string> {
  return withFixedDate(() => runAppDesignExtrasScriptAt(script))
}

async function runAppDesignExtrasScriptAt(script: string): Promise<string> {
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
    return JSON.stringify({ error: error instanceof Error ? error.message : String(error) })
  }
}
