/**
 * Parity driver for the pure TS logic of app documents (lane U1D, milestone 4).
 *
 * One async entry `runAppDocumentsScript(script)` takes a JSON script and returns a JSON result.
 * Each op calls the TS function at `003ed1ce49` (or drives its module state), and
 * `rust/app-documents-rs/src/port.rs` implements the same script on `rust/shared/app-documents`.
 */
import { basename, dirname, join } from 'pathe'
import { filename } from 'pathe/utils'

import { createAutomationCommandHandlers } from '../../../src/app/automation/bridge/handlers'
import {
  callNamesNode,
  expireSessionDocumentWhenQuiet,
  forgetSessionDocument,
  markSessionDocumentClosed,
  rememberSessionDocument,
  sessionDocument
} from '../../../src/app/automation/bridge/session-document'
import {
  listAutomationDocuments,
  resolveAutomationTarget,
  stripAutomationTargetArgs
} from '../../../src/app/automation/bridge/target'
import { documentTabForUntargetedEdit } from '../../../src/app/automation/bridge/untargeted-document'
import { readAgentSession } from '../../../src/app/automation/agents'
import {
  isFigArchiveName,
  documentFileName,
  documentPathFor,
  documentNameFromFigPath,
  downloadNameFromPath,
  figDownloadName
} from '../../../src/app/document/io/names'
import {
  forgetRecentDocument,
  forgetRecentDocuments,
  forgetRecentFile,
  recentFiles,
  recentLocalFileAt,
  recentLocalFilePaths,
  rememberRecentFile,
  recentDocuments,
  readStoredRecentDocuments
} from '../../../src/app/recent-files/store'
import { recentFilesLimit } from '../../../src/app/recent-files/preferences'
import { resolveRecentFilesLimit } from '../../../src/app/recent-files/limit'
import { isRecentFilesSort, sortRecentDocuments } from '../../../src/app/recent-files/sort'
import { matchingRecentFiles } from '../../../src/app/recent-files/workspace'
import { readAutomationSettings, updateAutomationSettings } from '../../../src/app/settings/automation'
import { resolveAppTheme } from '../../../src/app/settings/theme'
import {
  DEFAULT_APP_PREFERENCES,
  appPreferences,
  parseAppPreferences,
  readStoredAppPreferences
} from '../../../src/app/settings/preferences/store'
import { getAppTheme, setAppTheme } from '../../../src/app/shell/theme'
import {
  activeTab,
  allTabs,
  closeTab,
  createDocumentTab,
  createHomeTab,
  createTab,
  ensureHomeTab,
  getTabById,
  getTabsSnapshot,
  openNewFileTab,
  replaceTabs,
  showsDocument,
  showNewTab,
  switchAdjacentTab,
  switchTab,
  tabCount,
  withHomePinned
} from '../../../src/app/tabs'
import { sessionOfTabs } from '../../../src/app/tabs/session'
import { setLocale } from '../../../packages/vue/src/i18n/locale'

type JsonObject = Record<string, unknown>

const TAB_KINDS = new Set(['home', 'new-file', 'document'])

function asObject(value: unknown): JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as JsonObject)
    : {}
}

function text(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value : fallback
}

function bool(value: unknown, fallback = false): boolean {
  return typeof value === 'boolean' ? value : fallback
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : []
}

/// --- session.ts -----------------------------------------------------------------------------

function fakeTabsFromJson(value: unknown): {
  id: string
  kind: 'home' | 'new-file' | 'document'
  store: { getDocumentFilePath: () => string | null; state: { currentPageId: string } }
}[] {
  return list(value).map((entry) => {
    const object = asObject(entry)
    const kindText = text(object.kind, 'document')
    const kind = TAB_KINDS.has(kindText)
      ? (kindText as 'home' | 'new-file' | 'document')
      : 'document'
    const path = typeof object.path === 'string' ? object.path : null
    return {
      id: text(object.id),
      kind,
      store: {
        getDocumentFilePath: () => path,
        state: { currentPageId: text(object.pageId) }
      }
    }
  })
}

function sessionToJson(session: { tabs: { path: string; pageId?: string; notified?: boolean }[]; activeIndex: number } | null): unknown {
  if (!session) return null
  return {
    tabs: session.tabs.map((tab) => {
      const out: JsonObject = { path: tab.path }
      if (tab.pageId !== undefined) out.pageId = tab.pageId
      if (tab.notified !== undefined) out.notified = tab.notified
      return out
    }),
    activeIndex: session.activeIndex
  }
}

/// --- recent store state ----------------------------------------------------------------------

let fakeDateRestore: (() => void) | null = null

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
  const restore = () => {
    globalThis.Date = realDate
  }
  fakeDateRestore = restore
  try {
    return run()
  } finally {
    restore()
    fakeDateRestore = null
  }
}

function recentToJson(doc: {
  id: string
  kind: string
  path?: string
  name: string
  updatedAt: string
  createdAt?: string
}): JsonObject {
  const out: JsonObject = {}
  for (const [key, value] of Object.entries(doc)) {
    if (value !== undefined) out[key] = value
  }
  return out
}

function resetRecent(): void {
  recentDocuments.value = []
  appPreferences.value = parseAppPreferences({})
  recentFilesLimit.value = 10
}

function runRecentStore(script: JsonObject): unknown {
  resetRecent()
  const now = typeof script.now === 'string' ? script.now : '2026-01-01T00:00:00.000Z'
  const fixed = Date.parse(now)
  const results: unknown[] = []
  return withFixedDate(Number.isFinite(fixed) ? fixed : 0, () => {
    for (const step of list(script.ops)) {
      const op = asObject(step)
      const kind = text(op.op)
      switch (kind) {
        case 'limit':
          recentFilesLimit.value = Number(op.value)
          results.push(recentFilesLimit.value)
          break
        case 'remember':
          rememberRecentFile(text(op.path))
          results.push(null)
          break
        case 'forgetId':
          forgetRecentDocument(text(op.id))
          results.push(null)
          break
        case 'forgetIds':
          forgetRecentDocuments(list(op.ids).map((id) => text(id)))
          results.push(null)
          break
        case 'forgetFile':
          forgetRecentFile(text(op.path))
          results.push(null)
          break
        case 'clear':
          recentDocuments.value = []
          results.push(null)
          break
        case 'state':
          results.push({
            documents: recentFiles.value.map(recentToJson),
            localPaths: recentLocalFilePaths.value
          })
          break
        case 'localAt':
          results.push(recentLocalFileAt(Number(op.index)))
          break
        default:
          results.push({ error: `unknown op ${kind}` })
      }
    }
    return { results }
  })
}

/// --- settings / automation state -------------------------------------------------------------

function resetSettings(): void {
  appPreferences.value = parseAppPreferences({})
  setAppTheme('dark')
  setLocale('en')
}

function runAutomationSettings(script: JsonObject): unknown {
  resetSettings()
  const results: unknown[] = []
  for (const step of list(script.ops)) {
    const op = asObject(step)
    switch (text(op.op)) {
      case 'state':
        results.push({
          theme: getAppTheme(),
          settings: readAutomationSettings()
        })
        break
      case 'update':
        try {
          results.push({ settings: updateAutomationSettings(op.input) })
        } catch (error) {
          results.push({ error: error instanceof Error ? error.message : String(error) })
        }
        break
      default:
        results.push({ error: `unknown op ${text(op.op)}` })
    }
  }
  return { results }
}

/// --- registry + automation targets -----------------------------------------------------------

interface TabSymbolEntry {
  real: string
  sym: string
  pages: string[]
}

interface TabSym {
  real: (ref: unknown) => string | undefined
  sym: (id: string) => string
  activeReal: () => string | undefined
  all: () => TabSymbolEntry[]
}

function translateDocumentId(value: unknown, symbols: TabSym): unknown {
  if (typeof value !== 'string') return value
  const windowed = /^main:(T\d+)$/.exec(value)
  if (windowed) {
    const real = symbols.real(windowed[1])
    return real ? `main:${real}` : value
  }
  if (/^T\d+$/.test(value)) {
    return symbols.real(value) ?? value
  }
  return value
}

function translatePageId(value: unknown, symbols: TabSym): unknown {
  if (typeof value !== 'string') return value
  const match = /^P:(T\d+):(\d+)$/.exec(value)
  if (!match) return value
  const realTab = symbols.real(match[1])
  if (!realTab) return value
  const tab = getTabById(realTab)
  if (!tab) return value
  const pages = tab.store.graph.getPages()
  const page = pages[Number(match[2]) - 1]
  return page ? page.id : value
}

function createTabSymbols(): TabSym {
  const forward = new Map<string, string>()
  const reverse = new Map<string, string>()
  const entries: TabSymbolEntry[] = []
  const sym = (id: string): string => {
    const known = forward.get(id)
    if (known !== undefined) return known
    const next = `T${forward.size + 1}`
    forward.set(id, next)
    reverse.set(next, id)
    const tab = getTabById(id)
    const pages = tab ? tab.store.graph.getPages().map((page) => page.id) : []
    entries.push({ real: id, sym: next, pages })
    return next
  }
  const resolve = (ref: unknown): string | undefined => {
    if (typeof ref !== 'string') return undefined
    if (reverse.has(ref)) return reverse.get(ref)
    if (ref === 'active') return activeTab.value?.id
    if (ref === 'home') return getTabsSnapshot().find((tab) => tab.kind === 'home')?.id
    return undefined
  }
  return {
    real: resolve,
    sym,
    activeReal: () => activeTab.value?.id,
    all: () => entries
  }
}

function snapshotTabs(symbols: TabSym): unknown {
  new Set(getTabsSnapshot().map((tab) => tab.id)).forEach(symbols.sym)
  const active = tabCount() > 0 ? (activeTab.value?.id ?? '') : ''
  return {
    active: active ? symbols.sym(active) : null,
    showsDocument: showsDocument(),
    count: tabCount(),
    tabs: getTabsSnapshot().map((tab) => ({
      id: symbols.sym(tab.id),
      kind: tab.kind,
      isActive: tab.id === active
    })),
    allTabs: allTabs.value.map((entry) => ({
      id: symbols.sym(entry.id),
      name: entry.name,
      isHome: entry.isHome,
      isNewFile: entry.isNewFile,
      isDirty: entry.isDirty,
      isPreparing: entry.isPreparing,
      isActive: entry.isActive
    }))
  }
}

function pageSymbol(tabId: string, store: { graph: { getPages: () => { id: string; name: string }[] } }, pageId: string): string {
  const pages = store.graph.getPages()
  const index = pages.findIndex((page) => page.id === pageId)
  return index >= 0 ? `P:${tabId}:${index + 1}` : pageId
}

function normalizeString(value: string, symbols: TabSym): string {
  let out = value
  const replacements: [string, string][] = []
  for (const entry of symbols.all()) {
    entry.pages.forEach((pageId, index) => {
      replacements.push([pageId, `P:${entry.sym}:${index + 1}`])
    })
    replacements.push([entry.real, entry.sym])
  }
  replacements.sort((a, b) => b[0].length - a[0].length)
  for (const [real, sym] of replacements) {
    if (real) out = out.split(real).join(sym)
  }
  return out
}

function normalizeValue(value: unknown, symbols: TabSym): unknown {
  if (typeof value === 'string') return normalizeString(value, symbols)
  if (Array.isArray(value)) return value.map((item) => normalizeValue(item, symbols))
  if (typeof value === 'object' && value !== null) {
    const out: JsonObject = {}
    for (const [key, entry] of Object.entries(value)) {
      out[key] = normalizeValue(entry, symbols)
    }
    return out
  }
  return value
}

interface Timer {
  id: number
  at: number
  fn: () => void
}

function runRegistryScript(script: JsonObject): Promise<unknown> {
  return (async () => {
    replaceTabs([])
    resetRecent()
    resetSettings()
    const symbols = createTabSymbols()
    const usedSessions = new Set<string>()
    const forgetSessions = () => {
      for (const session of usedSessions) forgetSessionDocument(session)
    }
    forgetSessions()
    const makeFigma = (() => {
      throw new Error('Figma API is not used by this driver')
    }) as unknown as Parameters<typeof createAutomationCommandHandlers>[0]
    const handlers = createAutomationCommandHandlers(makeFigma)
    let now = 1_700_000_000_000
    let nextTimerId = 1
    const timers: Timer[] = []
    const realSetTimeout = globalThis.setTimeout
    const realClearTimeout = globalThis.clearTimeout
    ;(globalThis as { setTimeout: typeof setTimeout }).setTimeout = ((
      fn: () => void,
      ms?: number
    ) => {
      const id = nextTimerId++
      timers.push({ id, at: now + (ms ?? 0), fn })
      return id as unknown as ReturnType<typeof setTimeout>
    }) as typeof setTimeout
    ;(globalThis as { clearTimeout: typeof clearTimeout }).clearTimeout = ((
      id: number
    ) => {
      const index = timers.findIndex((timer) => timer.id === id)
      if (index >= 0) timers.splice(index, 1)
    }) as typeof clearTimeout
    const advance = (ms: number) => {
      const target = now + ms
      for (;;) {
        timers.sort((a, b) => a.at - b.at)
        const timer = timers[0]
        if (!timer || timer.at > target) break
        timers.shift()
        now = timer.at
        timer.fn()
      }
      now = target
    }
    const storeOf = (ref?: unknown) => {
      const id = ref === undefined ? activeTab.value?.id : symbols.real(ref)
      if (id) {
        const tab = getTabById(id)
        if (tab) return tab.store
      }
      return activeTab.value?.store ?? getTabsSnapshot()[0]?.store
    }
    const results: unknown[] = []
    try {
      for (const step of list(script.ops)) {
        const op = asObject(step)
        const kind = text(op.op)
        try {
          switch (kind) {
            case 'home':
              results.push(symbols.sym(createHomeTab().id))
              break
            case 'newFile':
              results.push(symbols.sym(openNewFileTab().id))
              break
            case 'newDoc': {
              const tab = createTab(undefined, undefined, { active: bool(op.active, true) })
              results.push(symbols.sym(tab.id))
              break
            }
            case 'createDocument': {
              const tab = createDocumentTab(
                (text(op.documentKind, 'design') === 'board' ? 'board' : 'design') as 'design'
              )
              results.push(symbols.sym(tab.id))
              break
            }
            case 'showNewTab':
              showNewTab()
              results.push(symbols.activeReal() ? symbols.sym(symbols.activeReal()!) : null)
              break
            case 'ensureHome':
              ensureHomeTab()
              results.push(symbols.activeReal() ? symbols.sym(symbols.activeReal()!) : null)
              break
            case 'untargetedEdit': {
              const tab = documentTabForUntargetedEdit()
              results.push(symbols.sym(tab.id))
              break
            }
            case 'switch': {
              const id = symbols.real(op.tab)
              results.push(id === undefined ? false : switchTab(id))
              break
            }
            case 'switchAdjacent': {
              switchAdjacentTab(Number(op.step) === -1 ? -1 : 1)
              results.push(symbols.activeReal() ? symbols.sym(symbols.activeReal()!) : null)
              break
            }
            case 'close': {
              const id = symbols.real(op.tab)
              if (id === undefined) {
                results.push({ error: 'unknown tab' })
                break
              }
              const unsaved = text(op.unsaved)
              await closeTab(
                id,
                unsaved === 'save' || unsaved === 'discard' ? unsaved : undefined,
                { keepCopies: true }
              )
              results.push(null)
              break
            }
            case 'tabs':
              results.push(snapshotTabs(symbols))
              break
            case 'expireQuiet': {
              const session = text(op.session)
              usedSessions.add(session)
              expireSessionDocumentWhenQuiet(session)
              results.push(null)
              break
            }
            case 'rememberSession': {
              const session = text(op.session)
              usedSessions.add(session)
              const id = symbols.real(op.tab)
              if (id === undefined) {
                results.push({ error: 'unknown tab' })
                break
              }
              rememberSessionDocument(session, id, bool(op.owns))
              results.push(null)
              break
            }
            case 'markClosed': {
              const session = text(op.session)
              usedSessions.add(session)
              markSessionDocumentClosed(session)
              results.push(null)
              break
            }
            case 'forgetSession': {
              const session = text(op.session)
              usedSessions.add(session)
              forgetSessionDocument(session)
              results.push(null)
              break
            }
            case 'advance':
              advance(Number(op.ms) || 0)
              results.push(null)
              break
            case 'sessionState': {
              const session = text(op.session)
              usedSessions.add(session)
              const state = sessionDocument(session)
              if (state === 'none' || state === 'closed') results.push(state)
              else results.push({ tabId: symbols.sym(state.tab.id), owns: state.owns })
              break
            }
            case 'callNamesNode':
              results.push(callNamesNode(text(op.command, 'tool'), asObject(op.args)))
              break
            case 'stripTargetArgs':
              results.push(stripAutomationTargetArgs(asObject(op.args)))
              break
            case 'list': {
              const store = storeOf(op.front)
              if (!store) {
                results.push([])
                break
              }
              results.push(normalizeValue(listAutomationDocuments(store), symbols))
              break
            }
            case 'resolve': {
              const optionsObject = asObject(op.options)
              const store = storeOf(op.front)
              if (!store) {
                results.push({ error: 'no tabs' })
                break
              }
              const args = asObject(op.args)
              try {
                const target = resolveAutomationTarget(
                  store,
                  {
                    document_id: translateDocumentId(args.document_id, symbols),
                    page_id: translatePageId(args.page_id, symbols)
                  },
                  {
                    edit: bool(optionsObject.edit),
                    sessionId:
                      typeof optionsObject.sessionId === 'string'
                        ? optionsObject.sessionId
                        : undefined,
                    documentCommand:
                      optionsObject.documentCommand === 'close' ||
                      optionsObject.documentCommand === 'save'
                        ? optionsObject.documentCommand
                        : undefined,
                    namesNode: bool(optionsObject.namesNode),
                    cliFacing: bool(optionsObject.cliFacing),
                    selectionOnly: bool(optionsObject.selectionOnly)
                  }
                )
                const tab = getTabsSnapshot().find((entry) => entry.id === target.documentId)
                results.push({
                  documentId: symbols.sym(target.documentId),
                  documentName: target.documentName,
                  ...(target.path ? { path: target.path } : {}),
                  pageId: tab
                    ? pageSymbol(symbols.sym(tab.id), tab.store as never, target.pageId)
                    : target.pageId,
                  pageName: target.pageName,
                  openedForCall: target.openedForCall === true
                })
              } catch (error) {
                const message = error instanceof Error ? error.message : String(error)
                results.push({ error: normalizeString(message, symbols) })
              }
              break
            }
            case 'agentSessionClosed': {
              const store = storeOf(op.front)
              if (!store) {
                results.push({ error: 'no tabs' })
                break
              }
              const reply = await handlers.handleRequest(
                store,
                'agent_session_closed',
                asObject(op.args)
              )
              results.push({ reply })
              break
            }
            case 'handleCommand': {
              const store = storeOf(op.front)
              if (!store) {
                results.push({ error: 'no tabs' })
                break
              }
              try {
                const reply = await handlers.handleRequest(
                  store,
                  text(op.command),
                  asObject(op.args)
                )
                results.push({ reply })
              } catch (error) {
                results.push({ error: error instanceof Error ? error.message : String(error) })
              }
              break
            }
            default:
              results.push({ error: `unknown op ${kind}` })
          }
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error)
          results.push({ error: normalizeString(message, symbols) })
        }
      }
    } finally {
      globalThis.setTimeout = realSetTimeout
      globalThis.clearTimeout = realClearTimeout
      forgetSessions()
    }
    return { results }
  })()
}

/// --- dispatcher ------------------------------------------------------------------------------

async function runScript(script: JsonObject): Promise<unknown> {
  switch (text(script.op)) {
    case 'sessionOfTabs': {
      const tabs = fakeTabsFromJson(script.tabs) as never
      return sessionToJson(sessionOfTabs(tabs, text(script.activeTabId)))
    }
    case 'rememberSessionTabs': {
      // `rememberSessionTabs` writes only on Tauri; the pure result is the same computation.
      const tabs = fakeTabsFromJson(script.tabs) as never
      const current = sessionOfTabs(tabs, text(script.activeTabId))
      const preserved = list(script.preserved).map((entry) => asObject(entry))
      const opened = new Set(current.tabs.map((entry) => entry.path))
      const kept = preserved
        .filter((entry) => !opened.has(text(entry.path)))
        .map((entry) => ({
          path: text(entry.path),
          ...(entry.pageId !== undefined ? { pageId: text(entry.pageId) } : {}),
          ...(entry.notified !== undefined ? { notified: bool(entry.notified) } : {})
        }))
      return sessionToJson({
        tabs: [...current.tabs, ...kept],
        activeIndex: current.activeIndex
      })
    }
    case 'withHomePinned': {
      const tabs = list(script.tabs).map((entry) => asObject(entry)) as { id: string; isHome: boolean }[]
      const home = asObject(script.home)
      const pinned = withHomePinned(
        tabs.map((entry) => ({
          ...entry,
          store: {} as never,
          kind: entry.isHome ? ('home' as const) : ('document' as const)
        })),
        () => ({
          id: text(home.id, 'new-home'),
          isHome: true,
          store: {} as never,
          kind: 'home' as const
        })
      )
      return pinned.map((entry) => ({ id: entry.id, isHome: entry.kind === 'home' }))
    }
    case 'readAgentSession':
      return readAgentSession(script.value)
    case 'resolveRecentFilesLimit':
      return resolveRecentFilesLimit(script.value)
    case 'isRecentFilesSort':
      return isRecentFilesSort(script.value)
    case 'sortRecentDocuments':
      return sortRecentDocuments(
        list(script.documents) as never,
        text(script.sort, 'last-used') as never,
        text(script.locale, 'en')
      )
    case 'readStoredRecentDocuments':
      return readStoredRecentDocuments(text(script.raw))
    case 'matchingRecentFiles':
      return matchingRecentFiles(
        list(script.documents) as never,
        text(script.query),
        text(script.locale, 'en')
      )
    case 'recentStore':
      return runRecentStore(script)
    case 'parseAppPreferences':
      return parseAppPreferences(script.value)
    case 'readStoredAppPreferences':
      return readStoredAppPreferences(text(script.raw))
    case 'appPreferencesDefaults':
      return structuredClone(DEFAULT_APP_PREFERENCES)
    case 'resolveAppTheme':
      return resolveAppTheme(script.setting, bool(script.prefersDark))
    case 'automationSettings':
      return runAutomationSettings(script)
    case 'isFigArchiveName':
      return isFigArchiveName(text(script.name))
    case 'documentFileName':
      return documentFileName(text(script.name), text(script.kind, 'design') as never)
    case 'documentPathFor':
      return documentPathFor(text(script.path), text(script.kind, 'design') as never)
    case 'documentNameFromFigPath':
      return documentNameFromFigPath(text(script.path))
    case 'downloadNameFromPath':
      return downloadNameFromPath(text(script.path))
    case 'figDownloadName':
      return figDownloadName(text(script.fileName), text(script.sourceFormat))
    case 'filename':
      return filename(text(script.path))
    case 'basename':
      return basename(text(script.path))
    case 'dirname':
      return dirname(text(script.path))
    case 'join':
      return join(text(script.dir), text(script.file))
    case 'readAgentSessionFromHandlers':
      return { agent: readAgentSession(script.value) === null ? null : readAgentSession(script.value) }
    case 'registry':
      return runRegistryScript(script)
    default:
      return { error: 'unknown op' }
  }
}

export async function runAppDocumentsScript(script: string): Promise<string> {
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
