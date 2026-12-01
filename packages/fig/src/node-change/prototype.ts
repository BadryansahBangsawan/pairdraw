import * as v from 'valibot'

import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { guidToString } from '@pairdraw/kiwi/fig/guid'
import type {
  OverflowDirection,
  PrototypeAction,
  PrototypeConditionalBlock,
  PrototypeVariableValue,
  PrototypeEasingType,
  PrototypeNavigationType,
  PrototypeNodeAction,
  PrototypeOverlayPositionType,
  PrototypeReaction,
  PrototypeTransition,
  PrototypeTransitionType,
  PrototypeTrigger,
  ScrollBehavior,
  PrototypeTriggerType,
  SceneNode,
  VariableType
} from '@pairdraw/scene-graph'
import {
  DEFAULT_PROTOTYPE_EASING,
  OVERFLOW_DIRECTIONS,
  PROTOTYPE_EASING_CURVES
} from '@pairdraw/scene-graph/constants'
import type { Color, GUID } from '@pairdraw/scene-graph/primitives'

import type { KiwiNodeChange, SceneNodeToKiwiContext } from './export/context'
import { getOrCreateNodeGuid } from './export/context'

const guidSchema = v.object({ sessionID: v.number(), localID: v.number() })
const vectorSchema = v.object({ x: v.number(), y: v.number() })

/**
 * A `.fig` action, kept loose: fields this model does not read must survive an edit and come
 * back out unchanged (a spring's `easingFunction`, smart-animate flags, variable targets). Enums decode as the
 * schema's names (`'DISSOLVE'`, not `1`).
 */
const actionSchema = v.looseObject({
  transitionNodeID: v.optional(guidSchema),
  transitionType: v.optional(v.string()),
  transitionDuration: v.optional(v.number()),
  easingType: v.optional(v.string()),
  connectionType: v.optional(v.string()),
  navigationType: v.optional(v.string()),
  overlayRelativePosition: v.optional(vectorSchema),
  easingFunction: v.optional(v.array(v.number())),
  targetVariableID: v.optional(guidSchema),
  targetVariableValue: v.optional(v.unknown()),
  targetVariable: v.optional(v.unknown()),
  conditions: v.optional(v.array(v.unknown())),
  conditionalActions: v.optional(v.array(v.unknown())),
  targetVariableSetID: v.optional(v.unknown()),
  targetVariableModeID: v.optional(guidSchema),
  targetVariableSetKey: v.optional(v.string())
})

const eventSchema = v.looseObject({
  interactionType: v.optional(v.string()),
  interactionMaintained: v.optional(v.boolean()),
  interactionDuration: v.optional(v.number()),
  transitionTimeout: v.optional(v.number())
})

const interactionSchema = v.looseObject({
  id: v.optional(guidSchema),
  event: v.optional(eventSchema),
  actions: v.optional(v.array(actionSchema)),
  isDeleted: v.optional(v.boolean()),
  stateManagementVersion: v.optional(v.number())
})

const interactionsSchema = v.array(interactionSchema)

type FigmaAction = v.InferOutput<typeof actionSchema>
type FigmaEvent = v.InferOutput<typeof eventSchema>
type FigmaInteraction = v.InferOutput<typeof interactionSchema>

/**
 * The node actions this model edits, by the `.fig` navigation each is written as: Figma's Change
 * to is `SWAP_STATE` in the file, while `SWAP` (swap overlay) stays out of the model.
 */
const NAVIGATION_FROM_FIGMA: Readonly<Record<string, PrototypeNavigationType>> = {
  NAVIGATE: 'NAVIGATE',
  OVERLAY: 'OVERLAY',
  SWAP_STATE: 'CHANGE_TO',
  SCROLL_TO: 'SCROLL_TO'
}

const NAVIGATION_TO_FIGMA: Readonly<Record<PrototypeNavigationType, string>> = {
  NAVIGATE: 'NAVIGATE',
  OVERLAY: 'OVERLAY',
  CHANGE_TO: 'SWAP_STATE',
  SCROLL_TO: 'SCROLL_TO'
}

/** The triggers this model edits; `.fig` names them as the plugin API does. */
const MODELED_TRIGGERS: ReadonlySet<string> = new Set<PrototypeTriggerType>([
  'ON_CLICK',
  'ON_HOVER',
  'ON_PRESS',
  'MOUSE_ENTER',
  'MOUSE_LEAVE',
  'AFTER_TIMEOUT'
])

/** Triggers whose delay the file keeps in the event's `transitionTimeout`. */
const DELAYED_TRIGGERS: ReadonlySet<PrototypeTriggerType> = new Set<PrototypeTriggerType>([
  'AFTER_TIMEOUT',
  'MOUSE_ENTER',
  'MOUSE_LEAVE'
])

function isModeledTrigger(type: string | undefined): type is PrototypeTriggerType {
  return type !== undefined && MODELED_TRIGGERS.has(type)
}

/**
 * The animation play runs for a file's transition: Dissolve and Smart animate as themselves, an
 * eased scroll for Figma's animated scroll, and a cut for the rest. Export keeps the file's own
 * transition while the model still reads it this way, so Figma's slides and animated scrolls
 * survive an edit.
 */
function transitionFromFigma(type: string | undefined): PrototypeTransitionType {
  if (type === 'SMART_ANIMATE') return 'SMART_ANIMATE'
  return type === 'DISSOLVE' || type === 'SCROLL_ANIMATE' ? 'DISSOLVE' : 'INSTANT'
}

/** Figma's easing presets by the `EasingType` a file names them with. */
const EASING_FROM_FIGMA: Readonly<Record<string, PrototypeEasingType>> = {
  LINEAR: 'LINEAR',
  IN_CUBIC: 'EASE_IN',
  OUT_CUBIC: 'EASE_OUT',
  INOUT_CUBIC: 'EASE_IN_AND_OUT',
  IN_BACK_CUBIC: 'EASE_IN_BACK',
  OUT_BACK_CUBIC: 'EASE_OUT_BACK',
  INOUT_BACK_CUBIC: 'EASE_IN_AND_OUT_BACK',
  CUSTOM_CUBIC: 'CUSTOM_CUBIC_BEZIER',
  // A file names the preset springs by these enum values. The plugin API exposes no parameters
  // for them, and which preset each of ONE/TWO/THREE is has not been checked against live Figma.
  SPRING: 'GENTLE',
  GENTLE_SPRING: 'GENTLE',
  CUSTOM_SPRING: 'CUSTOM_SPRING',
  SPRING_PRESET_ONE: 'QUICK',
  SPRING_PRESET_TWO: 'BOUNCY',
  SPRING_PRESET_THREE: 'SLOW'
}

const EASING_TO_FIGMA: Readonly<Record<PrototypeEasingType, string>> = {
  LINEAR: 'LINEAR',
  EASE_IN: 'IN_CUBIC',
  EASE_OUT: 'OUT_CUBIC',
  EASE_IN_AND_OUT: 'INOUT_CUBIC',
  EASE_IN_BACK: 'IN_BACK_CUBIC',
  EASE_OUT_BACK: 'OUT_BACK_CUBIC',
  EASE_IN_AND_OUT_BACK: 'INOUT_BACK_CUBIC',
  CUSTOM_CUBIC_BEZIER: 'CUSTOM_CUBIC',
  GENTLE: 'GENTLE_SPRING',
  QUICK: 'SPRING_PRESET_ONE',
  BOUNCY: 'SPRING_PRESET_TWO',
  SLOW: 'SPRING_PRESET_THREE',
  CUSTOM_SPRING: 'CUSTOM_SPRING'
}

/**
 * A file's easing as a preset; a spring, a back curve, or a custom one plays as the default
 * easing, and its record keeps it until the easing is changed here.
 */
function easingFromFigma(type: string | undefined): PrototypeEasingType | undefined {
  return type !== undefined && Object.hasOwn(EASING_FROM_FIGMA, type)
    ? EASING_FROM_FIGMA[type]
    : undefined
}

/**
 * The easing fields to write: none while the file's own easing still reads as `easing`, else the
 * preset's type with its curve, which Figma stores beside it. An animation without an easing
 * keeps a spring or custom curve the file has; one whose type was set here, with no easing in the
 * file, gets the default written out. A Scroll to is written instant, so it takes none.
 */
function easingFunctionOf(
  easing: PrototypeEasingType,
  action: PrototypeNodeAction
): number[] | undefined {
  if (easing === 'CUSTOM_CUBIC_BEZIER' && action.transition.easingCurve) {
    const { x1, y1, x2, y2 } = action.transition.easingCurve
    return [x1, y1, x2, y2]
  }
  if (easing === 'CUSTOM_SPRING' && action.transition.easingSpring) {
    const { mass, stiffness, damping, initialVelocity } = action.transition.easingSpring
    return [mass, stiffness, damping, initialVelocity]
  }
  const curve = PROTOTYPE_EASING_CURVES[easing]
  return curve ? [...curve] : undefined
}

function easingToFigma(
  action: PrototypeNodeAction,
  raw: FigmaAction
): { easingType: string; easingFunction?: number[] } | null {
  const { type, easing } = action.transition
  const typedHere =
    raw.transitionType === undefined || transitionFromFigma(raw.transitionType) !== type
  const fallback =
    typedHere &&
    raw.easingType === undefined &&
    type !== 'INSTANT' &&
    action.navigation !== 'SCROLL_TO'
  const written = easing ?? (fallback ? DEFAULT_PROTOTYPE_EASING : undefined)
  if (!written) return null
  const custom = written === 'CUSTOM_CUBIC_BEZIER' || written === 'CUSTOM_SPRING'
  if (!custom && easingFromFigma(raw.easingType) === written) return null
  const easingFunction = easingFunctionOf(written, action)
  return {
    easingType: EASING_TO_FIGMA[written],
    ...(easingFunction ? { easingFunction } : {})
  }
}

/** True when the action is one the Prototype section edits: a node action, a back or a close. */
function isModeledAction(action: FigmaAction): boolean {
  return actionFromFigma(action) !== null
}

const SUPPORTED_EXPRESSION_FUNCTIONS: ReadonlySet<string> = new Set([
  'ADDITION',
  'SUBTRACTION',
  'RESOLVE_VARIANT',
  'MULTIPLY',
  'DIVIDE',
  'EQUALS',
  'NOT_EQUAL',
  'LESS_THAN',
  'LESS_THAN_OR_EQUAL',
  'GREATER_THAN',
  'GREATER_THAN_OR_EQUAL',
  'AND',
  'OR',
  'NOT',
  'STRINGIFY',
  'TERNARY',
  'VAR_MODE_LOOKUP',
  'NEGATE',
  'IS_TRUTHY',
  'KEYFRAME',
  'COMPOSE_COLOR'
])

interface RawExpressionValue {
  expressionFunction?: unknown
  expressionArguments?: unknown[]
}

interface RawAnyValue {
  boolValue?: unknown
  floatValue?: unknown
  textValue?: unknown
  colorValue?: unknown
  alias?: { guid?: GUID } | GUID
  expressionValue?: RawExpressionValue
}

interface RawDataValue {
  dataType?: unknown
  resolvedDataType?: unknown
  value?: unknown
}

function aliasGuidToString(alias: RawAnyValue['alias']): string | null {
  if (!alias || typeof alias !== 'object') return null
  const guid = (alias as { guid?: GUID }).guid ?? (alias as GUID)
  return typeof guid === 'object' && 'sessionID' in guid ? guidToString(guid) : null
}

/** A `VariableAnyValue` as the model keeps it; null for a type this phase does not model. */
function anyValueFromFigma(raw: unknown): PrototypeVariableValue | null {
  if (!raw || typeof raw !== 'object') return null
  const value = raw as RawAnyValue
  if (typeof value.boolValue === 'boolean') return { kind: 'boolean', value: value.boolValue }
  if (typeof value.floatValue === 'number') return { kind: 'number', value: value.floatValue }
  if (typeof value.textValue === 'string') return { kind: 'string', value: value.textValue }
  if (value.colorValue) return { kind: 'color', value: value.colorValue as Color }
  const variableId = aliasGuidToString(value.alias)
  if (variableId) return { kind: 'alias', variableId }
  const expression = value.expressionValue
  if (expression?.expressionFunction) {
    // An enum value this build does not know keeps the whole action raw; guessing would lose it.
    if (
      typeof expression.expressionFunction !== 'string' ||
      !SUPPORTED_EXPRESSION_FUNCTIONS.has(expression.expressionFunction)
    )
      return null
    const args: PrototypeVariableValue[] = []
    for (const arg of expression.expressionArguments ?? []) {
      const parsed = dataValueFromFigma(arg)
      if (!parsed) return null
      args.push(parsed)
    }
    return {
      kind: 'expression',
      fn: expression.expressionFunction,
      args
    }
  }
  return null
}

/** A `VariableData` (the wrapper a condition and an argument use) as the model keeps it. */
function dataValueFromFigma(raw: unknown): PrototypeVariableValue | null {
  if (!raw || typeof raw !== 'object') return null
  return anyValueFromFigma((raw as { value?: unknown }).value)
}

const VALUE_DATA_TYPES: Record<PrototypeVariableValue['kind'], string> = {
  boolean: 'BOOLEAN',
  number: 'FLOAT',
  string: 'STRING',
  color: 'COLOR',
  alias: 'ALIAS',
  expression: 'EXPRESSION'
}

const LITERAL_RESOLVED_TYPES: Partial<Record<PrototypeVariableValue['kind'], VariableType>> = {
  boolean: 'BOOLEAN',
  number: 'FLOAT',
  string: 'STRING',
  color: 'COLOR'
}

const RESOLVED_EXPRESSION_TYPES: Readonly<Record<string, VariableType>> = {
  EQUALS: 'BOOLEAN',
  NOT_EQUAL: 'BOOLEAN',
  LESS_THAN: 'BOOLEAN',
  LESS_THAN_OR_EQUAL: 'BOOLEAN',
  GREATER_THAN: 'BOOLEAN',
  GREATER_THAN_OR_EQUAL: 'BOOLEAN',
  AND: 'BOOLEAN',
  OR: 'BOOLEAN',
  NOT: 'BOOLEAN',
  IS_TRUTHY: 'BOOLEAN',
  SUBTRACTION: 'FLOAT',
  MULTIPLY: 'FLOAT',
  DIVIDE: 'FLOAT',
  NEGATE: 'FLOAT',
  STRINGIFY: 'STRING',
  COMPOSE_COLOR: 'COLOR'
}

function rawDataMatches(value: PrototypeVariableValue, raw: RawDataValue): boolean {
  if (raw.dataType !== VALUE_DATA_TYPES[value.kind]) return false
  if (!raw.value || typeof raw.value !== 'object') return false
  const rawValue = raw.value as RawAnyValue
  if (value.kind === 'alias') return aliasGuidToString(rawValue.alias) === value.variableId
  if (value.kind !== 'expression') return true
  const expr = rawValue.expressionValue
  return (
    expr?.expressionFunction === value.fn &&
    (expr.expressionArguments?.length ?? 0) === value.args.length
  )
}

function inferExpressionResolvedType(
  fn: string,
  args: readonly PrototypeVariableValue[],
  context?: SceneNodeToKiwiContext,
  rawArgs?: readonly unknown[]
): string | undefined {
  if (Object.hasOwn(RESOLVED_EXPRESSION_TYPES, fn)) return RESOLVED_EXPRESSION_TYPES[fn]
  if (fn === 'ADDITION') {
    const types = args.map((arg, index) => resolvedDataTypeOf(arg, context, rawArgs?.[index]))
    if (types.includes('STRING')) return 'STRING'
    return types.length >= 2 && types.every((type) => type === 'FLOAT') ? 'FLOAT' : undefined
  }
  if (fn === 'TERNARY' && args.length >= 3) {
    const thenType = resolvedDataTypeOf(args[1], context, rawArgs?.[1])
    const elseType = resolvedDataTypeOf(args[2], context, rawArgs?.[2])
    if (thenType && (!elseType || thenType === elseType)) return thenType
    return elseType && !thenType ? elseType : undefined
  }
  if (fn === 'VAR_MODE_LOOKUP' && args[0]) {
    return resolvedDataTypeOf(args[0], context, rawArgs?.[0])
  }
  return undefined
}

function resolvedDataTypeOf(
  value: PrototypeVariableValue,
  context?: SceneNodeToKiwiContext,
  raw?: unknown
): string | undefined {
  const literal = LITERAL_RESOLVED_TYPES[value.kind]
  if (literal) return literal
  if (value.kind === 'alias') {
    const varType = context?.graph.variables.get(value.variableId)?.type
    if (varType) return varType
  }
  const rawData = raw && typeof raw === 'object' ? (raw as RawDataValue) : undefined
  const matched = rawData && rawDataMatches(value, rawData)
  const rawArgs = matched
    ? (rawData.value as RawAnyValue | undefined)?.expressionValue?.expressionArguments
    : undefined
  if (value.kind === 'expression') {
    const inferred = inferExpressionResolvedType(value.fn, value.args, context, rawArgs)
    if (inferred) return inferred
  }
  return matched && typeof rawData.resolvedDataType === 'string'
    ? rawData.resolvedDataType
    : undefined
}

/** The `VariableAnyValue` fields a model value writes. */
function anyValueToFigma(
  value: PrototypeVariableValue,
  context?: SceneNodeToKiwiContext,
  raw?: unknown
): Record<string, unknown> {
  const rawValue = raw && typeof raw === 'object' ? (raw as RawAnyValue) : undefined
  switch (value.kind) {
    case 'boolean':
      return { boolValue: value.value }
    case 'number':
      return { floatValue: value.value }
    case 'string':
      return { textValue: value.value }
    case 'color':
      return { colorValue: value.value }
    case 'alias': {
      const guid = context?.varIdToGuid?.get(value.variableId) ?? parseGuid(value.variableId)
      return { alias: { guid: guid ?? undefined } }
    }
    case 'expression': {
      const expr =
        rawValue?.expressionValue?.expressionFunction === value.fn
          ? rawValue.expressionValue
          : undefined
      return {
        expressionValue: {
          expressionFunction: value.fn,
          expressionArguments: value.args.map((arg, index) =>
            dataValueToFigma(arg, context, expr?.expressionArguments?.[index])
          )
        }
      }
    }
    default:
      return {}
  }
}

/** The `VariableData` wrapper a condition and an expression argument write. */
function dataValueToFigma(
  value: PrototypeVariableValue,
  context?: SceneNodeToKiwiContext,
  raw?: unknown
): Record<string, unknown> {
  const resolvedDataType = resolvedDataTypeOf(value, context, raw)
  const entry: Record<string, unknown> = {
    dataType: VALUE_DATA_TYPES[value.kind],
    value: anyValueToFigma(
      value,
      context,
      raw && typeof raw === 'object' ? (raw as RawDataValue).value : undefined
    )
  }
  if (resolvedDataType) entry.resolvedDataType = resolvedDataType
  return entry
}
function variableSetIdToString(raw: unknown): string | null {
  const guid = raw && typeof raw === 'object' ? (raw as { guid?: GUID }).guid : undefined
  return guid ? guidToString(guid) : null
}

/** True when the interaction is one the Prototype section can show and edit. */
function isModeledInteraction(interaction: FigmaInteraction): boolean {
  if (interaction.isDeleted === true) return false
  if (!isModeledTrigger(interaction.event?.interactionType)) return false
  const actions = interaction.actions ?? []
  return actions.length > 0 && actions.every(isModeledAction)
}

function triggerFromFigma(event: FigmaEvent): PrototypeTrigger {
  const type = isModeledTrigger(event.interactionType) ? event.interactionType : 'ON_CLICK'
  return { type, delay: DELAYED_TRIGGERS.has(type) ? (event.transitionTimeout ?? 0) : 0 }
}

function transitionOf(action: FigmaAction): PrototypeTransition {
  const transition: PrototypeTransition = {
    type: transitionFromFigma(action.transitionType),
    duration: action.transitionDuration ?? 0
  }
  const easing = easingFromFigma(action.easingType)
  if (!easing) return transition
  const values = action.easingFunction
  if (easing === 'CUSTOM_CUBIC_BEZIER' && values && values.length >= 4) {
    return {
      ...transition,
      easing,
      easingCurve: {
        x1: values[0] ?? 0,
        y1: values[1] ?? 0,
        x2: values[2] ?? 1,
        y2: values[3] ?? 1
      }
    }
  }
  if (easing === 'CUSTOM_SPRING' && values && values.length >= 3) {
    return {
      ...transition,
      easing,
      easingSpring: {
        mass: values[0] ?? 1,
        stiffness: values[1] ?? 100,
        damping: values[2] ?? 15,
        initialVelocity: values[3] ?? 0
      }
    }
  }
  return { ...transition, easing }
}

const OVERLAY_POSITIONS: readonly PrototypeOverlayPositionType[] = [
  'CENTER',
  'TOP_LEFT',
  'TOP_CENTER',
  'TOP_RIGHT',
  'BOTTOM_LEFT',
  'BOTTOM_CENTER',
  'BOTTOM_RIGHT'
]

/** The placement a destination record's `overlayPositionType` names; unknown or absent is CENTER. */
export function overlayPositionFromFigma(value: unknown): PrototypeOverlayPositionType | undefined {
  return OVERLAY_POSITIONS.find((position) => position === value)
}

/** Where the frame a reaction opens as an overlay sits, by the destination record's node id. */
export type OverlayPlacementOf = (nodeId: string) => PrototypeOverlayPositionType | undefined

function reactionFromFigma(
  interaction: FigmaInteraction,
  placementOf?: OverlayPlacementOf
): PrototypeReaction | null {
  if (!isModeledInteraction(interaction)) return null
  const id = interaction.id ? guidToString(interaction.id) : null
  if (!id) return null
  const trigger = triggerFromFigma(interaction.event ?? {})
  const actions: PrototypeAction[] = []
  for (const action of interaction.actions ?? []) {
    const parsed = actionFromFigma(action, placementOf)
    if (!parsed) return null
    actions.push(parsed)
  }
  return { id, trigger, actions }
}

/** The variable-writing actions; split out to keep each decoder small. */
function variableActionFromFigma(
  connection: 'CONDITIONAL' | 'SET_VARIABLE' | 'SET_VARIABLE_MODE',
  action: FigmaAction
): PrototypeAction | null {
  if (connection === 'SET_VARIABLE') {
    const value = anyValueFromFigma(action.targetVariableValue)
    if (!value) return null
    let variableId: string | null = null
    if (action.targetVariableID) variableId = guidToString(action.targetVariableID)
    else if (value.kind === 'alias') variableId = value.variableId
    return { type: 'SET_VARIABLE', variableId, value }
  }
  if (connection === 'SET_VARIABLE_MODE') {
    return {
      type: 'SET_VARIABLE_MODE',
      collectionId: variableSetIdToString(action.targetVariableSetID),
      modeId: action.targetVariableModeID ? guidToString(action.targetVariableModeID) : null
    }
  }
  const blocks: PrototypeConditionalBlock[] = []
  for (const raw of action.conditionalActions ?? []) {
    const block = raw as { condition?: unknown; actions?: FigmaAction[] }
    const condition =
      block.condition === undefined ? undefined : dataValueFromFigma(block.condition)
    if (block.condition !== undefined && !condition) return null
    const blockActions: PrototypeAction[] = []
    for (const nested of block.actions ?? []) {
      const parsed = actionFromFigma(nested)
      if (!parsed) return null
      blockActions.push(parsed)
    }
    blocks.push({ ...(condition ? { condition } : {}), actions: blockActions })
  }
  return { type: 'CONDITIONAL', blocks }
}

/** A file's action as the model keeps it; null for a connection this phase does not model. */
function actionFromFigma(
  action: FigmaAction,
  placementOf?: OverlayPlacementOf
): PrototypeAction | null {
  const connection = action.connectionType ?? 'INTERNAL_NODE'
  if (connection === 'BACK') return { type: 'BACK' }
  if (connection === 'CLOSE') return { type: 'CLOSE' }
  if (
    connection === 'SET_VARIABLE' ||
    connection === 'SET_VARIABLE_MODE' ||
    connection === 'CONDITIONAL'
  )
    return variableActionFromFigma(connection, action)
  if (connection !== 'INTERNAL_NODE') return null
  if (action.navigationType && !Object.hasOwn(NAVIGATION_FROM_FIGMA, action.navigationType))
    return null
  const nodeId = action.transitionNodeID ? guidToString(action.transitionNodeID) : null
  const placement = nodeId ? placementOf?.(nodeId) : undefined
  return {
    type: 'NODE',
    nodeId,
    navigation: NAVIGATION_FROM_FIGMA[action.navigationType ?? 'NAVIGATE'] ?? 'NAVIGATE',
    transition: transitionOf(action),
    overlayPosition: placement ?? 'CENTER'
  }
}

/** A record's `scrollDirection` as the frame's overflow; a missing or unknown one does not scroll. */
export function overflowFromFigma(scrollDirection: unknown): OverflowDirection {
  return OVERFLOW_DIRECTIONS.find((direction) => direction === scrollDirection) ?? 'NONE'
}

/** The `scrollBehavior` a record stores; the Kiwi name for fixed is the one Figma's file uses. */
export function scrollBehaviorFromFigma(value: unknown): ScrollBehavior {
  if (value === 'FIXED_WHEN_CHILD_OF_SCROLLING_FRAME') return 'FIXED'
  if (value === 'STICKY_SCROLLS') return 'STICKY_SCROLLS'
  return 'SCROLLS'
}

/** A layer's scroll behavior as the Kiwi schema stores it. */
export function scrollBehaviorToFigma(behavior: ScrollBehavior): string {
  if (behavior === 'FIXED') return 'FIXED_WHEN_CHILD_OF_SCROLLING_FRAME'
  return behavior
}

/**
 * The reactions a `.fig` record carries. Interactions this model cannot edit (hover, drag,
 * variables) stay in the record's raw payload and keep round-tripping verbatim.
 */
export function extractPrototypeReactions(
  nc: NodeChange,
  placementOf?: OverlayPlacementOf
): PrototypeReaction[] {
  const parsed = v.safeParse(interactionsSchema, nc.prototypeInteractions)
  if (!parsed.success) return []
  return parsed.output.flatMap((interaction) => {
    const reaction = reactionFromFigma(interaction, placementOf)
    return reaction ? [reaction] : []
  })
}

function rawInteractions(node: SceneNode): FigmaInteraction[] {
  const parsed = v.safeParse(
    interactionsSchema,
    node.source.fig.rawNodeFields.prototypeInteractions
  )
  return parsed.success ? parsed.output : []
}

function reactionsAreEdited(node: SceneNode): boolean {
  return node.source.editedFields.includes('prototypeReactions')
}

/**
 * Where each frame sits when a reaction opens it as an overlay, by node ID. One pass per export.
 * The serializer hands a fresh context to every root it writes and to every copy it makes of
 * one, so the pass is kept under the property GUID map, which all of one export's contexts share.
 */
const placementsByExport = new WeakMap<
  SceneNodeToKiwiContext['propertyIdToGuid'],
  ReadonlyMap<string, PrototypeOverlayPositionType>
>()

function overlayPlacements(
  context: SceneNodeToKiwiContext
): ReadonlyMap<string, PrototypeOverlayPositionType> {
  const known = placementsByExport.get(context.propertyIdToGuid)
  if (known) return known
  const placements = new Map<string, PrototypeOverlayPositionType>()
  for (const layer of context.graph.getAllNodes()) {
    for (const reaction of layer.prototypeReactions) {
      for (const action of reaction.actions) {
        if (action.type !== 'NODE' || action.navigation !== 'OVERLAY' || !action.nodeId) continue
        placements.set(action.nodeId, action.overlayPosition)
      }
    }
  }
  placementsByExport.set(context.propertyIdToGuid, placements)
  return placements
}

/**
 * A destination frame's own prototype record: how it arrives, and where it sits. A placement the
 * file already recorded survives — editing one connection must not move a frame Figma placed.
 */
export function applyPrototypeDestination(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange
): void {
  const placement = overlayPlacements(context).get(node.id)
  if (!placement) return
  nc.navigationType = 'OVERLAY'
  if (!('overlayPositionType' in node.source.fig.rawNodeFields)) {
    nc.overlayPositionType = placement
  }
}

function parseGuid(id: string): GUID | null {
  const match = /^(\d+):(\d+)$/.exec(id)
  if (!match) return null
  return { sessionID: Number(match[1]), localID: Number(match[2]) }
}

/**
 * The file's own transition while the model still plays it as `type`, else `type` itself. A
 * Scroll to made here is written instant whatever it plays as: no Figma file shows which
 * transition Figma reads for an animated scroll made outside it, so the instant one it is known
 * to read is written.
 */
function transitionToFigma(
  type: PrototypeTransitionType,
  raw: string | undefined,
  navigation: PrototypeNavigationType
): string {
  if (raw !== undefined && transitionFromFigma(raw) === type) return raw
  if (navigation === 'SCROLL_TO') return 'INSTANT_TRANSITION'
  return type === 'INSTANT' ? 'INSTANT_TRANSITION' : type
}

interface RawConditionalBlock {
  condition?: unknown
  actions?: FigmaAction[]
}

function matchingRawBlock(
  block: PrototypeConditionalBlock,
  rawBlocks: readonly RawConditionalBlock[],
  index: number
): RawConditionalBlock | undefined {
  const atIndex = rawBlocks.at(index)
  const expected = block.condition
  if (!expected) return atIndex && atIndex.condition === undefined ? atIndex : undefined
  if (
    atIndex?.condition &&
    typeof atIndex.condition === 'object' &&
    rawDataMatches(expected, atIndex.condition)
  ) {
    return atIndex
  }
  return rawBlocks.find(
    (candidate) =>
      candidate.condition &&
      typeof candidate.condition === 'object' &&
      rawDataMatches(expected, candidate.condition)
  )
}

function expectedConnectionType(action: PrototypeAction): string {
  return action.type === 'NODE' ? 'INTERNAL_NODE' : action.type
}

/** One modeled action as a `.fig` action, merged onto the raw action it came from. */
function actionToFigma(
  action: PrototypeAction,
  base: FigmaAction,
  context: SceneNodeToKiwiContext,
  localIdCounter: { value: number }
): FigmaAction | null {
  if (action.type === 'BACK') return { ...base, connectionType: 'BACK' }
  if (action.type === 'CLOSE') return { ...base, connectionType: 'CLOSE' }
  if (action.type === 'SET_VARIABLE') {
    const guid = action.variableId
      ? (context.varIdToGuid?.get(action.variableId) ?? parseGuid(action.variableId))
      : undefined
    return {
      ...base,
      connectionType: 'SET_VARIABLE',
      ...(guid ? { targetVariableID: guid } : {}),
      targetVariableValue: anyValueToFigma(action.value, context, base.targetVariableValue)
    }
  }
  if (action.type === 'SET_VARIABLE_MODE') {
    const change: FigmaAction = { ...base, connectionType: 'SET_VARIABLE_MODE' }
    if (action.collectionId)
      change.targetVariableSetID = { guid: parseGuid(action.collectionId) ?? undefined }
    if (action.modeId) change.targetVariableModeID = parseGuid(action.modeId) ?? undefined
    return change
  }
  if (action.type === 'CONDITIONAL') {
    const rawBlocks = (base.conditionalActions ?? []) as RawConditionalBlock[]
    return {
      ...base,
      connectionType: 'CONDITIONAL',
      conditionalActions: action.blocks.map((block, blockIndex) => {
        const rawBlock = matchingRawBlock(block, rawBlocks, blockIndex)
        const writtenBlock: Record<string, unknown> = {
          actions: block.actions.flatMap((nested, nestedIndex) => {
            const candidate = rawBlock?.actions?.[nestedIndex]
            const rawNested =
              candidate &&
              (candidate.connectionType ?? 'INTERNAL_NODE') === expectedConnectionType(nested)
                ? candidate
                : {}
            const written = actionToFigma(nested, rawNested, context, localIdCounter)
            return written ? [written] : []
          })
        }
        if (block.condition) {
          writtenBlock.condition = dataValueToFigma(block.condition, context, rawBlock?.condition)
        }
        return writtenBlock
      })
    }
  }
  const target = action.nodeId
    ? getOrCreateNodeGuid(context, action.nodeId, localIdCounter)
    : undefined
  if (!target) return null
  return {
    ...base,
    transitionNodeID: target,
    connectionType: 'INTERNAL_NODE',
    navigationType: NAVIGATION_TO_FIGMA[action.navigation],
    transitionType: transitionToFigma(
      action.transition.type,
      base.transitionType,
      action.navigation
    ),
    transitionDuration: action.transition.duration,
    ...easingToFigma(action, base)
  }
}

/** A `.fig` interaction, merged onto the raw action it came from so unknown fields survive. */
function interactionToFigma(
  reaction: PrototypeReaction,
  raw: FigmaInteraction | undefined,
  context: SceneNodeToKiwiContext,
  localIdCounter: { value: number }
): FigmaInteraction | null {
  const id = parseGuid(reaction.id)
  if (!id) return null
  const event: FigmaEvent = { ...raw?.event, interactionType: reaction.trigger.type }
  // A delay is the event's `transitionTimeout`, but zero is its absence: only a positive delay is
  // written, and clearing one removes the field an imported file had.
  if (DELAYED_TRIGGERS.has(reaction.trigger.type)) {
    if (reaction.trigger.delay > 0) event.transitionTimeout = reaction.trigger.delay
    else delete event.transitionTimeout
  }
  const rawActions = raw?.actions ?? []
  const actions = reaction.actions.flatMap((action, index) => {
    const written = actionToFigma(action, rawActions[index] ?? {}, context, localIdCounter)
    return written ? [written] : []
  })
  if (actions.length === 0) return null
  return { ...raw, id, event, actions }
}

/**
 * Writes a layer's reactions as its record's `prototypeInteractions`. An untouched imported
 * record keeps its own payload; an edited one is written from the model plus every interaction
 * the model cannot show, so the Prototype section never drops a hover, drag or variable action.
 */
export function applyPrototypeReactions(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange,
  localIdCounter: { value: number }
): void {
  const raw = rawInteractions(node)
  if (!reactionsAreEdited(node)) {
    // The raw payload already holds every interaction; writing it again would only reorder them.
    if (raw.length > 0) return
    if (node.prototypeReactions.length === 0) return
  }
  const rawById = new Map<string, FigmaInteraction>()
  for (const interaction of raw) {
    const id = interaction.id ? guidToString(interaction.id) : null
    if (id) rawById.set(id, interaction)
  }
  const written = node.prototypeReactions.flatMap((reaction) => {
    const interaction = interactionToFigma(
      reaction,
      rawById.get(reaction.id),
      context,
      localIdCounter
    )
    return interaction ? [interaction] : []
  })
  const preserved = raw.filter((interaction) => !isModeledInteraction(interaction))
  // An emptied list is a removal: a present-but-empty field would say "edited, no connections".
  if (written.length === 0 && preserved.length === 0) return
  nc.prototypeInteractions = [...written, ...preserved]
}
