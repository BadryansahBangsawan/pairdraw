import { log, ui } from './runtime.ts'

export const fakeStore = {
  get state() {
    return ui.store
  },
  get visiblePaneCount() {
    return { value: ui.visiblePaneCount }
  },
  get panes() {
    return { maxVisiblePanes: ui.maxVisiblePanes }
  },
  get selectedNodes() {
    return { value: ui.store.selectedNodes }
  },
  get renderer() {
    return { profiler: { hudVisible: ui.profilerHudVisible } }
  },
  hasWritableSource: () => ui.hasWritableSource,
  getStorageBinding: () => (ui.cloudBinding ? { providerId: 'pairdraw-cloud' } : null),
  canStartShaderMode: () => ui.canStartShaderMode,
  replaceableInstanceLayers: () => Array.from({ length: ui.replaceableInstanceLayers }, () => '0:0'),
  canAutoArrangeNodes: () => ui.canAutoArrangeNodes,
  getNode: (id: string) => ui.store.nodes[id],
  graph: {
    getNode: (id: string) => ui.store.nodes[id],
    getChildren: () => []
  },
  undo: {
    runBatch: (_label: string, run: () => void) => run()
  },
  setTool: (tool: string) => {
    log(`store:setTool:${tool}`)
    ui.store.activeTool = tool
  },
  requestRepaint: () => {
    log('store:requestRepaint')
  },
  viewportCanvasCenter: () => ui.viewportCenter,
  applyZoom: (delta: number, x: number, y: number) => {
    log(`store:applyZoom:${delta}:${x}:${y}`)
  },
  alignNodes: (ids: string[], axis: string, edge: string) => {
    log(`store:alignNodes:${ids.join(',')}:${axis}:${edge}`)
  },
  saveFigFile: () => {
    log('store:saveFigFile')
    return Promise.resolve()
  },
  saveFigFileAs: () => {
    log('store:saveFigFileAs')
    return Promise.resolve()
  },
  setLayoutMode: (id: string, mode: string) => {
    log(`store:setLayoutMode:${id}:${mode}`)
    const node = ui.store.nodes[id]
    if (node) node.layoutMode = mode
  }
}

export function useEditorStore(): typeof fakeStore {
  return fakeStore
}
