import { primaryAction } from '@pairdraw/core/prototype'
import type {
  PrototypeAction,
  PrototypeActionType,
  PrototypeConditionalAction,
  PrototypeCubicBezier,
  PrototypeEasingType,
  PrototypeNavigationType,
  PrototypeNodeAction,
  PrototypeReaction,
  PrototypeSetVariableAction,
  PrototypeSpring,
  PrototypeTransitionType,
  PrototypeTriggerType,
  PrototypeVariableValue
} from '@pairdraw/scene-graph'
import { generateId } from '@pairdraw/scene-graph'

/** Figma's transition length for a new interaction, and its default delay, in seconds. */
export const DEFAULT_TRANSITION_DURATION = 0.3
export const DEFAULT_TIMEOUT_DELAY = 1

/**
 * A new interaction: a click that jumps to a frame the author picks. The panel shows one action
 * per interaction in this version, as Figma's first action row; `actions` keeps the array the
 * `.fig` model and Figma's plugin API use.
 */
export function createReaction(): PrototypeReaction {
  return {
    id: generateId(),
    trigger: { type: 'ON_CLICK', delay: 0 },
    actions: [nodeAction()]
  }
}

function nodeAction(action: Partial<PrototypeNodeAction> = {}): PrototypeNodeAction {
  return {
    type: 'NODE',
    nodeId: null,
    navigation: 'NAVIGATE',
    transition: { type: 'INSTANT', duration: DEFAULT_TRANSITION_DURATION },
    overlayPosition: 'CENTER',
    ...action
  }
}

function replaceAction(reaction: PrototypeReaction, action: PrototypeAction): PrototypeReaction {
  return { ...reaction, actions: [action, ...reaction.actions.slice(1)] }
}

export function withReaction(
  reactions: readonly PrototypeReaction[],
  reaction: PrototypeReaction
): PrototypeReaction[] {
  return [...reactions, reaction]
}

export function withoutReaction(
  reactions: readonly PrototypeReaction[],
  id: string
): PrototypeReaction[] {
  return reactions.filter((reaction) => reaction.id !== id)
}

/**
 * The interaction with one change to its trigger or first action. `next` reads the interaction as
 * it is, so callers patch only the field they change.
 */
export function withReactionChange(
  reactions: readonly PrototypeReaction[],
  id: string,
  next: (reaction: PrototypeReaction) => PrototypeReaction
): PrototypeReaction[] {
  return reactions.map((reaction) => (reaction.id === id ? next(reaction) : reaction))
}

/** Whether a trigger waits a delay first: After delay, Mouse enter, and Mouse leave. */
export function triggerHasDelay(type: PrototypeTriggerType): boolean {
  return type === 'AFTER_TIMEOUT' || type === 'MOUSE_ENTER' || type === 'MOUSE_LEAVE'
}

/**
 * Keeps the delay while it stays a delayed trigger; a new After delay gets Figma's default one, a
 * new Mouse enter or leave none, and any other trigger drops it.
 */
export function setTriggerType(
  reaction: PrototypeReaction,
  type: PrototypeTriggerType
): PrototypeReaction {
  if (reaction.trigger.type === type) return reaction
  const kept = triggerHasDelay(reaction.trigger.type) ? reaction.trigger.delay : 0
  if (!triggerHasDelay(type)) return { ...reaction, trigger: { type, delay: 0 } }
  const delay = type === 'AFTER_TIMEOUT' ? kept || DEFAULT_TIMEOUT_DELAY : kept
  return { ...reaction, trigger: { type, delay } }
}

export function setDelay(reaction: PrototypeReaction, delay: number): PrototypeReaction {
  return { ...reaction, trigger: { ...reaction.trigger, delay } }
}

/** The action a newly chosen kind starts as. */
function defaultAction(type: PrototypeActionType): PrototypeAction {
  if (type === 'NODE') return nodeAction()
  if (type === 'SET_VARIABLE')
    return { type, variableId: null, value: { kind: 'number', value: 0 } }
  if (type === 'SET_VARIABLE_MODE') return { type, collectionId: null, modeId: null }
  if (type === 'CONDITIONAL')
    return {
      type,
      blocks: [{ condition: { kind: 'boolean', value: true }, actions: [] }, { actions: [] }]
    }
  return { type }
}

/** The first action as another kind; a node action kept its frame while it stays one. */
export function setActionType(
  reaction: PrototypeReaction,
  type: PrototypeActionType
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type === type) return reaction
  return replaceAction(reaction, defaultAction(type))
}

/** The first action when it is a Set variable; edits of another kind leave the reaction alone. */
function variableAction(reaction: PrototypeReaction): PrototypeSetVariableAction | null {
  const current = primaryAction(reaction)
  return current?.type === 'SET_VARIABLE' ? current : null
}

/** Writes the variable a Set variable action sets. */
export function setVariableTarget(
  reaction: PrototypeReaction,
  variableId: string | null
): PrototypeReaction {
  const current = variableAction(reaction)
  if (!current || current.variableId === variableId) return reaction
  return replaceAction(reaction, { ...current, variableId })
}

/** Writes the value a Set variable action sets: a literal, a variable, or an expression. */
export function setVariableValue(
  reaction: PrototypeReaction,
  value: PrototypeVariableValue
): PrototypeReaction {
  const current = variableAction(reaction)
  if (!current) return reaction
  return replaceAction(reaction, { ...current, value })
}

/** Writes the collection mode a Change mode action switches to. */
export function setVariableModeTarget(
  reaction: PrototypeReaction,
  collectionId: string | null,
  modeId: string | null
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'SET_VARIABLE_MODE') return reaction
  if (current.collectionId === collectionId && current.modeId === modeId) return reaction
  return replaceAction(reaction, { ...current, collectionId, modeId })
}

/** The first action when it is a Conditional; edits of another kind leave the reaction alone. */
function conditionalAction(reaction: PrototypeReaction): PrototypeConditionalAction | null {
  const current = primaryAction(reaction)
  return current?.type === 'CONDITIONAL' ? current : null
}

/** The conditional with one branch replaced; a missing branch leaves the reaction alone. */
function withConditionalBlock(
  reaction: PrototypeReaction,
  index: number,
  change: (
    block: PrototypeConditionalAction['blocks'][number]
  ) => PrototypeConditionalAction['blocks'][number]
): PrototypeReaction {
  const current = conditionalAction(reaction)
  const block = current?.blocks[index]
  if (!current || !block) return reaction
  const blocks = current.blocks.map((existing, at) => (at === index ? change(existing) : existing))
  return replaceAction(reaction, { ...current, blocks })
}

/** Writes one branch's condition; undefined makes it the else branch. */
export function setConditionalCondition(
  reaction: PrototypeReaction,
  index: number,
  condition: PrototypeVariableValue | undefined
): PrototypeReaction {
  return withConditionalBlock(reaction, index, (block) => {
    const next = { ...block }
    if (condition) next.condition = condition
    else delete next.condition
    return next
  })
}

/** Points one branch at a frame, keeping the rest of a node action it already had. */
export function setConditionalTarget(
  reaction: PrototypeReaction,
  index: number,
  nodeId: string | null
): PrototypeReaction {
  return withConditionalBlock(reaction, index, (block) => {
    const first = block.actions.at(0)
    const action: PrototypeNodeAction =
      first?.type === 'NODE' ? { ...first, nodeId } : nodeAction({ nodeId })
    return { ...block, actions: [action, ...block.actions.slice(1)] }
  })
}

/** Adds an else-if branch before the final else. */
export function addConditionalBlock(reaction: PrototypeReaction): PrototypeReaction {
  const current = conditionalAction(reaction)
  if (!current) return reaction
  const blocks = [...current.blocks]
  blocks.splice(Math.max(blocks.length - 1, 0), 0, { actions: [] })
  return replaceAction(reaction, { ...current, blocks })
}

/** Removes one branch; the list always keeps its final else. */
export function removeConditionalBlock(
  reaction: PrototypeReaction,
  index: number
): PrototypeReaction {
  const current = conditionalAction(reaction)
  if (!current || current.blocks.length <= 1 || index < 0 || index >= current.blocks.length)
    return reaction
  const blocks = current.blocks.filter((_, at) => at !== index)
  return replaceAction(reaction, { ...current, blocks })
}

export function setNavigation(
  reaction: PrototypeReaction,
  navigation: PrototypeNodeAction['navigation']
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE' || current.navigation === navigation) return reaction
  // A frame, a variant, and a layer to scroll to are different picks; one does not carry over.
  const sameKind = targetKind(current.navigation) === targetKind(navigation)
  return replaceAction(reaction, {
    ...current,
    navigation,
    nodeId: sameKind ? current.nodeId : null
  })
}

/** What a node action points at: a frame for a navigation or overlay, else a variant or a layer. */
function targetKind(navigation: PrototypeNavigationType): 'frame' | 'variant' | 'layer' {
  if (navigation === 'CHANGE_TO') return 'variant'
  return navigation === 'SCROLL_TO' ? 'layer' : 'frame'
}

export function setTarget(reaction: PrototypeReaction, nodeId: string | null): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE') return reaction
  return replaceAction(reaction, { ...current, nodeId })
}

export function setTransition(
  reaction: PrototypeReaction,
  type: PrototypeTransitionType
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE') return reaction
  // The easing stays as it is: none plays as Figma's default, and keeps a file's spring intact.
  return replaceAction(reaction, {
    ...current,
    transition: { ...current.transition, type }
  })
}

export function setTransitionEasing(
  reaction: PrototypeReaction,
  easing: PrototypeEasingType
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE') return reaction
  const transition = { ...current.transition, easing }
  // A custom easing needs the values its type plays with, seeded from Figma's usual ones.
  if (easing === 'CUSTOM_CUBIC_BEZIER')
    transition.easingCurve ??= { x1: 0.42, y1: 0, x2: 0.58, y2: 1 }
  if (easing === 'CUSTOM_SPRING')
    transition.easingSpring ??= { mass: 1, stiffness: 100, damping: 15, initialVelocity: 0 }
  return replaceAction(reaction, { ...current, transition })
}

/** Writes one number of a custom cubic-bezier easing. */
export function setTransitionCurve(
  reaction: PrototypeReaction,
  field: keyof PrototypeCubicBezier,
  value: number
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE' || !current.transition.easingCurve) return reaction
  return replaceAction(reaction, {
    ...current,
    transition: {
      ...current.transition,
      easingCurve: { ...current.transition.easingCurve, [field]: value }
    }
  })
}

/** Writes one number of a custom spring easing. */
export function setTransitionSpring(
  reaction: PrototypeReaction,
  field: keyof PrototypeSpring,
  value: number
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE' || !current.transition.easingSpring) return reaction
  return replaceAction(reaction, {
    ...current,
    transition: {
      ...current.transition,
      easingSpring: { ...current.transition.easingSpring, [field]: value }
    }
  })
}

export function setTransitionDuration(
  reaction: PrototypeReaction,
  duration: number
): PrototypeReaction {
  const current = primaryAction(reaction)
  if (current?.type !== 'NODE') return reaction
  return replaceAction(reaction, {
    ...current,
    transition: { ...current.transition, duration }
  })
}

/** The actions the panel offers: Figma's node actions, its returns, and its variable actions. */
export type ActionChoice =
  | PrototypeNavigationType
  | 'BACK'
  | 'CLOSE'
  | 'SET_VARIABLE'
  | 'SET_VARIABLE_MODE'
  | 'CONDITIONAL'

export function actionChoice(reaction: PrototypeReaction): ActionChoice {
  const current = primaryAction(reaction)
  if (!current) return 'NAVIGATE'
  return current.type === 'NODE' ? current.navigation : current.type
}

export function setActionChoice(
  reaction: PrototypeReaction,
  choice: ActionChoice
): PrototypeReaction {
  if (
    choice === 'NAVIGATE' ||
    choice === 'OVERLAY' ||
    choice === 'CHANGE_TO' ||
    choice === 'SCROLL_TO'
  )
    return setNavigation(setActionType(reaction, 'NODE'), choice)
  return setActionType(reaction, choice)
}
