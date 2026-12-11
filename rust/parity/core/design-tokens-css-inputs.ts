/**
 * Inputs for `core-design-tokens-css-driver-rs`: every branch of `readCSSTokenValue`,
 * `sameCSSTokenValue`, `rewriteCSSTokenValue`, and `readCSSDesignTokens` over seeded graphs,
 * hand stylesheets and seeded random stylesheets.
 */
import { readFileSync } from 'node:fs'

type Input = { fn: string; args: unknown[] }
const inputs: Input[] = []
const add = (fn: string, ...args: unknown[]) => inputs.push({ fn, args })

const collection = (
  id: string,
  name: string,
  modes: { modeId: string; name: string; condition?: string }[],
  defaultModeId: string,
  variableIds: string[],
  extra: Record<string, unknown> = {}
) => ({ id, name, modes, defaultModeId, variableIds, ...extra })

const variable = (
  id: string,
  name: string,
  collectionId: string,
  type: string,
  valuesByMode: Record<string, unknown>,
  extra: Record<string, unknown> = {}
) => ({
  id,
  name,
  collectionId,
  type,
  valuesByMode,
  description: '',
  hiddenFromPublishing: false,
  ...extra
})

const colors: Record<string, unknown>[] = [
  { r: 1, g: 0.357, b: 0.18, a: 1 },
  { r: 1, g: 0, b: 0, a: 0.5 },
  { r: 0.2, g: 0.3, b: 0.4, a: 1 }
]
let colorIndex = 0
const nextColor = () => colors[colorIndex++ % colors.length]!

const doc = (vars: Record<string, unknown>[], collections: Record<string, unknown>[]) => [
  ...collections.map((col) => ({ op: 'addCollection', collection: col })),
  ...vars.map((v) => ({ op: 'addVariable', variable: v }))
]

// --- readCSSTokenValue: every branch -----------------------------------------------------
for (const css of [
  '#ff5b2e', '#FF5B2E80', '#f00', 'rgb(255 91 46)', 'rgba(255, 91, 46, 0.5)',
  'rgb(255, 91, 46, .5)', 'hsl(13.2 100% 59%)', 'hsla(13.2, 100%, 59%, .5)',
  'hwb(13.2 18% 0%)', 'lab(61.7 61.62 58.86)', 'lch(61.7 85.21 43.68)',
  'oklab(0.6853 0.1675 0.1214)', 'oklch(0.6853 0.2069 35.92)',
  'color(display-p3 1 0.36 0.18)', 'red', 'transparent', 'currentcolor',
  '220 14% 96%', '220 14% 96% / 0.5', '220deg 14% 96%', '220 14% 96% / 50%',
  '16px', '1.5rem', '150ms', '0.5', '0', '-2px', '+3', '1e3px', '33%', '45deg',
  '2rad', '2grad', '1turn', '1.2.3px', 'px', 'calc(100% - var(--a) * 2)',
  'clamp(1rem, 4vw, 1.5rem)', 'min(1px, 2px)', 'max(1px,2px)', 'round(1.2px)',
  'abs(-2px)', 'var(--space)', 'calc(1px) solid red', 'calc(1px', '(calc(1px))',
  'var(--brand)', 'var(--brand, red)', '--brand', 'VAR(--x)', 'var( --x )',
  'var(--x) / 2', '"Inter"', "'hello'", '"a\\a b"', '"unterminated', "''",
  'Inter, sans-serif', '"Inter", sans-serif', 'system-ui', '  Inter  ',
  '0 1px 2px rgba(0,0,0,0.1)', 'none', 'solid', '{x}', 'url(x.png)', '',
  '  ', '\u00a016px', '1PX'
] as string[]) {
  add('readCSSTokenValue', css, {})
  add('readCSSTokenValue', css, { font: true })
  add('readCSSTokenValue', css, { profile: 'display-p3' })
}
for (const css of ['color(display-p3 1 0.36 0.18)', 'oklch(0.7 0.2 40)', '#ff0000']) {
  add('readCSSTokenValue', css, { profile: 'display-p3' })
  add('readCSSTokenValue', css, { profile: 'bogus' })
}

// --- sameCSSTokenValue / rewriteCSSTokenValue --------------------------------------------
const values = [
  { kind: 'color', color: { r: 1, g: 0.5, b: 0.25, a: 1 }, notation: 'hex' },
  { kind: 'color', color: { r: 1, g: 0.5, b: 0.25, a: 0.5 }, notation: 'rgb' },
  { kind: 'color', color: { r: 0.6853, g: 0.2069, b: 0.1214, a: 1 }, notation: 'oklch' },
  { kind: 'number', value: 16, unit: 'px' },
  { kind: 'number', value: 1.5, unit: 'rem' },
  { kind: 'number', value: 150, unit: 'ms' },
  { kind: 'string', value: 'Inter' },
  { kind: 'font', family: 'Inter' },
  { kind: 'reference', name: 'brand' },
  { kind: 'expression', css: 'calc(1px + 2px)', unit: 'px' },
  { kind: 'expression', css: 'calc( 1px+2px )', unit: 'px' },
  { kind: 'other', css: '0 1px 2px red' }
]
for (const a of values) for (const b of values) add('sameCSSTokenValue', a, b)
for (const previous of values)
  for (const next of values) {
    add('rewriteCSSTokenValue', previous, next, 'next css', null)
    add('rewriteCSSTokenValue', previous, next, 'next css', 'display-p3')
  }

// --- readCSSDesignTokens: base, modes, labels, issues ------------------------------------
const sheets = [
  '',
  ':root { --brand: #ff5b2e; --space: 16px; --font-sans: Inter, sans-serif; --brand-ref: var(--brand); --shadow: 0 1px 2px #000 }',
  ':root { --a: 1px } [data-theme="dark"] { --a: 2px } .dark { --b: 3px }',
  '/* Theme: Dark */ .dark { --a: #000 } /* Density: Tight */ [data-density="compact"] { --gap: 2px }',
  '@media (prefers-color-scheme: dark) { :root { --a: #000 } } @media (min-width: 40rem) { :root { --gap: 24px } }',
  '@theme { --color-brand: #3b82f6; --animate-spin: spin 1s linear infinite }',
  '@layer base { :root { --a: #fff } } @layer modes { .dark { --a: #000 } }',
  '.card .title { --a: 1px } @font-face { font-family: X }',
  ':root { --brand: var(--missing) }',
  ':root { --brand: var(--space) } .dark { --space: 8px }',
  ':root { --ratio: calc(1px + 2px) } .dark { --value: calc(2px * 2) }',
  ':root { --e: clamp(1rem, 4vw, 1.5rem) }',
  '@starting-style { --a: 1px }',
  '%% { --a: 1px }',
  ':root { --color-*: initial; --color-brand: #000 }'
]
for (const css of sheets) {
  add('readTokens', { ops: [], css })
  add('readTokens', { ops: [], css, file: 'tokens.css' })
  add('readTokens', { ops: [], css, profile: 'display-p3' })
}

// an existing document: names, units, scopes, code syntax, conditions and a library
const theme = collection(
  'c-theme',
  'Theme',
  [
    { modeId: 'm-light', name: 'Light' },
    { modeId: 'm-dark', name: 'Dark' }
  ],
  'm-light',
  ['v-bg', 'v-text', 'v-space'],
  { modeAttribute: 'data-theme' }
)
const extras = collection(
  'c-extra',
  'Extra',
  [{ modeId: 'm-only', name: 'Only' }],
  'm-only',
  ['v-brand']
)
const library = collection(
  'c-lib',
  'Library',
  [{ modeId: 'm-lib', name: 'Default' }],
  'm-lib',
  ['v-lib'],
  { key: 'asset-key' }
)
const documentOps = doc(
  [
    variable('v-bg', 'Background', 'c-theme', 'COLOR', {
      'm-light': { r: 1, g: 1, b: 1, a: 1 },
      'm-dark': { r: 0, g: 0, b: 0, a: 1 }
    }, { codeSyntax: { WEB: 'var(--background)' }, scopes: ['ALL_SCOPES'] }),
    variable('v-text', 'Text/Strong', 'c-theme', 'COLOR', {
      'm-light': { r: 0, g: 0, b: 0, a: 1 },
      'm-dark': { r: 1, g: 1, b: 1, a: 1 }
    }, { scopes: ['TEXT_FILL'] }),
    variable('v-space', 'Space/small', 'c-theme', 'FLOAT', {
      'm-light': 16,
      'm-dark': 8
    }, { unit: 'rem', scopes: ['GAP'] }),
    variable('v-brand', 'brand', 'c-extra', 'COLOR', {
      'm-only': { r: 1, g: 0, b: 0, a: 1 }
    }, { codeSyntax: { WEB: 'var(--brand)' } }),
    variable('v-lib', 'Lib', 'c-lib', 'COLOR', { 'm-lib': { r: 0, g: 1, b: 0, a: 1 } })
  ],
  [theme, extras, library]
)
for (const css of [
  ':root { --background: #fff; --space-small: 1rem; --brand: #f00; --lib: #0f0 }',
  '[data-theme="dark"] { --background: #000; --space-small: 0.5rem }',
  '.dark { --background: #111 }',
  '/* Theme: Dark */ .dark { --text-strong: #111 }',
  ':root { --color-brand: #00f }',
  '.dark { --brand: #00f }',
  ':root { --background: var(--brand) }',
  ':root { --x: 1px }',
  ':root { --brand: 1px } .dark { --brand: 2px }',
  '@media (min-width: 40rem) { :root { --space-small: 2rem } }'
]) {
  add('readTokens', { ops: documentOps, css })
  add('readTokens', { ops: documentOps, css, file: 'design-system.css', profile: 'srgb' })
}

// expressions through the resolver, and a resolver that finds nothing
const expressionOps = doc(
  [
    variable('v-c1', 'Space/small', 'c-token', 'FLOAT', { 'm-c1': 4 }, { unit: 'px' }),
    variable('v-c2', 'Space/large', 'c-token', 'FLOAT', { 'm-c2': 32 }, { unit: 'px' })
  ],
  [
    collection('c-token', 'Token', [{ modeId: 'm-c1', name: 'Default' }, { modeId: 'm-c2', name: 'Dark' }], 'm-c1', ['v-c1', 'v-c2']),
    collection('c-width', 'Width', [{ modeId: 'm-w', name: 'Only' }], 'm-w', [])
  ]
)
for (const css of [
  ':root { --gap: clamp(1rem, 4vw, 1.5rem) }',
  ':root { --gap: calc(var(--space-small) * 2) }',
  '.dark { --gap: clamp(1rem, 4vw, 1.5rem) }',
  ':root { --w: round(10px) }'
]) {
  add('readTokens', { ops: expressionOps, css })
  add('readTokens', {
    ops: expressionOps,
    css,
    resolve: { 'clamp(1rem, 4vw, 1.5rem)|px': 24, 'round(10px)|px': 10 }
  })
}

// --- seeded random stylesheets -----------------------------------------------------------
let seed = 0x2545f491
const random = () => {
  seed ^= seed << 13
  seed ^= seed >>> 17
  seed ^= seed << 5
  return (seed >>> 0) / 0x100000000
}
const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]!
const keywords = ['a', '.dark', '[data-theme="dark"]', ':root', 'html', ':root.dark', 'a b', '.x, .y', '[data-x=y]']
const properties = ['--brand', '--space-small', '--color-x', '--background', '--font-sans', '--shadow']
const valueList = ['#ff5b2e', '1rem', '16px', 'var(--brand)', 'Inter, sans-serif', 'calc(1px + 2px)', '0 1px 2px red', '220 14% 96%', '"x"', 'oklch(0.7 0.2 40)']
const atRules = ['media (prefers-color-scheme: dark)', 'media (min-width: 40rem)', 'supports (display: grid)', 'layer x', 'container (max-width: 10px)']
for (let i = 0; i < 120; i += 1) {
  let css = ''
  const count = 1 + Math.floor(random() * 5)
  for (let k = 0; k < count; k += 1) {
    if (random() < 0.2) css += `/* ${pick(['Theme: Dark', 'Collection: Mode', 'x'])} */\n`
    const declarations = Array.from({ length: 1 + Math.floor(random() * 3) }, () => `${pick(properties)}: ${pick(valueList)}`).join('; ')
    const rule = `${pick(keywords)} { ${declarations} }`
    css += random() < 0.35 ? `@${pick(atRules)} { ${rule} }\n` : `${rule}\n`
  }
  add('readTokens', { ops: random() < 0.5 ? documentOps : [], css })
  add('readCSSTokenValue', pick(valueList), { font: random() < 0.3, profile: random() < 0.3 ? 'display-p3' : undefined })
}

const themeCss = readFileSync(new URL('../../../node_modules/tailwindcss/theme.css', import.meta.url), 'utf8')
add('readTokens', { ops: [], css: themeCss })
add('readTokens', { ops: documentOps, css: themeCss, file: 'theme.css' })

process.stdout.write(inputs.map((input) => JSON.stringify(input)).join('\n') + '\n')
