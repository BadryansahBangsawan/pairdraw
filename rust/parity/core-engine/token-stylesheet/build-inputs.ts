/**
 * Writes `token-stylesheet/inputs.jsonl` for the token stylesheet driver (`../token-stylesheet.ts`):
 * one `{"fn":"runTokenStylesheetScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: argument errors, then collections whose tokens cover every type,
 *    alias, unit, scope namespace, `WEB` name, name collision, mode slug and expression the
 *    stylesheet writes, in both formats and under the collection and type filters;
 * 2. generated scripts (seed `SEED`): random collections, modes and tokens, read in random formats.
 *
 * Number formulas, `WEB` code-syntax forms, mode conditions and values the CSS parser judges are
 * covered by their own groups. Left out, and refused as `Unported` by the port: the `dtcg` format.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/token-stylesheet/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'

type Op = Record<string, unknown>

const SEED = 20261218
const GENERATED = 200

const here = import.meta.dirname

const RED = { r: 1, g: 0, b: 0, a: 1 }
const BLUE = { r: 0, g: 0.2, b: 0.8, a: 0.5 }
const GRAY = { r: 0.5, g: 0.5, b: 0.5, a: 1 }

const collection = (id: string, name: string, modes: Array<[string, string]>, extra: object = {}): Op => ({
  op: 'addCollection',
  collection: {
    id,
    name,
    modes: modes.map(([modeId, modeName]) => ({ modeId, name: modeName })),
    defaultModeId: modes[0]?.[0] ?? '',
    variableIds: [],
    ...extra
  }
})
const variable = (id: string, collectionId: string, name: string, type: string, valuesByMode: object, extra: object = {}): Op => ({
  op: 'addVariable',
  variable: { id, name, type, collectionId, valuesByMode, description: '', hiddenFromPublishing: false, ...extra }
})
const tokens = (args: Op = {}): Op => ({ op: 'tokens', ...args })
const READS: Op[] = [
  tokens(),
  tokens({ format: 'tailwind' }),
  tokens({ format: 'css', type: 'color' }),
  tokens({ type: 'FLOAT' }),
  tokens({ type: 'STRING', format: 'tailwind' }),
  tokens({ collection: 'THEME' }),
  tokens({ collection: 'nothing' })
]

const HAND: Op[][] = [
  // Arguments, on an empty graph and on one token.
  [tokens(), tokens({ format: 'bogus' }), tokens({ type: 'nope' }), tokens({ format: '' }), tokens({ type: '' }), tokens({ format: 3 })],
  [
    collection('c1', 'Theme', [['m1', 'Light']]),
    variable('v1', 'c1', 'Primary', 'COLOR', { m1: RED }),
    tokens({ format: 'bogus' }),
    tokens({ type: 'boolean' }),
    tokens({ type: 'Color' }),
    tokens({ collection: '' }),
    tokens({ collection: 'th' })
  ],
  // Every type and value kind, with two modes.
  [
    collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
    variable('v1', 'c1', 'Color/Primary', 'COLOR', { m1: RED, m2: BLUE }),
    variable('v2', 'c1', 'Color/Surface', 'COLOR', { m1: GRAY, m2: GRAY }),
    variable('v3', 'c1', 'Accent', 'COLOR', { m1: { aliasId: 'v1' }, m2: { aliasId: 'v2' } }),
    variable('v4', 'c1', 'Link', 'COLOR', { m1: { aliasId: 'v3' } }),
    variable('v5', 'c1', 'Space/sm', 'FLOAT', { m1: 8, m2: 8 }),
    variable('v6', 'c1', 'Radius/md', 'FLOAT', { m1: 6, m2: 12 }, { scopes: ['CORNER_RADIUS'] }),
    variable('v7', 'c1', 'Text/2xl', 'FLOAT', { m1: 24 }, { unit: 'rem', scopes: ['FONT_SIZE'] }),
    variable('v8', 'c1', 'Opacity/half', 'FLOAT', { m1: 0.5 }, { scopes: ['OPACITY'] }),
    variable('v9', 'c1', 'Weight/bold', 'FLOAT', { m1: 700 }),
    variable('v10', 'c1', 'Duration', 'FLOAT', { m1: 150 }, { unit: 'ms' }),
    variable('v11', 'c1', 'Ratio', 'FLOAT', { m1: 1 / 3, m2: 0.1 + 0.2 }, { unit: '%' }),
    variable('v12', 'c1', 'Fonts/body', 'STRING', { m1: 'Inter', m2: '"Noto Naskh Arabic", serif' }, { scopes: ['FONT_FAMILY'] }),
    variable('v13', 'c1', 'Label', 'STRING', { m1: 'Say "hi"', m2: 'back\\slash\nnew line' }),
    variable('v14', 'c1', 'Flag', 'BOOLEAN', { m1: true, m2: false }),
    variable('v15', 'c1', 'Missing', 'COLOR', {}),
    variable('v16', 'c1', 'Dangling', 'COLOR', { m1: { aliasId: 'nope' } }),
    variable('v17', 'c1', 'Wrong', 'FLOAT', { m1: 'text' }),
    variable('v18', 'c1', 'Zero', 'FLOAT', { m1: -0, m2: 1e21 }),
    variable('v19', 'c1', 'Tiny', 'FLOAT', { m1: 0.0000004, m2: -2.5 }),
    variable('v20', 'c1', 'Calc', 'FLOAT', { m1: 4, m2: 8 }, { expressions: { m1: { css: 'calc(var(--spacing-sm) * 2)' } } }),
    ...READS
  ],
  // Number formulas (`tokens/formula.ts`): references, literals, precedence, the shapes CSS
  // cannot type, and a reference that does not exist.
  [
    collection('c1', 'Theme', [['m1', 'Light']]),
    variable('v1', 'c1', 'Space/base', 'FLOAT', { m1: 24 }),
    variable('v2', 'c1', 'Space/gap', 'FLOAT', { m1: 4 }, { scopes: ['GAP'] }),
    variable('v3', 'c1', 'Space/open', 'FLOAT', { m1: 1 }),
    variable('v4', 'c1', 'Space/sum', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'add', operands: [{ aliasId: 'v1' }, 8] } }
    }),
    variable('v5', 'c1', 'Space/scaled', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'multiply', operands: [{ aliasId: 'v2' }, 2] } }
    }),
    variable('v6', 'c1', 'Space/negated', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'negate', operands: [{ aliasId: 'v2' }] } }
    }),
    variable('v7', 'c1', 'Space/nested', 'FLOAT', {
      m1: {
        expression: 'FORMULA',
        type: 'FLOAT',
        value: {
          operator: 'subtract',
          operands: [{ aliasId: 'v1' }, { operator: 'add', operands: [{ aliasId: 'v2' }, 2] }]
        }
      }
    }),
    variable('v8', 'c1', 'Space/divided', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'divide', operands: [{ aliasId: 'v1' }, 16] } }
    }),
    variable('v9', 'c1', 'Space/literal', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'add', operands: [2, 3.5] } }
    }),
    variable('v10', 'c1', 'Ratio', 'FLOAT', { m1: 0.5 }, { scopes: ['OPACITY'] }),
    variable('v11', 'c1', 'Broken/product', 'FLOAT', {
      m1: {
        expression: 'FORMULA',
        type: 'FLOAT',
        value: { operator: 'multiply', operands: [{ aliasId: 'v1' }, { aliasId: 'v2' }] }
      }
    }),
    variable('v12', 'c1', 'Broken/divide', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'divide', operands: [{ aliasId: 'v1' }, { aliasId: 'v2' }] } }
    }),
    variable('v13', 'c1', 'Broken/mixed', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'add', operands: [{ aliasId: 'v1' }, { aliasId: 'v10' }] } }
    }),
    variable('v14', 'c1', 'Broken/logic', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'equal', operands: [{ aliasId: 'v1' }, 5] } }
    }),
    variable('v15', 'c1', 'Broken/missing', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'add', operands: [{ aliasId: 'nope' }, 1] } }
    }),
    variable('v16', 'c1', 'Text/formula', 'STRING', {
      m1: { expression: 'FORMULA', type: 'STRING', value: { operator: 'add', operands: ['a', 'b'] } }
    }),
    variable('v17', 'c1', 'Flag/formula', 'BOOLEAN', {
      m1: { expression: 'FORMULA', type: 'BOOLEAN', value: { operator: 'equal', operands: [1, 1] } }
    }),
    variable('v18', 'c1', 'Space/zero', 'FLOAT', {
      m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'divide', operands: [{ aliasId: 'v1' }, 0] } }
    }),
    ...READS
  ],
  // Names: WEB code syntax, collisions, namespaces said twice, empty and repeated segments.
  [
    collection('c1', 'Brand', [['m1', 'Default']]),
    variable('v1', 'c1', 'Primary', 'COLOR', { m1: RED }, { codeSyntax: { WEB: 'var(--brand)' } }),
    variable('v2', 'c1', 'Primary 2', 'COLOR', { m1: RED }, { codeSyntax: { WEB: '--brand' } }),
    variable('v3', 'c1', 'Tailwind class', 'COLOR', { m1: RED }, { codeSyntax: { WEB: 'bg-red-500' } }),
    variable('v4', 'c1', 'Color/primary', 'COLOR', { m1: BLUE }),
    variable('v5', 'c1', 'Colors/primary', 'COLOR', { m1: BLUE }),
    variable('v6', 'c1', 'color-primary', 'COLOR', { m1: BLUE }),
    variable('v7', 'c1', 'Gap/gap-1', 'FLOAT', { m1: 4 }),
    variable('v8', 'c1', '///', 'FLOAT', { m1: 4 }),
    variable('v9', 'c1', 'brandPrimary/Heading H1', 'STRING', { m1: 'x' }),
    variable('v10', 'c1', 'Ébène/Ⅻ', 'STRING', { m1: 'y' }),
    variable('v11', 'c1', 'Corner/lg', 'FLOAT', { m1: 4 }, { scopes: ['GAP', 'CORNER_RADIUS'] }),
    variable('v12', 'c1', 'Line height/tight', 'FLOAT', { m1: 1.2 }, { scopes: ['LINE_HEIGHT', 'ALL_SCOPES'] }),
    variable('v13', 'c1', 'Blur/soft', 'FLOAT', { m1: 4 }, { scopes: ['EFFECT_FLOAT'] }),
    variable('v14', 'c1', 'font-weight/x', 'FLOAT', { m1: 400 }, { scopes: ['FONT_STYLE'] }),
    variable('v15', 'c1', 'Shadows/x', 'STRING', { m1: 'a' }),
    ...READS
  ],
  // Modes: slugs that collide or are empty, a mode attribute, aliases across collections,
  // tailwind variants whose names two collections share, a deleted collection and variable.
  [
    collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark'], ['m3', 'dark!'], ['m4', '!!!'], ['m5', '']]),
    collection('c2', 'Brand Colors', [['b1', 'Base'], ['b2', 'Dark']], { modeAttribute: 'data-brand' }),
    collection('c3', 'Gone', [['g1', 'A'], ['g2', 'B']], { deleted: true }),
    variable('v1', 'c2', 'Blue', 'COLOR', { b1: BLUE, b2: RED }),
    variable('v2', 'c1', 'Primary', 'COLOR', { m1: { aliasId: 'v1' }, m2: RED, m3: { aliasId: 'v1' } }),
    variable('v3', 'c1', 'Link', 'COLOR', { m1: { aliasId: 'v2' } }),
    variable('v4', 'c1', 'Size', 'FLOAT', { m1: 1, m2: 2, m4: 3, m5: 4 }),
    variable('v5', 'c3', 'Old', 'COLOR', { g1: RED, g2: BLUE }),
    variable('v6', 'c1', 'Removed', 'COLOR', { m1: RED }, { deleted: true }),
    ...READS
  ],
  // The CSS parser's judgments: names and values it accepts or refuses, and mode conditions.
  [
    collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark'], ['m3', 'Wide']]),
    variable('v1', 'c1', 'Brand', 'STRING', { m1: 'x' }, { codeSyntax: { WEB: 'var(--brand, red)' } }),
    variable('v2', 'c1', 'Bad name', 'STRING', { m1: 'y' }, { codeSyntax: { WEB: '--a b' } }),
    variable('v3', 'c1', 'Url', 'STRING', { m1: 'url(data:image/png;base64,AA)' }),
    variable('v4', 'c1', 'Important', 'STRING', { m1: 'red !important' }),
    variable('v5', 'c1', 'Semicolon', 'STRING', { m1: 'a;b' }),
    variable('v6', 'c1', 'Quoted', 'STRING', { m1: '"a;b"' }),
    variable('v7', 'c1', 'Data', 'STRING', { m1: '"back\\slash"' }),
    variable('v8', 'c1', 'Expression', 'FLOAT', { m1: 1 }, { expressions: { m1: { css: 'calc(1px + 2px)' } } }),
    variable('v9', 'c1', 'Bad expression', 'FLOAT', { m1: 1 }, { expressions: { m1: { css: '1px; color: red' } } }),
    { op: 'updateCollection', collection: 'c1', changes: { modes: [{ modeId: 'm1', name: 'Light' }, { modeId: 'm2', name: 'Dark', condition: '[data-th="dark"]' }, { modeId: 'm3', name: 'Wide', condition: '@page x' }] } },
    ...READS
  ],
  // The validator and the expression problem, called directly.
  [
    { op: 'validatorDeclaration', name: 'a', value: '1px' },
    { op: 'validatorDeclaration', name: 'a', value: 'a;b' },
    { op: 'validatorDeclaration', name: 'a', value: '"a;b"' },
    { op: 'validatorDeclaration', name: 'a', value: 'red !important' },
    { op: 'validatorDeclaration', name: 'a', value: 'a{b:c}' },
    { op: 'validatorDeclaration', name: 'a b', value: '1' },
    { op: 'validatorDeclaration', name: 'a', value: 'url(data:image/png;base64,AA)' },
    { op: 'validatorCondition', condition: '[data-x="y"]' },
    { op: 'validatorCondition', condition: '@media (min-width: 10px)' },
    { op: 'validatorCondition', condition: '@page x' },
    { op: 'validatorCondition', condition: 'a, b' },
    { op: 'validatorCondition', condition: 'a{b:c}' },
    { op: 'cssExpressionProblem', css: 'calc(1px + 2px)', unit: 'px', tokens: [] },
    { op: 'cssExpressionProblem', css: '1px; color: red', unit: 'px', tokens: [] },
    { op: 'cssExpressionProblem', css: 'calc(1px', unit: 'px', tokens: [] },
    { op: 'cssExpressionProblem', css: '-var(--a)', unit: 'px', tokens: ['--a'] },
    { op: 'cssExpressionProblem', css: 'var(--a)', unit: 'px', tokens: [] },
    { op: 'cssExpressionProblem', css: 'var(--a)', unit: 'px', tokens: ['--a'] },
    { op: 'cssExpressionProblem', css: '1px', unit: 'px', tokens: [], support: false },
    { op: 'cssExpressionProblem', css: '1px', unit: 'px', tokens: [], support: true },
    { op: 'cssExpressionProblem', css: '1', unit: 'number', tokens: [], support: false }
  ],
  // Edits between reads: a value changes, a variable goes.
  [
    collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
    variable('v1', 'c1', 'Primary', 'COLOR', { m1: RED, m2: BLUE }),
    variable('v2', 'c1', 'Accent', 'COLOR', { m1: { aliasId: 'v1' } }),
    tokens(),
    { op: 'removeVariable', id: 'v1' },
    tokens(),
    { op: 'removeCollection', id: 'c1' },
    tokens()
  ]
]

const random = prng(SEED)
const int = (n: number) => Math.floor(random() * n)
const pick = <T>(list: readonly T[]): T => list[int(list.length)]
const COLLECTION_NAMES = ['Theme', 'Brand', 'Tokens', 'Primitives', 'theme', '!!', 'Mode']
const MODE_NAMES = ['Light', 'Dark', 'dark', 'Dark!', 'High contrast', '', '★', 'Compact']
const GROUPS = ['Color', 'Colors', 'Space', 'Radius', 'Text', 'Font', 'Fonts', 'Weight', 'Shadow', 'Gap', 'Blur', 'Brand', 'Layout', '']
const LEAVES = ['primary', 'Primary', 'sm', 'md', 'lg', '2xl', 'gap-1', 'Heading H1', 'brandPrimary', 'x', '1', 'ok']
const SCOPES = ['ALL_SCOPES', 'CORNER_RADIUS', 'GAP', 'WIDTH_HEIGHT', 'FONT_SIZE', 'LINE_HEIGHT', 'LETTER_SPACING', 'FONT_FAMILY', 'FONT_STYLE', 'EFFECT_FLOAT', 'OPACITY', 'FONT_VARIATIONS', 'ALL_FILLS']
const UNITS = ['px', 'rem', '%', 'ms', 's', 'deg', 'none']
const WEB = ['var(--brand)', '--brand', '--x-1', 'bg-red-500', '', ' var( --spaced ) ']
const STRINGS = ['Inter', 'Geist Mono', '"Quoted"', 'say "hi"', 'a;b', 'tab\there', 'line\nbreak', 'ok', '']
const FONT_STRINGS = ['Inter', 'Geist Mono', '"Noto Naskh Arabic", serif', 'system-ui']
const NUMBERS = [0, 1, 2.5, -4, 16, 24, 0.1 + 0.2, 1 / 3, 1e-7, 123456.789, 700]

const GEN: Op[][] = []
for (let s = 0; s < GENERATED; s++) {
  const ops: Op[] = []
  const all: Array<{ id: string; collection: string; modes: string[] }> = []
  const collections = 1 + int(3)
  let nextVariable = 1
  for (let c = 0; c < collections; c++) {
    const cid = `c${c}`
    const modeCount = 1 + int(3)
    const modes = Array.from({ length: modeCount }, (_, m) => [`${cid}m${m}`, pick(MODE_NAMES)] as [string, string])
    ops.push(collection(cid, pick(COLLECTION_NAMES), modes, random() < 0.15 ? { modeAttribute: 'data-theme' } : {}))
    const count = 1 + int(6)
    for (let i = 0; i < count; i++) {
      const id = `v${nextVariable++}`
      const type = pick(['COLOR', 'COLOR', 'FLOAT', 'FLOAT', 'STRING', 'BOOLEAN'])
      const extra: Op = {}
      if (random() < 0.3) extra.scopes = Array.from({ length: 1 + int(2) }, () => pick(SCOPES))
      if (random() < 0.15) extra.codeSyntax = { WEB: pick(WEB) }
      if (type === 'FLOAT' && random() < 0.2) extra.unit = pick(UNITS)
      const fontish = (extra.scopes as string[] | undefined)?.includes('FONT_FAMILY')
      const name = random() < 0.2 ? pick(LEAVES) : `${pick(GROUPS)}/${pick(LEAVES)}`
      const values: Record<string, unknown> = {}
      for (const [modeId] of modes) {
        if (random() < 0.15) continue
        if (all.length > 0 && random() < 0.2) {
          values[modeId] = { aliasId: pick(all).id }
          continue
        }
        if (type === 'COLOR') values[modeId] = { r: int(256) / 255, g: int(256) / 255, b: int(256) / 255, a: pick([1, 1, 0.5, 0]) }
        else if (type === 'FLOAT') values[modeId] = pick(NUMBERS)
        else if (type === 'STRING') values[modeId] = fontish || /^fonts?\//i.test(name) ? pick(FONT_STRINGS) : pick(STRINGS)
        else values[modeId] = random() < 0.5
      }
      ops.push(variable(id, cid, name, type, values, extra))
      all.push({ id, collection: cid, modes: modes.map(([m]) => m) })
    }
  }
  for (let r = 0; r < 3; r++) {
    const args: Op = {}
    if (random() < 0.5) args.format = pick(['css', 'tailwind'])
    if (random() < 0.2) args.type = pick(['COLOR', 'float', 'STRING', 'BOOLEAN'])
    if (random() < 0.2) args.collection = pick(COLLECTION_NAMES).slice(0, 3)
    ops.push(tokens(args))
  }
  GEN.push(ops)
}

const lines = [...HAND, ...GEN].map((ops) =>
  JSON.stringify({ fn: 'runTokenStylesheetScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
console.log(`${HAND.length} hand, ${GEN.length} generated`)
