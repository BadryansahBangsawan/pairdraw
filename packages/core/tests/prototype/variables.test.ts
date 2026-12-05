import { expect, test } from 'bun:test'

import type { PrototypeVariableValue } from '@pairdraw/scene-graph'

import { evaluateVariable } from '#core/prototype/variables'

const number = (value: number): PrototypeVariableValue => ({ kind: 'number', value })
const bool = (value: boolean): PrototypeVariableValue => ({ kind: 'boolean', value })
const string = (value: string): PrototypeVariableValue => ({ kind: 'string', value })
const expression = (fn: string, ...args: PrototypeVariableValue[]): PrototypeVariableValue => ({
  kind: 'expression',
  fn,
  args
})

test('numbers and booleans evaluate through the schema functions', () => {
  expect(evaluateVariable(expression('ADDITION', number(2), number(3)))).toEqual({
    ok: true,
    value: 5
  })
  expect(evaluateVariable(expression('MULTIPLY', number(4), number(2.5)))).toEqual({
    ok: true,
    value: 10
  })
  expect(evaluateVariable(expression('DIVIDE', number(3), number(0)))).toMatchObject({ ok: false })
  expect(evaluateVariable(expression('TERNARY', bool(true), string('a'), string('b')))).toEqual({
    ok: true,
    value: 'a'
  })
  expect(evaluateVariable(expression('AND', bool(true), bool(false)))).toEqual({
    ok: true,
    value: false
  })
  expect(evaluateVariable(expression('NOT', bool(false)))).toEqual({ ok: true, value: true })
  expect(evaluateVariable(expression('EQUALS', number(2), number(2)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('GREATER_THAN', number(2), number(5)))).toEqual({
    ok: true,
    value: false
  })
  expect(evaluateVariable(expression('STRINGIFY', number(7)))).toEqual({ ok: true, value: '7' })
})

test('the remaining schema functions evaluate', () => {
  const color = { r: 0.2, g: 0.4, b: 0.6, a: 1 }
  expect(evaluateVariable(expression('SUBTRACTION', number(5), number(2)))).toEqual({
    ok: true,
    value: 3
  })
  expect(evaluateVariable(expression('DIVIDE', number(6), number(2)))).toEqual({
    ok: true,
    value: 3
  })
  expect(evaluateVariable(expression('NOT_EQUAL', number(1), number(2)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('LESS_THAN', number(1), number(2)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('LESS_THAN_OR_EQUAL', number(2), number(2)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('GREATER_THAN_OR_EQUAL', number(2), number(2)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('OR', bool(false), bool(true)))).toEqual({
    ok: true,
    value: true
  })
  expect(evaluateVariable(expression('NEGATE', number(4)))).toEqual({ ok: true, value: -4 })
  expect(evaluateVariable(expression('IS_TRUTHY', string('')))).toEqual({ ok: true, value: false })
  expect(evaluateVariable(expression('ADDITION', string('a'), number(1)))).toEqual({
    ok: true,
    value: 'a1'
  })
  expect(
    evaluateVariable(
      expression('EQUALS', { kind: 'color', value: color }, { kind: 'color', value: { ...color } })
    )
  ).toEqual({ ok: true, value: true })
  expect(
    evaluateVariable(expression('COMPOSE_COLOR', { kind: 'color', value: color }, number(50)))
  ).toEqual({ ok: true, value: { ...color, a: 0.5 } })
})

test('aliases read from the session and unknown functions are refused', () => {
  expect(evaluateVariable({ kind: 'alias', variableId: '1:2' }, () => 42)).toEqual({
    ok: true,
    value: 42
  })
  expect(evaluateVariable({ kind: 'alias', variableId: '1:2' })).toMatchObject({ ok: false })
  expect(evaluateVariable(expression('FUTURE_FUNCTION', number(1)))).toEqual({
    ok: false,
    reason: 'Unsupported expression function FUTURE_FUNCTION'
  })
  expect(evaluateVariable(expression('KEYFRAME'))).toMatchObject({ ok: false })
})

test('AND and OR stop at the first value that decides them, and TERNARY needs a boolean', () => {
  const fails = expression('DIVIDE', number(1), number(0))
  expect(evaluateVariable(expression('AND', bool(false), fails))).toEqual({
    ok: true,
    value: false
  })
  expect(evaluateVariable(expression('OR', bool(true), fails))).toEqual({ ok: true, value: true })
  expect(evaluateVariable(expression('AND', bool(true), fails))).toEqual({
    ok: false,
    reason: 'DIVIDE by zero'
  })
  expect(evaluateVariable(expression('OR', bool(false), number(1)))).toEqual({
    ok: false,
    reason: 'OR needs booleans'
  })
  expect(evaluateVariable(expression('TERNARY', bool(true), number(1), fails))).toEqual({
    ok: true,
    value: 1
  })
  expect(evaluateVariable(expression('TERNARY', number(1), number(1), number(2)))).toEqual({
    ok: false,
    reason: 'TERNARY needs booleans'
  })
  expect(evaluateVariable(expression('TERNARY', bool(true), number(1)))).toEqual({
    ok: false,
    reason: 'TERNARY needs three values'
  })
})
