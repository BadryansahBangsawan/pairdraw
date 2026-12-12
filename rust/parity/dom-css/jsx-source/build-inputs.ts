/**
 * Writes `inputs.jsonl` for the `jsxSourceToTree` driver. Hand sources cover each construct the
 * reader names; a seeded shape generator then builds JSX/TSX module sources over components,
 * props, spreads, class helpers, maps, conditionals, styles, images and unsupported syntax, plus
 * deliberately broken sources for the refusal path.
 *
 * Usage (Bun): bun rust/parity/dom-css/jsx-source/build-inputs.ts > rust/parity/dom-css/jsx-source/inputs.jsonl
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

const TAGS = ['div', 'span', 'p', 'h1', 'h2', 'a', 'img', 'input', 'ul', 'li', 'section', 'button']
const COMPONENTS = ['Frame', 'Card', 'Text', 'Button', 'Missing', 'Gallery', 'Item']
const CLASSES = [
  'flex p-4',
  'gap-2 md:flex-row hover:bg-slate-50 before:content-["*"]',
  'text-sm text-[#404040] leading-[16px]',
  'relative h-[640px] w-[1024px]',
  'rounded-full border border-[#E5E5E5] bg-[#FAFAFA]',
  '',
  'size-6 rounded-md bg-primary text-primary-foreground'
]
const STRINGS = ['Hello', 'Acme Inc.', 'Design that ships', '$9', 'it\'s "quoted"', 'Ünïcode √', '']

function generator(seed: number) {
  const next = mulberry32(seed)
  const pick = <T>(values: readonly T[]): T => values[Math.floor(next() * values.length)]
  const chance = (p: number): boolean => next() < p

  const className = (): string => {
    const kind = Math.floor(next() * 7)
    if (kind === 0) return pick(CLASSES)
    if (kind === 1) return `"${pick(CLASSES)}"`
    if (kind === 2) return `{cn("flex", active && "gap-2", dark ? "bg-black" : "bg-white")}`
    if (kind === 3) return `{["flex", "p-4", dark && "bg-black"].filter(Boolean).join(" ")}`
    if (kind === 4) return `{dark ? "bg-black text-white" : "bg-white"}`
    if (kind === 5) return `{active && "opacity-100"}`
    return `{label}`
  }

  const expr = (depth: number): string => {
    if (depth <= 0) {
      return pick([
        '"text"',
        '42',
        '0',
        '-3',
        'true',
        'false',
        'null',
        '`hello ${title}`',
        'title',
        'items[0]',
        'count + 1',
        'count > 2',
        'dark ? "on" : "off"',
        'active || fallback',
        'unknownValue',
        'props.children',
        'items.at(-1)',
        '(() => 3)()'
      ])
    }
    return pick([
      expr(depth - 1),
      `(${expr(depth - 1)})`,
      `${expr(depth - 1)} + ${expr(depth - 1)}`,
      `${expr(depth - 1)} ? ${expr(depth - 1)} : ${expr(depth - 1)}`,
      `[${expr(depth - 1)}, ${expr(depth - 1)}]`,
      `{ a: ${expr(depth - 1)}, b: ${expr(depth - 1)} }`
    ])
  }

  const propList = (depth: number): string => {
    const props: string[] = []
    if (chance(0.6)) props.push(`className=${className()}`)
    if (chance(0.25)) props.push(`style={{ width: ${10 + Math.floor(next() * 300)}, color: '#111' }}`)
    if (chance(0.15)) props.push(`style="width: 320px; background-color: rgb(1, 2, 3)"`)
    if (chance(0.2)) props.push(`id=${JSON.stringify(pick(['root', 'field']))}`)
    if (chance(0.15)) props.push(`href="#"`)
    if (chance(0.15)) props.push(`src="a.png"`)
    if (chance(0.15)) props.push(`alt=${JSON.stringify(pick(['a', 'logo']))}`)
    if (chance(0.15)) props.push(`title=${JSON.stringify(pick(STRINGS))}`)
    if (chance(0.15)) props.push(`placeholder="name"`)
    if (chance(0.15)) props.push(`data-testid="x" aria-label="y"`)
    if (chance(0.15)) props.push(`key="k"`)
    if (chance(0.15)) props.push(`onClick={() => console.log("x")}`)
    if (chance(0.15)) props.push(`{...rest}`)
    if (chance(0.2)) props.push(`name=${JSON.stringify(pick(['Card', 'Badge', 'Row']))}`)
    if (chance(0.2)) props.push(`text=${JSON.stringify(pick(STRINGS))}`)
    if (chance(0.15)) props.push(`size={${12}}`)
    if (chance(0.2)) props.push(`flag`)
    if (chance(0.1)) props.push(`value={count}`)
    if (chance(0.1)) props.push(`{...{ role: 'note' }}`)
    if (chance(0.1) && depth > 0) props.push(`item={${expr(depth - 1)}}`)
    return props.join(' ')
  }

  const children = (depth: number): string => {
    const parts: string[] = []
    const count = Math.floor(next() * 3)
    for (let index = 0; index < count; index++) {
      parts.push(child(depth))
    }
    return parts.join('')
  }

  const child = (depth: number): string => {
    if (depth <= 0) return pick(['text', ' ', '{title}', '{count}', '123', ''])
    const kind = Math.floor(next() * 10)
    if (kind <= 2) return `<${pick(TAGS)} ${propList(depth - 1)}>${chance(0.5) ? pick(STRINGS) : ''}</${pick(TAGS)}>`
    if (kind === 3) return `<${pick(COMPONENTS)} ${propList(depth - 1)}>${children(depth - 1)}</${pick(COMPONENTS)}>`
    if (kind === 4) return `{items.map((item) => <li key={item.label}>{item.label}</li>)}`
    if (kind === 5) return `{items.map((item) => { return <${pick(TAGS)}>{item.label}</${pick(TAGS)}> })}`
    if (kind === 6) return `{dark ? <${pick(TAGS)} className="bg-black" /> : <${pick(COMPONENTS)} />}`
    if (kind === 7) return `{active && <${pick(TAGS)} className="opacity-100" />}`
    if (kind === 8) return `{${expr(depth - 1)}}`
    return `<${pick(TAGS)} ${propList(depth - 1)} />`
  }

  const element = (depth: number): string => {
    const kind = Math.floor(next() * 6)
    if (kind <= 1) {
      const tag = pick(TAGS)
      return `<${tag} ${propList(depth)}>${children(depth)}</${tag}>`
    }
    if (kind <= 3) {
      const component = pick(COMPONENTS)
      return `<${component} ${propList(depth)}>${children(depth)}</${component}>`
    }
    if (kind === 4) return `<>${children(depth)}</>`
    return `<${pick(['div', 'Frame'])} className="${pick(CLASSES)}">${child(depth)}</${pick(['div', 'Frame'])}>`
  }

  const moduleConsts = (): string =>
    [
      `const title = ${JSON.stringify(pick(STRINGS))}`,
      `const count = ${Math.floor(next() * 10)}`,
      `const active = ${next() < 0.5}`,
      `const dark = ${next() < 0.5}`,
      `const fallback = ${JSON.stringify(pick(STRINGS))}`,
      `const label = "${pick(CLASSES)}"`,
      `const items = [{ label: "a" }, { label: "b" }]`,
      `const rest = { role: "note", style: { color: "red" } }`
    ]
      .filter(() => chance(0.7))
      .join('\n')

  const componentDef = (name: string, depth: number): string =>
    `function ${name}(${pick(['', 'props', ''])}) {\n  return ${element(depth)}\n}`

  const source = (index: number): string => {
    if (index % 13 === 12) return broken(index)
    const body = element(2 + Math.floor(next() * 2))
    const kind = Math.floor(next() * 6)
    const components = [componentDef('Frame', 2), componentDef('Card', 1), componentDef('Text', 0)]
      .filter((_, position) => position === 0 || chance(0.6))
      .join('\n')
    if (kind === 0) return `${moduleConsts()}\n${components}\nexport default function Page() {\n  return ${body}\n}`
    if (kind === 1) return `${moduleConsts()}\nconst Page = () => ${body}\nexport default Page`
    if (kind === 2) return `${moduleConsts()}\n${components}\n${body}\n`
    if (kind === 3) {
      const arrow = `<${pick(COMPONENTS)} className="${pick(CLASSES)}" />`
      return `${moduleConsts()}\nexport const Card = () => ${arrow}\nexport const Page = () => ${body}`
    }
    if (kind === 4) return `${moduleConsts()}\nfunction Page() {\n  if (active) {\n    return ${body}\n  }\n  return <div>other</div>\n}\nexport default Page`
    const name = pick(COMPONENTS)
    return `${moduleConsts()}\nconst ${name} = (props) => ${body}\nexport default ${name}`
  }

  const broken = (index: number): string => {
    const sample = source(index + 1)
    const at = Math.floor(next() * Math.max(1, sample.length))
    const kind = Math.floor(next() * 5)
    if (kind === 0) return sample.slice(0, at)
    if (kind === 1) return `${sample.slice(0, at)}<${sample.slice(at)}`
    if (kind === 2) return sample.replace('return', 'retrun')
    if (kind === 3) return `${sample.slice(0, at)}}${sample.slice(at)}`
    return sample.replace('className', 'class="broken')
  }

  return { source }
}

const HAND: string[] = [
  fixture('login-page.tsx'),
  fixture('paper-tailwind.tsx'),
  '<div />',
  '<div className="p-4">text</div>',
  'export default () => <Frame name="Card"><Text text="hi" /></Frame>',
  'export default function Page() { return <> <A /> <B size={12} /> </> }',
  '<div style={{ width: 320, height: 200 }}>styled</div>',
  'const x = 1; export default () => <div prop={x} other="a" />',
  'export default () => <img src="a.png" alt="a" />',
  'export default () => <input placeholder="name" />',
  'export default () => <ul>{[1, 2].map((n) => <li key={n}>{n}</li>)}</ul>',
  'export default () => <><Comp a={<span />} /></>',
  'export default () => <ns.Item />',
  'export default () => <div>{unknown}</div>',
  'export default () => <div>{`tpl ${1 + 1}`}</div>',
  'export default () => <div style="width: 10px; color: red" />',
  'export default () => <div className={cn("flex", active && "gap-2")} />',
  'export default () => { if (unknown) { return <div /> } return <span /> }',
  'function Card({ title = "x" }) { return <div>{title}</div> } export default Card',
  'export default () => <div>{items.map(({ label }) => <p>{label}</p>)}</div>',
  'const base = "p-4"\nexport default () => <div className={base + " flex"}><Child title="x" /></div>',
  'export default ({ size = 4 }) => <div className={`p-${size} gap-2`} />',
  '',
  'this is not code',
  '// only a comment',
  '<div><span></div>',
  'export default 42'
]

const out: string[] = []
const line = (source: string): string =>
  JSON.stringify({ fn: 'runJsxSource', args: [source] })
for (const source of HAND) out.push(line(source))

const { source } = generator(20261221)
for (let index = 0; index < 340; index++) out.push(line(source(index)))
console.log(out.join('\n'))
