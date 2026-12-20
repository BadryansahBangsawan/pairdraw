/**
 * Parity driver for the pure and graph-backed app logic of comments, the prototype panel and
 * design memory (lane U4L, milestone 4).
 *
 * One async entry `runAppCollabExtrasScript(script)` takes a JSON script and returns a JSON
 * result. Each op calls the TS function at `003ed1ce49`; `rust/app-collab-extras-rs/src/port.rs`
 * executes the same script on `rust/shared/app-collab-extras`.
 */
import {
  readDesignMemory,
  writeDesignMemory,
  type DesignMemory
} from '../../../packages/scene-graph/src/design-memory/model.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../packages/scene-graph/src/ids.ts'
import type { NodeType, PrototypeReaction, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import {
  commentFormatForKey,
  commentPreview,
  continueList,
  formatComment,
  type CommentFormat,
  type CommentEdit
} from '../../../src/app/comments/format.ts'
import {
  liveStrokeBox,
  regionCanvasBounds,
  regionStrokeBox,
  simplifyStroke,
  strokeMaskURL,
  strokeToComment,
  type StrokeBox
} from '../../../src/app/comments/region.ts'
import {
  allowDesignMemoryValue,
  changeDesignMemory,
  createDesignMemoryFromDocument,
  learnDesignMemory,
  openDesignMemoryDialog,
  showDesignExample,
  toggleDesignExamples
} from '../../../src/app/editor/design-memory/actions.ts'
import {
  inheritedReactionCount,
  scrollDestinations,
  variantDestinations
} from '../../../src/app/editor/prototype/destinations.ts'
import {
  actionChoice,
  addConditionalBlock,
  createReaction,
  removeConditionalBlock,
  setActionChoice,
  setActionType,
  setConditionalCondition,
  setConditionalTarget,
  setDelay,
  setNavigation,
  setTarget,
  setTransition,
  setTransitionCurve,
  setTransitionDuration,
  setTransitionEasing,
  setTransitionSpring,
  setTriggerType,
  setVariableModeTarget,
  setVariableTarget,
  setVariableValue,
  triggerHasDelay,
  withReaction,
  withReactionChange,
  withoutReaction,
  type ActionChoice
} from '../../../src/app/editor/prototype/reactions.ts'
import { splitWheel } from '../../../src/app/editor/prototype/scroll.ts'
import { playFitArea, revealPan } from '../../../src/app/editor/prototype/viewport.ts'

type JsonObject = Record<string, unknown>

const text = (value: unknown, fallback = ''): string =>
  typeof value === 'string' ? value : fallback

const bool = (value: unknown, fallback = false): boolean =>
  typeof value === 'boolean' ? value : fallback

const num = (value: unknown, fallback = 0): number =>
  typeof value === 'number' ? value : fallback

const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : [])

const record = (value: unknown): JsonObject =>
  typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as JsonObject)
    : {}

function point(value: unknown): { x: number; y: number } {
  const data = record(value)
  return { x: num(data.x), y: num(data.y) }
}

function points(value: unknown): { x: number; y: number }[] {
  return list(value).map(point)
}

function utf16Boundary(value: string, index: number): number {
  if (!Number.isFinite(index)) return index
  const at = Math.trunc(index)
  if (at < 0 || at >= value.length) return at
  const unit = value.charCodeAt(at)
  if (unit >= 0xdc00 && unit <= 0xdfff) {
    const previous = value.charCodeAt(at - 1)
    if (at > 0 && previous >= 0xd800 && previous <= 0xdbff) return at - 1
  }
  return at
}

function typedEdit(value: unknown): CommentEdit {
  const data = record(value)
  const textValue = text(data.value)
  return {
    value: textValue,
    start: utf16Boundary(textValue, num(data.start)),
    end: utf16Boundary(textValue, num(data.end))
  }
}

function typedRegion(value: unknown) {
  const data = record(value)
  const bounds = record(data.bounds)
  return {
    points: list(data.points).map((pair) => {
      const entries = list(pair)
      return [num(entries[0]), num(entries[1])] as [number, number]
    }),
    width: num(data.width),
    bounds: {
      minX: num(bounds.minX),
      minY: num(bounds.minY),
      maxX: num(bounds.maxX),
      maxY: num(bounds.maxY)
    }
  }
}

function typedBox(value: unknown): StrokeBox {
  const data = record(value)
  return {
    left: num(data.left),
    top: num(data.top),
    width: num(data.width),
    height: num(data.height),
    d: text(data.d),
    stroke: num(data.stroke)
  }
}

function typedFrame(value: unknown) {
  const data = record(value)
  return { x: num(data.x), y: num(data.y), width: num(data.width), height: num(data.height) }
}

function typedStage(value: unknown) {
  const data = record(value)
  return { width: num(data.width), height: num(data.height) }
}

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
const OVERFLOW_DIRECTIONS: Record<string, true> = {
  NONE: true,
  HORIZONTAL: true,
  VERTICAL: true,
  BOTH: true
}
const LAYOUT_MODES: Record<string, true> = {
  NONE: true,
  HORIZONTAL: true,
  VERTICAL: true,
  GRID: true
}
const SCROLL_BEHAVIORS: Record<string, true> = {
  FIXED: true,
  SCROLLS: true,
  STICKY_SCROLLS: true
}
const TRIGGER_TYPES: Record<string, true> = {
  AFTER_TIMEOUT: true,
  MOUSE_ENTER: true,
  MOUSE_LEAVE: true,
  ON_CLICK: true,
  ON_HOVER: true,
  ON_PRESS: true
}

/** Builds the graph fixture both drivers use: a fresh graph, added pages and nodes by id. */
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
    if (typeof node.clipsContent === 'boolean') fields.clipsContent = node.clipsContent
    if (typeof node.rotation === 'number') fields.rotation = node.rotation
    if (typeof node.overflowDirection === 'string' && Object.hasOwn(OVERFLOW_DIRECTIONS, node.overflowDirection))
      fields.overflowDirection = node.overflowDirection
    if (typeof node.layoutMode === 'string' && Object.hasOwn(LAYOUT_MODES, node.layoutMode))
      fields.layoutMode = node.layoutMode
    if (typeof node.scrollBehavior === 'string' && Object.hasOwn(SCROLL_BEHAVIORS, node.scrollBehavior))
      fields.scrollBehavior = node.scrollBehavior
    if ('componentId' in node)
      fields.componentId = typeof node.componentId === 'string' ? node.componentId : null
    if (Array.isArray(node.prototypeReactions))
      fields.prototypeReactions = list(node.prototypeReactions).map((reaction) => {
        const entry = record(reaction)
        const trigger = record(entry.trigger)
        const rawTrigger = text(trigger.type, 'ON_CLICK')
        return {
          actions: [],
          id: text(entry.id),
          trigger: {
            delay: num(trigger.delay),
            type: Object.hasOwn(TRIGGER_TYPES, rawTrigger) ? rawTrigger : 'ON_CLICK'
          }
        }
      })
    if (Object.keys(fields).length > 0) graph.updateNode(id, fields as never)
  }
  return graph
}

function resolveParent(
  parent: unknown,
  pages: SceneNode[],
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

/** Fake editor store for the design-memory actions, recording what the store methods saw. */
function makeDesignStore(
  graph: SceneGraph,
  state: { designMemoryOpen: boolean; designMemoryLearnFrom: string[] | null; currentPageId: string },
  log: {
    labels: (string | undefined)[]
    switched: string[]
    selected: string[]
    revealed: string[]
  }
) {
  return {
    graph,
    state,
    designMemory: () => readDesignMemory(graph),
    setDesignMemory: (next: DesignMemory | null, label?: string) => {
      log.labels.push(label)
      writeDesignMemory(graph, next)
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
    }
  }
}

interface DesignState {
  designMemoryOpen: boolean
  designMemoryLearnFrom: string[] | null
  currentPageId: string
}

function designFixture(script: JsonObject) {
  const graph = buildGraph(record(script.graph))
  if (script.memory !== undefined) {
    writeDesignMemory(graph, script.memory as never)
  }
  const pages = graph.getPages()
  const state: DesignState = {
    designMemoryOpen: false,
    designMemoryLearnFrom: null,
    currentPageId: text(script.currentPageId, pages[0]?.id ?? '')
  }
  if (Array.isArray(script.learnFrom)) state.designMemoryLearnFrom = list(script.learnFrom).map(String)
  if (typeof script.open === 'boolean') state.designMemoryOpen = script.open
  const log = { labels: [] as (string | undefined)[], switched: [] as string[], selected: [] as string[], revealed: [] as string[] }
  const store = makeDesignStore(graph, state, log)
  return { graph, state, log, store }
}

function designOutput(
  graph: SceneGraph,
  state: DesignState,
  log: { labels: (string | undefined)[]; switched: string[]; selected: string[]; revealed: string[] },
  applied?: boolean
) {
  return {
    open: state.designMemoryOpen,
    learnFrom: state.designMemoryLearnFrom,
    currentPageId: state.currentPageId,
    selected: log.selected,
    revealed: log.revealed,
    switched: log.switched,
    applied: applied ?? log.labels.length > 0,
    memory: readDesignMemory(graph)
  }
}

async function runScript(script: JsonObject): Promise<unknown> {
  switch (text(script.op)) {
    // --- comments/format.ts ---------------------------------------------------------------
    case 'commentFormatForKey': {
      const format = commentFormatForKey({
        code: text(script.code),
        shiftKey: bool(script.shiftKey),
        altKey: bool(script.altKey),
        mod: bool(script.mod)
      })
      return { format }
    }
    case 'formatComment': {
      return formatComment(typedEdit(script.edit), text(script.format) as CommentFormat)
    }
    case 'continueList': {
      return continueList(typedEdit(script.edit))
    }
    case 'commentPreview':
      return commentPreview(text(script.text))

    // --- comments/region.ts ---------------------------------------------------------------
    case 'simplifyStroke': {
      const max = script.maxPoints === undefined ? 128 : num(script.maxPoints)
      return simplifyStroke(points(script.points), num(script.tolerance), max)
    }
    case 'strokeToComment':
      return strokeToComment(points(script.points), num(script.zoom))
    case 'regionCanvasBounds':
      return regionCanvasBounds(typedRegion(script.region) as never, point(script.origin))
    case 'regionStrokeBox':
      return regionStrokeBox(typedRegion(script.region) as never, point(script.origin), num(script.zoom))
    case 'liveStrokeBox':
      return liveStrokeBox(points(script.points), num(script.zoom))
    case 'strokeMaskURL':
      return strokeMaskURL(typedBox(script.box))

    // --- prototype/viewport.ts ------------------------------------------------------------
    case 'playFitArea':
      return playFitArea(
        typedFrame(script.frame) as never,
        text(script.overflow) as never,
        typedStage(script.stage) as never
      )
    case 'revealPan': {
      const view = record(script.view)
      return revealPan(
        typedFrame(script.frame) as never,
        point(script.reveal),
        text(script.overflow) as never,
        { panX: num(view.panX), panY: num(view.panY), zoom: num(view.zoom) } as never,
        typedStage(script.stage) as never
      )
    }

    // --- prototype/scroll.ts --------------------------------------------------------------
    case 'splitWheel': {
      const rest = record(script.rest)
      const fixed = { x: num(rest.x), y: num(rest.y) }
      const scrollBy = (_path: readonly string[], _dx: number, _dy: number) => fixed
      return splitWheel(scrollBy, list(script.path).map(String), num(script.dx), num(script.dy), num(script.zoom))
    }

    // --- prototype/reactions.ts -----------------------------------------------------------
    case 'createReaction': {
      const session = num(script.session, 1)
      const reset = (globalThis as Record<symbol, ((session: number) => void) | undefined>)[
        Symbol.for('pairdraw.ids.reset')
      ]
      if (reset) reset(session)
      else setIdSession(session)
      return createReaction()
    }
    case 'withReaction':
      return withReaction(list(script.reactions) as never, record(script.reaction) as never)
    case 'withoutReaction':
      return withoutReaction(list(script.reactions) as never, text(script.id))
    case 'withReactionChange': {
      const delta = num(script.delta, 1)
      return withReactionChange(list(script.reactions) as never, text(script.id), (reaction) => ({
        ...reaction,
        trigger: { ...reaction.trigger, delay: reaction.trigger.delay + delta }
      }))
    }
    case 'triggerHasDelay':
      return triggerHasDelay(text(script.type) as never)
    case 'setTriggerType':
      return setTriggerType(record(script.reaction) as never, text(script.type) as never)
    case 'setDelay':
      return setDelay(record(script.reaction) as never, num(script.delay))
    case 'setActionType':
      return setActionType(record(script.reaction) as never, text(script.type) as never)
    case 'setVariableTarget':
      return setVariableTarget(record(script.reaction) as never, script.variableId === null ? null : text(script.variableId))
    case 'setVariableValue':
      return setVariableValue(record(script.reaction) as never, record(script.value) as never)
    case 'setVariableModeTarget':
      return setVariableModeTarget(
        record(script.reaction) as never,
        script.collectionId === null ? null : text(script.collectionId),
        script.modeId === null ? null : text(script.modeId)
      )
    case 'setConditionalCondition':
      return setConditionalCondition(
        record(script.reaction) as never,
        num(script.index),
        script.condition === undefined ? undefined : (record(script.condition) as never)
      )
    case 'setConditionalTarget':
      return setConditionalTarget(
        record(script.reaction) as never,
        num(script.index),
        script.nodeId === null ? null : text(script.nodeId)
      )
    case 'addConditionalBlock':
      return addConditionalBlock(record(script.reaction) as never)
    case 'removeConditionalBlock':
      return removeConditionalBlock(record(script.reaction) as never, num(script.index))
    case 'setNavigation':
      return setNavigation(record(script.reaction) as never, text(script.navigation) as never)
    case 'setTarget':
      return setTarget(record(script.reaction) as never, script.nodeId === null ? null : text(script.nodeId))
    case 'setTransition':
      return setTransition(record(script.reaction) as never, text(script.type) as never)
    case 'setTransitionEasing':
      return setTransitionEasing(record(script.reaction) as never, text(script.easing) as never)
    case 'setTransitionCurve':
      return setTransitionCurve(record(script.reaction) as never, text(script.field) as never, num(script.value))
    case 'setTransitionSpring':
      return setTransitionSpring(record(script.reaction) as never, text(script.field) as never, num(script.value))
    case 'setTransitionDuration':
      return setTransitionDuration(record(script.reaction) as never, num(script.duration))
    case 'actionChoice':
      return actionChoice(record(script.reaction) as never)
    case 'setActionChoice':
      return setActionChoice(record(script.reaction) as never, text(script.choice) as ActionChoice)

    // --- prototype/destinations.ts --------------------------------------------------------
    case 'variantDestinations': {
      const graph = buildGraph(record(script.graph))
      return variantDestinations(graph, text(script.nodeId))
    }
    case 'inheritedReactionCount': {
      const graph = buildGraph(record(script.graph))
      return inheritedReactionCount(graph, text(script.nodeId))
    }
    case 'scrollDestinations': {
      const graph = buildGraph(record(script.graph))
      return scrollDestinations(graph, text(script.nodeId))
    }

    // --- design-memory/actions.ts ---------------------------------------------------------
    case 'openDesignMemoryDialog': {
      const { graph, state, log, store } = designFixture(script)
      openDesignMemoryDialog(store as never)
      return designOutput(graph, state, log, false)
    }
    case 'learnDesignMemory': {
      const { graph, state, log, store } = designFixture(script)
      learnDesignMemory(store as never, list(script.nodeIds).map(String))
      return designOutput(graph, state, log, false)
    }
    case 'createDesignMemoryFromDocument': {
      const { graph, state, log, store } = designFixture(script)
      createDesignMemoryFromDocument(store as never)
      return designOutput(graph, state, log, false)
    }
    case 'changeDesignMemory': {
      const { graph, state, log, store } = designFixture(script)
      const mode = text(script.mode, 'clearDecisions')
      changeDesignMemory(
        store as never,
        mode === 'same' ? (memory) => memory : (memory) => ({ ...memory, decisions: [] }),
        typeof script.label === 'string' ? script.label : 'Test change'
      )
      return designOutput(graph, state, log)
    }
    case 'allowDesignMemoryValue': {
      const { graph, state, log, store } = designFixture(script)
      allowDesignMemoryValue(store as never, text(script.group) as never, script.value as never)
      return designOutput(graph, state, log)
    }
    case 'toggleDesignExamples': {
      const { graph, state, log, store } = designFixture(script)
      toggleDesignExamples(store as never, list(script.nodeIds).map(String))
      return designOutput(graph, state, log)
    }
    case 'showDesignExample': {
      const { graph, state, log, store } = designFixture(script)
      await showDesignExample(store as never, text(script.nodeId))
      return designOutput(graph, state, log, false)
    }

    default:
      return { error: 'unknown op' }
  }
}

export async function runAppCollabExtrasScript(script: string): Promise<string> {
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
