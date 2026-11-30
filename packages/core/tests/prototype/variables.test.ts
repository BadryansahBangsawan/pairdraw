import { expect, test } from 'bun:test'
import type { PrototypeVariableValue } from '@pairdraw/scene-graph'
import { evaluateVariable } from '#core/prototype/variables'

const number = (value: number): PrototypeVariableValue => ({ kind: 'number', value })
const bool = (value: boolean): PrototypeVariableValue => ({ kind: 'boolean', value })
const string = (value: string): PrototypeVariableValue => ({ kind: 'string', value })
const expression = (
  fn: string,
  ...args: PrototypeVariableValue[]
): PrototypeVariableValue => ({ kind: 'expression', fn, args })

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
  expect(
    evaluateVariable(
      expression('TERNARY', bool(true), string('a'), string('b'))
    )
  ).toEqual({ ok: true, value: 'a' })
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
