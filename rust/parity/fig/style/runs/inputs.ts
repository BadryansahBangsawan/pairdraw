/**
 * Writes the recording inputs of `fig-style-runs-rs` (the `style-runs.ts` driver) as JSON lines on
 * stdout:
 *
 *     bun rust/parity/fig/style/runs/inputs.ts > rust/fig-style-runs-rs/inputs.jsonl
 *
 * `importStyleRunsWith` runs on: the cases of `packages/fig/tests/node-change/style/runs.test.ts`,
 * hand-written texts that reach every branch and failure (links, styles, bindings, fonts, decorations,
 * fills with variable colors, malformed tables), the text layers of the `.fig` fixture copies, and a
 * fixed-seed generator of texts. `textRunVariableBindingsOf` runs on hand-written and generated
 * overrides. The output is the same on every run.
 */
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { unzipSync } from 'fflate'

import { decodeFigKiwiCanvas } from '../../../../../packages/kiwi/src/fig/parse.ts'

type Obj = Record<string, unknown>

const here = import.meta.dirname
const rows: string[] = []
const runs = (nc: unknown, colors?: unknown) =>
  rows.push(JSON.stringify({ fn: 'importStyleRunsWith', args: colors === undefined ? [nc] : [nc, colors] }))
const bindings = (override: unknown) =>
  rows.push(JSON.stringify({ fn: 'textRunVariableBindingsOf', args: [override] }))

// ---- fixed-seed random numbers (mulberry32) ---------------------------------------------------
let seed = 0x5740_1e55
const random = () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const int = (n: number) => Math.floor(random() * n)
const chance = (p: number) => random() < p
const pick = <T>(items: readonly T[]): T => items[int(items.length)]

// ---- building blocks ----------------------------------------------------------------------------
const guid = (sessionID: number, localID: number) => ({ sessionID, localID })
const UNSET = guid(0xffffffff, 0xffffffff)
const alias = (g: unknown) => ({ dataType: 'ALIAS', resolvedDataType: 'FLOAT', value: { alias: { guid: g } } })
const entry = (variableField: string, variableData: unknown) => ({ variableField, variableData })
const multiply = (...args: unknown[]) => ({
  dataType: 'EXPRESSION',
  value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: args } }
})
const aliasValue = (g: unknown) => ({ value: { alias: { guid: g } } })
const solid = (r: number, g: number, b: number, extra: Obj = {}) => ({
  type: 'SOLID',
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true,
  blendMode: 'NORMAL',
  ...extra
})
const colorVar = (g: unknown) => ({ value: { alias: { guid: g } } })
const COLORS = { '7:1': { r: 1, g: 0.5, b: 0, a: 0.8 }, '7:2': { r: 0, g: 0, b: 1, a: 1 }, 'lib@1:0': { r: 0.2, g: 0.4, b: 0.6, a: 1 } }
const SIZE_ALIAS = entry('FONT_SIZE', alias(guid(7, 1)))

function text(overrides: Obj[], ids: unknown, fields: Obj = {}, characters: unknown = 'Hello world'): Obj {
  return {
    type: 'TEXT',
    fontSize: 12,
    textData: { characters, characterStyleIDs: ids, styleOverrideTable: overrides },
    ...fields
  }
}

// ---- hand-written texts ---------------------------------------------------------------------------
function handTexts(): Array<[Obj | unknown, unknown?]> {
  const out: Array<[unknown, unknown?]> = []
  const add = (nc: unknown, colors?: unknown) => out.push([nc, colors])
  // The test file's cases.
  add(
    text(
      [
        {
          styleID: 1,
          textCase: 'UPPER',
          hyperlink: { url: 'https://example.com' },
          styleIdForText: { guid: guid(1, 20) },
          parameterConsumptionMap: { entries: [SIZE_ALIAS] }
        },
        { styleID: 2, hyperlink: { guid: guid(3, 4) }, styleIdForFill: { guid: UNSET }, textCase: 'SMALL_CAPS' }
      ],
      [1, 1, 1, 1, 1, 0, 2, 2],
      { styleIdForFill: { guid: guid(1, 30) } }
    )
  )
  add(text([{ styleID: 1, fontSize: 20 }], [1, 1], { hyperlink: { url: 'https://a.b' } }))
  // Nothing to import.
  add({})
  add({ textData: null })
  add({ textData: { characters: '' } })
  add({ textData: { characters: 'abc', characterStyleIDs: [], styleOverrideTable: [] } })
  add(text([], [0, 0, 0]))
  add(text([{ styleID: 0, fontSize: 9 }], [0, 0, 0]))
  add(text([{ styleID: 1 }], [1, 1, 1]))
  add(text([{ styleID: 1, fontSize: 9 }], []))
  add(text([{ styleID: 1, fontSize: 9 }], [2, 2]))
  add(text([{ styleID: 1, fontSize: 9 }, { styleID: 1, fontSize: 10 }], [1, 1]))
  add(text([{ styleID: 1, fontSize: 9 }, { styleID: 2, fontSize: 9 }], [1, 2, 2, 1, 0, 0, 2, 1, 1, 1]))
  add(text([{ fontSize: 9 }], [1, 1]))
  add(text([{ styleID: 3, fontSize: 9 }], [3, 3, 3, 0, 3], {}, 'ab'))
  // A link the text keeps for itself.
  add(text([], [0, 0], { hyperlink: { url: 'https://t.t' } }))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1, 0, 0], { hyperlink: { url: 'https://t.t' } }, 'abcd'))
  add(text([{ styleID: 1, hyperlink: { url: 'https://own.own' } }], [1, 0, 1], { hyperlink: { url: 'https://t.t' } }, 'abc'))
  add(text([{ styleID: 1, fontSize: 5 }], [1], { hyperlink: { guid: guid(9, 9) } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: { guid: UNSET } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: { url: '' } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: { url: 'u', guid: guid(1, 1) } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: 'x' }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: {} }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1, 1, 1, 1, 1], { hyperlink: { url: 'https://t.t' } }, 'ab'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: { url: 'https://t.t' } }, '😀😀'))
  add(text([{ styleID: 1, fontSize: 5 }], [1, 1], { hyperlink: { url: { $utf16: [0xd83d] } } }, 'ab'))
  // Links on ranges.
  for (const hyperlink of [{ url: 'https://x' }, { guid: guid(2, 3) }, { guid: UNSET }, { url: '' }, {}, null, 'x', 5, [], { url: 5 }, { guid: 'g' }, { guid: 5 }, { guid: guid(1, 2), url: '' }])
    add(text([{ styleID: 1, hyperlink }], [1, 1]))
  // Case.
  for (const textCase of ['ORIGINAL', 'UPPER', 'LOWER', 'TITLE', 'SMALL_CAPS', 'SMALL_CAPS_FORCED', '', 3, null, 'upper'])
    add(text([{ styleID: 1, textCase }], [1, 1]))
  // Style references against the text's own.
  const ref = (s: number, l: number) => ({ guid: guid(s, l) })
  for (const [own, text0] of [
    [ref(1, 2), ref(1, 2)],
    [ref(1, 2), ref(3, 4)],
    [{ guid: UNSET }, ref(3, 4)],
    [{ guid: UNSET }, undefined],
    [{ guid: UNSET }, { guid: UNSET }],
    [ref(1, 2), undefined],
    [null, ref(3, 4)],
    [{}, ref(3, 4)],
    [{ guid: null }, ref(3, 4)],
    [{ guid: 5 }, undefined],
    [{ guid: [] }, undefined],
    ['g', 'g'],
    [5, undefined],
    [{ guid: { sessionID: 1 } }, undefined],
    [{ guid: { sessionID: 1, localID: 2.5 } }, { guid: { sessionID: 1, localID: 2 } }]
  ] as Array<[unknown, unknown]>) {
    for (const field of ['styleIdForText', 'styleIdForFill']) {
      const nc = text([{ styleID: 1, [field]: own }], [1, 1], text0 === undefined ? {} : { [field]: text0 })
      add(nc)
    }
  }
  // Fonts: a face saved in the text's derived data, and one read from the style name.
  const meta = (family: string, style: string, fontWeight?: number, fontStyle?: string) => ({
    key: { family, style },
    ...(fontWeight === undefined ? {} : { fontWeight }),
    ...(fontStyle === undefined ? {} : { fontStyle })
  })
  const derived = { derivedTextData: { fontMetaData: [meta('Inter', 'Bold', 700, 'NORMAL'), meta('Inter', 'Light Italic', 300, 'ITALIC'), meta('Odd', 'Plain')] } }
  for (const fontName of [
    { family: 'Inter', style: 'Bold' },
    { family: 'Inter', style: 'Light Italic' },
    { family: 'Odd', style: 'Plain' },
    { family: 'Inter', style: 'Semi Bold Italic' },
    { family: 'Inter', style: 'Regular' },
    { family: 'Inter', style: 'Heavy Oblique' },
    { family: 'Inter', style: 'Extra Condensed 800' },
    { family: 'Inter', style: '' },
    { family: 'Inter' },
    { style: 'Bold' },
    {},
    { family: 'Inter', style: 5 },
    { family: 5, style: 'Bold' }
  ]) {
    add(text([{ styleID: 1, fontName }], [1, 1], derived))
    add(text([{ styleID: 1, fontName }], [1, 1]))
  }
  add(text([{ styleID: 1, fontName: { family: 'Inter', style: 'Bold' } }], [1, 1], { derivedTextData: { fontMetaData: 5 } }))
  add(text([{ styleID: 1, fontName: { family: 'Inter', style: 'Bold' } }], [1, 1], { derivedTextData: { fontMetaData: [null] } }))
  add(text([{ styleID: 1, fontName: { family: 'Inter', style: 'Bold' } }], [1, 1], { derivedTextData: null }))
  add(text([{ styleID: 1, fontName: 'Inter' }], [1, 1]))
  add(text([{ styleID: 1, fontName: null, fontSize: 4 }], [1, 1]))
  // Sizes, variations, features.
  for (const fontSize of [0, 8, 12.5, -3, null, 'big', 1e21])
    add(text([{ styleID: 1, fontSize }], [1, 1]))
  add(text([{ styleID: 1, fontVariations: [{ axisTag: 2003265652, value: 700 }, { axisName: 'Optical size', value: 14 }, { axisName: '', value: 3 }, { value: 'x', axisTag: 1 }, { axisTag: 1 }] }], [1, 1]))
  add(text([{ styleID: 1, fontVariations: [] }], [1, 1]))
  add(text([{ styleID: 1, fontVariations: 5 }], [1, 1]))
  add(text([{ styleID: 1, fontVariations: null }], [1, 1]))
  add(text([{ styleID: 1, fontVariations: [null] }], [1, 1]))
  for (const detach of [true, false, 0, 1, null, ''])
    add(text([{ styleID: 1, detachOpticalSizeFromFontSize: detach }], [1, 1]))
  add(text([{ styleID: 1, fontVariantCommonLigatures: false, fontVariantCaps: 'ALL_SMALL', fontVariantNumericSpacing: 'TABULAR', toggledOnOTFeatures: ['ss01', 'SMCP', 'zzzz'], toggledOffOTFeatures: ['liga'] }], [1, 1]))
  add(text([{ styleID: 1, fontVariantCaps: 'NORMAL', fontVariantOrdinal: true, fontVariantSlashedZero: false }], [1, 1]))
  add(text([{ styleID: 1, toggledOnOTFeatures: 5 }], [1, 1]))
  add(text([{ styleID: 1, toggledOnOTFeatures: [5] }], [1, 1]))
  add(text([{ styleID: 1, toggledOffOTFeatures: ['a', null] }], [1, 1]))
  add(text([{ styleID: 1, fontVariantCaps: 'constructor' }], [1, 1]))
  // Letter spacing and line height.
  for (const letterSpacing of [{ value: 2, units: 'PIXELS' }, { value: 5, units: 'PERCENT' }, { value: 0, units: 'RAW' }, { value: 1 }, {}, null, 0, { value: null, units: 'PIXELS' }])
    add(text([{ styleID: 1, letterSpacing }], [1, 1]))
  for (const lineHeight of [
    { value: 20, units: 'PIXELS' },
    { value: 120, units: 'PERCENT' },
    { value: 100, units: 'PERCENT' },
    { value: 1.5, units: 'RAW' },
    { value: '2', units: 'RAW' },
    { value: 'x', units: 'RAW' },
    { value: 1, units: 'EM' },
    {},
    null,
    0,
    { value: 100 },
    { units: 'PERCENT' }
  ])
    add(text([{ styleID: 1, lineHeight }], [1, 1]))
  // Decorations.
  for (const textDecoration of ['UNDERLINE', 'STRIKETHROUGH', 'NONE', 'x', '', null, 3])
    add(text([{ styleID: 1, textDecoration }], [1, 1]))
  add(text([{ styleID: 1, textDecorationStyle: 'WAVY', textDecorationThickness: { value: 2 }, textDecorationSkipInk: false, textUnderlineOffset: { value: -1, units: 'PIXELS' } }], [1, 1]))
  add(text([{ styleID: 1, textDecorationThickness: {}, textUnderlineOffset: { value: null }, textDecorationSkipInk: null }], [1, 1]))
  add(text([{ styleID: 1, textDecorationThickness: 5, textUnderlineOffset: 'x', textDecorationStyle: '' }], [1, 1]))
  add(text([{ styleID: 1, textDecorationThickness: { units: 'AUTO' } }], [1, 1]))
  add(text([{ styleID: 1, textDecorationFillPaints: [solid(1, 0, 0)] }], [1, 1]))
  add(text([{ styleID: 1, textDecorationFillPaints: [] }], [1, 1]))
  add(text([{ styleID: 1, textDecorationFillPaints: [solid(1, 0, 0, { colorVar: colorVar(guid(7, 1)) })] }], [1, 1], {}, 'Hello'), COLORS)
  // Fills.
  add(text([{ styleID: 1, fillPaints: [solid(0.1, 0.2, 0.3)] }], [1, 1]))
  add(text([{ styleID: 1, fillPaints: [solid(0.1, 0.2, 0.3), solid(1, 1, 1, { opacity: 0.5, visible: false })] }], [1, 1]))
  add(text([{ styleID: 1, fillPaints: [] }], [1, 1]))
  add(text([{ styleID: 1, fillPaints: [solid(0, 0, 0, { colorVar: colorVar(guid(7, 1)) })] }], [1, 1]), COLORS)
  add(text([{ styleID: 1, fillPaints: [solid(0, 0, 0, { colorVar: colorVar(guid(7, 9)) })] }], [1, 1]), COLORS)
  add(text([{ styleID: 1, fillPaints: [solid(0, 0, 0, { colorVar: { value: { alias: { assetRef: { key: 'lib', version: '1:0' } } } } })] }], [1, 1]), COLORS)
  add(text([{ styleID: 1, fillPaints: [{ type: 'GRADIENT_LINEAR', stops: [{ position: 0, color: { r: 1, g: 0, b: 0, a: 1 } }, { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }], opacity: 1, visible: true }] }], [1, 1]))
  add(text([{ styleID: 1, fillPaints: 5 }], [1, 1]))
  add(text([{ styleID: 1, fillPaints: [null] }], [1, 1]))
  // Bindings.
  const bound = (...entries: unknown[]) => text([{ styleID: 1, parameterConsumptionMap: { entries } }], [1, 1])
  add(bound(SIZE_ALIAS))
  add(bound(entry('FONT_FAMILY', alias(guid(1, 1))), entry('FONT_STYLE', alias(guid(1, 2))), entry('LINE_HEIGHT', alias(guid(1, 3))), entry('PARAGRAPH_SPACING', alias(guid(1, 4))), entry('PARAGRAPH_INDENT', alias(guid(1, 5))), entry('LETTER_SPACING', alias(guid(1, 6)))))
  add(bound(entry('FONT_SIZE', multiply({ value: { floatValue: 2 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('LINE_HEIGHT', multiply({ value: { floatValue: 1.5 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('LETTER_SPACING', multiply(aliasValue(guid(1, 1)), { value: { floatValue: 3 } }))))
  add(bound(entry('FONT_FAMILY', multiply({ value: { floatValue: 2 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('PARAGRAPH_SPACING', multiply({ value: { floatValue: 2 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('FONT_SIZE', multiply({ value: { floatValue: 2 } }, { value: { floatValue: 3 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('FONT_SIZE', multiply(multiply({ value: { floatValue: 2 } }, aliasValue(guid(1, 1))), { value: { floatValue: 5 } }))))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'STRINGIFY', expressionArguments: [aliasValue(guid(2, 2))] } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'IS_TRUTHY', expressionArguments: [aliasValue(guid(2, 2)), aliasValue(guid(2, 3))] } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'IS_TRUTHY', expressionArguments: [] } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'ADD', expressionArguments: [aliasValue(guid(2, 2))] } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [] } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'MULTIPLY' } } })))
  add(bound(entry('FONT_SIZE', { dataType: 'EXPRESSION' })))
  add(bound(entry('FONT_SIZE', multiply(aliasValue(guid(1, 1)), aliasValue(guid(1, 2))))))
  add(bound(entry('FONT_SIZE', multiply({ value: { floatValue: 2 } }, { value: { floatValue: 1e308 } }, { value: { floatValue: 1e308 } }, aliasValue(guid(1, 1))))))
  add(bound(entry('FONT_SIZE', { value: { floatValue: 3 } })))
  add(bound(entry('FONT_SIZE', { value: { floatValue: Infinity } })))
  add(bound(entry('FONT_SIZE', {})))
  add(bound(entry('FONT_SIZE', undefined)))
  add(bound(entry('FONT_SIZE', { value: { alias: { guid: null } } })))
  add(bound(entry('FONT_SIZE', { value: { alias: { assetRef: { key: 'k' } } } })))
  add(bound(entry('FONT_SIZE', { value: { alias: 5 } })))
  add(bound(entry('WIDTH', alias(guid(1, 1)))))
  add(bound({ variableField: '' }, { variableField: null }, { variableField: 5 }, {}))
  add(bound(null))
  add(bound(5))
  add(text([{ styleID: 1, variableConsumptionMap: { entries: [SIZE_ALIAS] }, parameterConsumptionMap: { entries: [entry('FONT_SIZE', alias(guid(8, 8))), entry('FONT_FAMILY', alias(guid(8, 9)))] } }], [1, 1]))
  add(text([{ styleID: 1, variableConsumptionMap: { entries: [entry('FONT_SIZE', undefined), { variableData: alias(guid(1, 1)) }] } }], [1, 1]))
  add(text([{ styleID: 1, variableConsumptionMap: [] }], [1, 1]))
  add(text([{ styleID: 1, variableConsumptionMap: { entries: 5 } }], [1, 1]))
  add(text([{ styleID: 1, parameterConsumptionMap: { entries: 'ab' } }], [1, 1]))
  add(text([{ styleID: 1, parameterConsumptionMap: 5 }], [1, 1]))
  add(text([{ styleID: 1, parameterConsumptionMap: null }], [1, 1]))
  // Tables and IDs of every shape.
  add(text([{ styleID: 1, fontSize: 9 }], [1, 1], { textData: undefined }))
  add({ textData: { characters: 'ab', characterStyleIDs: [1, 1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] } })
  add({ textData: { characterStyleIDs: [1, 1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] } })
  add({ textData: { characters: null, characterStyleIDs: [1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] } })
  add({ textData: { characters: 5, characterStyleIDs: [1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] } })
  add({ textData: { characters: ['a', 'b'], characterStyleIDs: [1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] }, hyperlink: { url: 'u' } })
  add({ textData: { characters: { length: 3 }, characterStyleIDs: [1], styleOverrideTable: [{ styleID: 1, fontSize: 9 }] }, hyperlink: { url: 'u' } })
  add(text([null], [1, 1]))
  add(text([undefined], [1, 1]))
  add(text([5], [1, 1]))
  add(text(['ab'], [1, 1]))
  add(text([[]], [1, 1]))
  add(text('ab' as unknown as Obj[], [1, 1]))
  add(text(5 as unknown as Obj[], [1, 1]))
  add(text({} as unknown as Obj[], [1, 1]))
  add(text(null as unknown as Obj[], [1, 1]))
  add(text([{ styleID: 1, fontSize: 9 }], null))
  add(text([{ styleID: 1, fontSize: 9 }], 'ab'))
  add(text([{ styleID: 1, fontSize: 9 }], 5))
  add(text([{ styleID: '1', fontSize: 9 }], [1, '1', '1', 1]))
  add(text([{ styleID: null, fontSize: 9 }], [null, null, 1]))
  add(text([{ styleID: 1.5, fontSize: 9 }], [1.5, 1.5, 1]))
  add(text([{ styleID: 1, fontSize: 9 }], [1, null, 1, undefined, 1]))
  add(text([{ styleID: 1, fontSize: 9 }], [1, 1], { hyperlink: { url: 'u' } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 9 }], [1, null, 1], { hyperlink: { url: 'u' } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 9 }], 'ab' as unknown as number[], { hyperlink: { url: 'u' } }, 'abcd'))
  add(text([{ styleID: 1, fontSize: 9 }], [1, 1], { hyperlink: { url: 'u' } }, ''))
  add(text([{ styleID: 1, fontSize: 9 }], [], { hyperlink: { url: 'u' } }, 'abc'))
  add(text([{ styleID: 1, fontSize: 9 }], undefined, { hyperlink: { url: 'u' } }, 'abc'))
  add(null)
  add(5)
  add('text')
  add([])
  return out
}

// ---- real text layers ------------------------------------------------------------------------------
function fixtureTexts(): unknown[] {
  const fixtures = join(here, '..', 'fixtures')
  const out: unknown[] = []
  for (const name of readdirSync(fixtures).filter((f) => f.endsWith('.fig')).sort()) {
    let data = new Uint8Array(readFileSync(join(fixtures, name)))
    if (data[0] === 0x50) data = unzipSync(data)['canvas.fig']
    for (const change of decodeFigKiwiCanvas(data).nodeChanges) {
      if (!change.textData) continue
      if (JSON.stringify(change).length > 200_000) continue
      out.push(change)
      if (out.length >= 60) return out
    }
  }
  return out
}

// ---- generated texts -----------------------------------------------------------------------------
const STYLES = ['Regular', 'Bold', 'Italic', 'Bold Italic', 'SemiBold', 'Light Italic', 'Black', 'Condensed Medium', 'Thin 150', 'Extra Bold Oblique', '', 'Heavy', 'Book']
const FAMILIES = ['Inter', 'Roboto', 'Playfair Display', 'Noto Sans JP', '', 'Mono']
const LINKS = (): unknown => pick([{ url: 'https://x.test/a' }, { url: 'https://y.test' }, { guid: guid(int(9), int(9)) }, { guid: UNSET }, { url: '' }, {}, null])
const guidIn = () => pick([guid(7, 1), guid(7, 2), guid(1, 1), guid(2, 2), guid(30, 4)])

function genEntry(): unknown {
  const field = pick(['FONT_SIZE', 'FONT_FAMILY', 'FONT_STYLE', 'LETTER_SPACING', 'LINE_HEIGHT', 'PARAGRAPH_SPACING', 'PARAGRAPH_INDENT', 'WIDTH', 'OPACITY'])
  const kind = int(8)
  if (kind < 3) return entry(field, alias(guidIn()))
  if (kind < 5) return entry(field, multiply({ value: { floatValue: pick([0.5, 1, 2, 3.5, 10]) } }, aliasValue(guidIn())))
  if (kind === 5) return entry(field, { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: pick(['STRINGIFY', 'IS_TRUTHY']), expressionArguments: [aliasValue(guidIn())] } } })
  if (kind === 6) return entry(field, { value: { floatValue: pick([1, 2, Infinity]) } })
  return entry(field, undefined)
}

function genOverride(id: number): Obj {
  const o: Obj = { styleID: id }
  if (chance(0.5)) o.fontName = { family: pick(FAMILIES), style: pick(STYLES) }
  if (chance(0.5)) o.fontSize = pick([8, 10, 12, 14.5, 16, 24, 48])
  if (chance(0.15)) o.fontVariations = [{ axisTag: pick([2003265652, 1869640563, 5]), value: pick([100, 400, 700]) }, { axisName: pick(['Weight', 'Width', '']), value: 5 }]
  if (chance(0.1)) o.detachOpticalSizeFromFontSize = chance(0.5)
  if (chance(0.15)) {
    o.fontVariantCaps = pick(['NORMAL', 'SMALL', 'ALL_SMALL', 'TITLING'])
    o.fontVariantNumericFigure = pick(['LINING', 'OLDSTYLE'])
    o.toggledOnOTFeatures = [pick(['liga', 'ss01', 'cv05', 'zzzz'])]
    o.toggledOffOTFeatures = [pick(['calt', 'smcp'])]
  }
  if (chance(0.3)) o.letterSpacing = { value: pick([-1, 0, 1.5, 5]), units: pick(['PIXELS', 'PERCENT', 'RAW']) }
  if (chance(0.3)) o.lineHeight = { value: pick([12, 100, 120, 1.25]), units: pick(['PIXELS', 'PERCENT', 'RAW']) }
  if (chance(0.25)) o.textDecoration = pick(['UNDERLINE', 'STRIKETHROUGH', 'NONE'])
  if (chance(0.1)) {
    o.textDecorationStyle = pick(['SOLID', 'WAVY', 'DOTTED'])
    o.textDecorationThickness = pick([{ value: 2 }, {}, { value: null }])
    o.textUnderlineOffset = pick([{ value: -2 }, { value: 1 }])
    o.textDecorationSkipInk = chance(0.5)
  }
  if (chance(0.15)) o.textDecorationFillPaints = [solid(random(), random(), random(), chance(0.3) ? { colorVar: colorVar(guidIn()) } : {})]
  if (chance(0.35)) o.fillPaints = [solid(random(), random(), random(), chance(0.3) ? { colorVar: colorVar(guidIn()) } : {})]
  if (chance(0.2)) o.textCase = pick(['UPPER', 'LOWER', 'TITLE', 'ORIGINAL', 'SMALL_CAPS'])
  if (chance(0.2)) o.hyperlink = LINKS()
  if (chance(0.15)) o.styleIdForText = { guid: pick([guid(1, 20), guid(1, 21), UNSET]) }
  if (chance(0.15)) o.styleIdForFill = { guid: pick([guid(1, 30), guid(1, 31), UNSET]) }
  if (chance(0.3)) {
    const entries = Array.from({ length: 1 + int(3) }, genEntry)
    if (chance(0.5)) o.parameterConsumptionMap = { entries }
    else o.variableConsumptionMap = { entries }
    if (chance(0.2)) o.parameterConsumptionMap = { entries: [genEntry()] }
  }
  return o
}

function genText(): Obj {
  const length = int(30)
  const tableSize = int(4)
  const table = Array.from({ length: tableSize }, (_, i) => genOverride(1 + i + (chance(0.1) ? 5 : 0)))
  if (chance(0.15)) table.push(genOverride(0))
  const ids = Array.from({ length: chance(0.1) ? Math.max(0, length - 2) : length }, () => pick([0, 0, 1, 2, 3, 4, 1, 2]))
  const nc = text(table, ids, {}, 'x'.repeat(length))
  if (chance(0.25)) nc.hyperlink = LINKS()
  if (chance(0.3)) nc.styleIdForText = { guid: pick([guid(1, 20), guid(3, 4)]) }
  if (chance(0.3)) nc.styleIdForFill = { guid: pick([guid(1, 30), guid(3, 4)]) }
  if (chance(0.3)) {
    nc.derivedTextData = {
      fontMetaData: [{ key: { family: pick(FAMILIES), style: pick(STYLES) }, fontWeight: pick([300, 400, 700]), fontStyle: pick(['NORMAL', 'ITALIC']) }]
    }
  }
  return nc
}

// ---- output ----------------------------------------------------------------------------------------
for (const [nc, colors] of handTexts()) runs(nc, colors)
for (const nc of fixtureTexts()) runs(nc, COLORS)
for (let i = 0; i < 500; i++) runs(genText(), chance(0.7) ? COLORS : undefined)

const overrides: unknown[] = [
  {},
  null,
  5,
  'x',
  { parameterConsumptionMap: { entries: [SIZE_ALIAS] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', multiply({ value: { floatValue: 2 } }, aliasValue(guid(7, 1))))] } },
  { variableConsumptionMap: { entries: [SIZE_ALIAS, entry('FONT_SIZE', alias(guid(7, 2)))] } },
  { variableConsumptionMap: { entries: [entry('LINE_HEIGHT', multiply({ value: { floatValue: 4 } }, aliasValue(guid(7, 1)))), entry('FONT_FAMILY', alias(guid(7, 3)))] }, parameterConsumptionMap: { entries: [entry('LINE_HEIGHT', alias(guid(7, 9)))] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', { dataType: 'EXPRESSION', value: { expressionValue: { expressionFunction: 'ADD', expressionArguments: [] } } })] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', { dataType: 'EXPRESSION' })] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', undefined), entry('PARAGRAPH_SPACING', { value: { floatValue: 2 } })] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', alias(guid(7, 1))), null] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', alias('x'))] } },
  { parameterConsumptionMap: { entries: [entry('FONT_SIZE', alias({ sessionID: 'a', localID: null }))] } },
  { variableConsumptionMap: [] },
  { variableConsumptionMap: { entries: 5 } },
  { parameterConsumptionMap: [] },
  { parameterConsumptionMap: 'x' },
  { variableConsumptionMap: null, parameterConsumptionMap: null }
]
for (const override of overrides) bindings(override)
for (let i = 0; i < 150; i++) bindings(genOverride(1))

process.stdout.write(rows.map((row) => `${row}\n`).join(''))
