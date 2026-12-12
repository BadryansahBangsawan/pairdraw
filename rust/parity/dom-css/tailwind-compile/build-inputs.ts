/**
 * Writes `inputs.jsonl` for the Tailwind compile driver: class lists from the two import fixtures
 * plus seeded combinations of utilities, arbitrary values, variants and unknown classes, and a
 * few document stylesheets.
 *
 * Usage (Bun): bun rust/parity/dom-css/tailwind-compile/build-inputs.ts > rust/parity/dom-css/tailwind-compile/inputs.jsonl
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const here = import.meta.dirname
const fixture = (name: string): string =>
  readFileSync(join(here, '../../fixtures', name), 'utf8')

function mulberry32(seed: number): () => number {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const next = mulberry32(20261222)
const pick = <T>(values: readonly T[]): T => values[Math.floor(next() * values.length)]

const UTILITIES = [
  'flex', 'inline-flex', 'flex-col', 'flex-row', 'items-center', 'items-start', 'justify-center',
  'justify-start', 'justify-between', 'gap-2', 'gap-3', 'gap-6', 'gap-8', 'p-4', 'p-6', 'px-4',
  'px-16', 'py-2', 'py-24', 'm-2', 'mx-auto', 'w-full', 'h-12', 'size-6', 'max-w-sm', 'min-h-svh',
  'text-sm', 'text-[13px]', 'text-[56px]', 'font-medium', 'font-semibold', 'leading-[16px]',
  'leading-[64px]', 'tracking-[-1.5px]', 'text-[#404040]', 'text-[#0A0A0A]', 'bg-[#FFFFFF]',
  'bg-[#FAFAFA]', 'bg-[#22C55E]', 'bg-[#4F46E5]', 'bg-muted', 'bg-primary', 'bg-transparent',
  'text-primary-foreground', 'rounded-md', 'rounded-full', 'rounded-[10px]', 'rounded-[16px]',
  'border', 'border-[#E5E5E5]', 'border-[#D4D4D4]', 'relative', 'absolute', 'overflow-hidden',
  'bottom-8', 'right-8', 'self-center', 'h-[640px]', 'w-[1024px]', 'w-[720px]', 'w-[560px]',
  'w-[160px]', 'h-[120px]', 'bg-black', 'bg-white', 'text-white', 'opacity-100', 'opacity-50',
  'md:flex-row', 'md:p-10', 'hover:bg-slate-50', 'focus:outline-none', 'before:content-["*"]',
  'after:content-[\'x\']', 'sm:text-lg', 'dark:bg-black', 'unknown-utility', 'text-', '-mt-2',
  'important', '[color:red]', 'before:block'
]

const CSS_SAMPLES = [
  undefined,
  'body { margin: 0 }',
  '.card { color: red; }',
  '/* comment */ body { margin: 0 }',
  '@import "tailwindcss";\n.card { color: red }'
]

const out: string[] = []
const line = (input: { css?: string; classes: string[] }): string =>
  JSON.stringify({ fn: 'runTailwindCompile', args: [JSON.stringify(input)] })

const fromFixture = (name: string): string[] =>
  [...fixture(name).matchAll(/className="([^"]*)"/g)].flatMap((match) =>
    (match[1] ?? '').split(/\s+/).filter(Boolean)
  )

for (const name of ['login-page.tsx', 'paper-tailwind.tsx']) {
  const classes = fromFixture(name)
  out.push(line({ classes }))
  out.push(line({ classes: [...classes, ...classes] }))
  out.push(line({ classes: classes.slice(0, Math.ceil(classes.length / 2)) }))
}

out.push(line({ classes: [] }))
out.push(line({ classes: [''] }))
out.push(line({ classes: ['flex p-4 gap-2'] }))

for (let index = 0; index < 220; index++) {
  const count = Math.floor(next() * 8)
  const classes = Array.from({ length: count }, () => pick(UTILITIES))
  if (next() < 0.2) classes.push(classes[0] ?? 'flex')
  const css = pick(CSS_SAMPLES)
  out.push(css === undefined ? line({ classes }) : line({ classes, css }))
}

console.log(out.join('\n'))
