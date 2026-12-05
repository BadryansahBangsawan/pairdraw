import { expect, test } from 'bun:test'

import { evaluateVariable } from '#core/prototype/variables'

test('TERNARY does not evaluate its untaken branch', () => {
  const result = evaluateVariable({
    kind: 'expression',
    fn: 'TERNARY',
    args: [
      { kind: 'boolean', value: false },
      {
        kind: 'expression',
        fn: 'DIVIDE',
        args: [
          { kind: 'number', value: 10 },
          { kind: 'number', value: 0 }
        ]
      },
      { kind: 'number', value: 0 }
    ]
  })

  expect(result).toEqual({ ok: true, value: 0 })
})
