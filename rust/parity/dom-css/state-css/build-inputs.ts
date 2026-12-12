/**
 * Writes `state-css/inputs.jsonl` for `runStateStylesCssScript`: graphs whose last op is
 * `stateStylesToCSS`, covering a frame, a component family, paint, class attrs, text and the
 * refusal paths.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runStateStylesCssScript', args: [JSON.stringify(ops)] }))

const PAGE = '0:2'
const RED = { r: 1, g: 0, b: 0, a: 1 }
const frame = (id: number, overrides: Record<string, unknown> = {}, parent = PAGE, type = 'FRAME') => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const css = (id: string) => ({ op: 'stateStylesToCSS', id })

script([
  frame(3, {
    name: 'Card',
    width: 200,
    height: 100,
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }],
    strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: RED, weight: 2, align: 'INSIDE' }]
  }),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3'),
  css('0:3')
])
script([
  frame(3, { name: 'Badge Card', width: 120, height: 40 }, PAGE, 'COMPONENT'),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3'),
  frame(5, { name: 'Label', width: 80, height: 20 }, '0:3'),
  frame(6, { name: '9 lives', width: 10, height: 10 }, '0:3'),
  css('0:3')
])
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  frame(5, { name: 'Hover', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  css('0:3')
])
script([frame(3, { name: 'Text Holder', width: 100, height: 40 }), frame(4, { name: 'Words', width: 60, height: 20 }, '0:3', 'TEXT'), css('0:3')])
script([css('nope')])
script([frame(3, { name: 'X' })])
rows.push(JSON.stringify({ fn: 'runStateStylesCssScript', args: ['{}'] }))

writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), rows.join('\n') + '\n')
console.log(JSON.stringify({ lines: rows.length }))
