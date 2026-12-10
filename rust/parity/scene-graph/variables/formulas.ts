/**
 * Hand-written S3 formula scripts: the tokenizer, the parser and its errors, the evaluator and
 * its errors, stored formulas and color expressions resolving through the graph, printing,
 * reference names, type inference, the file schema, and the checker's refusals.
 */
type Op = Record<string, unknown>

const RED = { r: 1, g: 0, b: 0, a: 1 }
const fill = (color: object) => ({ type: 'SOLID', color, opacity: 1, visible: true })

/** Collection 0:3 (modes 0:4, 0:5 "Dark"): size 0:6, gap 0:7, flag 0:8, label 0:9, red 0:10;
 * collection 0:11 "Other" (mode 0:12) with its own size 0:13; rectangle 0:14; total 0:15, which
 * the parse cases edit. */
export const FORMULA_SETUP: Op[] = [
  { op: 'createCollection', name: 'C' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 10 },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: '0:3', value: 2.5 },
  { op: 'createVariable', name: 'flag', type: 'BOOLEAN', collectionId: '0:3', value: true },
  { op: 'createVariable', name: 'label', type: 'STRING', collectionId: '0:3', value: 'hi' },
  { op: 'createVariable', name: 'red', type: 'COLOR', collectionId: '0:3', value: RED },
  { op: 'createCollection', name: 'Other' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:11', value: 3 },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { fills: [fill(RED)] } },
  { op: 'createVariable', name: 'total', type: 'FLOAT', collectionId: '0:3', value: 0 }
]

const state: Op = { op: 'variablesState' }
const s = (name: string, ops: Op[]) => ({ name, ops: [...FORMULA_SETUP, ...ops, state] })

const tokens = (source: string): Op => ({ op: 'formulaTokens', source })
const parse = (source: string, variableId = '0:15', modeId = '0:4'): Op => ({
  op: 'parseVariableFormula',
  variableId,
  modeId,
  source
})
const formula = (type: string, value: unknown) => ({ expression: 'FORMULA', type, value })
const op = (operator: string, ...operands: unknown[]) => ({ operator, operands })
const variable = (id: string, type: string, values: object, extra: object = {}) => ({
  id,
  name: id,
  type,
  collectionId: '0:3',
  valuesByMode: values,
  description: '',
  hiddenFromPublishing: false,
  ...extra
})
const nested = (depth: number): unknown => (depth === 0 ? 1 : op('negate', nested(depth - 1)))

export const FORMULA_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  {
    name: 'formula tokens',
    ops: [
      '1 + 2.5 * .5 - 1. / 1e5 + 2E-3 + 1e',
      '#FF0000 #ff000080 #FF00001 #FF0000x #12345 #1234567g',
      'café 名前 _x$ $y x1 ٣ abc٣ TRUTHY If TEXT AND Or nOt True FALSE',
      '<= >= == != && || < > ! - + * / & | = @ ~',
      '"a\\"b" "open \\" "unterminated',
      '{a} {a {a{b} {  spaced  } {}',
      '😀 𝐀bc a　b﻿c\u0085d  ',
      '(a, b)',
      '"\ud800" {\udc00}',
      ''
    ].map(tokens)
  },
  s('parse', [
    parse('1 + 2 * 3'),
    parse('(1 + 2) * 3'),
    parse('-5'),
    parse('-(5)'),
    parse('- {gap}'),
    parse('+ 4'),
    parse('{size} + gap'),
    parse('size * 2', '0:15', '0:5'),
    parse('{size} + 1', '0:6'),
    parse('{C::size} + {Other::size}'),
    parse('{#0:13} + 1'),
    parse('if(flag, 1, 2)'),
    parse('IF(not flag, 1, 2)'),
    parse('if(size > 5 and flag, size, gap)'),
    parse('1 < 2 == true', '0:8'),
    parse('text(size) + "px"', '0:9'),
    parse('"a" + 1.255', '0:9'),
    parse('"n" + true', '0:9'),
    parse('text(0.125) + text(2.0000002) + text(-0.004) + text(1e10) + text(0.999)', '0:9'),
    parse('text(3) + text(-1.5) + text(true) + text("x") + text(1e-7) + text(-2.675)', '0:9'),
    parse('truthy("no") or truthy(" OFF ") or truthy("") or truthy(0)', '0:8'),
    parse('truthy("x") && truthy(2) && !false', '0:8'),
    parse('label == "hi" || label != "x"', '0:8'),
    parse('#00FF0080', '0:10'),
    parse('if(gap >= 3, red, #00FF00)', '0:10'),
    parse('red', '0:10'),
    parse('"tab\\t\\u0041"', '0:9'),
    parse('7 - 2 - 1'),
    parse('8 / 2 / 2'),
    parse('2 * (3 * 4)')
  ]),
  s('parse errors', [
    parse(''),
    parse('   '),
    parse(`${'1+'.repeat(2050)}1`),
    parse('@'),
    parse('"abc'),
    parse('{a'),
    parse('{}'),
    parse('{   }'),
    parse('"\\x"', '0:9'),
    parse('(1'),
    parse('if(true, 1)'),
    parse('if true'),
    parse('text(1, 2)', '0:9'),
    parse('truthy()', '0:8'),
    parse('1 +'),
    parse('1 2'),
    parse(')'),
    parse(','),
    parse('and'),
    parse('not 1', '0:8'),
    parse('-true'),
    parse('1 < 2 < 3', '0:8'),
    parse('1 == 2 == 3', '0:8'),
    parse('"a" - 1'),
    parse('true + 1'),
    parse('#FF0000 == #FF0000', '0:8'),
    parse('if(1, 2, 3)'),
    parse('if(flag, 1, "a")'),
    parse(`${'('.repeat(70)}1${')'.repeat(70)}`),
    parse(`${'-'.repeat(70)}1`),
    parse('"text"'),
    parse('nosuch'),
    parse('size', '0:10'),
    parse('1', 'missing'),
    parse('1', '0:6', '0:12'),
    parse('{size} + 1'),
    parse('1 / 0'),
    parse('1e400'),
    parse('1e400 + 1'),
    parse('{#missing}'),
    parse('text(size)'),
    parse('if(flag)')
  ]),
  s('ambiguous names', [
    { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: '0:11', value: 1 },
    { op: 'createVariable', name: 'dup', type: 'FLOAT', collectionId: '0:11', value: 1 },
    { op: 'createVariable', name: 'dup', type: 'FLOAT', collectionId: '0:11', value: 2 },
    parse('gap'),
    parse('dup'),
    parse('Other::dup'),
    parse('size', '0:13', '0:12'),
    { op: 'variableFormulaReference', id: '0:6' },
    { op: 'variableFormulaReference', id: '0:7' },
    { op: 'variableFormulaReference', id: '0:16' },
    { op: 'variableFormulaReference', id: '0:8' },
    { op: 'variableFormulaReference', id: 'missing' },
    { op: 'updateVariable', id: '0:8', mutator: 'markDeleted' },
    { op: 'variableFormulaReference', id: '0:8' },
    parse('{#0:8}', '0:8'),
    parse('flag', '0:8'),
    { op: 'updateVariable', id: '0:9', mutator: 'rename', name: ' spaced ' },
    { op: 'variableFormulaReference', id: '0:9' },
    { op: 'updateVariable', id: '0:9', mutator: 'rename', name: '#hash' },
    { op: 'variableFormulaReference', id: '0:9' },
    { op: 'updateVariable', id: '0:9', mutator: 'rename', name: 'a{b}' },
    { op: 'variableFormulaReference', id: '0:9' },
    { op: 'updateVariableCollection', id: '0:3', mutator: 'rename', name: 'C{x}' },
    { op: 'variableFormulaReference', id: '0:9' }
  ]),
  s('stored formulas', [
    {
      op: 'addVariable',
      variable: variable('f1', 'FLOAT', {
        '0:4': formula('FLOAT', op('add', { aliasId: '0:6' }, op('multiply', { aliasId: '0:7' }, 2))),
        '0:5': formula('FLOAT', op('divide', 1, 0))
      })
    },
    { op: 'addVariable', variable: variable('f2', 'STRING', { '0:4': formula('STRING', op('text', { aliasId: 'f1' })) }) },
    { op: 'addVariable', variable: variable('f3', 'FLOAT', { '0:4': formula('STRING', 'x') }) },
    { op: 'addVariable', variable: variable('f4', 'FLOAT', { '0:4': formula('FLOAT', op('bogus', 1, 2)) }) },
    { op: 'addVariable', variable: variable('f5', 'FLOAT', { '0:4': formula('FLOAT', op('add', 1, { aliasId: 'missing' })) }) },
    { op: 'addVariable', variable: variable('f6', 'FLOAT', { '0:4': formula('FLOAT', op('add', { aliasId: 'f6' }, 1)) }) },
    { op: 'addVariable', variable: variable('f7', 'FLOAT', { '0:4': formula('FLOAT', op('add', { $num: 'Infinity' }, 1)) }) },
    { op: 'addVariable', variable: variable('f8', 'COLOR', { '0:4': formula('COLOR', op('if', { aliasId: '0:8' }, { r: 0, g: 1, b: 0, a: 0.5 }, { aliasId: '0:10' })) }) },
    { op: 'addVariable', variable: variable('f9', 'COLOR', { '0:4': formula('COLOR', { r: { $num: 'NaN' }, g: 0, b: 0, a: 1 }) }) },
    { op: 'addVariable', variable: variable('f10', 'FLOAT', { '0:4': formula('FLOAT', op('multiply', 1e200, 1e200)) }) },
    { op: 'addVariable', variable: variable('f11', 'BOOLEAN', { '0:4': formula('BOOLEAN', op('less', { aliasId: '0:9' }, 1)) }) },
    { op: 'addVariable', variable: variable('f12', 'FLOAT', { '0:4': formula('FLOAT', nested(64)) }) },
    { op: 'addVariable', variable: variable('f13', 'FLOAT', { '0:4': formula('FLOAT', op('add', 1, { aliasId: 'f9' })) }) },
    ...['f1', 'f2', 'f3', 'f4', 'f5', 'f6', 'f7', 'f8', 'f9', 'f10', 'f11', 'f12', 'f13'].flatMap((id) => [
      { op: 'resolveVariable', variableId: id },
      { op: 'resolveVariable', variableId: id, modeId: '0:5' }
    ]),
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' },
    { op: 'resolveVariable', variableId: 'f1' },
    { op: 'resolveVariableForNode', nodeId: '0:14', variableId: 'f1', fallback: 'default' },
    { op: 'collectionsResolving', ids: ['f1', 'f2'] },
    { op: 'bindVariable', nodeId: '0:14', field: 'fills/0/color', variableId: 'f8' },
    { op: 'getNode', id: '0:14' },
    { op: 'updateVariable', id: '0:8', mutator: 'setValue', modeId: '0:4', value: false },
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:4' },
    { op: 'refreshBoundPaints', id: '0:14' },
    { op: 'getNode', id: '0:14' },
    { op: 'bindVariable', nodeId: '0:14', field: 'opacity', variableId: 'f1' },
    { op: 'bindVariable', nodeId: '0:14', field: 'fills/0/color', variableId: 'f9' },
    { op: 'getNode', id: '0:14' }
  ]),
  s('color expressions and unsupported values', [
    { op: 'createVariable', name: 'op', type: 'FLOAT', collectionId: '0:3', value: 40 },
    { op: 'createVariable', name: 'word', type: 'STRING', collectionId: '0:3', value: 'x' },
    { op: 'addVariable', variable: variable('c1', 'COLOR', { '0:4': { expression: 'COMPOSE_COLOR', color: { aliasId: '0:10' }, opacity: { aliasId: '0:16' } } }) },
    { op: 'addVariable', variable: variable('c2', 'COLOR', { '0:4': { expression: 'COMPOSE_COLOR', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 250 } }) },
    { op: 'addVariable', variable: variable('c3', 'COLOR', { '0:4': { expression: 'COMPOSE_COLOR', color: { aliasId: '0:9' }, opacity: 10 } }) },
    { op: 'addVariable', variable: variable('c4', 'COLOR', { '0:4': { expression: 'COMPOSE_COLOR', color: { aliasId: '0:10' }, opacity: { aliasId: '0:17' } } }) },
    { op: 'addVariable', variable: variable('c5', 'COLOR', { '0:4': { expression: 'COMPOSE_COLOR', color: { aliasId: 'missing' }, opacity: -5 } }) },
    {
      op: 'addVariable',
      variable: variable('u1', 'FLOAT', {
        '0:4': { expression: 'UNSUPPORTED', function: 'VAR_MODE_LOOKUP', value: { b: 1, a: [2], 3: null }, references: ['0:6', null], modes: ['0:4'] }
      })
    },
    ...['c1', 'c2', 'c3', 'c4', 'c5', 'u1'].map((id) => ({ op: 'resolveVariable', variableId: id })),
    { op: 'collectionsResolving', ids: ['c1', 'u1'] },
    { op: 'bindVariable', nodeId: '0:14', field: 'fills/0/color', variableId: 'c1' },
    { op: 'getNode', id: '0:14' },
    parse('{c1}', '0:10'),
    parse('{u1}'),
    ...['c1', 'u1'].map((id) => ({ op: 'formatVariableFormula', value: { aliasId: id } }))
  ]),
  s('printing', [
    ...[
      formula('FLOAT', op('add', 1, op('add', 2, 3))),
      formula('STRING', op('add', 'a', op('add', 1, 2))),
      formula('FLOAT', op('subtract', 1, op('subtract', 2, 3))),
      formula('FLOAT', op('multiply', op('add', 1, 2), op('negate', { aliasId: '0:6' }))),
      formula('BOOLEAN', op('equal', op('less', 1, 2), true)),
      formula('BOOLEAN', op('not', op('and', true, false))),
      formula('FLOAT', op('negate', -3)),
      formula('FLOAT', op('add', -3, 4)),
      formula('STRING', op('text', op('if', { aliasId: '0:8' }, 1.5, 2))),
      formula('COLOR', op('if', true, { r: 1, g: 0.5, b: 0, a: 0.25 }, { r: 2, g: -1, b: { $num: 'NaN' }, a: 1 })),
      formula('STRING', op('add', '"quoted"\n', { aliasId: '0:9' })),
      formula('FLOAT', op('bogus', 1)),
      formula('FLOAT', nested(64)),
      formula('BOOLEAN', op('or', op('or', { aliasId: '0:8' }, false), op('and', true, op('and', false, true)))),
      formula('STRING', op('add', { aliasId: '0:9' }, op('add', { aliasId: '0:9' }, { aliasId: '0:9' }))),
      formula('STRING', op('add', { aliasId: '0:9' }, op('add', { aliasId: '0:6' }, { aliasId: '0:9' }))),
      12.5,
      'plain "text"',
      true,
      RED,
      { aliasId: '0:13' }
    ].map((value) => ({ op: 'formatVariableFormula', value })),
    ...[10, 20, 40, 1000, { $num: 'NaN' }].flatMap((width) => [
      {
        op: 'formatVariableFormula',
        value: formula('FLOAT', op('add', op('add', { aliasId: '0:6' }, { aliasId: '0:7' }), op('add', { aliasId: '0:6' }, 100))),
        width
      },
      {
        op: 'formatVariableFormula',
        value: formula('BOOLEAN', op('or', op('and', { aliasId: '0:8' }, true), op('less', { aliasId: '0:6' }, 1))),
        width,
        display: true
      },
      {
        op: 'formatVariableFormula',
        value: formula('FLOAT', op('multiply', { aliasId: '0:6' }, { aliasId: '0:7' })),
        width
      }
    ])
  ]),
  s('infer, evaluate and schema', [
    ...[
      op('add', 1, 2),
      op('add', 'a', { aliasId: '0:6' }),
      op('add', { aliasId: '0:6' }, { aliasId: '0:7' }),
      op('if', { aliasId: '0:8' }, { aliasId: '0:6' }, 1),
      op('less', { aliasId: '0:9' }, 1),
      op('bogus', 1, 2),
      op('bogus', { aliasId: '0:6' }),
      op('add', true, { aliasId: '0:6' }),
      { r: 1, g: { $num: 'Infinity' }, b: 0, a: 1 },
      nested(64),
      { aliasId: '0:6' }
    ].flatMap((node) => [
      { op: 'inferFormulaType', node },
      { op: 'inferFormulaType', node, typed: true },
      { op: 'evaluateVariableFormula', node }
    ]),
    { op: 'evaluateVariableFormula', node: op('divide', 1, 0) },
    { op: 'evaluateVariableFormula', node: op('add', { aliasId: 'missing' }, op('bogus')) },
    { op: 'evaluateVariableFormula', node: op('add', 'a', op('bogus')) },
    { op: 'evaluateVariableFormula', node: op('text', { $num: 'NaN' }) },
    { op: 'evaluateVariableFormula', node: op('multiply', 1e300, 1e300) },
    { op: 'evaluateVariableFormula', node: op('equal', 'a', 'a') },
    { op: 'evaluateVariableFormula', node: op('notEqual', 0, { $num: '-0' }) },
    { op: 'evaluateVariableFormula', node: op('greaterOrEqual', 2, 2) },
    { op: 'evaluateVariableFormula', node: op('lessOrEqual', 3, 2) },
    { op: 'evaluateVariableFormula', node: op('greater', 3, 2) },
    { op: 'evaluateVariableFormula', node: op('truthy', '  No ') },
    { op: 'evaluateVariableFormula', node: { aliasId: '0:10' } },
    { op: 'evaluateVariableFormula' },
    { op: 'inferFormulaType', node: { x: 1 } },
    ...[
      formula('FLOAT', op('add', 1, 2)),
      formula('STRING', op('add', 1, 2)),
      formula('FLOAT', op('add', 1)),
      formula('FLOAT', op('add', 1, 2, 3, 4)),
      formula('FLOAT', op('bogus', 1)),
      formula('FLOAT', { $num: 'NaN' }),
      formula('COLOR', { r: 1, g: 1, b: 1, a: 1, extra: true }),
      formula('COLOR', { r: 1, g: 1, b: 1 }),
      formula('FLOAT', { aliasId: 3 }),
      formula('FLOAT', { aliasId: '0:6', more: 1 }),
      formula('TEXT', 1),
      { ...formula('FLOAT', 1), extra: 1 },
      { expression: 'FORMULA', type: 'FLOAT' },
      formula('FLOAT', nested(64)),
      formula('FLOAT', nested(65)),
      formula('BOOLEAN', op('less', { aliasId: 'x' }, 1)),
      formula('FLOAT', op('if', true, { aliasId: 'x' }, 'a')),
      [1],
      'FORMULA',
      null
    ].map((value) => ({ op: 'isVariableFormula', value }))
  ]),
  s('formula checker refusals', [
    ...[
      formula('FLOAT', op('add', 1)),
      formula('FLOAT', op('toString', 1)),
      formula('FLOAT', op('a-b', 1)),
      formula('FLOAT', op('', 1)),
      formula('FLOAT', nested(65)),
      formula('NUMBER', 1),
      { ...formula('FLOAT', 1), extra: 1 },
      { expression: 'FORMULA', type: 'FLOAT' },
      formula('FLOAT', { operator: 'add', operands: [1, 2], x: 1 }),
      formula('FLOAT', { operator: 'add', operands: 'x' }),
      formula('FLOAT', null),
      formula('FLOAT', [1]),
      formula('COLOR', { r: 1, g: 1, b: 1 }),
      { expression: 'COMPOSE_COLOR', color: { r: { $num: 'NaN' }, g: 0, b: 0, a: 1 }, opacity: 1 },
      { expression: 'COMPOSE_COLOR', color: RED, opacity: { $num: 'Infinity' } },
      { expression: 'COMPOSE_COLOR', color: RED, opacity: '5' },
      { expression: 'COMPOSE_COLOR', color: RED },
      { expression: 'UNSUPPORTED', function: 'F', value: [], references: [], modes: [] },
      { expression: 'UNSUPPORTED', function: 'F', value: {}, references: [1], modes: [] },
      { expression: 'UNSUPPORTED', function: 'F', value: {}, references: [], modes: [null] },
      { expression: 'UNSUPPORTED', function: 1, value: {}, references: [], modes: [] },
      { expression: 'OTHER' },
      { expression: 3 }
    ].map((value) => ({ op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: '0:3', value })),
    { op: 'inferFormulaType', node: op('add', 1) },
    { op: 'inferFormulaType' }
  ])
]

const PIECES = [
  '1', '2.5', '.5', '1e3', '0', '-', '+', '*', '/', '(', ')', ',', '<', '<=', '>', '>=', '==', '!=',
  'and', 'or', 'not', '&&', '||', '!', 'true', 'false', 'if(', 'text(', 'truthy(', '"a"', '"b c"',
  '#FF0000', '#00FF0080', '{size}', '{gap}', 'flag', 'label', 'red', '{C::size}', '{Other::size}',
  '{#0:13}', 'total', 'nosuch', ' ', '@', '"', '{', '}', '{}'
]
const OPERATORS = [
  'add', 'subtract', 'multiply', 'divide', 'negate', 'equal', 'notEqual', 'less', 'lessOrEqual',
  'greater', 'greaterOrEqual', 'and', 'or', 'not', 'text', 'truthy', 'if', 'bogus'
]
const ARITY: Record<string, number> = { negate: 1, not: 1, text: 1, truthy: 1, if: 3, bogus: 2 }
const LEAVES: unknown[] = [
  0, 1, 2.5, -3, 1e300, 'a', '', 'no', true, false, { r: 0.2, g: 0.4, b: 0.6, a: 1 },
  { aliasId: '0:6' }, { aliasId: '0:7' }, { aliasId: '0:8' }, { aliasId: '0:9' }, { aliasId: '0:10' },
  { aliasId: '0:13' }, { aliasId: 'missing' }
]
const TYPES = ['FLOAT', 'STRING', 'BOOLEAN', 'COLOR']

/** Fixed-seed formula scripts: random sources parsed, random trees stored, resolved and printed. */
export function generateFormulaScripts(
  seed: number,
  count: number,
  length: number,
  rand: (seed: number) => () => number
): Op[][] {
  const next = rand(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(next() * list.length)] as T
  const tree = (depth: number): unknown => {
    if (depth > 3 || next() < 0.35) return pick(LEAVES)
    const operator = pick(OPERATORS)
    const arity = ARITY[operator] ?? 2
    return op(operator, ...Array.from({ length: arity }, () => tree(depth + 1)))
  }
  const source = () => Array.from({ length: 1 + Math.floor(next() * 7) }, () => pick(PIECES)).join(' ')
  const scripts: Op[][] = []
  for (let i = 0; i < count; i++) {
    const ops: Op[] = [...FORMULA_SETUP]
    for (let j = 0; j < length; j++) {
      const r = next()
      const id = `g${j}`
      if (r < 0.3) ops.push(parse(source(), pick(['0:15', '0:9', '0:8', '0:10'])))
      else if (r < 0.5) {
        const type = pick(TYPES)
        ops.push({ op: 'addVariable', variable: variable(id, type, { '0:4': formula(type, tree(0)) }) })
        ops.push({ op: 'resolveVariable', variableId: id })
      } else if (r < 0.6) ops.push({ op: 'evaluateVariableFormula', node: tree(0) })
      else if (r < 0.7) ops.push({ op: 'inferFormulaType', node: tree(0), typed: next() < 0.5 })
      else if (r < 0.8)
        ops.push({ op: 'formatVariableFormula', value: formula(pick(TYPES), tree(0)), width: pick([10, 30, 80]) })
      else if (r < 0.88) ops.push(tokens(source()))
      else if (r < 0.94) ops.push({ op: 'isVariableFormula', value: formula(pick(TYPES), tree(0)) })
      else ops.push({ op: 'updateVariable', id: pick(['0:6', '0:7', '0:9']), mutator: 'setValue', modeId: '0:4', value: pick(LEAVES) })
    }
    ops.push(state)
    scripts.push(ops)
  }
  return scripts
}
