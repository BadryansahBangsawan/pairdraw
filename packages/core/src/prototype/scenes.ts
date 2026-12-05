import type {
  PrototypeAction,
  PrototypeConditionalAction,
  PrototypeReaction,
  PrototypeSetVariableAction,
  PrototypeSetVariableModeAction,
  PrototypeTransition,
  SceneGraph,
  SceneNode,
  VariableValue
} from '@pairdraw/scene-graph'
import { instanceMainComponent } from '@pairdraw/scene-graph/instances'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import {
  createVariableResolver,
  getActiveModeId,
  getNodeVariableModeId,
  hasBoundPaints,
  refreshBoundPaints,
  type VariableResolver
} from '@pairdraw/scene-graph/variables'

import { extractPageContext, findPageId } from '#core/io/subgraph'

import type { PlayRevert } from './pointer'
import { componentLayerResolver, reactionsWithInherited } from './reactions'
import {
  changeTarget,
  createPlayScene,
  type PlayChange,
  type PlayScene,
  type PlaySceneView
} from './scene'
import { clampScroll, scrollAlong, scrollIntoView, type ScrollChange } from './scroll'
import { primaryAction, shownFrame, step, type PlayClick, type PlaySession } from './session'
import {
  createSmartAnimation,
  type PlayFrame,
  type SmartAnimation
} from './smart-animate/animation'
import { evaluateVariable, type PrototypeResolvedValue } from './variables'

/** How many changed frames play keeps; a frame dropped beyond them starts again as designed. */
export const PLAY_SCENE_LIMIT = 4

/**
 * An After delay reaction the layers a frame shows add: the layer it runs from, which is an
 * instance or a copy inside one, the main component or layer it stands for, whose reaction it is,
 * the reaction, its action, and the delay in milliseconds.
 */
export interface PlayTimeout {
  sourceId: string
  /** The main component an instance shows, or the main layer a copy stands for. */
  variantId: string
  reactionId: string
  action: PrototypeAction
  delayMs: number
}

/**
 * What a reaction did: the session after it, and the Change to it made, if it made one. A Scroll
 * to also says which frames it scrolled, for an animation to step between, and where the layer it
 * scrolled to is drawn now, for a screen that scrolls by panning to bring into view.
 */
export interface PlayStep {
  session: PlaySession
  changed: PlayChange | null
  scrolled?: ScrollChange[]
  reveal?: Vector | null
  /**
   * A Smart animate Change to's animation from the frame as it was to its copy as it is now, for
   * the player to run over the transition's duration; the copy shows the change at once.
   */
  animation?: SmartAnimation
  /** Why a variable action could not run; the player shows it instead of guessing a value. */
  variablesRefused?: string
  /** The action actually run, after a Conditional picked a branch. */
  action?: PrototypeAction
  /** Whether play's variable values changed, so a frame showing them must be drawn again. */
  repaint?: boolean
}

/**
 * The frames play changed, each kept as a private copy so the document never changes. Frames move
 * through the session as before; a Change to switches an instance on its frame's copy, which is
 * made at the first change, so a prototype without one copies nothing.
 */
export interface PlayScenes {
  /** The graph play reads a top-level frame from: its copy once changed, else the document. */
  graphFor(rootId: string): SceneGraph
  /**
   * A fresh copy of `rootId` with the session's variable values and modes applied, for a caller
   * that must keep the state it sees after play moves on (a video's earlier frames).
   */
  cloneGraphFor(rootId: string): SceneGraph
  /**
   * The action a Conditional would run now, resolving nested conditionals; a condition this build
   * cannot evaluate is refused with its reason.
   */
  resolve(
    action: PrototypeAction,
    rootId?: string
  ): { action: PrototypeAction } | { refused: string }
  /**
   * The actions of the first matching Conditional branch, or `[action]` for any other action; a
   * condition this build cannot evaluate is refused with its reason.
   */
  resolveBranch(
    action: PrototypeAction,
    rootId?: string
  ): { actions: readonly PrototypeAction[] } | { refused: string }
  /** Whether this session has changed a variable's value or a collection's mode. */
  hasVariables(): boolean
  /** The changed frames the canvas draws from their copies, by frame id. */
  readonly views: ReadonlyMap<string, PlaySceneView>
  /** How far play scrolled each frame that scrolls, by frame id. */
  readonly scroll: ReadonlyMap<string, Vector>
  /**
   * Scrolls the frames along `path`, a pointer's path in `rootId`, innermost first, and returns
   * what none of them could take, for the canvas to pan by.
   */
  scrollBy(rootId: string, path: readonly string[], dx: number, dy: number): Vector
  /** Sets one frame's offset, as an animated Scroll to steps it toward where it ends. */
  setScroll(id: string, offset: Vector): void
  /** Runs a reaction of a layer in `rootId`, the shown frame unless a timer names another. */
  run(session: PlaySession, click: PlayClick, rootId?: string): PlayStep
  /**
   * Undoes a While hovering or While pressing reaction, unless play moved on from what it did: an
   * instance that shows another variant by now, or an overlay or frame no longer shown.
   */
  revert(session: PlaySession, revert: PlayRevert): PlayStep
  /**
   * The After delay reactions of the instances `rootId` shows and of the copies inside them, by
   * the variants and main layers they stand for now.
   */
  instanceTimeouts(rootId: string): PlayTimeout[]
  /**
   * Drops the copies of frames that hold any of these document layers, after an edit to them:
   * the frame's own layers and the variants its copy holds.
   */
  forget(nodeIds: Iterable<string>): void
  clear(): void
}

export function createPlayScenes(
  getDocument: () => SceneGraph,
  limit = PLAY_SCENE_LIMIT
): PlayScenes {
  // Insertion order is use order: a frame changed again moves to the end, and the first goes.
  const scenes = new Map<string, PlayScene>()
  const scroll = new Map<string, Vector>()
  // The play session's variable values and mode overrides, applied only to frame copies.
  const values = new Map<string, PrototypeResolvedValue>()
  const modes = new Map<string, string>()

  function literalOf(value: VariableValue | undefined): PrototypeResolvedValue | undefined {
    if (typeof value === 'boolean' || typeof value === 'number' || typeof value === 'string')
      return value
    if (value && typeof value === 'object' && 'r' in value) return value
    return undefined
  }

  /**
   * The mode a top-level frame shows a collection in during play: the session's, else the one the
   * canvas resolves for the frame, its own or an ancestor's, then the active mode.
   */
  function modeIn(graph: SceneGraph, collectionId: string, rootId?: string): string {
    const mode = modes.get(collectionId)
    if (mode) return mode
    return rootId && graph.getNode(rootId)
      ? getNodeVariableModeId(graph, rootId, collectionId)
      : getActiveModeId(graph, collectionId)
  }

  /** A variable's value in play, following aliases; an alias cycle has no value. */
  function valueOf(
    variableId: string,
    rootId?: string,
    seen = new Set<string>()
  ): PrototypeResolvedValue | undefined {
    if (seen.has(variableId)) return undefined
    seen.add(variableId)
    const overlay = values.get(variableId)
    if (overlay !== undefined) return overlay
    const graph = rootId ? graphFor(rootId) : getDocument()
    const variable = graph.variables.get(variableId)
    if (!variable) return undefined
    const mode = modeIn(graph, variable.collectionId, rootId)
    const raw = mode ? variable.valuesByMode[mode] : undefined
    if (raw && typeof raw === 'object' && 'aliasId' in raw)
      return valueOf(raw.aliasId, rootId, seen)
    return literalOf(raw)
  }

  /**
   * Writes the session's values into a frame's copy. A value goes into every mode of its variable,
   * as `valueOf` reads it whatever the mode, so a layer pinned to another mode shows it.
   */
  function applyValues(graph: SceneGraph): void {
    // A play scene shares the document's variable table; copy it before an override touches it.
    if (graph.variables === getDocument().variables) graph.variables = new Map(graph.variables)
    for (const [variableId, value] of values) {
      const variable = graph.variables.get(variableId)
      if (!variable) continue
      const valuesByMode = { ...variable.valuesByMode }
      for (const { modeId } of graph.variableCollections.get(variable.collectionId)?.modes ?? [])
        valuesByMode[modeId] = value
      graph.variables.set(variableId, { ...variable, valuesByMode })
    }
  }

  /** Sets the session's modes on every layer of a frame's copy that does not show them yet. */
  function applyModes(graph: SceneGraph): void {
    if (modes.size === 0) return
    for (const node of graph.getAllNodes()) {
      if ([...modes].every(([collectionId, modeId]) => node.variableModes[collectionId] === modeId))
        continue
      const overrides = { ...node.variableModes }
      for (const [collectionId, modeId] of modes) overrides[collectionId] = modeId
      graph.updateNode(node.id, { variableModes: overrides })
    }
  }

  function applyVariables(graph: SceneGraph): void {
    applyValues(graph)
    applyModes(graph)
  }

  function sceneFor(rootId: string): PlayScene {
    const existing = scenes.get(rootId)
    if (existing) return existing
    const scene = createPlayScene(getDocument(), rootId)
    applyVariables(scene.graph)
    scenes.set(rootId, scene)
    return scene
  }

  function graphFor(rootId: string): SceneGraph {
    if (values.size === 0 && modes.size === 0) return scenes.get(rootId)?.graph ?? getDocument()
    return sceneFor(rootId).graph
  }

  /**
   * The frame as play shows it before a change: the document while play has not changed it, else
   * a copy of play's copy, which the change is about to edit in place.
   */
  function frameBefore(rootId: string): PlayFrame {
    const scene = scenes.get(rootId)
    if (!scene) return { graph: getDocument(), rootId }
    const pageId = findPageId(scene.graph, rootId) ?? scene.graph.rootId
    return {
      graph: extractPageContext(scene.graph, pageId, [rootId], { shareTables: true }),
      rootId
    }
  }

  /**
   * Runs a Change to on `rootId`'s copy, and with a Smart animate transition the animation from the
   * frame as it was.
   */
  function changeWith(
    rootId: string,
    sourceId: string,
    variantId: string,
    transition: PrototypeTransition | null
  ): Pick<PlayStep, 'changed' | 'animation'> {
    const smart = transition?.type === 'SMART_ANIMATE' && transition.duration > 0
    const before = smart && changeTarget(graphFor(rootId), rootId, sourceId, variantId)
    const from = before ? frameBefore(rootId) : null
    const changed = changeIn(rootId, sourceId, variantId)
    if (!changed || !from) return { changed }
    const to = { graph: graphFor(rootId), rootId }
    return {
      changed,
      animation: createSmartAnimation(from, to, transition?.easing, {
        curve: transition?.easingCurve,
        spring: transition?.easingSpring,
        duration: transition?.duration
      })
    }
  }

  function changeIn(rootId: string, sourceId: string, variantId: string): PlayChange | null {
    // Checked on what play shows now, so a Change to that cannot run copies nothing.
    if (!changeTarget(graphFor(rootId), rootId, sourceId, variantId)) return null
    const scene = sceneFor(rootId)
    const change = scene.changeTo(sourceId, variantId)
    scenes.delete(rootId)
    scenes.set(rootId, scene)
    for (const oldest of scenes.keys()) {
      if (scenes.size <= limit) break
      scenes.delete(oldest)
    }
    // What the switched instance holds may be shorter now than a frame scrolled past.
    if (change) clampScroll(scene.graph, scroll)
    return change
  }

  /**
   * Refreshes bound paints on layers a Change to swap touched: the swap writes applied paint
   * colors on its cloned layers, which otherwise shadow later variable or mode changes.
   */
  function refreshTouchedBoundPaints(scene: PlayScene): void {
    if (scene.touched.size === 0) return
    let resolver: VariableResolver | undefined
    for (const id of scene.touched) {
      const node = scene.graph.getNode(id)
      if (!node || !hasBoundPaints(node)) continue
      resolver ??= createVariableResolver(scene.graph)
      refreshBoundPaints(scene.graph, node, resolver)
    }
  }

  /** Brings every frame play keeps a copy of up to the session, `rootId`'s included. */
  function applyToScenes(rootId: string, apply: (scene: PlayScene) => void): void {
    sceneFor(rootId)
    for (const scene of scenes.values()) apply(scene)
  }

  function setVariableStep(
    session: PlaySession,
    action: PrototypeSetVariableAction,
    rootId: string
  ): PlayStep {
    if (!action.variableId) return { session, changed: null, action }
    const result = evaluateVariable(action.value, (id) => valueOf(id, rootId))
    if (!result.ok) return { session, changed: null, variablesRefused: result.reason, action }
    values.set(action.variableId, result.value)
    // Any variable can feed a color through a formula, so swapped paints are checked for every
    // value; only those whose color changed are rewritten.
    applyToScenes(rootId, (scene) => {
      applyValues(scene.graph)
      refreshTouchedBoundPaints(scene)
    })
    return { session, changed: null, repaint: true, action }
  }

  function setModeStep(
    session: PlaySession,
    action: PrototypeSetVariableModeAction,
    rootId: string
  ): PlayStep {
    if (!action.collectionId || !action.modeId) return { session, changed: null, action }
    modes.set(action.collectionId, action.modeId)
    applyToScenes(rootId, (scene) => {
      applyModes(scene.graph)
      refreshTouchedBoundPaints(scene)
    })
    return { session, changed: null, repaint: true, action }
  }

  /** Whether an evaluated variable counts as true for a Conditional. */
  function truthy(value: PrototypeResolvedValue): boolean {
    return (
      value === true ||
      (typeof value === 'number' && value !== 0) ||
      (typeof value === 'string' && value.length > 0)
    )
  }

  function takenBranch(
    action: PrototypeConditionalAction,
    rootId?: string
  ): { actions: readonly PrototypeAction[] } | { refused: string } {
    for (const block of action.blocks) {
      if (block.condition) {
        const result = evaluateVariable(block.condition, (id) => valueOf(id, rootId))
        if (!result.ok) return { refused: result.reason }
        if (!truthy(result.value)) continue
      }
      return { actions: block.actions }
    }
    return { actions: [] }
  }

  function resolveBranch(
    action: PrototypeAction,
    rootId?: string
  ): { actions: readonly PrototypeAction[] } | { refused: string } {
    if (action.type !== 'CONDITIONAL') return { actions: [action] }
    return takenBranch(action, rootId)
  }

  /** The first branch's action whose condition holds, resolving nested conditionals. */
  function resolveAction(
    action: PrototypeAction,
    rootId?: string
  ): { action: PrototypeAction } | { refused: string } {
    if (action.type !== 'CONDITIONAL') return { action }
    const branch = takenBranch(action, rootId)
    if ('refused' in branch) return branch
    if (branch.actions.length === 0) return { action }
    return resolveAction(branch.actions[0], rootId)
  }

  function mergeStep(target: PlayStep, next: PlayStep): void {
    target.session = next.session
    if (next.changed) target.changed = next.changed
    if (next.repaint) target.repaint = true
    if (next.scrolled?.length) target.scrolled = [...(target.scrolled ?? []), ...next.scrolled]
    if (next.reveal !== undefined) target.reveal = next.reveal
    if (next.animation) target.animation = next.animation
  }

  function conditionalStep(
    session: PlaySession,
    action: PrototypeConditionalAction,
    sourceId: string,
    rootId: string
  ): PlayStep {
    const branch = takenBranch(action, rootId)
    if ('refused' in branch) {
      return { session, changed: null, variablesRefused: branch.refused, action }
    }
    if (branch.actions.length === 0) return { session, changed: null, action }
    const merged: PlayStep = { session, changed: null, action }
    let currentRoot = rootId
    let primary: PrototypeAction | undefined
    for (const item of branch.actions) {
      const prevSession = merged.session
      const transition = item.type === 'NODE' ? item.transition : null
      const next = runAction(prevSession, { sourceId, action: item, transition }, currentRoot)
      mergeStep(merged, next)
      if (next.session !== prevSession) currentRoot = shownFrame(next.session)
      const transitioned =
        next.session !== prevSession ||
        next.changed !== null ||
        Boolean(next.animation) ||
        Boolean(next.scrolled?.length)
      if (next.action) {
        merged.action = next.action
        if (transitioned) primary = next.action
      }
      if (next.variablesRefused) {
        merged.variablesRefused = next.variablesRefused
        return merged
      }
    }
    if (primary) merged.action = primary
    return merged
  }

  function runAction(session: PlaySession, click: PlayClick, rootId: string): PlayStep {
    const { sourceId, action } = click
    if (action.type === 'SET_VARIABLE') return setVariableStep(session, action, rootId)
    if (action.type === 'SET_VARIABLE_MODE') return setModeStep(session, action, rootId)
    if (action.type === 'CONDITIONAL') return conditionalStep(session, action, sourceId, rootId)
    if (action.type === 'NODE' && action.navigation === 'CHANGE_TO') {
      if (!action.nodeId) return { session, changed: null, action }
      return { session, action, ...changeWith(rootId, sourceId, action.nodeId, action.transition) }
    }
    if (action.type === 'NODE' && action.navigation === 'SCROLL_TO') {
      if (!action.nodeId) return { session, changed: null, scrolled: [], reveal: null, action }
      const moved = scrollIntoView(graphFor(rootId), scroll, rootId, action.nodeId)
      return { session, changed: null, action, ...moved }
    }
    return { session: step(getDocument(), session, action), changed: null, action }
  }

  return {
    graphFor,
    cloneGraphFor(rootId) {
      const copy = createPlayScene(getDocument(), rootId)
      applyVariables(copy.graph)
      return copy.graph
    },
    resolve: resolveAction,
    resolveBranch,
    hasVariables: () => values.size > 0 || modes.size > 0,
    views: scenes,
    scroll,
    scrollBy(rootId, path, dx, dy) {
      return scrollAlong(graphFor(rootId), scroll, path, dx, dy)
    },
    setScroll(id, offset) {
      scroll.set(id, offset)
    },
    run(session, click, rootId = shownFrame(session)) {
      return runAction(session, click, rootId)
    },
    revert(session, revert) {
      if (revert.kind === 'change') {
        const graph = graphFor(revert.rootId)
        const instance = graph.getNode(revert.instanceId)
        if (!instance || instanceMainComponent(graph, instance)?.id !== revert.to) {
          return { session, changed: null }
        }
        const { rootId, instanceId, from, transition } = revert
        return { session, ...changeWith(rootId, instanceId, from, transition) }
      }
      const shown =
        revert.kind === 'overlay'
          ? session.overlays.at(-1) === revert.frameId
          : session.frameId === revert.frameId
      if (!shown) return { session, changed: null }
      const action = { type: revert.kind === 'overlay' ? 'CLOSE' : 'BACK' } as const
      return { session: step(getDocument(), session, action), changed: null }
    },
    instanceTimeouts(rootId) {
      const graph = graphFor(rootId)
      const timeouts: PlayTimeout[] = []
      const sourceOf = componentLayerResolver(graph)
      const collect = (node: SceneNode, variantId: string, inherited: PrototypeReaction[]) => {
        for (const reaction of reactionsWithInherited(node, inherited)) {
          const action = reaction.trigger.type === 'AFTER_TIMEOUT' && primaryAction(reaction)
          if (!action) continue
          timeouts.push({
            sourceId: node.id,
            variantId,
            reactionId: reaction.id,
            action,
            delayMs: reaction.trigger.delay * 1000
          })
        }
      }
      const visit = (id: string) => {
        for (const child of graph.getChildren(id)) {
          if (child.type === 'INSTANCE') {
            const main = instanceMainComponent(graph, child)
            if (main) collect(child, main.id, main.prototypeReactions)
          } else {
            // A plain copy inherits its main layer's After delay; the resolver reads each
            // instance's copy map once, so arming costs one search per instance, not per copy.
            const source = sourceOf(child)
            if (source && source.id !== child.id)
              collect(child, source.id, source.prototypeReactions)
          }
          visit(child.id)
        }
      }
      visit(rootId)
      return timeouts
    },
    forget(nodeIds) {
      const design = getDocument()
      for (const id of nodeIds) {
        for (const [rootId, scene] of scenes) {
          // The copy holds the frame and every variant its instances switch to, wherever they
          // are, under the page and document it copied, which an edit elsewhere touches too.
          const copied = scene.graph.getNode(id)
          const held = copied !== undefined && copied.type !== 'CANVAS' && id !== scene.graph.rootId
          if (design.isDescendant(id, rootId) || held) scenes.delete(rootId)
        }
      }
    },
    clear() {
      scenes.clear()
      scroll.clear()
      values.clear()
      modes.clear()
    }
  }
}
