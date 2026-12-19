/**
 * Mutable mock state for the ui-commands parity driver. Mock modules of the app's stores,
 * dialogs and editors read and log through this module, so one Node process can drive the real
 * `app-menu.ts` and keyboard registry over many recorded states.
 */
export interface UiStoreState {
  documentKind: 'design' | 'board'
  canvasView: { id: string; revision?: number }
  hostRestrictions: { readOnly?: boolean; comments?: boolean }
  selectedIds: Set<string>
  selectedNodes: { type: string }[]
  nodes: Record<string, { layoutMode?: string }>
  editingTextId: string | null
  numberFieldFocused: boolean
  showRulers: boolean
  showAnnotations: boolean | undefined
  showPixelGrid: boolean | undefined
  showLayoutGrids: boolean | undefined
  showRemoteCursors: boolean
  showUI: boolean
  activeTool: string
  snappingPreferences: { geometry: boolean; objects: boolean; pixelGrid: boolean }
  autosaveEnabled: boolean
  panX: number
  panY: number
  zoom: number
}

export interface UiState {
  log: string[]
  store: UiStoreState
  hasWritableSource: boolean
  cloudBinding: boolean
  canStartShaderMode: boolean
  textLinkTargets: number
  replaceableInstanceLayers: number
  canAutoArrangeNodes: boolean
  visiblePaneCount: number
  maxVisiblePanes: number
  profilerHudVisible: boolean
  commentsShowOnCanvas: boolean
  layersPanelOpen: boolean
  designPanelOpen: boolean
  theme: 'light' | 'dark' | 'auto'
  locale: string
  availableLocales: string[]
  localeLabels: Record<string, string>
  otherPages: { id: string; name: string }[]
  commandEnabled: Record<string, boolean>
  inputFocused: boolean
  showsDocument: boolean
  viewportCenter: { x: number; y: number }
  nudge: { small: number; large: number }
}

function defaultStoreState(): UiStoreState {
  return {
    documentKind: 'design',
    canvasView: { id: 'edit' },
    hostRestrictions: {},
    selectedIds: new Set<string>(),
    selectedNodes: [],
    nodes: {},
    editingTextId: null,
    numberFieldFocused: false,
    showRulers: false,
    showAnnotations: undefined,
    showPixelGrid: undefined,
    showLayoutGrids: undefined,
    showRemoteCursors: false,
    showUI: true,
    activeTool: 'SELECT',
    snappingPreferences: { geometry: true, objects: true, pixelGrid: true },
    autosaveEnabled: false,
    panX: 0,
    panY: 0,
    zoom: 1
  }
}

export const ui: UiState = {
  log: [],
  store: defaultStoreState(),
  hasWritableSource: false,
  cloudBinding: false,
  canStartShaderMode: false,
  textLinkTargets: 0,
  replaceableInstanceLayers: 0,
  canAutoArrangeNodes: false,
  visiblePaneCount: 1,
  maxVisiblePanes: 2,
  profilerHudVisible: false,
  commentsShowOnCanvas: false,
  layersPanelOpen: false,
  designPanelOpen: false,
  theme: 'light',
  locale: 'en',
  availableLocales: ['en'],
  localeLabels: { en: 'English' },
  otherPages: [],
  commandEnabled: {},
  inputFocused: false,
  showsDocument: true,
  viewportCenter: { x: 0, y: 0 },
  nudge: { small: 1, large: 10 }
}

export function resetUi(): void {
  ui.log = []
  ui.store = defaultStoreState()
  ui.hasWritableSource = false
  ui.cloudBinding = false
  ui.canStartShaderMode = false
  ui.textLinkTargets = 0
  ui.replaceableInstanceLayers = 0
  ui.canAutoArrangeNodes = false
  ui.visiblePaneCount = 1
  ui.maxVisiblePanes = 2
  ui.profilerHudVisible = false
  ui.commentsShowOnCanvas = false
  ui.layersPanelOpen = false
  ui.designPanelOpen = false
  ui.theme = 'light'
  ui.locale = 'en'
  ui.availableLocales = ['en']
  ui.localeLabels = { en: 'English' }
  ui.otherPages = []
  ui.commandEnabled = {}
  ui.inputFocused = false
  ui.showsDocument = true
  ui.viewportCenter = { x: 0, y: 0 }
  ui.nudge = { small: 1, large: 10 }
}

export function log(token: string): void {
  ui.log.push(token)
}

export function clearLog(): void {
  ui.log.length = 0
}
