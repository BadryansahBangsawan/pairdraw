/**
 * Builds the seeded corpus for `dom-css-graph-async-rs`: `designDocumentToSceneGraph`,
 * `htmlToSceneGraph` and `tailwindHTMLToSceneGraph`.
 */
import { writeFileSync } from 'node:fs'
import { htmlToDesignDocument } from '../../../packages/dom-css/src/import/html.ts'

const ROOT = new URL('../../../', import.meta.url).pathname.replaceAll('%20', ' ')
const mulberry32 = (seed: number) => () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const random = mulberry32(20261212)
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]!
const between = (min: number, max: number) => min + Math.floor(random() * (max - min + 1))

const COLORS = ['#ff0000', '#00aa55', 'rgba(0, 0, 0, 0.5)', 'tomato', '#123456'] as const
const TAGS = ['div', 'section', 'header', 'p', 'span', 'button', 'article'] as const
const TAILWIND = [
  'p-4', 'px-2', 'py-1', 'm-2', 'flex', 'grid', 'gap-2', 'items-center', 'justify-between',
  'w-full', 'w-1/2', 'h-10', 'bg-red-500', 'bg-blue-100', 'text-white', 'text-lg', 'font-bold',
  'rounded', 'rounded-lg', 'border', 'shadow', 'grid-cols-2', 'col-span-2', 'flex-col', 'hidden'
] as const

const inlineStyle = () =>
  [
    random() < 0.8 ? `width: ${between(20, 240)}px` : '',
    random() < 0.8 ? `height: ${between(10, 120)}px` : '',
    random() < 0.7 ? `background: ${pick(COLORS)}` : '',
    random() < 0.5 ? `color: ${pick(COLORS)}` : '',
    random() < 0.5 ? `padding: ${between(0, 16)}px` : '',
    random() < 0.4 ? `border: ${between(1, 4)}px solid ${pick(COLORS)}` : '',
    random() < 0.3 ? 'display: flex' : ''
  ]
    .filter(Boolean)
    .join('; ')

const element = (depth: number, tailwind: boolean): string => {
  const tag = pick(TAGS)
  const classes = tailwind
    ? Array.from({ length: between(1, 4) }, () => pick(TAILWIND)).join(' ')
    : ''
  const style = random() < 0.85 ? ` style="${inlineStyle()}"` : ''
  const attrs = `${tailwind ? ` class="${classes}"` : ''}${style}`
  const children = Array.from({ length: depth > 0 ? between(0, 3) : 0 }, () =>
    random() < 0.35 ? pick(['Hello', 'A label', 'Text with spaces']) : element(depth - 1, tailwind)
  ).join('')
  return `<${tag}${attrs}>${children}</${tag}>`
}

const cssText = () =>
  [
    `.card { background: ${pick(COLORS)}; padding: ${between(0, 12)}px; border-radius: ${between(0, 12)}px; }`,
    `.row { display: flex; gap: ${between(0, 12)}px; }`,
    `p { color: ${pick(COLORS)}; font-size: ${between(10, 24)}px; }`,
    `button { width: ${between(40, 160)}px; height: ${between(16, 48)}px; }`,
    `section { margin: ${between(0, 20)}px; }`
  ]
    .slice(0, between(1, 5))
    .join('\n')

const htmlCase = () => {
  const body = Array.from({ length: between(1, 4) }, () => element(between(0, 2), false)).join('')
  return `${random() < 0.5 ? `<style>${cssText()}</style>` : ''}<main style="padding: ${between(0, 20)}px">${body}</main>`
}

const tailwindCase = () => {
  const body = Array.from({ length: between(1, 3) }, () => element(between(0, 2), true)).join('')
  return `<div class="${pick(TAILWIND)}">${body}</div>`
}

const scripts: unknown[] = []
for (let index = 0; index < 120; index++) {
  scripts.push({ op: 'html', html: htmlCase(), css: random() < 0.7 ? cssText() : undefined })
}
for (let index = 0; index < 120; index++) {
  const html = htmlCase()
  scripts.push({
    op: 'designDocument',
    document: await htmlToDesignDocument(html, { cssText: random() < 0.6 ? cssText() : undefined })
  })
}
for (let index = 0; index < 100; index++) {
  scripts.push({
    op: 'tailwind',
    html: tailwindCase(),
    candidates: Array.from({ length: between(4, 16) }, () => pick(TAILWIND)),
    css: random() < 0.4 ? cssText() : ''
  })
}
// A tag name the importer did not lowercase keeps its spelling.
scripts.push({
  op: 'designDocument',
  document: {
    type: 'document',
    children: [{ type: 'element', tagName: 'ΣΊΣΥΦΟΣ', attrs: {}, children: [] }]
  }
})
// Malformed CSS: a declaration with no colon inside a rule block.
scripts.push({
  op: 'tailwind',
  html: '<div class="m-2"><p class="px-2 shadow" style="width: 123px"></p></div>',
  candidates: ['h-10', 'text-white', 'rounded', 'shadow'],
  css: '.card { background: rgba(0, 0, 0, 0.5); padding: 3px; }\n.row { displayé flex; gap: 3px; }'
})
// The two ADR-034/036 HTML shapes the html5ever reader could not match (select contents, the
// table-section tags). parse5 is the tree now (`shared/parse5`), so they are back in the corpus.
scripts.push(
  {
    op: 'html',
    html: '<select><option>a<option>b<div>c</div><optgroup><option>d</select>'
  },
  {
    op: 'html',
    html: '<table><tbody><tr><td>a</td></tr><th>b</th></tbody><a>x</a></table>'
  },
  {
    op: 'html',
    css: 'select { width: 40px } option { height: 10px }',
    html: '<select><option>a</option><option selected>b</option></select>'
  }
)
// Layout, text and background helpers of `import/{flow,text,background-pictures}.ts`, reached
// through the HTML op: grid placement, wrapped align-content, flex sizing, inline runs with a
// link, block paragraphs, and stacked background pictures.
scripts.push(
  {
    op: 'html',
    html: '<div style="display: grid; grid-template-columns: 40px 1fr; gap: 4px"><div style="grid-column: 2; grid-row: 1 / span 2">a</div><div>b</div></div>'
  },
  {
    op: 'html',
    html: '<div style="display: flex; flex-wrap: wrap; align-content: space-between; width: 120px"><span>a</span><span>b</span></div>'
  },
  {
    op: 'html',
    html: '<p style="margin: 4px 0; line-height: 1.5">a <b>bold</b> <a href="https://x.test">link</a> tail</p><pre>  keep  </pre>'
  },
  {
    op: 'html',
    html: '<div style="background-image: url(a.png), linear-gradient(red, blue); background-size: 10px 20px, cover; background-position: left top, center">x</div>'
  },
  {
    op: 'html',
    html: '<div style="display: inline; width: 50%; height: 10px">inline</div>'
  }
)
// Invalid scripts.
scripts.push({}, { op: 'nope' }, { op: 'html' }, { op: 'designDocument', document: {} })

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runDomCssGraphAsyncScript', args: [JSON.stringify(script)] })
)
const out = `${ROOT}/rust/parity/dom-css/graph-async-inputs.jsonl`
writeFileSync(out, lines.join('\n') + '\n')
console.log(`${out}: ${lines.length}`)
