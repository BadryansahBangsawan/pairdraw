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
  return typeof value === 'object' && value !== null && 'r' in value
}

function equal(a: PrototypeResolvedValue, b: PrototypeResolvedValue): boolean {
  if (isColor(a) && isColor(b))
    return a.r === b.r && a.g === b.g && a.b === b.b && (a.a ?? 1) === (b.a ?? 1)
  return a === b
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
  [left, right]: PrototypeResolvedValue[]
): PrototypeEvaluation {
  if (left === undefined || right === undefined)
    return { ok: false, reason: `${fn} needs two values` }
  if (fn === 'ADDITION' && (typeof left === 'string' || typeof right === 'string'))
    return { ok: true, value: `${String(left)}${String(right)}` }
  const values = numbers(fn, left, right)
  if (typeof values === 'string') return { ok: false, reason: values }
  const [a, b] = values
  if (a === undefined || b === undefined) return { ok: false, reason: `${fn} needs two values` }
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
  [left, right]: PrototypeResolvedValue[]
): PrototypeEvaluation {
  if (left === undefined || right === undefined)
    return { ok: false, reason: `${fn} needs two values` }
  if (fn === 'EQUALS') return { ok: true, value: equal(left, right) }
  if (fn === 'NOT_EQUAL') return { ok: true, value: !equal(left, right) }
  const values = numbers(fn, left, right)
  if (typeof values === 'string') return { ok: false, reason: values }
  const [a, b] = values
  if (a === undefined || b === undefined) return { ok: false, reason: `${fn} needs two values` }
  if (fn === 'LESS_THAN') return { ok: true, value: a < b }
  if (fn === 'LESS_THAN_OR_EQUAL') return { ok: true, value: a <= b }
  if (fn === 'GREATER_THAN') return { ok: true, value: a > b }
  return { ok: true, value: a >= b }
}

function logic(fn: 'AND' | 'NOT' | 'OR', values: PrototypeResolvedValue[]): PrototypeEvaluation {
  const bools = booleans(fn, ...values)
  if (typeof bools === 'string') return { ok: false, reason: bools }
  if (fn === 'NOT') {
    const only = bools[0]
    return only === undefined
      ? { ok: false, reason: 'NOT needs a value' }
      : { ok: true, value: !only }
  }
  return { ok: true, value: fn === 'AND' ? bools.every(Boolean) : bools.some(Boolean) }
}

function conversion(
  fn: 'COMPOSE_COLOR' | 'IS_TRUTHY' | 'NEGATE' | 'STRINGIFY' | 'TERNARY',
  values: PrototypeResolvedValue[]
): PrototypeEvaluation {
  const [first, second, third] = values
  if (first === undefined) return { ok: false, reason: `${fn} needs a value` }
  if (fn === 'IS_TRUTHY') return { ok: true, value: Boolean(first) }
  if (fn === 'STRINGIFY') return { ok: true, value: String(first) }
  if (fn === 'NEGATE') {
    const number = numbers(fn, first)
    return typeof number === 'string'
      ? { ok: false, reason: number }
      : { ok: true, value: -(number[0] ?? 0) }
  }
  if (fn === 'COMPOSE_COLOR') {
    if (!isColor(first) || second === undefined)
      return { ok: false, reason: 'COMPOSE_COLOR needs a colour and an opacity' }
    const opacity = numbers(fn, second)
    return typeof opacity === 'string'
      ? { ok: false, reason: opacity }
      : { ok: true, value: { ...first, a: (opacity[0] ?? 0) / 100 } }
  }
  if (second === undefined || third === undefined)
    return { ok: false, reason: 'TERNARY needs three values' }
  const condition = booleans(fn, first)
  return typeof condition === 'string'
    ? { ok: false, reason: condition }
    : { ok: true, value: condition[0] ? second : third }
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
  if (fn === 'AND' || fn === 'OR' || fn === 'NOT') return logic(fn, values)
  if (
    fn === 'IS_TRUTHY' ||
    fn === 'STRINGIFY' ||
    fn === 'NEGATE' ||
    fn === 'TERNARY' ||
    fn === 'COMPOSE_COLOR'
  )
    return conversion(fn, values)
  return { ok: false, reason: `Unsupported expression function ${fn}` }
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

  const evaluated: PrototypeResolvedValue[] = []
  for (const argument of value.args) {
    const result = evaluateVariable(argument, resolveAlias)
    if (!result.ok) return result
    evaluated.push(result.value)
  }
  return evaluateFunction(String(value.fn), evaluated)
}
