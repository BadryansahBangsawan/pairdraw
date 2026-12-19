/**
 * Parity driver for the `ui-commands` unit: the menu schema (`src/app/shell/menu/schema.ts`),
 * the shortcut registry (`src/app/shell/keyboard/*`), the shortcut token/platform helpers
 * (`packages/vue/src/editor/commands`), and the menu's enablement and checked-state rules
 * (`src/app/shell/menu/app-menu.ts`, `features.ts`).
 *
 * The app modules that read Vue stores and the DOM are replaced with mocks under `./mocks` that
 * record what a handler did; the menu schema, shortcut registry, token helpers, focus rules,
 * tinykeys and happy-dom are the real TS code. A fresh happy-dom window per `resolveKey` call
 * makes each recorded key dispatch independent.
 */
import { registerHooks } from 'node:module'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

import { Window } from 'happy-dom'

import { fakeStore } from './mocks/active-store.ts'
import { clearLog, log, resetUi, ui } from './mocks/runtime.ts'
import {
  validateAppMenuShortcut,
  validateAppMenuShortcuts,
  validateFormatShortcut,
  validateIdScript,
  validateMenuState,
  validateNudgeDistance,
  validateNudgeForKey,
  validatePlatformShortcut,
  validateReservedScript,
  validateResolveKey,
  validateRunNodeEditKey,
  validateShortcutNull,
  validateShortcutSheet,
  validateToolAfterZoom
} from './validate.ts'

const here = fileURLToPath(new URL('.', import.meta.url))
const mocks = join(here, 'mocks')
const repoRoot = resolve(here, '../../..')

const mockModules: Record<string, string> = {
  '@/app/editor/active-store': 'active-store.ts',
  '@/app/editor/links': 'links.ts',
  '@/app/settings/preferences/apply': 'preferences-apply.ts',
  '@/app/settings/preferences/store': 'preferences-store.ts',
  '@/app/settings/dialog': 'settings-dialog.ts',
  '@/app/shell/side-panels': 'side-panels.ts',
  '@/app/shell/theme': 'theme.ts',
  '@pairdraw/vue/i18n': 'i18n.ts',
  '@pairdraw/vue/editor/commands': 'editor-commands.ts',
  '@/app/tabs': 'tabs.ts',
  '@/app/cloud/integration': 'cloud-integration.ts',
  '@/app/storage/save-to/session': 'save-to-session.ts',
  '@/app/tauri/env': 'tauri-env.ts',
  '@/app/demo/document': 'demo-document.ts',
  '@/app/shell/menu/use': 'menu-use.ts',
  '@/app/shell/menu/actions/editor': 'actions-editor.ts',
  '@/app/shell/menu/actions/selection': 'actions-selection.ts',
  '@/app/editor/clipboard/paste/replace': 'clipboard-paste-replace.ts',
  '@/app/editor/clipboard/png': 'clipboard-png.ts',
  '@/app/editor/clipboard/properties': 'clipboard-properties.ts',
  '@/app/editor/layers/find': 'layers-find.ts',
  '@/app/editor/place/dialog': 'place-dialog.ts',
  '@/app/editor/selection/rename-dialog': 'rename-dialog.ts',
  '@/app/presence/cursor-motion': 'cursor-motion.ts',
  '@/app/slides/present': 'present.ts',
  '@/app/comments/use': 'comments-use.ts',
  '@pairdraw/vue/canvas': 'vue-canvas.ts',
  '@/app/shell/keyboard/auto-layout': 'auto-layout.ts',
  '@/app/editor/session': 'editor-session.ts'
}

let tinykeysFlavor = 'mac'
const tinykeysModule = join(repoRoot, 'node_modules/tinykeys/dist/tinykeys.module.js')
const iconStub = pathToFileURL(join(mocks, 'icon.ts')).href

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith('~icons/')) return { url: iconStub, shortCircuit: true }
    const file = mockModules[specifier]
    if (file) return { url: pathToFileURL(join(mocks, file)).href, shortCircuit: true }
    if (specifier === 'tinykeys') {
      const url = pathToFileURL(tinykeysModule).href
      return { url: tinykeysFlavor === 'mac' ? url : `${url}?flavor=${tinykeysFlavor}`, shortCircuit: true }
    }
    return next(specifier, context)
  },
  load(url, context, next) {
    if (url.endsWith('.vue')) return { format: 'module', source: 'export default {}', shortCircuit: true }
    return next(url, context)
  }
})

const MAC_UA = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36'
const LINUX_UA = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36'

function installWindow(w: Window, platform: 'mac' | 'other'): void {
  const ww = w as unknown as Record<string, unknown>
  const globals = [
    'document',
    'HTMLElement',
    'HTMLInputElement',
    'HTMLTextAreaElement',
    'HTMLButtonElement',
    'HTMLCanvasElement',
    'KeyboardEvent',
    'PointerEvent',
    'Event',
    'Element',
    'Node',
    'location',
    'localStorage',
    'sessionStorage',
    'history',
    'CustomEvent',
    'MouseEvent',
    'FocusEvent',
    'DOMRect',
    'SVGElement',
    'DocumentFragment',
    'MutationObserver'
  ]
  for (const key of globals) {
    const value = ww[key]
    if (value !== undefined) {
      Object.defineProperty(globalThis, key, { value, configurable: true, writable: true })
    }
  }
  const raf = (w as unknown as { requestAnimationFrame: (cb: FrameRequestCallback) => number }).requestAnimationFrame?.bind(w)
  if (raf) Object.defineProperty(globalThis, 'requestAnimationFrame', { value: raf, configurable: true, writable: true })
  const caf = (w as unknown as { cancelAnimationFrame: (id: number) => void }).cancelAnimationFrame?.bind(w)
  if (caf) Object.defineProperty(globalThis, 'cancelAnimationFrame', { value: caf, configurable: true, writable: true })
  const gcs = w.getComputedStyle.bind(w)
  Object.defineProperty(globalThis, 'getComputedStyle', { value: gcs, configurable: true, writable: true })
  Object.defineProperty(globalThis, 'window', { value: w, configurable: true, writable: true })
  const nav = w.navigator
  Object.defineProperty(globalThis, 'navigator', { value: nav, configurable: true, writable: true })
  Object.defineProperty(nav, 'platform', {
    value: platform === 'mac' ? 'MacIntel' : 'Linux x86_64',
    configurable: true
  })
  Object.defineProperty(nav, 'userAgent', {
    value: platform === 'mac' ? MAC_UA : LINUX_UA,
    configurable: true
  })
}

function setUserAgent(userAgent: string): void {
  Object.defineProperty(globalThis.navigator, 'userAgent', { value: userAgent, configurable: true })
}

function useDefaultUserAgent(): void {
  setUserAgent(MAC_UA)
}

const initWindow = new Window({ url: 'https://local.test/' })
installWindow(initWindow, 'mac')

const schemaModule = await import('../../../src/app/shell/menu/schema.ts')
const menuShortcutModule = await import('../../../src/app/shell/menu/shortcut.ts')
const selectionGateModule = await import('../../../src/app/shell/menu/selection-gate.ts')
const featuresModule = await import('../../../src/app/shell/menu/features.ts')
const appMenuModule = await import('../../../src/app/shell/menu/app-menu.ts')
const commandRegistryModule = await import('../../../packages/vue/src/editor/commands/registry.ts')
const commandShortcutModule = await import('../../../packages/vue/src/editor/commands/shortcut.ts')
const layoutModule = await import('../../../src/app/shell/keyboard/layout.ts')
const reservedModule = await import('../../../src/app/shell/keyboard/reserved.ts')
const nudgingModule = await import('../../../src/app/shell/keyboard/nudging.ts')
const zoomToolModule = await import('../../../src/app/shell/keyboard/zoom-tool.ts')
const nodeEditModule = await import('../../../src/app/shell/keyboard/node-edit.ts')
const sheetModule = await import('../../../src/app/shell/keyboard/sheet.ts')
const autoLayoutModule = await import('../../../src/app/shell/keyboard/auto-layout.ts')
const constantsModule = await import('../../../src/constants.ts')
const registryModule = await import('../../../src/app/shell/keyboard/registry.ts')

let otherRegistryModule: typeof registryModule | null = null
try {
  installWindow(initWindow, 'other')
  tinykeysFlavor = 'other'
  otherRegistryModule = (await import(
    /* @vite-ignore */ '../../../src/app/shell/keyboard/registry.ts?flavor=other'
  )) as typeof registryModule
} catch {
  otherRegistryModule = null
}
tinykeysFlavor = 'mac'
installWindow(initWindow, 'mac')

function parseScript(script: string): Record<string, unknown> {
  const parsed: unknown = JSON.parse(script)
  if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error('script must be a JSON object')
  }
  return parsed as Record<string, unknown>
}

function canonical(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical)
  if (value !== null && typeof value === 'object') {
    const source = value as Record<string, unknown>
    const out: Record<string, unknown> = {}
    for (const key of Object.keys(source).sort()) out[key] = canonical(source[key])
    return out
  }
  return value
}

function json(value: unknown): string {
  const text = JSON.stringify(canonical(value))
  return text === undefined ? 'null' : text
}

function findMenuEntry(id: string): Record<string, unknown> | undefined {
  const visit = (entries: readonly Record<string, unknown>[]): Record<string, unknown> | undefined => {
    for (const entry of entries) {
      if (entry.id === id) return entry
      const sub = entry.sub as readonly Record<string, unknown>[] | undefined
      if (sub) {
        const found = visit(sub)
        if (found) return found
      }
    }
    return undefined
  }
  const groups = schemaModule.APP_MENU_SCHEMA as readonly {
    items: readonly Record<string, unknown>[]
  }[]
  for (const group of groups) {
    const found = visit(group.items)
    if (found) return found
  }
  return (schemaModule.APP_MENU_APP_ITEMS as readonly Record<string, unknown>[]).find(
    (entry) => entry.id === id
  )
}

export function menuSchema(): string {
  return json({ groups: schemaModule.APP_MENU_SCHEMA, appItems: schemaModule.APP_MENU_APP_ITEMS })
}

export function appMenuShortcuts(script: string): string {
  const parsed = parseScript(script)
  validateAppMenuShortcuts(parsed)
  const groups = parsed.groups as Parameters<typeof menuShortcutModule.appMenuShortcuts>[0]
  return json(menuShortcutModule.appMenuShortcuts(groups))
}

export function appMenuShortcut(script: string): string {
  const parsed = parseScript(script)
  validateAppMenuShortcut(parsed)
  const id = parsed.id as string
  useDefaultUserAgent()
  return json({ value: menuShortcutModule.appMenuShortcut(id) ?? null })
}

export function platformShortcut(script: string): string {
  const parsed = parseScript(script)
  validatePlatformShortcut(parsed)
  const { id, entry, userAgent } = parsed as {
    id?: string
    entry?: Record<string, unknown>
    userAgent?: string
  }
  useDefaultUserAgent()
  if (userAgent !== undefined) setUserAgent(userAgent)
  const target = entry ?? (typeof id === 'string' ? findMenuEntry(id) : undefined)
  if (!target) return json({ value: null })
  const value = menuShortcutModule.platformShortcut(
    target as unknown as Parameters<typeof menuShortcutModule.platformShortcut>[0]
  )
  return json({ value: value ?? null })
}

export function shortcutTokenToTinykeys(script: string): string {
  const parsed = parseScript(script)
  validateShortcutNull(parsed)
  const shortcut = parsed.shortcut as string | null
  return json({ value: menuShortcutModule.shortcutTokenToTinykeys(shortcut ?? undefined) ?? null })
}

export function shortcutTokenToAccelerator(script: string): string {
  const parsed = parseScript(script)
  validateShortcutNull(parsed)
  const shortcut = parsed.shortcut as string | null
  return json({ value: menuShortcutModule.shortcutTokenToAccelerator(shortcut ?? undefined) ?? null })
}

export function formatShortcut(script: string): string {
  const parsed = parseScript(script)
  validateFormatShortcut(parsed)
  const { shortcut, platform, userAgent } = parsed as {
    shortcut: string | null
    platform?: 'mac' | 'windows' | 'linux' | null
    userAgent?: string
  }
  useDefaultUserAgent()
  if (userAgent !== undefined) setUserAgent(userAgent)
  const value = commandShortcutModule.formatShortcut(
    shortcut ?? undefined,
    platform ?? undefined
  )
  return json({ value: value ?? null })
}

export function shortcutPlatform(userAgent: string): string {
  return commandShortcutModule.shortcutPlatform(userAgent)
}

export function appMenuShortcutLabel(script: string): string {
  const parsed = parseScript(script)
  validateIdScript(parsed)
  const { id, userAgent } = parsed as { id: string; userAgent?: string }
  useDefaultUserAgent()
  if (userAgent !== undefined) setUserAgent(userAgent)
  return json({ value: menuShortcutModule.appMenuShortcutLabel(id) ?? null })
}

export function appMenuTinykeysShortcut(script: string): string {
  const parsed = parseScript(script)
  validateIdScript(parsed)
  const id = parsed.id as string
  useDefaultUserAgent()
  return json({ value: menuShortcutModule.appMenuTinykeysShortcut(id) ?? null })
}

export function appMenuAccelerator(script: string): string {
  const parsed = parseScript(script)
  validateIdScript(parsed)
  const { id, userAgent } = parsed as { id: string; userAgent?: string }
  useDefaultUserAgent()
  if (userAgent !== undefined) setUserAgent(userAgent)
  return json({ value: menuShortcutModule.appMenuAccelerator(id) ?? null })
}

export function editorCommandMetadata(script: string): string {
  const parsed = parseScript(script)
  validateIdScript(parsed)
  const id = parsed.id as string
  const metadata = commandRegistryModule.editorCommandMetadata(
    id as Parameters<typeof commandRegistryModule.editorCommandMetadata>[0]
  )
  return json({ value: metadata ?? null })
}

export function editorCommandMetadataAll(): string {
  return json(commandRegistryModule.EDITOR_COMMAND_METADATA)
}

export function menuItemsNeedingSelection(): string {
  return json([...selectionGateModule.MENU_ITEMS_NEEDING_SELECTION])
}

export function shortcutConstants(): string {
  return json({
    removeAutoLayout: autoLayoutModule.REMOVE_AUTO_LAYOUT_SHORTCUT,
    shortcutSheet: sheetModule.SHORTCUT_SHEET_SHORTCUT,
    shortcutSheetKeybindings: sheetModule.SHORTCUT_SHEET_KEYBINDINGS,
    extraExportFormatsIncluded: constantsModule.EXTRA_EXPORT_FORMATS_INCLUDED
  })
}

export function shortcutCode(key: string, code: string): string {
  return layoutModule.shortcutCode({ key, code })
}

export function isReservedModShortcut(script: string): boolean {
  const parsed = parseScript(script)
  validateReservedScript(parsed)
  const event = parsed as {
    key: string
    code: string
    metaKey?: boolean
    ctrlKey?: boolean
    altKey?: boolean
    shiftKey?: boolean
  }
  return reservedModule.isReservedModShortcut(event as unknown as KeyboardEvent)
}

export function nudgeDistance(script: string): number {
  const parsed = parseScript(script)
  validateNudgeDistance(parsed)
  const { large, nudge } = parsed as {
    large: boolean
    nudge?: { small: number; large: number }
  }
  if (nudge) {
    ui.nudge = { small: nudge.small, large: nudge.large }
    return nudgingModule.nudgeDistance(large, nudge)
  }
  ui.nudge = { small: 1, large: 10 }
  return nudgingModule.nudgeDistance(large)
}

export function nudgeForKey(script: string): string {
  const raw = parseScript(script)
  validateNudgeForKey(raw)
  const parsed = raw as {
    state: {
      documentKind: 'design' | 'board'
      canvasView: { id: string; revision?: number }
      hostRestrictions: { readOnly?: boolean; comments?: boolean }
      selectedIds?: string[]
      editingTextId?: string | null
    }
    event: {
      code: string
      shiftKey?: boolean
      metaKey?: boolean
      ctrlKey?: boolean
      altKey?: boolean
    }
    nudge?: { small: number; large: number }
  }
  const state = {
    documentKind: parsed.state.documentKind,
    canvasView: parsed.state.canvasView,
    hostRestrictions: parsed.state.hostRestrictions,
    selectedIds: new Set(parsed.state.selectedIds ?? []),
    editingTextId: parsed.state.editingTextId ?? null
  }
  const event = {
    code: parsed.event.code,
    shiftKey: parsed.event.shiftKey === true,
    metaKey: parsed.event.metaKey === true,
    ctrlKey: parsed.event.ctrlKey === true,
    altKey: parsed.event.altKey === true
  }
  if (parsed.nudge) ui.nudge = { small: parsed.nudge.small, large: parsed.nudge.large }
  else ui.nudge = { small: 1, large: 10 }
  const value = parsed.nudge
    ? nudgingModule.nudgeForKey(
        state as Parameters<typeof nudgingModule.nudgeForKey>[0],
        event,
        parsed.nudge
      )
    : nudgingModule.nudgeForKey(
        state as Parameters<typeof nudgingModule.nudgeForKey>[0],
        event
      )
  return json({ value: value ?? null })
}

export function toolAfterZoomKey(script: string): string {
  const parsed = parseScript(script)
  validateToolAfterZoom(parsed)
  const { toolBefore, activeTool, heldMs, zoomed } = parsed as {
    toolBefore: string | null
    activeTool: string
    heldMs: number
    zoomed: boolean
  }
  const value = zoomToolModule.toolAfterZoomKey(
    toolBefore as Parameters<typeof zoomToolModule.toolAfterZoomKey>[0],
    activeTool as Parameters<typeof zoomToolModule.toolAfterZoomKey>[1],
    heldMs,
    zoomed
  )
  return json({ value: value ?? null })
}

export function runNodeEditKey(script: string): string {
  resetUi()
  clearLog()
  const raw = parseScript(script)
  validateRunNodeEditKey(raw)
  const parsed = raw as {
    state: {
      documentKind: 'design' | 'board'
      canvasView: { id: string; revision?: number }
      hostRestrictions: { readOnly?: boolean; comments?: boolean }
      editingTextId?: string | null
      numberFieldFocused?: boolean
      cutTool?: boolean
      nodeEdit?: boolean
    }
    event: {
      key?: string
      code: string
      metaKey?: boolean
      ctrlKey?: boolean
      altKey?: boolean
      shiftKey?: boolean
      repeat?: boolean
    }
    onCanvas?: boolean
    nudge?: { small: number; large: number }
  }
  ui.store.documentKind = parsed.state.documentKind
  ui.store.canvasView = parsed.state.canvasView
  ui.store.hostRestrictions = parsed.state.hostRestrictions
  ui.store.editingTextId = parsed.state.editingTextId ?? null
  ui.store.numberFieldFocused = parsed.state.numberFieldFocused === true
  const editState =
    parsed.state.nodeEdit === false
      ? null
      : {
          cutTool: parsed.state.cutTool === true,
          selectedVertexIndices: new Set<number>(),
          selectedSegmentIndices: new Set<number>(),
          selectedHandles: new Set<string>()
        }
  const store = {
    state: { ...ui.store, nodeEditState: editState },
    nodeEditJoinEndpoints: () => log('node:joinEndpoints'),
    nodeEditNudgeSelected: (dx: number, dy: number, first: boolean) =>
      log(`node:nudgeSelected:${dx}:${dy}:${first}`),
    nodeEditSetCutTool: (on: boolean) => log(`node:setCutTool:${on}`)
  }
  if (parsed.nudge) ui.nudge = { small: parsed.nudge.small, large: parsed.nudge.large }
  const event = {
    key: parsed.event.key ?? '',
    code: parsed.event.code,
    metaKey: parsed.event.metaKey === true,
    ctrlKey: parsed.event.ctrlKey === true,
    altKey: parsed.event.altKey === true,
    shiftKey: parsed.event.shiftKey === true,
    repeat: parsed.event.repeat === true
  }
  const value = nodeEditModule.runNodeEditKey(
    store as unknown as Parameters<typeof nodeEditModule.runNodeEditKey>[0],
    event as unknown as KeyboardEvent,
    parsed.onCanvas ?? true
  )
  return json({ value, calls: [...ui.log] })
}

export function shortcutSheet(script: string): string {
  const raw = parseScript(script)
  validateShortcutSheet(raw)
  const parsed = raw as {
    op: string
    entries?: unknown[]
    sections?: unknown[]
    shortcut?: string
    query?: string
  }
  switch (parsed.op) {
    case 'constants':
      return json({
        shortcut: sheetModule.SHORTCUT_SHEET_SHORTCUT,
        keybindings: sheetModule.SHORTCUT_SHEET_KEYBINDINGS
      })
    case 'menuEntries':
      return json(
        sheetModule.menuShortcutEntries(
          (parsed.entries ?? []) as Parameters<typeof sheetModule.menuShortcutEntries>[0]
        )
      )
    case 'sections':
      return json(
        sheetModule.shortcutSheetSections(
          (parsed.sections ?? []) as Parameters<typeof sheetModule.shortcutSheetSections>[0]
        )
      )
    case 'keyGroups':
      return json(sheetModule.shortcutKeyGroups(parsed.shortcut ?? ''))
    case 'filter':
      return json(
        sheetModule.filterShortcutSheet(
          (parsed.sections ?? []) as Parameters<typeof sheetModule.filterShortcutSheet>[0],
          parsed.query ?? ''
        )
      )
    default:
      throw new Error(`unknown shortcutSheet op: ${parsed.op}`)
  }
}

interface MenuStateInput {
  hasWritableSource?: boolean
  cloudBinding?: boolean
  canStartShaderMode?: boolean
  textLinkTargets?: number
  replaceableInstanceLayers?: number
  canAutoArrangeNodes?: boolean
  visiblePaneCount?: number
  maxVisiblePanes?: number
  profilerHudVisible?: boolean
  commentsShowOnCanvas?: boolean
  layersPanelOpen?: boolean
  designPanelOpen?: boolean
  theme?: 'light' | 'dark' | 'auto'
  locale?: string
  availableLocales?: string[]
  localeLabels?: Record<string, string>
  otherPages?: { id: string; name: string }[]
  commandEnabled?: Record<string, boolean>
  documentKind?: 'design' | 'board'
  canvasView?: { id: string; revision?: number }
  hostRestrictions?: { readOnly?: boolean; comments?: boolean }
  selectedIds?: string[]
  selectedNodes?: { type: string }[]
  nodes?: Record<string, { layoutMode?: string }>
  editingTextId?: string | null
  numberFieldFocused?: boolean
  showRulers?: boolean
  showAnnotations?: boolean | null
  showPixelGrid?: boolean | null
  showLayoutGrids?: boolean | null
  showRemoteCursors?: boolean
  showUI?: boolean
  snappingPreferences?: { geometry: boolean; objects: boolean; pixelGrid: boolean }
  autosaveEnabled?: boolean
  activeTool?: string
  zoom?: number
  panX?: number
  panY?: number
}

function applyState(input: Partial<MenuStateInput>): void {
  const s = input
  if (s.hasWritableSource !== undefined) ui.hasWritableSource = s.hasWritableSource
  if (s.cloudBinding !== undefined) ui.cloudBinding = s.cloudBinding
  if (s.canStartShaderMode !== undefined) ui.canStartShaderMode = s.canStartShaderMode
  if (s.textLinkTargets !== undefined) ui.textLinkTargets = s.textLinkTargets
  if (s.replaceableInstanceLayers !== undefined)
    ui.replaceableInstanceLayers = s.replaceableInstanceLayers
  if (s.canAutoArrangeNodes !== undefined) ui.canAutoArrangeNodes = s.canAutoArrangeNodes
  if (s.visiblePaneCount !== undefined) ui.visiblePaneCount = s.visiblePaneCount
  if (s.maxVisiblePanes !== undefined) ui.maxVisiblePanes = s.maxVisiblePanes
  if (s.profilerHudVisible !== undefined) ui.profilerHudVisible = s.profilerHudVisible
  if (s.commentsShowOnCanvas !== undefined) ui.commentsShowOnCanvas = s.commentsShowOnCanvas
  if (s.layersPanelOpen !== undefined) ui.layersPanelOpen = s.layersPanelOpen
  if (s.designPanelOpen !== undefined) ui.designPanelOpen = s.designPanelOpen
  if (s.theme !== undefined) ui.theme = s.theme
  if (s.locale !== undefined) ui.locale = s.locale
  if (s.availableLocales !== undefined) ui.availableLocales = s.availableLocales
  if (s.localeLabels !== undefined) ui.localeLabels = s.localeLabels
  if (s.otherPages !== undefined) ui.otherPages = s.otherPages
  if (s.commandEnabled !== undefined) ui.commandEnabled = s.commandEnabled
  if (s.documentKind !== undefined) ui.store.documentKind = s.documentKind
  if (s.canvasView !== undefined) ui.store.canvasView = s.canvasView
  if (s.hostRestrictions !== undefined) ui.store.hostRestrictions = s.hostRestrictions
  if (s.selectedIds !== undefined) ui.store.selectedIds = new Set(s.selectedIds)
  if (s.selectedNodes !== undefined) ui.store.selectedNodes = s.selectedNodes
  if (s.nodes !== undefined) ui.store.nodes = s.nodes
  if (s.editingTextId !== undefined) ui.store.editingTextId = s.editingTextId
  if (s.numberFieldFocused !== undefined) ui.store.numberFieldFocused = s.numberFieldFocused
  if (s.showRulers !== undefined) ui.store.showRulers = s.showRulers
  if (s.showAnnotations !== undefined)
    ui.store.showAnnotations = s.showAnnotations === null ? undefined : s.showAnnotations
  if (s.showPixelGrid !== undefined)
    ui.store.showPixelGrid = s.showPixelGrid === null ? undefined : s.showPixelGrid
  if (s.showLayoutGrids !== undefined)
    ui.store.showLayoutGrids = s.showLayoutGrids === null ? undefined : s.showLayoutGrids
  if (s.showRemoteCursors !== undefined) ui.store.showRemoteCursors = s.showRemoteCursors
  if (s.showUI !== undefined) ui.store.showUI = s.showUI
  if (s.snappingPreferences !== undefined) ui.store.snappingPreferences = s.snappingPreferences
  if (s.autosaveEnabled !== undefined) ui.store.autosaveEnabled = s.autosaveEnabled
  if (s.activeTool !== undefined) ui.store.activeTool = s.activeTool
  if (s.zoom !== undefined) ui.store.zoom = s.zoom
  if (s.panX !== undefined) ui.store.panX = s.panX
  if (s.panY !== undefined) ui.store.panY = s.panY
}

interface SerializedEntry {
  separator?: true
  menuId?: string | null
  label?: string
  shortcut?: string | null
  disabled?: boolean | null
  checked?: boolean | null
  sub?: SerializedEntry[]
}

function serializeMenuEntry(entry: {
  separator?: boolean
  menuId?: string
  label?: string
  shortcut?: string
  disabled?: boolean
  checked?: boolean
  sub?: readonly unknown[]
}): SerializedEntry {
  if (entry.separator) return { separator: true }
  const out: SerializedEntry = {
    menuId: entry.menuId ?? null,
    label: entry.label ?? '',
    shortcut: typeof entry.shortcut === 'string' ? entry.shortcut : null,
    disabled: typeof entry.disabled === 'boolean' ? entry.disabled : null,
    checked: typeof entry.checked === 'boolean' ? entry.checked : null
  }
  if (Array.isArray(entry.sub)) {
    out.sub = entry.sub.map((child) => serializeMenuEntry(child as Parameters<typeof serializeMenuEntry>[0]))
  }
  return out
}

export function menuState(script: string): string {
  const raw = parseScript(script)
  validateMenuState(raw)
  const parsed = raw as {
    op: string
    state?: Partial<MenuStateInput>
    userAgent?: string
  }
  resetUi()
  applyState(parsed.state ?? {})
  useDefaultUserAgent()
  if (parsed.userAgent !== undefined) setUserAgent(parsed.userAgent)
  if (parsed.op === 'topMenus') {
    const { topMenus } = appMenuModule.useAppMenu()
    const groups = topMenus.value
    return json(
      groups.map((group) => ({
        label: group.label,
        items: group.items.map((entry) => serializeMenuEntry(entry as Parameters<typeof serializeMenuEntry>[0]))
      }))
    )
  }
  if (parsed.op === 'featureAvailable') {
    return json({
      localFile: featuresModule.menuFeatureAvailable('local-file'),
      cloudDocument: featuresModule.menuFeatureAvailable('cloud-document'),
      none: featuresModule.menuFeatureAvailable(undefined)
    })
  }
  throw new Error(`unknown menuState op: ${parsed.op}`)
}

interface KeyPressSetup extends Partial<MenuStateInput> {
  inputFocused?: boolean
  showsDocument?: boolean
  viewportCenter?: { x: number; y: number }
  nudge?: { small: number; large: number }
  focus?:
    | 'body'
    | 'canvas'
    | 'input'
    | 'textarea'
    | 'contenteditable'
    | 'canvas-text-input'
    | 'button'
  overlay?:
    | 'none'
    | 'dialog'
    | 'menu'
    | 'listbox'
    | 'picker'
    | 'dismissable'
    | 'closed-dialog'
    | 'hidden-dialog'
    | 'picker-dismissable'
    | 'picker-inside-dismissable'
  origin?: 'target' | 'overlay'
}

interface KeyEventScript {
  type?: 'keydown' | 'keyup' | 'pointerdown' | 'pointerup' | 'focusin'
  key?: string
  code?: string
  meta?: boolean
  ctrl?: boolean
  alt?: boolean
  shift?: boolean
  repeat?: boolean
  button?: number
  setup?: KeyPressSetup
}

export function resolveKey(script: string): string {
  const raw = parseScript(script)
  validateResolveKey(raw)
  const parsed = raw as {
    platform?: 'mac' | 'other'
    userAgent?: string
    events: KeyEventScript[]
  }
  const platform = parsed.platform === 'other' ? 'other' : 'mac'
  const module = platform === 'other' && otherRegistryModule ? otherRegistryModule : registryModule
  if (platform === 'other' && !otherRegistryModule) {
    throw new Error('the non-mac registry flavor was not loaded')
  }
  const w = new Window({ url: 'https://local.test/' })
  installWindow(w, platform)
  if (parsed.userAgent !== undefined) setUserAgent(parsed.userAgent)
  resetUi()
  const inputFocused = { value: false }
  const options = {
    inputFocused,
    store: fakeStore,
    runCommand: (id: string) => log(`command:${id}`),
    actions: new Proxy({} as Record<string, (...args: unknown[]) => void>, {
      get: (_target, property) => {
        const name = String(property)
        return (...args: unknown[]) => {
          const suffix = args.length > 0 ? `:${args.map((arg) => String(arg)).join(',')}` : ''
          log(`action:${name}${suffix}`)
        }
      }
    }),
    openFileDialog: () => log('option:openFileDialog'),
    closeActiveTab: () => log('option:closeActiveTab'),
    createTab: () => log('option:createTab'),
    openNewFileTab: () => log('option:openNewFileTab'),
    switchAdjacentTab: (step: number) => log(`option:switchAdjacentTab:${step}`)
  }
  module.registerKeyboardShortcuts(
    options as unknown as Parameters<typeof module.registerKeyboardShortcuts>[0]
  )

  const doc = w.document
  const body = doc.body as unknown as { innerHTML: string; appendChild: (el: unknown) => void }
  body.innerHTML = ''
  const focusElements = new Map<string, ReturnType<typeof doc.createElement>>()
  let overlayElement: ReturnType<typeof doc.createElement> | null = null
  const results: { effects: string[]; prevented: boolean }[] = []
  for (const item of parsed.events) {
    const setup = item.setup ?? {}
    clearLog()
    sheetModule.shortcutSheetOpen.value = false
    applyState(setup)
    const focus = setup.focus ?? 'body'
    const focusIsText =
      focus === 'input' || focus === 'textarea' || focus === 'contenteditable' || focus === 'canvas-text-input'
    inputFocused.value = setup.inputFocused !== undefined ? setup.inputFocused : focusIsText
    if (setup.showsDocument !== undefined) ui.showsDocument = setup.showsDocument
    if (setup.viewportCenter !== undefined) ui.viewportCenter = setup.viewportCenter
    if (setup.nudge !== undefined) ui.nudge = setup.nudge

    if (overlayElement) {
      overlayElement.remove()
      overlayElement = null
    }
    const overlay = setup.overlay ?? 'none'
    if (overlay !== 'none') {
      const el = doc.createElement('div')
      if (overlay === 'dialog') el.setAttribute('role', 'dialog')
      else if (overlay === 'menu') el.setAttribute('role', 'menu')
      else if (overlay === 'listbox') el.setAttribute('role', 'listbox')
      else if (overlay === 'picker') el.setAttribute('data-picker-content', '')
      else if (overlay === 'dismissable') el.setAttribute('data-dismissable-layer', '')
      else if (overlay === 'closed-dialog') {
        el.setAttribute('role', 'dialog')
        el.setAttribute('data-state', 'closed')
      } else if (overlay === 'hidden-dialog') {
        el.setAttribute('role', 'dialog')
        el.setAttribute('style', 'visibility: hidden')
      } else if (overlay === 'picker-dismissable') {
        el.setAttribute('data-dismissable-layer', '')
        el.setAttribute('data-picker-content', '')
      } else if (overlay === 'picker-inside-dismissable') {
        el.setAttribute('data-dismissable-layer', '')
        const picker = doc.createElement('div')
        picker.setAttribute('data-picker-content', '')
        el.appendChild(picker)
      }
      body.appendChild(el)
      overlayElement = el
    }

    let target: ReturnType<typeof doc.createElement> = doc.body
    if (focus === 'body') {
      const active = doc.activeElement
      if (active && active !== doc.body && 'blur' in active && typeof active.blur === 'function') active.blur()
    }
    if (focus !== 'body') {
      let el = focusElements.get(focus)
      if (!el) {
        if (focus === 'canvas') {
          el = doc.createElement('canvas')
          body.appendChild(el)
        } else if (focus === 'button') {
          el = doc.createElement('button')
          body.appendChild(el)
        } else if (focus === 'canvas-text-input') {
          el = doc.createElement('textarea')
          el.setAttribute('data-canvas-text-input', '')
          body.appendChild(el)
        } else if (focus === 'textarea') {
          el = doc.createElement('textarea')
          body.appendChild(el)
        } else if (focus === 'input') {
          el = doc.createElement('input')
          body.appendChild(el)
        } else {
          el = doc.createElement('div')
          el.setAttribute('contenteditable', 'true')
          body.appendChild(el)
        }
        focusElements.set(focus, el)
      }
      if (focusIsText || focus === 'button') {
        ;(el as unknown as { focus: () => void }).focus()
      }
      target = el
    }
    if (setup.origin === 'overlay' && overlayElement) target = overlayElement

    const eventType = item.type ?? 'keydown'
    let event: unknown
    if (eventType === 'keydown' || eventType === 'keyup') {
      event = new w.KeyboardEvent(eventType, {
        key: item.key ?? '',
        code: item.code ?? '',
        metaKey: item.meta === true,
        ctrlKey: item.ctrl === true,
        altKey: item.alt === true,
        shiftKey: item.shift === true,
        repeat: item.repeat === true,
        bubbles: true,
        cancelable: true,
        composed: true
      })
    } else if (eventType === 'pointerdown' || eventType === 'pointerup') {
      event = new w.PointerEvent(eventType, {
        button: item.button ?? 0,
        bubbles: true,
        cancelable: true,
        composed: true
      })
    } else {
      event = new w.FocusEvent(eventType, { bubbles: true, cancelable: true, composed: true })
    }
    const domEvent = event as { dispatchEvent: (event: unknown) => boolean; defaultPrevented: boolean }
    const targetEvent = event as { defaultPrevented: boolean }
    ;(target as unknown as typeof domEvent).dispatchEvent(event)
    if (sheetModule.shortcutSheetOpen.value) {
      log('sheet:openShortcutSheet')
      sheetModule.shortcutSheetOpen.value = false
    }
    results.push({ effects: [...ui.log], prevented: targetEvent.defaultPrevented })
  }
  return json({ results })
}
