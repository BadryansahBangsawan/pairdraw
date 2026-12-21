/**
 * Parity driver for the play runtime of `packages/core/src/prototype/` (lane U4P, milestone 4).
 *
 * One entry `runCorePrototypeScript(script)` takes a JSON script and returns a JSON result, each
 * op answered as `{"ok": ...}` or `{"error": "..."}`. Each op calls the TS function at
 * `003ed1ce49`; `rust/core-prototype-rs/src/script.rs` runs the same script on
 * `rust/shared/core-prototype`.
 */
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type {
  Fill,
  NodeType,
  PrototypeAction,
  PrototypeReaction,
  PrototypeTriggerType,
  SceneNode
} from '../../../packages/scene-graph/src/types.ts'
import { easingAt, easingCSS } from '../../../packages/core/src/prototype/easing.ts'
import { framesOnPage } from '../../../packages/core/src/prototype/frames.ts'
import { playHitTest } from '../../../packages/core/src/prototype/hit.ts'
import {
  hasPointerTriggers,
  pointerPath,
  pointerReactions
} from '../../../packages/core/src/prototype/pointer.ts'
import {
  asInstanceEdit,
  componentLayer,
  componentLayerResolver,
  effectiveReactions,
  reactionsWithInherited,
  sameReaction,
  withoutInheritedCopies
} from '../../../packages/core/src/prototype/reactions.ts'
import { changeTarget, createPlayScene } from '../../../packages/core/src/prototype/scene.ts'
import { PLAY_SCENE_LIMIT, createPlayScenes, type PlayStep } from '../../../packages/core/src/prototype/scenes.ts'
import { createSmartAnimation } from '../../../packages/core/src/prototype/smart-animate/animation.ts'
import { matchLayers } from '../../../packages/core/src/prototype/smart-animate/match.ts'
import { snapshotPlayFrame } from '../../../packages/core/src/prototype/snapshot.ts'
import { populateInstanceChildren } from '../../../packages/scene-graph/src/instances/index.ts'
import {
  primaryAction,
  reactionAt,
  restartSession,
  shownFrame,
  startFrame,
  startSession,
  step,
  timeoutReactions,
  type PlaySession
} from '../../../packages/core/src/prototype/session.ts'
import { clampScroll, scrollAlong, scrollIntoView, scrollRange, scrollShiftX, scrollShiftY, liftedChildIds, scrollsInPlay } from '../../../packages/core/src/prototype/scroll.ts'
import {
  animationFor,
  dissolveEasing,
  frameAt,
  planTimeline,
  sessionDrawKey,
  TimelineError,
  transitionMs,
  type Timeline,
  type TimelineFrame
} from '../../../packages/core/src/prototype/timeline.ts'
import { evaluateVariable } from '../../../packages/core/src/prototype/variables.ts'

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

const ok = (value: unknown) => ({ ok: value })
const err = (message: string) => ({ error: message })

function vector(value: unknown): { x: number; y: number } {
  const data = record(value)
  return { x: num(data.x), y: num(data.y) }
}

function scrollMap(value: unknown): Map<string, { x: number; y: number }> {
  const out = new Map<string, { x: number; y: number }>()
  for (const [id, offset] of Object.entries(record(value))) out.set(id, vector(offset))
  return out
}

function scrollRecord(scroll: Map<string, { x: number; y: number }>): JsonObject {
  return Object.fromEntries(scroll)
}

function session(value: unknown): PlaySession {
  const data = record(value)
  return {
    frameId: text(data.frameId),
    startFrameId: text(data.startFrameId),
    history: list(data.history).map((id) => text(id)),
    overlays: list(data.overlays).map((id) => text(id))
  }
}

function action(value: unknown): PrototypeAction {
  const data = record(value)
  const transitionType = text(data.transitionType, 'INSTANT')
  return {
    type: 'NODE',
    nodeId: typeof data.nodeId === 'string' ? data.nodeId : null,
    navigation: text(data.navigation, 'NAVIGATE'),
    overlayPosition: 'CENTER',
    transition: {
      type: transitionType,
      duration: num(data.duration),
      ...(typeof data.easing === 'string' ? { easing: data.easing } : {})
    }
  } as PrototypeAction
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
  SCRIPT: true,
  SECTION: true,
  SHAPE_WITH_TEXT: true,
  SLICE: true,
  STAR: true,
  STICKY: true,
  TEXT: true,
  VECTOR: true
}
const TRIGGER_TYPES: Record<string, true> = {
  AFTER_TIMEOUT: true,
  MOUSE_ENTER: true,
  MOUSE_LEAVE: true,
  ON_CLICK: true,
  ON_HOVER: true,
  ON_PRESS: true
}

const LAYOUT_MODES: Record<string, true> = { NONE: true, HORIZONTAL: true, VERTICAL: true, GRID: true }
const SIZING_MODES: Record<string, true> = { FIXED: true, HUG: true }
const OVERFLOW_DIRECTIONS: Record<string, true> = { NONE: true, HORIZONTAL: true, VERTICAL: true, BOTH: true }
const SCROLL_BEHAVIORS: Record<string, true> = { SCROLLS: true, FIXED: true, STICKY_SCROLLS: true }
const NAVIGATIONS: Record<string, true> = { CHANGE_TO: true, NAVIGATE: true, OVERLAY: true, SCROLL_TO: true }
const OVERLAY_POSITIONS: Record<string, true> = {
  BOTTOM_CENTER: true, BOTTOM_LEFT: true, BOTTOM_RIGHT: true, CENTER: true,
  TOP_CENTER: true, TOP_LEFT: true, TOP_RIGHT: true
}
const TRANSITION_TYPES: Record<string, true> = { INSTANT: true, DISSOLVE: true, SMART_ANIMATE: true }
const EASINGS: Record<string, true> = {
  BOUNCY: true, CUSTOM_CUBIC_BEZIER: true, CUSTOM_SPRING: true, EASE_IN: true,
  EASE_IN_AND_OUT: true, EASE_IN_AND_OUT_BACK: true, EASE_IN_BACK: true, EASE_OUT: true,
  EASE_OUT_BACK: true, GENTLE: true, LINEAR: true, QUICK: true, SLOW: true
}

/** A fixture enum value, or the fallback the Rust fixture parser uses for an unknown one. */
function canonEnum(raw: unknown, allowed: Record<string, true>, fallback: string): string {
  const value = text(raw)
  return Object.hasOwn(allowed, value) ? value : fallback
}

function colorSummary(value: unknown): unknown {
  const data = record(value)
  return { r: num(data.r), g: num(data.g), b: num(data.b), a: num(data.a, 1) }
}

function canonicalVarValue(raw: unknown): unknown {
  const data = record(raw)
  const kind = typeof data.kind === 'string' ? data.kind : ''
  if (kind === 'alias') return { kind: 'alias', variableId: text(data.variableId) }
  if (kind === 'boolean') return { kind: 'boolean', value: bool(data.value) }
  if (kind === 'number') return { kind: 'number', value: num(data.value) }
  if (kind === 'string') return { kind: 'string', value: text(data.value) }
  if (kind === 'color') return { kind: 'color', value: colorSummary(data.value) }
  if (kind === 'expression')
    return { kind: 'expression', fn: text(data.fn), args: list(data.args).map(canonicalVarValue) }
  return { kind: 'boolean', value: bool(data.value) }
}

function canonicalTransition(raw: unknown): Record<string, unknown> {
  const data = record(raw)
  const out: Record<string, unknown> = {
    type: canonEnum(data.type, TRANSITION_TYPES, 'INSTANT'),
    duration: num(data.duration)
  }
  if (typeof data.easing === 'string') out.easing = canonEnum(data.easing, EASINGS, 'EASE_OUT')
  const curve = data.easingCurve
  if (typeof curve === 'object' && curve !== null && !Array.isArray(curve)) {
    const c = record(curve)
    out.easingCurve = { x1: num(c.x1), y1: num(c.y1), x2: num(c.x2), y2: num(c.y2) }
  }
  const spring = data.easingSpring
  if (typeof spring === 'object' && spring !== null && !Array.isArray(spring)) {
    const sp = record(spring)
    out.easingSpring = {
      mass: num(sp.mass, 1),
      stiffness: num(sp.stiffness, 100),
      damping: num(sp.damping),
      initialVelocity: num(sp.initialVelocity)
    }
  }
  return out
}

function canonicalAction(raw: unknown): PrototypeAction {
  const data = record(raw)
  const type = text(data.type)
  if (type === 'CLOSE') return { type: 'CLOSE' } as PrototypeAction
  if (type === 'NODE')
    return {
      type: 'NODE',
      nodeId: typeof data.nodeId === 'string' ? data.nodeId : null,
      navigation: canonEnum(data.navigation, NAVIGATIONS, 'NAVIGATE'),
      overlayPosition: canonEnum(data.overlayPosition, OVERLAY_POSITIONS, 'CENTER'),
      transition: canonicalTransition(data.transition)
    } as PrototypeAction
  if (type === 'SET_VARIABLE')
    return {
      type: 'SET_VARIABLE',
      variableId: typeof data.variableId === 'string' ? data.variableId : null,
      value: canonicalVarValue(data.value)
    } as PrototypeAction
  if (type === 'SET_VARIABLE_MODE')
    return {
      type: 'SET_VARIABLE_MODE',
      collectionId: typeof data.collectionId === 'string' ? data.collectionId : null,
      modeId: typeof data.modeId === 'string' ? data.modeId : null
    } as PrototypeAction
  if (type === 'CONDITIONAL')
    return {
      type: 'CONDITIONAL',
      blocks: list(data.blocks).map((rawBlock) => {
        const block = record(rawBlock)
        const condition =
          block.condition === undefined || block.condition === null
            ? undefined
            : canonicalVarValue(block.condition)
        return {
          ...(condition === undefined ? {} : { condition }),
          actions: list(block.actions).map(canonicalAction)
        }
      })
    } as PrototypeAction
  return { type: 'BACK' } as PrototypeAction
}

function canonicalStoredValue(raw: unknown): unknown {
  if (typeof raw === 'number' || typeof raw === 'string' || typeof raw === 'boolean') return raw
  const data = record(raw)
  if (typeof data.aliasId === 'string') return { aliasId: data.aliasId }
  if (typeof data.kind !== 'string' && typeof data.r === 'number')
    return { r: num(data.r), g: num(data.g), b: num(data.b), a: num(data.a, 1) }
  return { kind: 'other' }
}

function canonicalRevert(raw: unknown): unknown {
  const data = record(raw)
  const out: Record<string, unknown> = { kind: text(data.kind) }
  for (const key of ['watchId', 'rootId', 'instanceId', 'from', 'to', 'frameId'])
    if (key in data) out[key] = text(data[key])
  if (data.transition !== undefined && data.transition !== null && typeof data.transition === 'object')
    out.transition = canonicalTransition(data.transition)
  else out.transition = null
  return out
}

/** Builds the graph fixture both drivers use: a fresh graph, added pages and nodes by id. */
function buildGraph(spec: JsonObject): SceneGraph {
  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  for (const pageName of list(spec.pages)) graph.addPage(text(pageName))
  const pages = graph.getPages()
  const nodes = list(spec.nodes).map(record)
  const accepted: { id: string; node: JsonObject }[] = []
  const ids = new Set<string>()
  for (const node of nodes) {
    if (typeof node.id !== 'string' || node.id === '' || ids.has(node.id)) continue
    const parent = resolveParent(node.parent, pages, ids)
    if (parent === undefined) continue
    const rawType = text(node.type, 'FRAME')
    const type = Object.hasOwn(NODE_TYPES, rawType) ? rawType : 'FRAME'
    graph.createNodeWithId(node.id, type as NodeType, parent, {})
    ids.add(node.id)
    accepted.push({ id: node.id, node })
  }
  for (const { id, node } of accepted) {
    const fields: Record<string, unknown> = {}
    if (typeof node.name === 'string') fields.name = node.name
    if (typeof node.visible === 'boolean') fields.visible = node.visible
    for (const key of [
      'x',
      'y',
      'width',
      'height',
      'rotation',
      'opacity',
      'cornerRadius',
      'topLeftRadius',
      'topRightRadius',
      'bottomRightRadius',
      'bottomLeftRadius'
    ] as const) {
      if (typeof node[key] === 'number') fields[key] = node[key]
    }
    if (typeof node.text === 'string') fields.text = node.text
    if (typeof node.layoutMode === 'string')
      fields.layoutMode = canonEnum(node.layoutMode, LAYOUT_MODES, 'NONE')
    if (typeof node.primaryAxisSizing === 'string')
      fields.primaryAxisSizing = canonEnum(node.primaryAxisSizing, SIZING_MODES, 'FIXED')
    if (typeof node.counterAxisSizing === 'string')
      fields.counterAxisSizing = canonEnum(node.counterAxisSizing, SIZING_MODES, 'FIXED')
    if (typeof node.overflowDirection === 'string')
      fields.overflowDirection = canonEnum(node.overflowDirection, OVERFLOW_DIRECTIONS, 'NONE')
    if (typeof node.scrollBehavior === 'string')
      fields.scrollBehavior = canonEnum(node.scrollBehavior, SCROLL_BEHAVIORS, 'SCROLLS')
    if (typeof node.clipsContent === 'boolean') fields.clipsContent = node.clipsContent
    if (typeof node.componentId === 'string') fields.componentId = node.componentId
    if (typeof node.instanceOf === 'string') fields.componentId = node.instanceOf
    if (node.variableModes !== undefined && typeof node.variableModes === 'object') {
      fields.variableModes = Object.fromEntries(
        Object.entries(record(node.variableModes)).map(([key, value]) => [key, text(value)])
      )
    }
    if (
      node.componentPropertyValues !== undefined &&
      typeof node.componentPropertyValues === 'object'
    ) {
      fields.componentPropertyValues = Object.fromEntries(
        Object.entries(record(node.componentPropertyValues)).map(([key, value]) => [key, text(value)])
      )
    }
    if (node.derivedLayout !== undefined) fields.derivedLayout = node.derivedLayout
    if (Array.isArray(node.fills))
      fields.fills = list(node.fills).map((raw): Fill => {
        const fill = record(raw)
        return {
          type: 'SOLID',
          color: { r: num(fill.r), g: num(fill.g), b: num(fill.b), a: num(fill.a, 1) },
          opacity: num(fill.opacity, 1),
          visible: true,
          blendMode: 'NORMAL'
        } as Fill
      })
    if (Object.keys(fields).length > 0) graph.updateNode(id, fields as never)
    if (Array.isArray(node.prototypeReactions))
      graph.updateNode(id, {
        prototypeReactions: list(node.prototypeReactions).map((reaction): PrototypeReaction => {
          const entry = record(reaction)
          const trigger = record(entry.trigger)
          const rawTrigger = text(trigger.type, 'ON_CLICK')
          return {
            actions: Array.isArray(entry.actions)
              ? list(entry.actions).map(canonicalAction)
              : [],
            id: text(entry.id),
            trigger: {
              delay: num(trigger.delay),
              type: (Object.hasOwn(TRIGGER_TYPES, rawTrigger)
                ? rawTrigger
                : 'ON_CLICK') as PrototypeTriggerType
            }
          }
        })
      } as never)
  }
  for (const { id, node } of accepted) {
    if (typeof node.instanceOf === 'string')
      populateInstanceChildren(graph, id, node.instanceOf, 'deep')
  }
  for (const raw of list(spec.collections)) {
    const collection = record(raw)
    graph.addCollection({
      id: text(collection.id),
      name: text(collection.name),
      modes: list(collection.modes).map((mode) => {
        const entry = record(mode)
        return { modeId: text(entry.modeId), name: text(entry.name) }
      }),
      defaultModeId: text(collection.defaultModeId),
      variableIds: []
    } as never)
  }
  for (const raw of list(spec.variables)) {
    const variable = record(raw)
    const valuesByMode: Record<string, unknown> = {}
    for (const [modeId, value] of Object.entries(record(variable.valuesByMode)))
      valuesByMode[modeId] = canonicalStoredValue(value)
    graph.addVariable({
      id: text(variable.id),
      name: text(variable.name),
      type: text(variable.type, 'FLOAT'),
      collectionId: text(variable.collectionId),
      valuesByMode,
      description: '',
      hiddenFromPublishing: false
    } as never)
  }
  for (const raw of list(spec.activeModes)) {
    const mode = record(raw)
    graph.activeMode.set(text(mode.collectionId), text(mode.modeId))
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

function nodeOf(graph: SceneGraph, id: string): SceneNode | undefined {
  return id === '' ? undefined : graph.getNode(id)
}

function reactionsOf(spec: unknown): PrototypeReaction[] {
  return list(record(spec).reactions).map((reaction): PrototypeReaction => {
    const entry = record(reaction)
    const trigger = record(entry.trigger)
    const rawTrigger = text(trigger.type, 'ON_CLICK')
    return {
      actions: [],
      id: text(entry.id),
      trigger: {
        delay: num(trigger.delay),
        type: (Object.hasOwn(TRIGGER_TYPES, rawTrigger)
          ? rawTrigger
          : 'ON_CLICK') as PrototypeTriggerType
      }
    }
  })
}

function transitionSummary(value: unknown): unknown {
  const data = record(value)
  return {
    type: text(data.type, 'INSTANT'),
    duration: num(data.duration),
    easing: typeof data.easing === 'string' ? data.easing : null
  }
}

function varValueSummary(value: unknown): unknown {
  if (value === null || value === undefined) return null
  if (typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean')
    return value
  const data = record(value)
  if (typeof data.aliasId === 'string') return { kind: 'alias', variableId: data.aliasId }
  if (typeof data.kind === 'string') {
    if (data.kind === 'alias') return { kind: 'alias', variableId: text(data.variableId) }
    if (data.kind === 'expression')
      return { kind: 'expression', fn: text(data.fn), args: list(data.args).map(varValueSummary) }
    if (data.kind === 'color') return { kind: 'color', value: colorSummary(data.value) }
    if (data.kind === 'number') return { kind: 'number', value: num(data.value) }
    if (data.kind === 'string') return { kind: 'string', value: text(data.value) }
    if (data.kind === 'boolean') return { kind: 'boolean', value: bool(data.value) }
    return { kind: 'other' }
  }
  if (typeof data.r === 'number') return colorSummary(value)
  return { kind: 'other' }
}

function actionSummary(action: PrototypeAction): unknown {
  if (action.type === 'NODE')
    return {
      type: 'NODE',
      navigation: action.navigation,
      nodeId: action.nodeId ?? null,
      overlayPosition: action.overlayPosition,
      transition: transitionSummary(action.transition)
    }
  if (action.type === 'BACK') return { type: 'BACK' }
  if (action.type === 'CLOSE') return { type: 'CLOSE' }
  if (action.type === 'SET_VARIABLE')
    return {
      type: 'SET_VARIABLE',
      variableId: action.variableId ?? null,
      value: varValueSummary(action.value)
    }
  if (action.type === 'SET_VARIABLE_MODE')
    return {
      type: 'SET_VARIABLE_MODE',
      collectionId: action.collectionId ?? null,
      modeId: action.modeId ?? null
    }
  return {
    type: 'CONDITIONAL',
    blocks: action.blocks.map((block) => ({
      condition: block.condition ? varValueSummary(block.condition) : null,
      actions: block.actions.map(actionSummary)
    }))
  }
}

function mintNormalizer(original: Set<string>): (id: string) => string {
  const minted = new Map<string, string>()
  return (id: string) => {
    if (original.has(id)) return id
    let alias = minted.get(id)
    if (!alias) {
      alias = `<minted:${minted.size}>`
      minted.set(id, alias)
    }
    return alias
  }
}

function nodeSummary(node: SceneNode, normalize: (id: string) => string): unknown {
  return {
    id: normalize(node.id),
    name: node.name,
    type: node.type,
    parentId: node.parentId ? normalize(node.parentId) : null,
    childIds: node.childIds.map(normalize),
    x: node.x,
    y: node.y,
    width: node.width,
    height: node.height,
    rotation: node.rotation,
    opacity: node.opacity,
    cornerRadius: node.cornerRadius,
    visible: node.visible,
    layoutMode: node.layoutMode,
    fills: node.fills.map((fill) =>
      fill.type === 'SOLID'
        ? { type: 'SOLID', color: colorSummary(fill.color), opacity: fill.opacity }
        : { type: fill.type }
    ),
    prototypeReactions: node.prototypeReactions.map((reaction) => ({
      id: reaction.id,
      trigger: reaction.trigger.type,
      delay: reaction.trigger.delay,
      actions: reaction.actions.map(actionSummary)
    })),
    componentId: node.componentId ? normalize(node.componentId) : null,
    variableModes: node.variableModes,
    text: node.text
  }
}

function graphSummary(
  graph: SceneGraph,
  normalize: (id: string) => string
): unknown {
  return {
    rootId: normalize(graph.rootId),
    nodes: [...graph.getAllNodes()].map((node) => nodeSummary(node, normalize)),
    variables: [...graph.variables.values()].map((variable) => ({
      id: variable.id,
      collectionId: variable.collectionId,
      valuesByMode: Object.fromEntries(
        Object.entries(variable.valuesByMode).map(([modeId, value]) => [
          modeId,
          varValueSummary(value)
        ])
      )
    })),
    collections: [...graph.variableCollections.values()].map((collection) => ({
      id: collection.id,
      defaultModeId: collection.defaultModeId,
      modes: collection.modes.map((mode) => mode.modeId),
      variableIds: [...collection.variableIds]
    })),
    activeMode: Object.fromEntries(graph.activeMode)
  }
}

function stepSummary(
  step: PlayStep,
  normalize: (id: string) => string,
  seeks: number[]
): unknown {
  const out: JsonObject = {
    session: step.session,
    changed: step.changed
      ? {
          rootId: normalize(step.changed.rootId),
          instanceId: normalize(step.changed.instanceId),
          from: normalize(step.changed.from),
          to: normalize(step.changed.to)
        }
      : null
  }
  if (step.scrolled)
    out.scrolled = step.scrolled.map((change) => ({
      id: normalize(change.id),
      from: change.from,
      to: change.to
    }))
  if (step.reveal !== undefined) out.reveal = step.reveal
  if (step.variablesRefused !== undefined) out.variablesRefused = step.variablesRefused
  if (step.action) out.action = actionSummary(step.action)
  if (step.repaint) out.repaint = true
  if (step.animation) {
    const animation = step.animation
    const frames = []
    for (const progress of seeks) {
      animation.seek(progress)
      frames.push({
        progress,
        revision: animation.revision,
        graph: graphSummary(animation.graph, normalize)
      })
    }
    out.animation = {
      rootId: normalize(animation.rootId),
      touched: [...animation.touched].map(normalize),
      revision: animation.revision,
      frames
    }
  }
  return out
}

function sortedScrollRecord(scroll: Map<string, { x: number; y: number }>): JsonObject {
  return Object.fromEntries(
    [...scroll.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
  )
}

function clickSummary(click: { sourceId: string; action: PrototypeAction; transition: unknown } | null): unknown {
  if (!click) return null
  return {
    sourceId: click.sourceId,
    action: actionSummary(click.action),
    transition: click.transition ? transitionSummary(click.transition) : null
  }
}

function timelineSummary(timeline: Timeline, normalize: (id: string) => string): unknown {
  return {
    durationMs: timeline.durationMs,
    loops: timeline.loops,
    truncated: timeline.truncated,
    segments: timeline.segments.map((segment) => {
      if (segment.kind === 'hold')
        return {
          kind: 'hold',
          session: segment.session,
          startMs: segment.startMs,
          endMs: segment.endMs,
          graph: segment.graph ? graphSummary(segment.graph, normalize) : null
        }
      return {
        kind: segment.kind,
        from: segment.from,
        to: segment.to,
        startMs: segment.startMs,
        endMs: segment.endMs,
        fadeMs: segment.fadeMs,
        easing: segment.easing ?? null,
        easingCurve: segment.easingCurve
          ? {
              x1: segment.easingCurve.x1,
              y1: segment.easingCurve.y1,
              x2: segment.easingCurve.x2,
              y2: segment.easingCurve.y2
            }
          : null,
        easingSpring: segment.easingSpring
          ? {
              mass: segment.easingSpring.mass,
              stiffness: segment.easingSpring.stiffness,
              damping: segment.easingSpring.damping,
              initialVelocity: segment.easingSpring.initialVelocity
            }
          : null,
        fromGraph: segment.fromGraph ? graphSummary(segment.fromGraph, normalize) : null,
        toGraph: segment.toGraph ? graphSummary(segment.toGraph, normalize) : null
      }
    }),
    steps: timeline.steps.map((step) => ({
      atMs: step.atMs,
      frameId: step.frameId,
      trigger: step.trigger,
      transition: step.transition
    })),
    skippedClicks: timeline.skippedClicks.map((click) => ({
      atMs: click.atMs,
      nodeId: click.nodeId
    })),
    overlayPositions: timeline.overlayPositions
  }
}

function frameSummary(frame: TimelineFrame, normalize: (id: string) => string): unknown {
  if ('smart' in frame)
    return {
      kind: 'smart',
      progress: frame.progress,
      from: frame.smart.from,
      to: frame.smart.to,
      startMs: frame.smart.startMs,
      endMs: frame.smart.endMs,
      fadeMs: frame.smart.fadeMs,
      easing: frame.smart.easing ?? null
    }
  if ('from' in frame)
    return {
      kind: 'mix',
      from: frame.from,
      to: frame.to,
      mix: frame.mix,
      fromGraph: frame.fromGraph ? graphSummary(frame.fromGraph, normalize) : null,
      toGraph: frame.toGraph ? graphSummary(frame.toGraph, normalize) : null
    }
  return {
    kind: 'hold',
    session: frame.session,
    graph: frame.graph ? graphSummary(frame.graph, normalize) : null
  }
}

function runScript(script: JsonObject): unknown {
  switch (text(script.op)) {
    // --- easing.ts, pointer.ts, reactions.ts, session.ts, timeline.ts (bridged helpers) --------
    case 'easingAt':
      return ok(easingAt(script.easing as never, script.progress as never, script.playback as never))
    case 'easingCSS':
      return ok(easingCSS(script.easing as never, script.curve as never))
    case 'primaryAction':
      return ok(primaryAction(script.reaction as never))
    case 'dissolveEasing':
      return ok(dissolveEasing(script.progress as never))
    case 'sameReaction':
      return ok(sameReaction(script.a as never, script.b as never))
    case 'evaluateVariable':
      return (() => {
        const aliases = record(script.aliases)
        const result = evaluateVariable(
          script.value as never,
          (id: string) => aliases[id] as never
        )
        return result.ok ? ok(result.value) : err(result.reason)
      })()

    // --- session.ts, timeline.ts over plain values ------------------------------------------
    case 'startSession':
      return ok(startSession(text(script.frameId)))
    case 'shownFrame':
      return ok(shownFrame(session(script.session)))
    case 'restartSession':
      return ok(restartSession(session(script.session)))
    case 'sessionDrawKey':
      return ok(sessionDrawKey(session(script.session)))
    case 'transitionMs':
      return ok(transitionMs(action(script.action)))
    case 'animationFor':
      return ok(animationFor(session(script.session), action(script.action)))

    // --- over the graph ---------------------------------------------------------------------
    case 'framesOnPage':
      return ok(framesOnPage(buildGraph(record(script.graph)) as never, text(script.pageId)).map((n) => n.id))
    case 'topFrameOf': {
      const graph = buildGraph(record(script.graph))
      const frame = nodeOf(graph, text(script.id))
      return ok(frame ? [topFrameId(graph, frame)] : [])
    }
    case 'startFrame': {
      const graph = buildGraph(record(script.graph))
      const selected = new Set(list(script.selectedIds).map((id) => text(id)))
      return ok([startFrame(graph, text(script.pageId), selected)])
    }
    case 'step':
      return ok(step(buildGraph(record(script.graph)), session(script.session), action(script.action)))
    case 'scrollsInPlay': {
      const graph = buildGraph(record(script.graph))
      const node = nodeOf(graph, text(script.id))
      return ok(node !== undefined && scrollsInPlay(node))
    }
    case 'scrollRange':
      return ok(scrollRange(buildGraph(record(script.graph)) as never, text(script.id)))
    case 'scrollAlong': {
      const scroll = scrollMap(script.scroll)
      const rest = scrollAlong(
        buildGraph(record(script.graph)) as never,
        scroll,
        list(script.path).map((id) => text(id)),
        num(script.dx),
        num(script.dy)
      )
      return ok({ rest, scroll: scrollRecord(scroll) })
    }
    case 'clampScroll': {
      const scroll = scrollMap(script.scroll)
      clampScroll(buildGraph(record(script.graph)) as never, scroll)
      return ok(scrollRecord(scroll))
    }
    case 'scrollIntoView': {
      const scroll = scrollMap(script.scroll)
      const result = scrollIntoView(
        buildGraph(record(script.graph)) as never,
        scroll,
        text(script.rootId),
        text(script.targetId)
      )
      return ok({ ...result, scroll: scrollRecord(scroll) })
    }
    case 'scrollShiftX':
    case 'scrollShiftY': {
      const node = nodeOf(buildGraph(record(script.graph)), text(script.id))
      const offset = script.scroll === undefined ? undefined : vector(script.scroll)
      const fn = text(script.op) === 'scrollShiftX' ? scrollShiftX : scrollShiftY
      return ok(node === undefined ? 0 : fn(node, offset))
    }
    case 'liftedChildIds':
      return ok([
        ...liftedChildIds(
          buildGraph(record(script.graph)),
          list(script.childIds).map((id) => text(id)),
          script.scroll === undefined ? undefined : vector(script.scroll)
        )
      ])
    case 'playHitTest': {
      const graph = buildGraph(record(script.graph))
      const takesAll = bool(script.takesAll, true)
      const hit = playHitTest(
        graph as never,
        text(script.rootId),
        num(script.x),
        num(script.y),
        scrollMap(script.scroll),
        () => takesAll
      )
      return ok(hit ? hit.id : null)
    }
    case 'pointerPath': {
      const graph = buildGraph(record(script.graph))
      const takesAll = bool(script.takesAll, true)
      return ok([
        ...pointerPath(
          graph as never,
          text(script.rootId),
          num(script.x),
          num(script.y),
          scrollMap(script.scroll),
          () => takesAll
        )
      ])
    }
    case 'hasPointerTriggers':
      return ok(hasPointerTriggers(buildGraph(record(script.graph)) as never, text(script.rootId)))
    case 'pointerReactions': {
      const graph = buildGraph(record(script.graph))
      const trigger = canonEnum(script.trigger, TRIGGER_TYPES, 'ON_CLICK') as PrototypeTriggerType
      return ok(
        pointerReactions(graph as never, text(script.nodeId), trigger).map((reaction) => ({
          sourceId: reaction.sourceId,
          delayMs: reaction.delayMs,
          transition: reaction.transition ? reaction.transition.type : null
        }))
      )
    }
    case 'effectiveReactions': {
      const graph = buildGraph(record(script.graph))
      const node = nodeOf(graph, text(script.id))
      return ok(node ? summarizeReactions(effectiveReactions(graph as never, node as never)) : [])
    }
    case 'reactionsWithInherited': {
      const graph = buildGraph(record(script.graph))
      const node = nodeOf(graph, text(script.id))
      const from = nodeOf(graph, text(script.inheritedFrom))
      const inherited = from?.prototypeReactions ?? []
      return ok(node ? summarizeReactions(reactionsWithInherited(node as never, inherited)) : [])
    }
    case 'componentLayer': {
      const graph = buildGraph(record(script.graph))
      const node = nodeOf(graph, text(script.id))
      const layer = node ? componentLayer(graph as never, node as never) : undefined
      return ok(layer ? { id: layer.id } : null)
    }
    case 'componentLayerResolver': {
      const graph = buildGraph(record(script.graph))
      const resolve = componentLayerResolver(graph as never)
      return ok(
        list(script.ids).map((raw) => {
          const node = nodeOf(graph, text(raw))
          const layer = node ? resolve(node as never) : undefined
          return layer ? { id: layer.id } : null
        })
      )
    }
    case 'withoutInheritedCopies': {
      const graph = buildGraph(record(script.graph))
      const main = nodeOf(graph, text(script.previousMainId))
      return ok(summarizeReactions(withoutInheritedCopies(reactionsOf(script.own), main as never)))
    }
    // --- scenes, timeline and smart animate ------------------------------------------------
    case 'asInstanceEdit': {
      const reaction = reactionsOf({ reactions: [script.reaction] })[0]
      if (!reaction) return err('TypeError: missing reaction')
      const inherited = reactionsOf({ reactions: list(script.inherited) })
      const result = asInstanceEdit(reaction, inherited)
      const changed = result.id !== reaction.id
      return ok({
        changed,
        id: changed ? '<minted>' : result.id,
        trigger: result.trigger.type,
        delay: result.trigger.delay,
        actions: result.actions.length
      })
    }
    case 'changeTarget': {
      const graph = buildGraph(record(script.graph))
      return ok(
        changeTarget(
          graph as never,
          text(script.rootId),
          text(script.sourceId),
          text(script.variantId)
        )
      )
    }
    case 'createPlayScene': {
      const graph = buildGraph(record(script.graph))
      const original = new Set(graph.getAllNodes().map((node) => node.id))
      const normalize = mintNormalizer(original)
      const scene = createPlayScene(graph as never, text(script.rootId))
      const results = []
      for (const raw of list(script.changes)) {
        const change = record(raw)
        const changed = scene.changeTo(text(change.sourceId), text(change.variantId))
        results.push({
          changed: changed
            ? {
                rootId: normalize(changed.rootId),
                instanceId: normalize(changed.instanceId),
                from: normalize(changed.from),
                to: normalize(changed.to)
              }
            : null,
          revision: scene.revision,
          touched: [...scene.touched].map(normalize),
          document: graphSummary(graph, (id) => id),
          copy: graphSummary(scene.graph, normalize)
        })
      }
      return ok({ results })
    }
    case 'matchLayers': {
      const graph = buildGraph(record(script.graph))
      const match = matchLayers(graph as never, text(script.fromRootId), graph as never, text(script.toRootId))
      return ok({ pairs: match.pairs, leaving: match.leaving, entering: match.entering })
    }
    case 'createSmartAnimation': {
      const graph = buildGraph(record(script.graph))
      const original = new Set(graph.getAllNodes().map((node) => node.id))
      const normalize = mintNormalizer(original)
      const animation = createSmartAnimation(
        { graph: graph as never, rootId: text(script.fromRootId) },
        { graph: graph as never, rootId: text(script.toRootId) },
        script.easing === undefined ? undefined : (script.easing as never),
        script.playback === undefined ? undefined : (script.playback as never)
      )
      const frames = []
      for (const raw of list(script.seeks)) {
        const progress = num(raw)
        animation.seek(progress)
        frames.push({
          progress,
          revision: animation.revision,
          graph: graphSummary(animation.graph, normalize)
        })
      }
      return ok({
        rootId: animation.rootId,
        touched: [...animation.touched].map(normalize),
        revision: animation.revision,
        frames
      })
    }
    case 'playScenes': {
      const graph = buildGraph(record(script.graph))
      const original = new Set(graph.getAllNodes().map((node) => node.id))
      const normalize = mintNormalizer(original)
      const limit = typeof script.limit === 'number' ? script.limit : PLAY_SCENE_LIMIT
      const play = createPlayScenes(() => graph, limit)
      const results = []
      for (const raw of list(script.actions)) {
        const item = record(raw)
        const kind = text(item.kind)
        if (kind === 'hasVariables') {
          results.push(play.hasVariables())
        } else if (kind === 'resolve') {
          const action = canonicalAction(item.action)
          const rootId = typeof item.rootId === 'string' ? text(item.rootId) : undefined
          const resolved = play.resolve(action, rootId)
          results.push('refused' in resolved ? { refused: resolved.refused } : { action: actionSummary(resolved.action) })
        } else if (kind === 'resolveBranch') {
          const action = canonicalAction(item.action)
          const rootId = typeof item.rootId === 'string' ? text(item.rootId) : undefined
          const branch = play.resolveBranch(action, rootId)
          results.push(
            'refused' in branch
              ? { refused: branch.refused }
              : { actions: branch.actions.map(actionSummary) }
          )
        } else if (kind === 'run') {
          const clickData = record(item.click)
          const transition =
            clickData.transition === undefined ||
            clickData.transition === null ||
            typeof clickData.transition !== 'object'
              ? null
              : (canonicalTransition(clickData.transition) as never)
          const click = {
            sourceId: text(clickData.sourceId),
            action: canonicalAction(clickData.action),
            transition
          }
          const rootId = typeof item.rootId === 'string' ? text(item.rootId) : undefined
          const step = play.run(session(item.session), click as never, rootId)
          const seeks = list(item.seeks).map((value) => num(value))
          results.push(stepSummary(step, normalize, seeks))
        } else if (kind === 'revert') {
          const step = play.revert(session(item.session), canonicalRevert(item.revert) as never)
          results.push(stepSummary(step, normalize, list(item.seeks).map((value) => num(value))))
        } else if (kind === 'graphFor') {
          results.push(graphSummary(play.graphFor(text(item.rootId)), normalize))
        } else if (kind === 'cloneGraphFor') {
          results.push(graphSummary(play.cloneGraphFor(text(item.rootId)), normalize))
        } else if (kind === 'instanceTimeouts') {
          results.push(
            play.instanceTimeouts(text(item.rootId)).map((timeout) => ({
              sourceId: normalize(timeout.sourceId),
              variantId: normalize(timeout.variantId),
              reactionId: timeout.reactionId,
              action: actionSummary(timeout.action),
              delayMs: timeout.delayMs
            }))
          )
        } else if (kind === 'scrollBy') {
          const rest = play.scrollBy(
            text(item.rootId),
            list(item.path).map((id) => text(id)),
            num(item.dx),
            num(item.dy)
          )
          results.push({ rest, scroll: sortedScrollRecord(play.scroll as never) })
        } else if (kind === 'setScroll') {
          play.setScroll(text(item.id), vector(item.offset))
          results.push(null)
        } else if (kind === 'forget') {
          play.forget(list(item.nodeIds).map((id) => text(id)))
          results.push(null)
        } else if (kind === 'clear') {
          play.clear()
          results.push(null)
        } else if (kind === 'views') {
          results.push({
            views: [...play.views.keys()].map(normalize),
            scroll: sortedScrollRecord(play.scroll as never)
          })
        } else if (kind === 'scroll') {
          results.push(sortedScrollRecord(play.scroll as never))
        } else {
          results.push(err(`unknown playScenes action ${kind}`))
        }
      }
      return ok(results)
    }
    case 'timeoutReactions': {
      const graph = buildGraph(record(script.graph))
      return ok(
        timeoutReactions(graph as never, session(script.session)).map((entry) => ({
          action: actionSummary(entry.action),
          delayMs: entry.delayMs
        }))
      )
    }
    case 'reactionAt': {
      const graph = buildGraph(record(script.graph))
      const trigger = canonEnum(script.trigger, TRIGGER_TYPES, 'ON_CLICK') as PrototypeTriggerType
      const scroll = script.scroll === undefined ? undefined : scrollMap(script.scroll)
      const click = reactionAt(
        graph as never,
        session(script.session),
        num(script.x),
        num(script.y),
        trigger,
        scroll as never
      )
      return ok(clickSummary(click))
    }
    case 'planTimeline': {
      const graph = buildGraph(record(script.graph))
      const original = new Set(graph.getAllNodes().map((node) => node.id))
      const normalize = mintNormalizer(original)
      const optionsData = record(script.options)
      const options = {
        startFrameId: text(optionsData.startFrameId),
        clicks: list(optionsData.clicks).map((raw) => {
          const click = record(raw)
          return { atMs: num(click.atMs), nodeId: text(click.nodeId) }
        }),
        maxMs: num(optionsData.maxMs),
        tailMs: num(optionsData.tailMs)
      }
      try {
        const timeline = planTimeline(graph as never, options)
        const frames = list(script.framesAt).map((at) =>
          frameSummary(frameAt(timeline, num(at)), normalize)
        )
        return ok({ timeline: timelineSummary(timeline, normalize), frames })
      } catch (error) {
        if (error instanceof TimelineError)
          return err(`TimelineError[${error.reason}]: ${error.message}`)
        return err(String(error))
      }
    }
    case 'frameAtEmpty': {
      try {
        frameAt(
          {
            segments: [],
            durationMs: 0,
            skippedClicks: [],
            loops: false,
            truncated: false,
            steps: [],
            overlayPositions: {}
          } as never,
          num(script.atMs)
        )
        return ok(null)
      } catch (error) {
        if (error instanceof TimelineError)
          return err(`TimelineError[${error.reason}]: ${error.message}`)
        return err(String(error))
      }
    }
    case 'snapshotPlayFrame': {
      const graph = buildGraph(record(script.graph))
      const calls: unknown[] = []
      const surfaceOk = bool(script.surface, true)
      const encodeOk = bool(script.encode, true)
      const fakeCanvas = {
        clear: (color: unknown) => calls.push(['clear', color]),
        scale: (x: number, y: number) => calls.push(['scale', x, y]),
        translate: (x: number, y: number) => calls.push(['translate', x, y])
      }
      const fakeSurface = {
        getCanvas: () => fakeCanvas,
        flush: () => calls.push(['flush']),
        makeImageSnapshot: () => ({
          encodeToBytes: () => (encodeOk ? new Uint8Array([1, 2, 3]) : null),
          delete: () => calls.push(['image.delete'])
        }),
        delete: () => calls.push(['surface.delete'])
      }
      const renderer = {
        ck: {
          TRANSPARENT: 0,
          MakeSurface: (width: number, height: number) => {
            calls.push(['makeSurface', width, height])
            return surfaceOk ? fakeSurface : null
          }
        },
        worldViewport: null as unknown,
        invalidateNodePicture: (id: string) => calls.push(['invalidate', id]),
        renderNode: (
          _canvas: unknown,
          _graph: unknown,
          id: string,
          options: { playing?: boolean; playScroll?: Map<string, { x: number; y: number }> }
        ) => {
          calls.push([
            'render',
            id,
            options.playing === true,
            options.playScroll ? Object.fromEntries(options.playScroll) : null,
            renderer.worldViewport
          ])
        }
      }
      const bytes = snapshotPlayFrame(renderer as never, graph as never, text(script.frameId), {
        scale: script.scale === undefined ? 1 : num(script.scale),
        scroll: script.scroll === undefined ? undefined : scrollMap(script.scroll),
        touched: script.touched === undefined ? undefined : list(script.touched).map((id) => text(id))
      })
      return ok({ bytes: bytes ? [...bytes] : null, calls })
    }
    default:
      return err(`unknown op ${text(script.op)}`)
  }
}

function topFrameId(graph: SceneGraph, node: SceneNode): string | null {
  let top: SceneNode | null = node
  while (top?.parentId) {
    const parent = graph.getNode(top.parentId)
    if (!parent || parent.type === 'CANVAS') break
    top = parent
  }
  return top?.type === 'FRAME' ? top.id : null
}

function summarizeReactions(reactions: readonly PrototypeReaction[]) {
  return reactions.map((reaction) => ({
    id: reaction.id,
    trigger: reaction.trigger.type,
    actions: reaction.actions.length
  }))
}

export function runCorePrototypeScript(script: string): string {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return JSON.stringify({ error: 'invalid script' })
  }
  return JSON.stringify(runScript(parsed as JsonObject))
}
