import { fromUint8Array, isValid, toUint8Array } from 'js-base64'

import type {
  AnnotationCategory as AnnotationCategoryModel,
  AnnotationMeasurement as AnnotationMeasurementModel,
  NodeType,
  SceneGraph,
  SceneNode as CoreSceneNode
} from '@pairdraw/scene-graph'
import { createConnector, freeEndpoint } from '@pairdraw/scene-graph/connectors'
import { computeBounds } from '@pairdraw/scene-graph/geometry'
import type { GroupFitOptions } from '@pairdraw/scene-graph/group-bounds'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'
import { randomInt } from '@pairdraw/scene-graph/random'
import { assertGroupPlacement } from '@pairdraw/scene-graph/slots'

import type { SkiaRenderer } from '#core/canvas'
import { groupFitOptions } from '#core/canvas/boolean'
import { IS_BROWSER, type InterfaceTheme } from '#core/constants'
import { newLayerDefaults } from '#core/editor/shapes/defaults'
import { booleanOperationPaints, createBooleanOperation } from '#core/editor/structure/boolean'
import { wrapNodes } from '#core/editor/structure/container-wrap'
import { ungroupNode } from '#core/editor/structure/group/ungroup'
import { setDefaultPageBackground } from '#core/figma-api/page-backgrounds'
import { defaultIcons, type IconProvider } from '#core/icons'
import type { RasterCodec } from '#core/io/formats/raster'
import { createSVGNodes } from '#core/io/formats/svg'
import { textAutoResizeChanges } from '#core/layout/text-auto-resize'
import { fontManager } from '#core/text/font/manager'

import { assertComponentSourceScope } from './component-scope'
import { componentFromNode } from './components'
import { flattenSceneNodes } from './flatten'
import { listFigmaFonts } from './fonts/list'
import { loadFigmaFont } from './fonts/load'
import type { FigmaFontNameInput } from './fonts/names'
import { variationAxisTags } from './fonts/variations'
import { freshReadGraph } from './fresh-read'
import * as images from './images'
import type {
  FigmaBooleanOperationNode,
  FigmaComponentNode,
  FigmaComponentSetNode,
  FigmaConnectorNode,
  FigmaEllipseNode,
  FigmaFrameNode,
  FigmaGroupNode,
  FigmaLineNode,
  FigmaPolygonNode,
  FigmaRectangleNode,
  FigmaSectionNode,
  FigmaSliceNode,
  FigmaShapeWithTextNode,
  FigmaStarNode,
  FigmaTextNode,
  FigmaVectorNode
} from './node-types'
import { startPendingLayout } from './pending-layout'
import { startPendingComponentSync } from './pending-sync'
import {
  FigmaNodeProxy,
  INTERNAL_ID,
  loadPage,
  MIXED,
  pageOfNode,
  setPageHost,
  type FigmaFont,
  type NodeProxyHost
} from './proxy'
import { newShapeWithText } from './shape-with-text'
import type { ExportImageOptions } from './types'
import { figmaUtil } from './util'
import { FigmaVariablesAPI } from './variables'
import { combineComponentsAsVariants } from './variants'

const noop = () => undefined

/** A view of the document: its centre point and its zoom. */
export interface FigmaViewport {
  center: Vector
  zoom: number
}

/** What a host passes to `FigmaAPI` beyond the document. */
export interface FigmaAPIOptions {
  /** Fetches the HTTP(S) URLs `figma.createImageAsync` loads; the global `fetch` by default. */
  fetch?: images.ImageFetch
  /**
   * Loads a page's layers, for a host that loads pages as they are visited, as the editor does a
   * file it opens: `page.loadAsync`, `figma.loadAllPagesAsync`, and `setCurrentPageAsync` call
   * it, as they load pages in Figma's dynamic-page mode. Without one every page is in memory.
   */
  loadPage?: (pageId: string) => Promise<void>
  /** The page holding a layer not loaded yet, which `getNodeByIdAsync` loads to find it. */
  pageOfNode?: (nodeId: string) => Promise<string | null>
  /**
   * Runs when a script puts the API on another page, so a host can show that page too. The host
   * owns which page is on screen, and a plugin that switches page expects to see it switched.
   */
  onPageChange?: (pageId: string) => void | Promise<void>
  /**
   * Runs when a script moves the viewport, so a host can show the same view. A host owns the
   * viewport on screen, and a plugin that pans or zooms expects to see the result.
   */
  onViewportChange?: (viewport: FigmaViewport) => void
  /**
   * The page the host already shows. Seeded here rather than assigned after construction, so a
   * plain tool call does not ask the host to switch to the page it is already on.
   */
  pageId?: string
  /**
   * The view the host already shows, seeded for the same reason: a tool that only reads or draws
   * must not move the viewport of whoever is looking at the document.
   */
  viewport?: FigmaViewport
  /**
   * Runs when a script sets the page selection, so a host can select those layers too. The host
   * owns which layers are selected on screen, and a plugin that selects expects to see them selected.
   */
  onSelectionChange?: (ids: readonly string[], pageId: string) => void
  /**
   * The selection the host already shows, seeded for the same reason as the page and the viewport:
   * a tool that only reads must not reselect what is already selected.
   */
  selection?: readonly string[]
  /**
   * Brings instances in line with the component edits made so far, for a host that syncs them
   * after edits itself, as the editor does; reading a layer calls it first. Without one the API
   * records edits and syncs their instances itself.
   */
  flushComponentSync?: () => void
}

export { FigmaNodeProxy } from './proxy'
export { getPageBackgrounds, setPageBackgrounds } from './page-backgrounds'
export {
  APPEARANCE_OVERRIDE_FIELDS,
  AUTO_LAYOUT_OVERRIDE_FIELDS,
  CLIP_OVERRIDE_FIELDS,
  CORNER_OVERRIDE_FIELDS,
  EFFECT_OVERRIDE_FIELDS,
  FILL_OVERRIDE_FIELDS,
  GRID_OVERRIDE_FIELDS,
  OPACITY_OVERRIDE_FIELDS,
  OVERRIDE_FIELD_GROUPS,
  SIZE_OVERRIDE_FIELDS,
  STROKE_OVERRIDE_FIELDS,
  TEXT_OVERRIDE_FIELDS
} from './overrides'
export { freshRead, freshReadGraph } from './fresh-read'
export { flushPendingLayout } from './pending-layout'
export { flushPendingComponentSync } from './pending-sync'
export type { FigmaEffect } from './effects'
export type { ExportImageOptions } from './types'
export {
  ImageTooLargeError,
  MAX_IMAGE_FETCH_BYTES,
  readBoundedImage,
  type ImageFetch
} from './images'
export {
  FigmaVariable,
  FigmaVariableCollection,
  FigmaVariablesAPI,
  type FigmaComposedColor,
  type FigmaVariableAlias,
  type FigmaVariableValue
} from './variables'
export type {
  FigmaBooleanOperationNode,
  FigmaComponentNode,
  FigmaComponentSetNode,
  FigmaConnectorNode,
  FigmaEllipseNode,
  FigmaFrameNode,
  FigmaGroupNode,
  FigmaInstanceNode,
  FigmaLineNode,
  FigmaPolygonNode,
  FigmaRectangleNode,
  FigmaSectionNode,
  FigmaSliceNode,
  FigmaShapeWithTextNode,
  FigmaSlotNode,
  FigmaStarNode,
  FigmaTextNode,
  FigmaVectorNode
} from './node-types'
export type { FigmaFont, FigmaFontName } from './proxy'
export type { FigmaFontNameInput } from './fonts/names'
export type { FigmaVariationSettings } from './fonts/variations'

// TODO(figma-api): Implement the full official PluginAPI interface once our compatibility
// layer covers all required node-specific return types and unsupported APIs are modeled explicitly.
/** What a plugin keeps in `figma.clientStorage`: JSON values, copied in and out. */
const clientStorageValues = new Map<string, unknown>()

const clientStorage: ClientStorageAPI = {
  async getAsync(key: string): Promise<unknown> {
    const value = clientStorageValues.get(key)
    return value === undefined ? undefined : structuredClone(value)
  },
  async setAsync(key: string, value: unknown): Promise<void> {
    clientStorageValues.set(key, structuredClone(value))
  },
  async deleteAsync(key: string): Promise<void> {
    clientStorageValues.delete(key)
  },
  async keysAsync(): Promise<string[]> {
    return [...clientStorageValues.keys()]
  }
}

/** Figma's live category object: read-only fields plus the edits Figma allows. */
export interface AnnotationCategoryProxy {
  readonly id: string
  readonly label: string
  readonly color: AnnotationCategoryModel['color']
  readonly isPreset: boolean
  readonly customColor: AnnotationCategoryModel['customColor']
  setLabel(label: string): void
  setColor(color: AnnotationCategoryModel['color']): void
  remove(): void
}

export type MeasurementSideProxy = 'TOP' | 'BOTTOM' | 'LEFT' | 'RIGHT'
export type MeasurementOffsetProxy =
  | { type: 'INNER'; relative: number }
  | { type: 'OUTER'; fixed: number }
export interface MeasurementProxy {
  id: string
  start: { node: FigmaNodeProxy; side: MeasurementSideProxy }
  end: { node: FigmaNodeProxy; side: MeasurementSideProxy }
  offset: MeasurementOffsetProxy
  freeText: string
}

/** A page's proxy: a layer proxy plus the page-only selection and measurement methods. */
export type FigmaPageProxy = FigmaNodeProxy & {
  selection: FigmaNodeProxy[]
  getMeasurements(): MeasurementProxy[]
  getMeasurementsForNode(node: FigmaNodeProxy): MeasurementProxy[]
  addMeasurement(
    start: { node: FigmaNodeProxy; side: MeasurementSideProxy },
    end: { node: FigmaNodeProxy; side: MeasurementSideProxy },
    options?: { offset?: MeasurementOffsetProxy; freeText?: string }
  ): MeasurementProxy
  editMeasurement(
    id: string,
    value: { offset?: MeasurementOffsetProxy; freeText?: string }
  ): MeasurementProxy
  deleteMeasurement(id: string): void
}

/** The two storage offsets for a measurement after an offset edit; the other one becomes 0. */
function switchedOffset(
  measurement: AnnotationMeasurementModel,
  offset: MeasurementOffsetProxy | undefined
): { inner: number; outer: number } {
  if (offset?.type === 'INNER') return { inner: offset.relative, outer: 0 }
  if (offset?.type === 'OUTER') return { inner: 0, outer: offset.fixed }
  return { inner: measurement.innerOffsetRelative, outer: measurement.outerOffsetFixed }
}

function oppositeSide(side: MeasurementSideProxy): MeasurementSideProxy {
  if (side === 'TOP') return 'BOTTOM'
  if (side === 'BOTTOM') return 'TOP'
  if (side === 'LEFT') return 'RIGHT'
  return 'LEFT'
}

export class FigmaAPI implements NodeProxyHost {
  /**
   * The read-freshening proxy. It is not the raw graph, so an identity check against an editor's
   * graph goes through `underlyingGraph`; node internals already hold the raw graph.
   */
  readonly graph: SceneGraph
  /** Figma's `figma.annotations` surface, over the document's category map. */
  readonly annotations = {
    getAnnotationCategoriesAsync: async (): Promise<AnnotationCategoryProxy[]> =>
      [...this.graph.annotationCategories.values()].map((category) =>
        this._wrapAnnotationCategory(category)
      ),
    getAnnotationCategoryByIdAsync: async (id: string): Promise<AnnotationCategoryProxy | null> => {
      const category = this.graph.annotationCategories.get(id)
      return category ? this._wrapAnnotationCategory(category) : null
    },
    addAnnotationCategoryAsync: async (input: {
      label: string
      color: AnnotationCategoryModel['color']
    }): Promise<AnnotationCategoryProxy> => {
      const category: AnnotationCategoryModel = {
        id: `${randomInt()}:${randomInt()}`,
        label: input.label,
        color: input.color,
        isPreset: false,
        customColor: null
      }
      this.graph.annotationCategories.set(category.id, category)
      return this._wrapAnnotationCategory(category)
    }
  }
  private _currentPageId: string
  private _selection: FigmaNodeProxy[] = []
  private _nodeCache = new Map<string, FigmaNodeProxy>()
  private _pageProxies = new WeakSet<FigmaNodeProxy>()
  private _renderer: SkiaRenderer | null = null
  /** The interface theme new sections take their fill from, as in Figma. */
  theme: InterfaceTheme = 'light'

  readonly mixed = MIXED
  /** Figma's color and Markdown helpers, as `figma.util`. */
  readonly util: UtilAPI = figmaUtil
  /** The document's variables and collections, as Figma's `figma.variables`. */
  readonly variables: FigmaVariablesAPI
  /** Values a plugin keeps for its next run, as Figma's `figma.clientStorage`. */
  readonly clientStorage: ClientStorageAPI = clientStorage

  /** How `createImageAsync` fetches HTTP(S) URLs; a host passes one that gets past CORS. */
  readonly #fetch: images.ImageFetch
  readonly #onPageChange: ((pageId: string) => void | Promise<void>) | undefined
  readonly #onViewportChange: ((viewport: FigmaViewport) => void) | undefined
  readonly #onSelectionChange: ((ids: readonly string[], pageId: string) => void) | undefined
  /** The last host page switch, so `setCurrentPageAsync` can wait for it. */
  #pageChange: Promise<void> = Promise.resolve()
  /** Counts page switches, so a switch whose page loads after a later one does not undo it. */
  #pageSwitch = 0

  constructor(graph: SceneGraph, options: FigmaAPIOptions = {}) {
    this.graph = freshReadGraph(graph)
    this.#fetch = options.fetch ?? ((input, init) => fetch(input, init))
    if (options.loadPage)
      setPageHost(this, { load: options.loadPage, pageOfNode: options.pageOfNode })
    this.#onPageChange = options.onPageChange
    this.#onViewportChange = options.onViewportChange
    this.#onSelectionChange = options.onSelectionChange
    this.variables = new FigmaVariablesAPI(graph)
    startPendingLayout(graph)
    startPendingComponentSync(graph, options.flushComponentSync)
    this._currentPageId = pageIdToStart(graph, options.pageId)
    if (options.viewport) {
      this._viewport = {
        x: options.viewport.center.x,
        y: options.viewport.center.y,
        zoom: options.viewport.zoom
      }
    }
    // Seeded here, not assigned through the setter, so a tool that only reads does not ask the
    // host to select the layers it is already showing.
    this._selection = (options.selection ?? []).flatMap((id) =>
      this.graph.getNode(id) ? [this.wrapNode(id)] : []
    )
  }

  setRenderer(renderer: SkiaRenderer | null): void {
    this._renderer = renderer
  }

  get groupFitOptions(): GroupFitOptions {
    return groupFitOptions(this._renderer, this.graph)
  }

  get currentPageId(): string {
    return this._currentPageId
  }

  wrapNode(id: string): FigmaNodeProxy {
    let proxy = this._nodeCache.get(id)
    if (!proxy) {
      proxy = new FigmaNodeProxy(id, this.graph, this)
      this._nodeCache.set(id, proxy)
    }
    return proxy
  }

  private _ensurePageProxy(proxy: FigmaNodeProxy): FigmaPageProxy {
    if (!this._pageProxies.has(proxy)) {
      Object.defineProperty(proxy, 'selection', {
        get: () => this._selection,
        set: (nodes: FigmaNodeProxy[]) => {
          const next = nodes.map((node) => node[INTERNAL_ID])
          const current = this._selection.map((node) => node[INTERNAL_ID])
          this._selection = nodes
          if (next.length === current.length && next.every((id, index) => id === current[index]))
            return
          this.#onSelectionChange?.(next, this._currentPageId)
        },
        enumerable: true,
        configurable: true
      })
      const pageId = this._currentPageId
      const measurements = {
        getMeasurements: () => this._measurementsOnPage(pageId),
        getMeasurementsForNode: (node: FigmaNodeProxy) =>
          this._measurementsOnPage(pageId).filter(
            (measurement) =>
              measurement.start.node.id === node[INTERNAL_ID] ||
              measurement.end.node.id === node[INTERNAL_ID]
          ),
        addMeasurement: (
          start: { node: FigmaNodeProxy; side: MeasurementSideProxy },
          end: { node: FigmaNodeProxy; side: MeasurementSideProxy },
          options?: { offset?: MeasurementOffsetProxy; freeText?: string }
        ) => this._addMeasurement(pageId, start, end, options),
        editMeasurement: (
          id: string,
          value: { offset?: MeasurementOffsetProxy; freeText?: string }
        ) => this._editMeasurement(pageId, id, value),
        deleteMeasurement: (id: string) => this._deleteMeasurement(pageId, id)
      }
      Object.defineProperties(
        proxy,
        Object.fromEntries(
          Object.entries(measurements).map(([name, value]) => [
            name,
            { value, enumerable: true, configurable: true }
          ])
        )
      )
      this._pageProxies.add(proxy)
    }
    return proxy as FigmaPageProxy
  }

  get root(): FigmaNodeProxy {
    return this.wrapNode(this.graph.rootId)
  }

  get currentPage(): FigmaPageProxy {
    return this._ensurePageProxy(this.wrapNode(this._currentPageId))
  }

  set currentPage(page: FigmaNodeProxy) {
    const pageId = page[INTERNAL_ID]
    this.#pageSwitch++
    if (pageId === this._currentPageId) return
    this._currentPageId = pageId
    this.#pageChange = Promise.resolve(this.#onPageChange?.(pageId))
  }

  /** Every measurement stored on a layer of `pageId`. */
  private _measurementsOnPage(pageId: string): MeasurementProxy[] {
    const result: MeasurementProxy[] = []
    for (const node of this.graph.nodes.values()) {
      if (node.measurements.length === 0) continue
      if (node.id !== pageId && !this.graph.isDescendant(node.id, pageId)) continue
      for (const measurement of node.measurements) result.push(this._measurementProxy(measurement))
    }
    return result
  }

  private _measurementProxy(measurement: AnnotationMeasurementModel): MeasurementProxy {
    const start = this.getNodeById(measurement.fromNodeId)
    const end = this.getNodeById(measurement.toNodeId)
    if (!start || !end)
      throw new Error(`in getMeasurements: Measurement ${measurement.id} has no layer`)
    const offset = measurement.outerOffsetFixed
      ? { type: 'OUTER' as const, fixed: measurement.outerOffsetFixed }
      : { type: 'INNER' as const, relative: measurement.innerOffsetRelative }
    return {
      id: measurement.id,
      start: { node: start, side: measurement.fromNodeSide },
      end: {
        node: end,
        side: measurement.toSameSide
          ? measurement.fromNodeSide
          : oppositeSide(measurement.fromNodeSide)
      },
      offset,
      freeText: measurement.freeText
    }
  }

  private _addMeasurement(
    pageId: string,
    start: { node: FigmaNodeProxy; side: MeasurementSideProxy },
    end: { node: FigmaNodeProxy; side: MeasurementSideProxy },
    options?: { offset?: MeasurementOffsetProxy; freeText?: string }
  ): MeasurementProxy {
    const axis = (side: MeasurementSideProxy) => (side === 'LEFT' || side === 'RIGHT' ? 'x' : 'y')
    if (axis(start.side) !== axis(end.side))
      throw new Error(
        `in addMeasurement: Measurement sides ${start.side} and ${end.side} are not on the same axis`
      )
    const startId = start.node[INTERNAL_ID]
    const measurement: AnnotationMeasurementModel = {
      id: `${randomInt()}:${randomInt()}`,
      fromNodeId: startId,
      toNodeId: end.node[INTERNAL_ID],
      fromNodeSide: start.side,
      toSameSide: end.side === start.side,
      innerOffsetRelative: options?.offset?.type === 'INNER' ? options.offset.relative : 0,
      outerOffsetFixed: options?.offset?.type === 'OUTER' ? options.offset.fixed : 0,
      freeText: options?.freeText ?? ''
    }
    const node = this.graph.getNode(startId)
    if (!node) throw new Error(`in addMeasurement: Node ${startId} is not on page ${pageId}`)
    this.graph.updateNode(startId, { measurements: [...node.measurements, measurement] })
    return this._measurementProxy(measurement)
  }

  private _findMeasurement(id: string): [string, AnnotationMeasurementModel] | null {
    for (const node of this.graph.nodes.values()) {
      const found = node.measurements.find((measurement) => measurement.id === id)
      if (found) return [node.id, found]
    }
    return null
  }

  private _editMeasurement(
    pageId: string,
    id: string,
    value: { offset?: MeasurementOffsetProxy; freeText?: string }
  ): MeasurementProxy {
    void pageId
    const found = this._findMeasurement(id)
    if (!found) throw new Error(`in editMeasurement: Unknown measurement ${id}`)
    const [nodeId, measurement] = found
    const node = this.graph.getNode(nodeId)
    if (!node) throw new Error(`in editMeasurement: Unknown measurement ${id}`)
    const offsets = switchedOffset(measurement, value.offset)
    const next: AnnotationMeasurementModel = {
      ...measurement,
      innerOffsetRelative: offsets.inner,
      outerOffsetFixed: offsets.outer,
      freeText: value.freeText ?? measurement.freeText
    }
    this.graph.updateNode(nodeId, {
      measurements: node.measurements.map((entry) => (entry.id === id ? next : entry))
    })
    return this._measurementProxy(next)
  }

  private _deleteMeasurement(pageId: string, id: string): void {
    void pageId
    const found = this._findMeasurement(id)
    if (!found) return
    const [nodeId] = found
    const node = this.graph.getNode(nodeId)
    if (!node) return
    this.graph.updateNode(nodeId, {
      measurements: node.measurements.filter((entry) => entry.id !== id)
    })
  }

  /** A live category object, as Figma hands out: setters edit the document's category. */
  private _wrapAnnotationCategory(category: AnnotationCategoryModel): AnnotationCategoryProxy {
    const categories = this.graph.annotationCategories
    return {
      get id() {
        return category.id
      },
      get label() {
        return categories.get(category.id)?.label ?? category.label
      },
      get color() {
        return categories.get(category.id)?.color ?? category.color
      },
      get isPreset() {
        return categories.get(category.id)?.isPreset ?? category.isPreset
      },
      get customColor() {
        return categories.get(category.id)?.customColor ?? null
      },
      setLabel: (label: string) => {
        const current = categories.get(category.id)
        if (current) categories.set(category.id, { ...current, label })
      },
      setColor: (color: AnnotationCategoryModel['color']) => {
        const current = categories.get(category.id)
        if (current) categories.set(category.id, { ...current, color })
      },
      remove: () => {
        categories.delete(category.id)
      }
    }
  }

  getNodeById(id: string): FigmaNodeProxy | null {
    const node = this.graph.getNode(id)
    return node ? this.wrapNode(id) : null
  }

  /** As in Figma's dynamic-page mode, a layer on a page not loaded yet loads that page. */
  async getNodeByIdAsync(id: string): Promise<FigmaNodeProxy | null> {
    const node = this.getNodeById(id)
    // A page asked for by id is its own holder, and one whose layers are not in yet loads first.
    const unloadedPage = node?.type === 'CANVAS' && this.graph.getChildren(id).length === 0
    if (node && !unloadedPage) return node
    const pageId = node
      ? id
      : ((await pageOfNode(this, id)) ??
        (this.graph.getPages().some((page) => page.id === id) ? id : null))
    if (!pageId) return null
    await loadPage(this, pageId)
    return this.getNodeById(id) ?? node
  }

  /**
   * The page switch Figma requires in dynamic-page mode, which sets `currentPage`. As in Figma, a
   * missing node throws at once and a node that is no page rejects.
   */
  setCurrentPageAsync(page: FigmaNodeProxy): Promise<void>
  setCurrentPageAsync(page: PageNode): Promise<void>
  // Scripts are not type-checked, so the call checks for a missing node as Figma does.
  setCurrentPageAsync(page: PageNode | FigmaNodeProxy | null | undefined): Promise<void> {
    if (page == null) throw new Error(`in setCurrentPageAsync: Expected node, got ${String(page)}`)
    if (this._rawNode(page).type !== 'CANVAS') {
      return Promise.reject(new Error('figma.setCurrentPageAsync expects a PageNode'))
    }
    const pageId = this._nodeId(page)
    const pageSwitch = ++this.#pageSwitch
    return loadPage(this, pageId).then(() => {
      if (pageSwitch !== this.#pageSwitch) return undefined
      if (this.graph.getNode(pageId)?.type !== 'CANVAS')
        throw new Error('in setCurrentPageAsync: The page was removed while it loaded')
      this._currentPageId = pageId
      this.#pageChange = Promise.resolve(this.#onPageChange?.(pageId))
      return this.#pageChange
    })
  }

  // --- Node Creation ---

  /** New layers start as the editor's tools make them, which is how Figma's plugin API makes them. */
  private _createNode(type: NodeType): FigmaNodeProxy {
    const defaults = newLayerDefaults(type, this.theme)
    // Figma's plugin API makes a line with no height, a 496 px section, and a hugging frame.
    if (type === 'LINE') defaults.height = 0
    if (type === 'SECTION') Object.assign(defaults, { width: 496, height: 496 })
    if (type === 'FRAME' || type === 'COMPONENT') defaults.primaryAxisSizing = 'HUG'
    const node = this.graph.createNode(type, this._currentPageId, defaults)
    return this.wrapNode(node.id)
  }

  createFrame(): FigmaFrameNode {
    return this._createNode('FRAME') as FigmaFrameNode
  }

  createSlice(): FigmaSliceNode {
    return this._createNode('SLICE') as FigmaSliceNode
  }

  createRectangle(): FigmaRectangleNode {
    return this._createNode('RECTANGLE') as FigmaRectangleNode
  }

  createEllipse(): FigmaEllipseNode {
    return this._createNode('ELLIPSE') as FigmaEllipseNode
  }

  createText(): FigmaTextNode {
    const text = this._createNode('TEXT') as FigmaTextNode
    // Figma's plugin text starts empty at 12px and sizes itself to its content: no width, one
    // line tall.
    const node = this.graph.getNode(text.id)
    const defaults = { fontSize: 12, textAutoResize: 'WIDTH_AND_HEIGHT' as const, width: 0 }
    this.graph.updateNode(text.id, { ...defaults, ...textAutoResizeChanges(node, defaults) })
    return text
  }

  createLine(): FigmaLineNode {
    return this._createNode('LINE') as FigmaLineNode
  }

  createPolygon(): FigmaPolygonNode {
    return this._createNode('POLYGON') as FigmaPolygonNode
  }

  createStar(): FigmaStarNode {
    return this._createNode('STAR') as FigmaStarNode
  }

  createShapeWithText(): FigmaShapeWithTextNode {
    return this.wrapNode(newShapeWithText(this).id) as FigmaShapeWithTextNode
  }

  createVector(): FigmaVectorNode {
    return this._createNode('VECTOR') as FigmaVectorNode
  }

  /** The layers Figma makes from SVG markup, on the current page at its origin. */
  // eslint-disable-next-line pairdraw/no-mixed-case-acronym-identifiers -- Figma Plugin API name.
  createNodeFromSvg(svg: string): FigmaFrameNode {
    const node = createSVGNodes(this.graph, this._currentPageId, svg, {
      keepEmpty: true,
      profile: this.graph.documentColorSpace
    })
    if (!node) throw new Error('in createNodeFromSvg: Failed to convert SVG file')
    return this.wrapNode(node.id) as FigmaFrameNode
  }

  /**
   * A connector as Figma's plugin API makes one: "Connector line", free from the page origin to
   * 200 px right of it, with no start cap and an arrow at the end.
   */
  createConnector(): FigmaConnectorNode {
    const node = createConnector(this.graph, this._currentPageId, {
      start: freeEndpoint(0, 0),
      end: freeEndpoint(200, 0),
      startCap: 'NONE',
      endCap: 'ARROW_LINES'
    })
    return this.wrapNode(node.id) as FigmaConnectorNode
  }

  createComponent(): FigmaComponentNode {
    return this._createNode('COMPONENT') as FigmaComponentNode
  }

  createSection(): FigmaSectionNode {
    return this._createNode('SECTION') as FigmaSectionNode
  }

  createPage(): FigmaNodeProxy {
    const page = this.graph.addPage('Page')
    setDefaultPageBackground(this.graph, page, this.theme)
    return this.wrapNode(page.id)
  }

  // --- Grouping ---

  private _nodeId(node: BaseNode | FigmaNodeProxy): string {
    return (node as BaseNode & { [INTERNAL_ID]: string })[INTERNAL_ID]
  }

  private _rawNode(node: BaseNode | FigmaNodeProxy): CoreSceneNode {
    const id = this._nodeId(node)
    const raw = this.graph.getNode(id)
    if (!raw) throw new Error(`Node ${id} not found`)
    return raw
  }

  group(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaGroupNode
  group(nodes: ReadonlyArray<BaseNode>, parent: BaseNode & ChildrenMixin, index?: number): GroupNode
  group(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaGroupNode {
    const parentId = this._nodeId(parent)
    const members = nodes.map((node) => this._rawNode(node))
    assertGroupPlacement(
      this.graph,
      parentId,
      members.map((member) => member.id),
      'group'
    )
    const groupNode = wrapNodes(this.graph, 'GROUP', members, parentId, index)
    return this.wrapNode(groupNode.id) as FigmaGroupNode
  }

  ungroup(node: FigmaNodeProxy): FigmaNodeProxy[]
  ungroup(node: SceneNode & ChildrenMixin): Array<SceneNode>
  ungroup(node: (SceneNode & ChildrenMixin) | FigmaNodeProxy): Array<SceneNode> | FigmaNodeProxy[] {
    const children = ungroupNode(this.graph, this._nodeId(node)) ?? []
    return children.map((id) => this.wrapNode(id))
  }

  createComponentFromNode(node: FigmaNodeProxy): FigmaNodeProxy {
    const raw = this.graph.getNode(node[INTERNAL_ID])
    if (!raw) throw new Error('Node not found')
    assertComponentSourceScope(this.graph, raw.id, 'createComponentFromNode')
    return this.wrapNode(componentFromNode(this.graph, raw, raw.parentId ?? this._currentPageId).id)
  }

  combineAsVariants(
    nodes: ReadonlyArray<FigmaComponentNode>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaComponentSetNode
  combineAsVariants(
    nodes: ReadonlyArray<ComponentNode>,
    parent: BaseNode & ChildrenMixin,
    index?: number
  ): ComponentSetNode
  combineAsVariants(
    nodes: ReadonlyArray<ComponentNode | FigmaComponentNode>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaComponentSetNode {
    const componentSet = combineComponentsAsVariants(
      this.graph,
      nodes.map((node) => this._nodeId(node)),
      this._nodeId(parent),
      index
    )
    return this.wrapNode(componentSet.id) as FigmaComponentSetNode
  }

  // --- Boolean Operations ---

  private _booleanOperation(
    operation: 'UNION' | 'SUBTRACT' | 'INTERSECT' | 'EXCLUDE',
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode {
    if (nodes.length < 2) throw new Error('Need at least 2 nodes for boolean operation')
    const parentId = this._nodeId(parent)
    const members = nodes.map((node) => this._rawNode(node))
    assertGroupPlacement(
      this.graph,
      parentId,
      members.map((member) => member.id),
      operation.toLowerCase()
    )
    const { node: group } = createBooleanOperation(
      this.graph,
      members,
      parentId,
      operation,
      index,
      booleanOperationPaints(operation, members, 'script'),
      this.groupFitOptions
    )
    return this.wrapNode(group.id) as FigmaBooleanOperationNode
  }

  union(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode
  union(
    nodes: ReadonlyArray<BaseNode>,
    parent: BaseNode & ChildrenMixin,
    index?: number
  ): BooleanOperationNode
  union(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode {
    return this._booleanOperation('UNION', nodes, parent, index)
  }

  subtract(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode
  subtract(
    nodes: ReadonlyArray<BaseNode>,
    parent: BaseNode & ChildrenMixin,
    index?: number
  ): BooleanOperationNode
  subtract(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode {
    return this._booleanOperation('SUBTRACT', nodes, parent, index)
  }

  intersect(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode
  intersect(
    nodes: ReadonlyArray<BaseNode>,
    parent: BaseNode & ChildrenMixin,
    index?: number
  ): BooleanOperationNode
  intersect(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode {
    return this._booleanOperation('INTERSECT', nodes, parent, index)
  }

  exclude(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent: FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode
  exclude(
    nodes: ReadonlyArray<BaseNode>,
    parent: BaseNode & ChildrenMixin,
    index?: number
  ): BooleanOperationNode
  exclude(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaBooleanOperationNode {
    return this._booleanOperation('EXCLUDE', nodes, parent, index)
  }

  // --- Flatten ---

  flatten(
    nodes: ReadonlyArray<FigmaNodeProxy>,
    parent?: FigmaNodeProxy,
    index?: number
  ): FigmaVectorNode
  flatten(
    nodes: ReadonlyArray<BaseNode>,
    parent?: BaseNode & ChildrenMixin,
    index?: number
  ): VectorNode
  flatten(
    nodes: ReadonlyArray<BaseNode | FigmaNodeProxy>,
    parent?: (BaseNode & ChildrenMixin) | FigmaNodeProxy,
    index?: number
  ): FigmaVectorNode {
    if (nodes.length === 0) throw new Error('Need at least 1 node to flatten')
    const parentId = this._nodeId(parent ?? this.currentPage)
    const sourceNodes: CoreSceneNode[] = []
    for (const node of nodes) {
      const raw = this.graph.getNode(this._nodeId(node))
      if (!raw) throw new Error('Node not found')
      sourceNodes.push(raw)
    }
    assertGroupPlacement(
      this.graph,
      parentId,
      sourceNodes.map((node) => node.id),
      'flatten'
    )
    const vector = flattenSceneNodes(this.graph, this._renderer, sourceNodes, parentId)
    if (index != null) this.graph.insertChildAt(vector.id, parentId, index)
    for (const node of nodes) {
      this.graph.deleteNode(this._nodeId(node))
    }
    return this.wrapNode(vector.id) as FigmaVectorNode
  }

  // --- Viewport ---

  private _viewport = { x: 0, y: 0, zoom: 1 }

  get viewport(): FigmaViewport & {
    scrollAndZoomIntoView: (nodes: readonly { absoluteBoundingBox: Rect }[]) => void
  } {
    return {
      center: { x: this._viewport.x, y: this._viewport.y },
      zoom: this._viewport.zoom,
      scrollAndZoomIntoView: (nodes) => {
        const b = computeBounds(nodes.map((n) => n.absoluteBoundingBox))
        if (b.width === 0 && b.height === 0 && nodes.length === 0) return

        const padding = 80
        const contentW = b.width + padding * 2
        const contentH = b.height + padding * 2
        const viewW = IS_BROWSER ? window.innerWidth : 1280
        const viewH = IS_BROWSER ? window.innerHeight : 720
        const zoom = Math.min(viewW / contentW, viewH / contentH, 1)
        // A script scrolling to its own result must not move the view someone else is looking at:
        // only `viewport` and a page switch do that.
        this._viewport = { x: b.x + b.width / 2, y: b.y + b.height / 2, zoom }
      }
    }
  }

  set viewport(v: FigmaViewport) {
    this._showViewport({ x: v.center.x, y: v.center.y, zoom: v.zoom })
  }

  /**
   * Moves the viewport and puts the host on the same view. A tool that scrolls nodes into view
   * does not call this: only a viewport a writer asks for moves the view of whoever is looking.
   */
  private _showViewport(next: { x: number; y: number; zoom: number }): void {
    const current = this._viewport
    this._viewport = next
    if (current.x === next.x && current.y === next.y && current.zoom === next.zoom) return
    this.#onViewportChange?.({ center: { x: next.x, y: next.y }, zoom: next.zoom })
  }

  createImage(data: Uint8Array): Image {
    return images.createImage(this.graph, data)
  }

  getImageByHash(hash: string): Image | null {
    return images.imageByHash(this.graph, hash)
  }

  /** Fetches the image at `src` through the host's `fetch` and stores it as `createImage` does. */
  createImageAsync(src: string): Promise<Image> {
    return images.fetchImage(this.graph, src, this.#fetch)
  }

  // --- Stubs ---

  /** Loads the font so text measures and draws with it from then on; rejects as Figma does. */
  async loadFontAsync(fontName: FigmaFontNameInput): Promise<void> {
    await loadFigmaFont(fontName)
  }

  /**
   * The axis tags a variable family takes in `variationSettings`, or `null` for a static family.
   * Figma answers for any family it lists; Pairdraw reads the axes from a file the family has
   * loaded, so a family has to be loaded first.
   */
  getFontFamilyVariationAxes(family: string): string[] | null {
    const variation = fontManager.familyVariation(family)
    if (variation === undefined) {
      throw new Error(
        `in getFontFamilyVariationAxes: Font family "${family}" is not available. Load it with figma.loadFontAsync({ family: "${family}" }) first.`
      )
    }
    return variation ? variationAxisTags(variation.axes) : null
  }

  /** Every face a script can set, by family; see {@link listFigmaFonts}. */
  listAvailableFontsAsync(): Promise<FigmaFont[]> {
    return listFigmaFonts()
  }

  base64Encode(data: Uint8Array): string {
    return fromUint8Array(data)
  }

  base64Decode(data: string): Uint8Array {
    if (!isValid(data)) throw new TypeError('Invalid Base64 string')
    return toUint8Array(data)
  }

  /**
   * A script run in the editor has no UI to talk to, and Figma still gives every plugin a UI
   * object, so scripts that guard on `figma.ui` keep working here: the calls do nothing.
   */
  readonly ui: {
    onmessage: ((message: unknown, props: unknown) => void) | undefined
    postMessage(message: unknown): void
    resize(width: number, height: number): void
    close(): void
    show(): void
    hide(): void
  } = {
    onmessage: undefined,
    postMessage: noop,
    resize: noop,
    close: noop,
    show: noop,
    hide: noop
  }

  showUI(html?: string, options?: unknown): void {
    void html
    void options
  }

  notify(message: string): { cancel: () => void } {
    if (typeof console !== 'undefined') console.warn(`[figma.notify] ${message}`)
    return { cancel: noop }
  }

  /**
   * A script is one call rather than a plugin with a lifetime, so nothing closes; the message is
   * shown as Figma shows it, through `notify`.
   */
  closePlugin(message?: string): void {
    if (message) this.notify(message)
  }

  /** Loads every page's layers, one after another, for a host that loads them as visited. */
  async loadAllPagesAsync(): Promise<void> {
    for (const page of this.graph.getPages()) await loadPage(this, page.id)
  }

  commitUndo(): void {
    return undefined
  }

  triggerUndo(): void {
    return undefined
  }

  exportImage?: (nodeIds: string[], options: ExportImageOptions) => Promise<Uint8Array | null>
  /**
   * Renders nodes of a graph other than the open document's, such as a copy a tool resized, so
   * checking a variant leaves the document and its undo history untouched.
   */
  exportGraphImage?: (
    graph: SceneGraph,
    pageId: string,
    nodeIds: string[],
    options: ExportImageOptions
  ) => Promise<Uint8Array | null>
  /** Where icon tools search and fetch icons; hosts may pass a self-hosted or bundled set. */
  icons: IconProvider = defaultIcons
  rasterCodec?: RasterCodec
  /** The document as it was before the current AI run first edited `pageId`, or null if unedited. */
  changeBaseline?: (pageId: string) => SceneGraph | null
}

/** The page an API starts on: the one the host shows, else the document's first page. */
function pageIdToStart(graph: SceneGraph, pageId?: string): string {
  const pages = graph.getPages()
  return pageId ?? (pages.length > 0 ? pages[0].id : graph.rootId)
}
