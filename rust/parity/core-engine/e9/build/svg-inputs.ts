/**
 * Scripts for the SVG reader of the E9 driver (`../../e9.ts`, op `svgImport`: `createSVGNodes`):
 * the repo's own SVG files, hand-built documents that reach each branch of the import (sizes and
 * view boxes, `preserveAspectRatio`, groups, clips, gradients, strokes, text, `use`, options and
 * the markup that does not parse), and seeded random documents (mulberry32, seed `SEED`).
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261217
const ROOT = join(import.meta.dirname, '../../../../..')

type Op = Record<string, unknown>
const script = (...ops: Op[]): string => JSON.stringify([{ op: 'editorCreate' }, ...ops])
export const svgLines: string[] = []
const add = (...ops: Op[]) => svgLines.push(script(...ops))
const imp = (source: string, extra: Op = {}) => add({ op: 'svgImport', source, ...extra })

function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a |= 0
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rand() * items.length)]
const int = (max: number) => Math.floor(rand() * max)

const NS = 'xmlns="http://www.w3.org/2000/svg"'
const svg = (body: string, attrs = 'width="24" height="24" viewBox="0 0 24 24"') =>
  `<svg ${NS} ${attrs}>${body}</svg>`

// --- the repo's own files ------------------------------------------------------------------------
const FILES = [
  'public/brand/mark-micro.svg',
  'public/brand/mark-mono.svg',
  'public/brand/mark.svg',
  'public/brand/app-icon.svg',
  'public/brand/favicon.svg',
  'public/brand/mark-dark.svg',
  'assets/ai-logos/omp-color.svg',
  'extensions/vscode/media/pairdraw.svg',
  'tests/fixtures/vectorize/euro_shield.recraft.svg',
  'packages/vue/src/shared/assets/cursors/hand.svg',
  'packages/vue/src/shared/assets/cursors/rotate.svg',
  'packages/vue/src/shared/assets/cursors/move.svg',
  'packages/vue/src/shared/assets/cursors/pen.svg',
  'packages/vue/src/shared/assets/cursors/resize.svg',
  'packages/vue/src/shared/assets/cursors/pencil.svg',
  'packages/vue/src/shared/assets/cursors/comment.svg',
  'packages/vue/src/shared/assets/cursors/cut.svg',
  'packages/vue/src/shared/assets/cursors/eyedropper.svg'
]
for (const file of FILES) {
  const source = readFileSync(join(ROOT, file), 'utf8')
  imp(source)
  imp(source, { name: 'Imported', x: 40, y: 30 })
  imp(source, { profile: 'display-p3', defaultColor: '#336699' })
}

// --- sizes, view boxes, preserveAspectRatio ---------------------------------------------------------
const PATH = '<path d="M2 2h20v20H2z" fill="#f00"/>'
for (const attrs of [
  'width="24" height="24" viewBox="0 0 24 24"',
  'width="48" height="24" viewBox="0 0 24 24"',
  'width="24" height="48" viewBox="0 0 24 24"',
  'viewBox="0 0 24 24"',
  'viewBox="-4 -4 32 32"',
  'viewBox="0 0 24"',
  'viewBox="0 0 0 24"',
  'viewBox="0,0,24,24"',
  'viewBox=",0 0 24 24"',
  'viewBox="0 0 24 24," width="10"',
  'width="30"',
  'width="30" height="0"',
  'width="30px" height="12pt"',
  'width="1e1" height="1e1"',
  'height="20"',
  '',
  'width="24" height="24"',
  'width="48" height="24" viewBox="0 0 24 24" preserveAspectRatio="none"',
  'width="48" height="24" viewBox="0 0 24 24" preserveAspectRatio="xMinYMin meet"',
  'width="48" height="24" viewBox="0 0 24 24" preserveAspectRatio="xMaxYMax"',
  'width="48" height="24" viewBox="0 0 24 24" preserveAspectRatio="xMidYMax slice"',
  'width="24" height="48" viewBox="0 0 24 24" preserveAspectRatio="xMinYMid"',
  'width="24" height="48" viewBox="0 0 24 24" preserveAspectRatio="  xMaxYMin   slice "',
  'width="24" height="48" viewBox="0 0 24 24" preserveAspectRatio="defer xMaxYMin"',
  'width="24" height="48" viewBox="0 0 24 24" preserveAspectRatio="bogus"',
  'width="24" height="48" viewBox="0 0 24 24" id="the-root"',
  'width="24" height="48" viewBox="0 0 24 24" id=""'
])
  imp(svg(PATH, attrs))

// --- documents that are not SVG, or draw nothing ---------------------------------------------------
for (const source of [
  '',
  '   ',
  '<svg',
  '<html></html>',
  '<svg/>',
  `<svg ${NS}/>`,
  `<svg ${NS} width="10" height="10"/>`,
  `<svg ${NS} width="10" height="10"><g/></svg>`,
  `<svg ${NS} width="10" height="10"><path d="" fill="red"/></svg>`,
  `<svg ${NS} width="10" height="10"><path d="M" fill="red"/></svg>`,
  `<svg ${NS} width="10" height="10"><path d="bogus"/></svg>`,
  `<svg ${NS} width="10" height="10"><defs><path id="p" d="M0 0h5v5z"/></defs></svg>`,
  `﻿<svg ${NS} width="10" height="10"><path d="M0 0h5v5z"/></svg>`,
  `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE svg>\n<svg ${NS} width="10" height="10"><path d="M0 0h5v5z"/></svg>`,
  `<!-- c --><svg ${NS} width="10" height="10"><path d="M0 0h5v5z"/></svg>`,
  `<svg ${NS} width="10" height="10"><path d="M0 0h5v5z"></svg>`,
  `<svg ${NS} width="10" height="10"><path d="M0 0h5v5z" d="M1 1"/></svg>`,
  `<svg ${NS} width="10" height="10"><![CDATA[x]]><path d="M0 0h5v5z"/></svg>`,
  `<svg:svg xmlns:svg="http://www.w3.org/2000/svg" width="10" height="10"><svg:path d="M0 0h5v5z"/></svg:svg>`
]) {
  imp(source)
  imp(source, { keepEmpty: true })
}

// --- groups, ids, visibility ------------------------------------------------------------------------
const bodies: string[] = [
  '<g id="outer"><g id="inner" opacity="0.4"><path d="M0 0h8v8z" fill="#00f"/></g><path id="sib" d="M10 10h8v8z"/></g>',
  '<g opacity="0.5" display="none"><path d="M0 0h8v8z"/></g><path d="M10 10h8v8z" visibility="hidden"/>',
  '<g visibility="hidden"><path d="M0 0h8v8z" visibility="visible"/></g>',
  '<g id="a"><path d="M0 0h8v8z"/></g><g id="a"><path d="M10 0h8v8z"/></g>',
  '<g><g><g><path d="M0 0h8v8z"/></g></g></g>',
  '<path d="M0 0h8v8z" id="p1" opacity="0.3"/><path d="M10 0h8v8z" id="p2" style="opacity:0.7;fill:#0f0"/>',
  '<path d="M0 0h8v8z" style="fill:none;stroke:#123456;stroke-width:3;stroke-linecap:round;stroke-linejoin:bevel"/>',
  '<path d="M0 0h8v8z" fill="none"/>',
  '<path d="M0 0h8v8z" fill="currentColor" stroke="currentColor" stroke-width="2"/>',
  '<path d="M0 0L8 8" stroke="#f00" stroke-opacity="0.5" stroke-linecap="square" stroke-linejoin="miter"/>',
  '<path d="M0 0L8 8" stroke="#f00" fill="#00f" fill-opacity="0.25" fill-rule="evenodd"/>',
  '<path d="M0 0h20v20H0zM5 5h10v10H5z" fill-rule="evenodd" fill="#abc"/>',
  '<path d="M0 0h20v20H0zM5 5h10v10H5z" style="fill-rule:evenodd"/>',
  '<path d="M0 0 8 8" fill="rgb(10,20,30)"/>',
  '<path d="M0 0h8v8z" fill="hsl(120 50% 40%)"/>',
  '<path d="M0 0h8v8z" fill="color(display-p3 1 0 0)"/>',
  '<path d="M0 0h8v8z" fill="not-a-color"/>',
  '<path d="M0 0h8v8z" fill="#12345678"/>',
  '<rect x="1" y="2" width="10" height="6" rx="2" fill="#0a0"/>',
  '<rect x="1" y="2" width="10" height="6" rx="20" ry="1"/>',
  '<rect width="0" height="5"/><rect width="5" height="0"/>',
  '<circle cx="12" cy="12" r="6"/><circle cx="1" cy="1" r="0"/>',
  '<ellipse cx="12" cy="12" rx="8" ry="3"/>',
  '<line x1="0" y1="0" x2="20" y2="20" stroke="#000"/>',
  '<polyline points="0,0 10,0 10,10" fill="none" stroke="#000"/>',
  '<polygon points="0,0 10,0 10,10"/>',
  '<polygon points="0,0"/>',
  '<polyline points="1 2 3"/>',
  '<path d="M0 0h8v8z" transform="translate(4 4)"/>',
  '<path d="M0 0h8v8z" transform="rotate(45 4 4)"/>',
  '<path d="M0 0h8v8z" transform="scale(2) skewX(10)"/>',
  '<path d="M0 0h8v8z" transform="matrix(1 0 0 -1 0 24)"/>',
  '<path d="M0 0h8v8z" transform="none"/>',
  '<path d="M0 0h8v8z" transform="bogus(3)"/>',
  '<g transform="translate(2 2)"><g transform="scale(0.5)"><path d="M0 0h8v8z"/></g></g>',
  '<defs><path id="p" d="M0 0h8v8z" fill="#f0f"/></defs><use href="#p"/><use href="#p" x="10" y="2"/>',
  '<defs><g id="g"><path d="M0 0h4v4z"/><path d="M5 5h4v4z"/></g></defs><use xlink:href="#g" xmlns:xlink="http://www.w3.org/1999/xlink" transform="translate(3 3)"/>',
  '<symbol id="s"><path d="M0 0h4v4z"/></symbol><use href="#s"/>',
  '<use href="#missing"/><use/>',
  '<defs><g id="loop"><use href="#loop"/></g></defs><use href="#loop"/>',
  '<style>.a{fill:red}</style><path class="a" d="M0 0h8v8z"/>',
  '<title>t</title><desc>d</desc><metadata/><path d="M0 0h8v8z"/>'
]
for (const body of bodies) {
  imp(svg(body))
  imp(svg(body, 'viewBox="0 0 24 24"'))
}

// --- clip paths -------------------------------------------------------------------------------------
const clipBodies = [
  '<clipPath id="c"><rect width="10" height="10"/></clipPath><path d="M0 0h20v20H0z" clip-path="url(#c)"/>',
  '<defs><clipPath id="c"><rect width="10" height="10"/><circle cx="5" cy="5" r="3" visibility="hidden"/></clipPath></defs><g clip-path="url(#c)"><path d="M0 0h20v20H0z"/><path d="M2 2h5v5z"/></g>',
  '<clipPath id="c" clipPathUnits="objectBoundingBox"><path d="M0 0h1v1z"/></clipPath><path d="M2 2h10v10H2z" clip-path="url(#c)"/>',
  '<clipPath id="c" clipPathUnits="objectBoundingBox"><path d="M0 0h1v1z"/></clipPath><text x="2" y="10" clip-path="url(#c)">T</text>',
  '<clipPath id="c" display="none"><rect width="10" height="10"/></clipPath><path d="M0 0h20v20H0z" clip-path="url(#c)"/>',
  '<clipPath id="c"/><path d="M0 0h20v20H0z" clip-path="url(#c)"/>',
  '<clipPath id="c" clip-rule="evenodd"><path d="M0 0h10v10H0zM2 2h6v6H2z" clip-rule="evenodd"/></clipPath><path d="M0 0h20v20H0z" clip-path="url(#c)"/>',
  '<clipPath id="c1"><rect width="12" height="12"/></clipPath><clipPath id="c2"><circle cx="6" cy="6" r="5"/></clipPath><g clip-path="url(#c1)"><g clip-path="url(#c2)"><path d="M0 0h20v20H0z"/></g></g>',
  '<path d="M0 0h20v20H0z" clip-path="url(#nope)"/>',
  '<clipPath id="c" transform="translate(2 2)"><rect width="10" height="10" transform="rotate(10)"/></clipPath><path d="M0 0h20v20H0z" clip-path="url(#c)"/>'
]
for (const body of clipBodies) imp(svg(body))

// --- gradients --------------------------------------------------------------------------------------
const gradients = [
  '<linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient><rect width="24" height="24" fill="url(#g)"/>',
  '<linearGradient id="g" x1="0" y1="0" x2="24" y2="24" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#f00"/><stop offset="50%" stop-color="#0f0" stop-opacity="0.5"/><stop offset="100%" stop-color="#00f"/></linearGradient><rect width="24" height="24" fill="url(#g)"/>',
  '<linearGradient id="g" gradientTransform="rotate(45)"><stop offset="0" stop-color="red"/><stop offset="1"/></linearGradient><rect width="24" height="24" fill="url( #g )"/>',
  '<radialGradient id="r" cx="12" cy="12" r="10" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient><circle cx="12" cy="12" r="10" fill="url(#r)" fill-opacity="0.5"/>',
  '<radialGradient id="r" gradientTransform="scale(1 0.5)"><stop offset="1" stop-color="#fff"/><stop offset="0.2" stop-color="#000"/></radialGradient><rect width="24" height="24" fill="url(#r)" transform="translate(1 1)"/>',
  '<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="24" gradientTransform="translate(3)"><stop offset="0" stop-color="red"/></linearGradient><path d="M0 0h24v24z" fill="url(#g)" transform="translate(2 2)"/>',
  '<linearGradient id="g"/><rect width="24" height="24" fill="url(#g)"/>',
  '<rect width="24" height="24" fill="url(#none)"/>',
  '<linearGradient id="g"><stop offset="1" stop-color="red"/></linearGradient><linearGradient id="g"><stop offset="0" stop-color="blue"/></linearGradient><rect width="24" height="24" fill="url(#g)"/>',
  '<linearGradient id="g" x1="25%" y1="10%" x2="75%" y2="90%"><stop offset="0" stop-color="red"/><stop offset="2" stop-color="blue"/><stop offset="-1" stop-color="green"/></linearGradient><rect width="24" height="24" fill="url(#g)"/>',
  '<linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient><path d="M0 0h24" fill="url(#g)"/>',
  '<linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient><rect width="24" height="24" fill="url(#g )"/>',
  '<linearGradient id="g"><stop offset="x" stop-color="red"/><stop stop-color="bogus"/></linearGradient><rect width="24" height="24" fill="url(#g)" stroke="url(#g)"/>'
]
for (const body of gradients) {
  imp(svg(body))
  imp(svg(body), { profile: 'display-p3' })
}

// --- text -------------------------------------------------------------------------------------------
const texts = [
  '<text x="2" y="10">Hello</text>',
  '<text x="2" y="10" font-size="8" font-family="Arial, sans-serif" font-weight="700" font-style="italic" letter-spacing="1" fill="#f00" fill-opacity="0.5">Styled</text>',
  '<text x="12" y="10" text-anchor="middle">Mid</text><text x="22" y="20" text-anchor="end" text-decoration="underline">End</text>',
  '<text x="2" y="10">One <tspan fill="#00f" font-weight="bold">two</tspan> three</text>',
  '<text x="2" y="10">A<tspan x="2" y="20">B</tspan><tspan dy="5">C</tspan></text>',
  '<text id="label" x="2" y="10" opacity="0.5" transform="translate(1 1) scale(1.5)">T</text>',
  '<text x="2" y="10" text-decoration="line-through" font-family="\'Fira Code\', monospace">strike</text>',
  '<text></text><text x="1" y="1">   </text>',
  '<path d="M0 0h8v8z"/><text x="2" y="10">after</text><path d="M10 10h8v8z"/><text x="1" y="3">last</text>',
  '<g id="grp"><text x="2" y="10">in group</text></g>',
  '<text x="2" y="10">line one\nline two</text>',
  '<text x="2" y="10" display="none">hidden</text>',
  '<text x="2 4 6" y="10">spread</text>',
  '<text x="2" y="10" font-size="12px" style="font-family:Georgia;fill:#123">css</text>',
  '<text x="2" y="10">emoji \u{1F600} and é</text>',
  '<text x="2" y="10" transform="rotate(30 5 5)">rot</text>',
  '<text x="2" y="10" fill="currentColor">cc</text>',
  '<text x="2" y="10" fill="url(#none)">u</text>'
]
for (const body of texts) {
  imp(svg(body))
  imp(svg(body, 'viewBox="0 0 48 12" width="96" height="24"'), { defaultColor: '#445566' })
}

// --- options ----------------------------------------------------------------------------------------
imp(svg(PATH), { name: '' })
imp(svg(PATH), { name: 'Named', x: 5, y: -5 })
imp(svg(PATH, 'viewBox="0 0 24 24"'), { name: 'Group named' })
imp(svg(PATH), { defaultColor: '#0000ff' })
imp(svg('<path d="M0 0h8v8z" fill="currentColor"/>'), { defaultColor: 'rgb(0 255 0)' })
imp(svg('<path d="M0 0h8v8z" fill="currentColor"/>'), { defaultColor: 'bogus' })
imp(svg('<path d="M0 0h8v8z"/>'), { profile: 'display-p3', defaultColor: 'color(display-p3 0 1 0)' })
imp(svg(PATH), { profile: 'nope' })
imp(svg(PATH), { parentId: 'missing' })
imp(svg(PATH), { parentId: 3 })
imp(svg(PATH), { name: 7 })
imp(svg(PATH), { x: 'a', y: null })
add({ op: 'svgImport' })
add({ op: 'svgImport', source: 5 })
add(
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { name: 'Host', x: 10, y: 10, width: 100, height: 100 } },
  { op: 'svgImport', source: svg(PATH), parentId: '0:3' },
  { op: 'svgImport', source: svg('<text x="1" y="9">in frame</text>'), parentId: '0:3', x: 3, y: 4 }
)
add({ op: 'svgImport', source: svg(PATH) }, { op: 'svgImport', source: svg(PATH) }, { op: 'undoAction' })
const slice = (extra: Op) => ({ op: 'createNode', type: 'SLICE', parent: '0:1', overrides: extra })
add(slice({ name: 's', width: 5, height: 5 }), { op: 'svgImport', source: svg(PATH), parentId: '0:3' })

// --- seeded random documents -------------------------------------------------------------------------
const COLORS = ['red', '#0f0', '#12345680', 'rgb(1,2,3)', 'currentColor', 'none', 'url(#g1)', 'url(#g2)', 'hsl(10 20% 30%)', 'bogus']
const randomShape = (): string => {
  const paint = `${rand() < 0.6 ? ` fill="${pick(COLORS)}"` : ''}${rand() < 0.4 ? ` stroke="${pick(COLORS)}" stroke-width="${1 + int(4)}"` : ''}${rand() < 0.3 ? ` stroke-linecap="${pick(['round', 'square', 'butt'])}" stroke-linejoin="${pick(['round', 'bevel', 'miter'])}"` : ''}${rand() < 0.2 ? ` opacity="${(int(10) / 10).toFixed(1)}"` : ''}${rand() < 0.15 ? ` fill-opacity="${(int(10) / 10).toFixed(1)}"` : ''}${rand() < 0.1 ? ' display="none"' : ''}${rand() < 0.1 ? ` id="e${int(5)}"` : ''}${rand() < 0.2 ? ` transform="${pick(['translate(3 3)', 'rotate(20)', 'scale(1.5 0.5)', 'skewX(15)', 'matrix(1 0.2 0 1 2 3)'])}"` : ''}${rand() < 0.15 ? ' clip-path="url(#cp)"' : ''}`
  switch (int(8)) {
    case 0: return `<rect x="${int(10)}" y="${int(10)}" width="${1 + int(14)}" height="${1 + int(14)}"${rand() < 0.4 ? ` rx="${int(5)}"` : ''}${paint}/>`
    case 1: return `<circle cx="${int(20)}" cy="${int(20)}" r="${int(10)}"${paint}/>`
    case 2: return `<ellipse cx="${int(20)}" cy="${int(20)}" rx="${1 + int(9)}" ry="${1 + int(9)}"${paint}/>`
    case 3: return `<line x1="${int(24)}" y1="${int(24)}" x2="${int(24)}" y2="${int(24)}"${paint}/>`
    case 4: return `<polygon points="${Array.from({ length: 3 + int(3) }, () => `${int(24)},${int(24)}`).join(' ')}"${paint}/>`
    case 5: return `<polyline points="${Array.from({ length: 2 + int(3) }, () => `${int(24)} ${int(24)}`).join(' ')}"${paint}/>`
    case 6: return `<text x="${int(20)}" y="${5 + int(15)}"${rand() < 0.4 ? ` text-anchor="${pick(['start', 'middle', 'end'])}"` : ''}${paint}>${pick(['A', 'Hello', 'x<tspan fill="red">y</tspan>z', 'Wide text here', ''])}</text>`
    default: return `<path d="M${int(24)} ${int(24)}${pick([` L${int(24)} ${int(24)} L${int(24)} ${int(24)}z`, ` C${int(24)} ${int(24)} ${int(24)} ${int(24)} ${int(24)} ${int(24)}`, ` Q${int(24)} ${int(24)} ${int(24)} ${int(24)}`, ` h${int(10)} v${int(10)}`, ` A5 3 30 0 1 ${int(24)} ${int(24)}`])}"${rand() < 0.2 ? ' fill-rule="evenodd"' : ''}${paint}/>`
  }
}
const randomBody = (depth: number): string => {
  const count = 1 + int(4)
  return Array.from({ length: count }, () => {
    if (depth < 2 && rand() < 0.25)
      return `<g${rand() < 0.4 ? ` id="g${int(4)}"` : ''}${rand() < 0.3 ? ` opacity="0.${1 + int(8)}"` : ''}${rand() < 0.15 ? ' visibility="hidden"' : ''}${rand() < 0.2 ? ` transform="translate(${int(5)} ${int(5)})"` : ''}${rand() < 0.15 ? ' clip-path="url(#cp)"' : ''}>${randomBody(depth + 1)}</g>`
    return randomShape()
  }).join('')
}
const randomDefs = () =>
  `<defs><linearGradient id="g1" x1="${int(3)}" y1="0" x2="${int(24)}" y2="${int(24)}" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="#00f" stop-opacity="0.5"/></linearGradient><radialGradient id="g2"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient><clipPath id="cp"${rand() < 0.3 ? ' clipPathUnits="objectBoundingBox"' : ''}>${rand() < 0.3 ? '<path d="M0 0h1v1z"/>' : `<rect width="${5 + int(15)}" height="${5 + int(15)}"/>`}</clipPath></defs>`
for (let i = 0; i < 160; i++) {
  const attrs = pick([
    'width="24" height="24" viewBox="0 0 24 24"',
    'viewBox="0 0 24 24"',
    'width="48" height="32" viewBox="0 0 24 24"',
    'width="24" height="24" viewBox="4 4 16 16" preserveAspectRatio="xMinYMax slice"',
    'width="30" height="20" viewBox="0 0 24 24" preserveAspectRatio="xMaxYMid"',
    'width="12" height="12"'
  ])
  const options: Op = {}
  if (rand() < 0.3) options.name = pick(['N', 'Icon'])
  if (rand() < 0.3) options.x = int(50)
  if (rand() < 0.2) options.profile = 'display-p3'
  if (rand() < 0.2) options.defaultColor = pick(['#ff8800', 'rgb(0 0 255)'])
  if (rand() < 0.2) options.keepEmpty = true
  imp(svg(`${randomDefs()}${randomBody(0)}`, attrs), options)
}

// --- `svgToVectorPaths`: `svgToVectorPaths(svgText, bounds, options)` ---------------------------
export const vectorizeLines: string[] = []
const vec = (source: unknown, extra: Op = {}) =>
  vectorizeLines.push(
    script({ op: 'svgToVectorPaths', width: 24, height: 24, source, ...extra })
  )
const box = (body: string, attrs = 'viewBox="0 0 24 24"') => svg(body, attrs)
const square = '<path d="M2 2h20v20z" fill="#ff0000"/>'

vec(box(square))
vec(box(square), { preserveAspectRatio: false })
vec(box(square), { preserveAspectRatio: true })
vec(box(square), { width: 48, height: 32 })
vec(box(square), { width: 48, height: 32, preserveAspectRatio: true })
vec(box(square, 'width="48" height="32" viewBox="0 0 24 24"'), { width: 30, height: 60, preserveAspectRatio: true })
for (const preserve of [false, true]) {
  vec(box(square, 'width="30" height="20" viewBox="0 0 24 24" preserveAspectRatio="xMinYMax slice"'), {
    width: 48,
    height: 32,
    preserveAspectRatio: preserve
  })
  vec(box(square, 'width="30" height="20" viewBox="0 0 24 24" preserveAspectRatio="xMaxYMid meet"'), {
    width: 48,
    height: 32,
    preserveAspectRatio: preserve
  })
  vec(box(square, 'width="30" height="20" viewBox="0 0 24 24" preserveAspectRatio="none"'), {
    width: 48,
    height: 32,
    preserveAspectRatio: preserve
  })
  vec(box(square, 'viewBox="4 6 16 12"'), { width: 32, height: 32, preserveAspectRatio: preserve })
  vec(box(square, 'width="12" height="12"'), { width: 40, height: 20, preserveAspectRatio: preserve })
}
// Default colour, profile and colour-space named colours.
for (const profile of [undefined, 'srgb', 'display-p3']) {
  const extra: Op = profile ? { profile } : {}
  vec(box('<path d="M0 0h10v10z" fill="color(display-p3 1 0.5 0)"/>'), extra)
  vec(
    box('<path d="M0 0h10v10z" fill="currentColor" stroke="currentColor" stroke-width="2"/>'),
    { defaultColor: '#ff8800', ...extra }
  )
  vec(
    box('<path d="M0 0h10v10z" stroke="#00ff00" stroke-width="1.5" stroke-opacity="0.4"/>'),
    { defaultColor: 'rgb(0 0 255)', ...extra }
  )
}
// No fill and no stroke: default solid fill.
vec(box('<path d="M1 1h6v6z"/>'))
vec(box('<path d="M1 1h6v6z"/>'), { defaultColor: '#123456' })
// Transforms, strokes, caps and joins, fill rules, open subpaths.
vec(
  box(
    '<g transform="translate(2 3) scale(0.5)" opacity="0.7"><path d="M0 0h20v10z" transform="rotate(15 5 5)" fill="#08f" fill-rule="evenodd" stroke="#f80" stroke-width="3" stroke-linecap="round" stroke-linejoin="bevel" stroke-opacity="0.5"/></g>'
  ),
  { width: 40, height: 30, preserveAspectRatio: true }
)
vec(box('<path d="M2 2h8v8" fill="#f00"/>'))
vec(box('<path d="M2 2h8v8" stroke="#f00" stroke-width="1"/>'))
vec(box('<path d="M2 2h8v8z" fill="#f00" stroke="#0f0" stroke-width="1"/>'))
// Hidden elements stay in `paths` but are left out of `contentBounds`.
vec(
  box(
    '<path d="M2 2h6v6z" fill="#f00"/><path d="M12 12h9v9z" fill="#0f0" visibility="hidden"/><g visibility="hidden"><path d="M0 0h20v20z" fill="#00f"/></g>'
  )
)
vec(box('<path d="M2 2h6v6z" fill="#f00" display="none"/>'))
vec(box('<path d="M2 2h6v6z" fill="#f00" visibility="hidden"/>'))
// Zero-size geometry is filtered from `contentBounds`.
vec(box('<path d="M5 5" stroke="#f00" stroke-width="1"/><path d="M2 2h0v8z" fill="#00f"/>'))
vec(box('<path d="M8 8h0" stroke="#f00" stroke-width="1"/><path d="M2 2h6v6z" fill="#0f0"/>'))
// Gradients and clips (user space and object bounding box).
vec(
  box(
    '<defs><linearGradient id="g1" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="24" y2="24"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="#00f" stop-opacity="0.5"/></linearGradient><radialGradient id="g2"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient></defs><path d="M2 2h20v20z" fill="url(#g1)" fill-opacity="0.8"/><path d="M4 4h8v8z" fill="url(#g2)"/>'
  ),
  { width: 48, height: 48, profile: 'display-p3', preserveAspectRatio: true }
)
vec(
  box(
    '<defs><clipPath id="c1"><rect x="1" y="1" width="10" height="10" visibility="hidden"/></clipPath><clipPath id="c2" clipPathUnits="objectBoundingBox"><path d="M0 0h1v1z"/></clipPath></defs><path d="M2 2h20v20z" fill="#f00" clip-path="url(#c1)"/><g clip-path="url(#c2)"><path d="M3 3h12v12z" fill="#0f0"/></g>'
  ),
  { width: 32, height: 32, preserveAspectRatio: true }
)
// Text pieces, runs, anchors, transforms and clip paths.
vec(
  box(
    '<text x="2" y="10" font-family="Inter, sans-serif" font-size="8" fill="#123456">Hi</text><text x="12" y="18" text-anchor="middle" transform="rotate(10)" fill-opacity="0.6"><tspan x="12" y="18" font-weight="700" font-style="italic" text-decoration="underline">A</tspan><tspan x="14" y="18" fill="currentColor" letter-spacing="1">b</tspan></text>',
    'viewBox="0 0 24 24"'
  ),
  { width: 48, height: 48, defaultColor: '#ff8800', preserveAspectRatio: true }
)
vec(
  box(
    '<defs><clipPath id="tc" clipPathUnits="objectBoundingBox"><rect x="0" y="0" width="1" height="1"/></clipPath></defs><path d="M1 1h4v4z" fill="#f00"/><text x="4" y="12" clip-path="url(#tc)" fill="#00f">T</text><path d="M10 10h8v8z" fill="#0f0"/>'
  ),
  { preserveAspectRatio: false }
)
// Repository SVGs through the public function's coordinate space rules.
for (const file of ['public/brand/mark.svg', 'assets/ai-logos/omp-color.svg', 'tests/fixtures/vectorize/euro_shield.recraft.svg']) {
  const source = readFileSync(join(ROOT, file), 'utf8')
  vec(source, { width: 64, height: 48 })
  vec(source, { width: 64, height: 48, preserveAspectRatio: true, profile: 'display-p3', defaultColor: '#ff8800' })
}
// Non-`<svg>` root, markup that draws nothing, and degenerate coordinate spaces.
vec('<g><path d="M1 1h10v10z" fill="#f00"/></g>')
vec('<svg xmlns="http://www.w3.org/2000/svg"></svg>')
vec('')
vec('<svg xmlns="http://www.w3.org/2000/svg"><path')
vec(box('<path d="M2 2h6v6z" fill="#f00"/>', 'viewBox="0 0 0 0" width="0" height="0"'))
vec(box('<path d="M2 2h6v6z" fill="#f00"/>', 'viewBox="-2 -2 10 10" width="0" height="0"'))
vec(box('<path d="M2 2h6v6z" fill="#f00"/>'), { width: 0, height: 0 })
vec(box('<path d="M2 2h6v6z" fill="#f00"/>'), { width: -10, height: 24 })
vec(box('<path d="M2 2h6v6z" fill="#f00"/>'), { width: 24.5, height: 12.25 })
// Error inputs: missing source, non-string source, bad colour and profile.
vectorizeLines.push(script({ op: 'svgToVectorPaths', width: 24, height: 24 }))
vec(null)
vec(42)
vec(box('<path d="M0 0h10v10z" fill="boguscolor"/>'))
vec(box('<path d="M0 0h10v10z" fill="currentColor"/>'), { defaultColor: 'not-a-colour' })
vec(box('<path d="M0 0h10v10z" fill="#ff0000"/>'), { profile: 'bogus' })
vec(box('<path d="M0 0h10v10z" fill="currentColor"/>'), { profile: 'bogus', defaultColor: '#ff0000' })
vec(box('<path d="M0 0h10v10z" fill="#ff0000"/>'), { width: '24', height: 24 })
vec(box('<path d="M0 0h10v10z" fill="#ff0000"/>'), { height: undefined })
