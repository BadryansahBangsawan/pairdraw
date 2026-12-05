import type { PrototypeVariableValue } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'

/** What a variable or expression resolves to at play time. */
export type PrototypeResolvedValue = boolean | number | string | Color

export type PrototypeEvaluation =
  | { ok: true; value: PrototypeResolvedValue }
  | { ok: false; reason: string }

/** Resolves an alias to the value its variable holds in this session. */
export type PrototypeAliasResolver = (variableId: string) => PrototypeResolvedValue | undefined

function isColor(value: PrototypeResolvedValue): value is Color {
  return typeof value === 'object' && 'r' in value
}

function equal(a: PrototypeResolvedValue, b: PrototypeResolvedValue): boolean {
  if (isColor(a) && isColor(b)) return a.r === b.r && a.g === b.g && a.b === b.b && a.a === b.a
  return a === b
}

/** A value written as text, or null for a colour, which has no text form here. */
function stringOf(value: PrototypeResolvedValue): string | null {
  if (typeof value === 'string') return value
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  return null
}

function numbers(fn: string, ...values: PrototypeResolvedValue[]): number[] | string {
  const result: number[] = []
  for (const value of values) {
    if (typeof value !== 'number') return `${fn} needs numbers`
    result.push(value)
  }
  return result
}

function booleans(fn: string, ...values: PrototypeResolvedValue[]): boolean[] | string {
  const result: boolean[] = []
  for (const value of values) {
    if (typeof value !== 'boolean') return `${fn} needs booleans`
    result.push(value)
  }
  return result
}

function arithmetic(
  fn: 'ADDITION' | 'DIVIDE' | 'MULTIPLY' | 'SUBTRACTION',
  values: PrototypeResolvedValue[]
): PrototypeEvaluation {
  if (values.length < 2) return { ok: false, reason: `${fn} needs two values` }
  const left = values[0]
  const right = values[1]
  if (fn === 'ADDITION' && (typeof left === 'string' || typeof right === 'string')) {
    const a = stringOf(left)
    const b = stringOf(right)
    return a === null || b === null
      ? { ok: false, reason: 'ADDITION cannot join a colour' }
      : { ok: true, value: a + b }
  }
  const operands = numbers(fn, left, right)
  if (typeof operands === 'string') return { ok: false, reason: operands }
  const a = operands[0]
  const b = operands[1]
  if (fn === 'ADDITION') return { ok: true, value: a + b }
  if (fn === 'SUBTRACTION') return { ok: true, value: a - b }
  if (fn === 'MULTIPLY') return { ok: true, value: a * b }
  return b === 0 ? { ok: false, reason: 'DIVIDE by zero' } : { ok: true, value: a / b }
}

function comparison(
  fn:
    | 'EQUALS'
    | 'GREATER_THAN'
    | 'GREATER_THAN_OR_EQUAL'
    | 'LESS_THAN'
    | 'LESS_THAN_OR_EQUAL'
    | 'NOT_EQUAL',
  values: PrototypeResolvedValue[]
): PrototypeEvaluation {
  if (values.length < 2) return { ok: false, reason: `${fn} needs two values` }
  const left = values[0]
  const right = values[1]
  if (fn === 'EQUALS') return { ok: true, value: equal(left, right) }
  if (fn === 'NOT_EQUAL') return { ok: true, value: !equal(left, right) }
  const operands = numbers(fn, left, right)
  if (typeof operands === 'string') return { ok: false, reason: operands }
  const a = operands[0]
  const b = operands[1]
  if (fn === 'LESS_THAN') return { ok: true, value: a < b }
  if (fn === 'LESS_THAN_OR_EQUAL') return { ok: true, value: a <= b }
  if (fn === 'GREATER_THAN') return { ok: true, value: a > b }
  return { ok: true, value: a >= b }
}

function not(values: PrototypeResolvedValue[]): PrototypeEvaluation {
  const operands = booleans('NOT', ...values)
  if (typeof operands === 'string') return { ok: false, reason: operands }
  if (operands.length < 1) return { ok: false, reason: 'NOT needs a value' }
  return { ok: true, value: !operands[0] }
}

function conversion(
  fn: 'COMPOSE_COLOR' | 'IS_TRUTHY' | 'NEGATE' | 'STRINGIFY',
  values: PrototypeResolvedValue[]
): PrototypeEvaluation {
  if (values.length < 1) return { ok: false, reason: `${fn} needs a value` }
  const first = values[0]
  if (fn === 'IS_TRUTHY') return { ok: true, value: Boolean(first) }
  if (fn === 'STRINGIFY') {
    const text = stringOf(first)
    return text === null
      ? { ok: false, reason: 'STRINGIFY cannot write a colour as text' }
      : { ok: true, value: text }
  }
  if (fn === 'NEGATE') {
    const number = numbers(fn, first)
    return typeof number === 'string'
      ? { ok: false, reason: number }
      : { ok: true, value: -number[0] }
  }
  if (!isColor(first) || values.length < 2)
    return { ok: false, reason: 'COMPOSE_COLOR needs a colour and an opacity' }
  const opacity = numbers(fn, values[1])
  return typeof opacity === 'string'
    ? { ok: false, reason: opacity }
    : { ok: true, value: { ...first, a: opacity[0] / 100 } }
}

function evaluateFunction(fn: string, values: PrototypeResolvedValue[]): PrototypeEvaluation {
  if (fn === 'ADDITION' || fn === 'SUBTRACTION' || fn === 'MULTIPLY' || fn === 'DIVIDE')
    return arithmetic(fn, values)
  if (
    fn === 'EQUALS' ||
    fn === 'NOT_EQUAL' ||
    fn === 'LESS_THAN' ||
    fn === 'LESS_THAN_OR_EQUAL' ||
    fn === 'GREATER_THAN' ||
    fn === 'GREATER_THAN_OR_EQUAL'
  )
    return comparison(fn, values)
  if (fn === 'NOT') return not(values)
  if (fn === 'IS_TRUTHY' || fn === 'STRINGIFY' || fn === 'NEGATE' || fn === 'COMPOSE_COLOR')
    return conversion(fn, values)
  return { ok: false, reason: `Unsupported expression function ${fn}` }
}

/**
 * TERNARY, AND and OR evaluate only the arguments their result needs, so a guard such as
 * `x != 0 ? 10 / x : 0` never fails on the branch it does not take.
 */
function evaluateLazily(
  fn: 'AND' | 'OR' | 'TERNARY',
  args: readonly PrototypeVariableValue[],
  resolveAlias: PrototypeAliasResolver
): PrototypeEvaluation {
  if (fn === 'TERNARY') {
    if (args.length < 3) return { ok: false, reason: 'TERNARY needs three values' }
    const condition = evaluateVariable(args[0], resolveAlias)
    if (!condition.ok) return condition
    if (typeof condition.value !== 'boolean') return { ok: false, reason: 'TERNARY needs booleans' }
    return evaluateVariable(condition.value ? args[1] : args[2], resolveAlias)
  }
  for (const argument of args) {
    const result = evaluateVariable(argument, resolveAlias)
    if (!result.ok) return result
    if (typeof result.value !== 'boolean') return { ok: false, reason: `${fn} needs booleans` }
    if (result.value === (fn === 'OR')) return result
  }
  return { ok: true, value: fn === 'AND' }
}

/**
 * The value of a variable expression at play time, with aliases read from the session overlay.
 * A function this build cannot compute, or a type a function does not take, is refused with a
 * reason rather than guessed.
 */
export function evaluateVariable(
  value: PrototypeVariableValue,
  resolveAlias: PrototypeAliasResolver = () => undefined
): PrototypeEvaluation {
  if (value.kind === 'alias') {
    const resolved = resolveAlias(value.variableId)
    return resolved === undefined
      ? { ok: false, reason: `Variable ${value.variableId} has no value here` }
      : { ok: true, value: resolved }
  }
  if (value.kind !== 'expression') return { ok: true, value: value.value }
  if (value.fn === 'TERNARY' || value.fn === 'AND' || value.fn === 'OR')
    return evaluateLazily(value.fn, value.args, resolveAlias)

  const evaluated: PrototypeResolvedValue[] = []
  for (const argument of value.args) {
    const result = evaluateVariable(argument, resolveAlias)
    if (!result.ok) return result
    evaluated.push(result.value)
  }
  return evaluateFunction(String(value.fn), evaluated)
}
