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
  componentLayer,
  componentLayerResolver,
  effectiveReactions,
  reactionsWithInherited,
  sameReaction,
  withoutInheritedCopies
} from '../../../packages/core/src/prototype/reactions.ts'
import {
  primaryAction,
  restartSession,
  shownFrame,
  startFrame,
  startSession,
  step,
  type PlaySession
} from '../../../packages/core/src/prototype/session.ts'
import { clampScroll, scrollAlong, scrollIntoView, scrollRange, scrollShiftX, scrollShiftY, liftedChildIds, scrollsInPlay } from '../../../packages/core/src/prototype/scroll.ts'
import {
  animationFor,
  dissolveEasing,
  sessionDrawKey,
  transitionMs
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
    if (Object.keys(fields).length > 0) graph.updateNode(id, fields as never)
    if (Array.isArray(node.prototypeReactions))
      graph.updateNode(id, {
        prototypeReactions: list(node.prototypeReactions).map((reaction): PrototypeReaction => {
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
      } as never)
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
      const trigger = text(script.trigger, 'ON_CLICK') as PrototypeTriggerType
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
