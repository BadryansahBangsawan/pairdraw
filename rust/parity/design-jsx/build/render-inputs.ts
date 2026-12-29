/**
 * Builds the input corpus for `design-jsx-transform-rs` and `design-jsx-render-rs`: every JSX
 * snippet in the design-jsx tests, the design-authoring references and the JSX renderer docs,
 * plus hand cases for every branch and error of `transform.ts` and `render.ts`, plus seeded
 * random JSX.
 *
 * - TS test files: parse with sucrase (typescript) and acorn, keep every string or template
 *   literal without expressions that looks like JSX. A template literal whose text only becomes
 *   JSX at run time (`${…}` interpolation) is not a snippet; the hand cases cover those shapes.
 * - Markdown: fenced blocks tagged `jsx` or `tsx` (or `ts` holding a JSX element).
 * - Output: `transform-inputs.jsonl` and `render-inputs.jsonl`, one
 *   `{"fn": name, "args": [script]}` per line, `script` a JSON string as the drivers take it.
 *
 * Run from the worktree root:
 *   node --import=$(sh rust/parity/node-tools.sh) rust/parity/design-jsx/build/render-inputs.ts
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { parse } = require('../../../../packages/design-jsx/node_modules/acorn/dist/acorn.js')
const { transform } = require('../../../../packages/design-jsx/node_modules/sucrase/dist/index.js')

const ROOT = fileURLToPath(new URL('../../../../', import.meta.url))

const TEST_DIR = join(ROOT, 'packages/core/tests/design-jsx')
const MARKDOWN = [
  'skills/pairdraw/references/design-authoring.md',
  'packages/docs/reference/design-authoring.md',
  'packages/docs/programmable/jsx-renderer.md',
  'packages/docs/programmable/native-api.md',
  'packages/docs/user-guide/checking-designs.md'
].map((path) => join(ROOT, path))

const looksLikeJSX = (text: string): boolean => {
  const trimmed = text.trim()
  if (trimmed.length === 0) return false
  if (trimmed.startsWith('<')) return true
  return /<[A-Za-z_$][\w$.-]*(\s|\/?>)/.test(trimmed) && /\breturn\b/.test(trimmed)
}

/** Every JSX-looking string and expression-free template literal in one TS source. */
function snippetsFromTest(file: string): string[] {
  const source = readFileSync(file, 'utf8')
  const { code } = transform(source, { transforms: ['typescript'], filePath: file })
  const program = parse(code, { ecmaVersion: 'latest', sourceType: 'module' })
  const found: string[] = []
  const visit = (node: unknown): void => {
    if (node === null || typeof node !== 'object') return
    const record = node as Record<string, unknown>
    if (record.type === 'Literal' && typeof record.value === 'string') {
      if (looksLikeJSX(record.value)) found.push(record.value)
    } else if (record.type === 'TemplateLiteral') {
      const expressions = record.expressions as unknown[]
      const quasis = record.quasis as { value: { cooked?: string } }[]
      if (expressions.length === 0) {
        const cooked = quasis[0]?.value.cooked
        if (typeof cooked === 'string' && looksLikeJSX(cooked)) found.push(cooked)
      }
    }
    for (const [key, value] of Object.entries(record)) {
      if (key === 'loc' || key === 'start' || key === 'end' || key === 'range') continue
      if (Array.isArray(value)) for (const item of value) visit(item)
      else if (value && typeof value === 'object') visit(value)
    }
  }
  visit(program)
  return found
}

/** JSX fenced blocks in one Markdown file. */
function snippetsFromMarkdown(file: string): string[] {
  const lines = readFileSync(file, 'utf8').split('\n')
  const found: string[] = []
  for (let i = 0; i < lines.length; i++) {
    const fence = /^```(\w*)\s*$/.exec(lines[i] ?? '')
    if (!fence) continue
    const lang = fence[1] ?? ''
    const body: string[] = []
    i++
    while (i < lines.length && !/^```\s*$/.test(lines[i] ?? '')) {
      body.push(lines[i] ?? '')
      i++
    }
    const text = body.join('\n').trim()
    if (lang === 'jsx' || lang === 'tsx' || (lang === 'ts' && /<[A-Z][\w.]*[\s/>]/.test(text))) {
      if (looksLikeJSX(text)) found.push(text)
    }
  }
  return found
}

/** A small deterministic generator; `Math.random` never runs in a recording. */
function seededRandom(seed: number): () => number {
  let state = seed >>> 0
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0
    return state / 0x100000000
  }
}

const COLORS = ['#ff0000', '#0f0', 'rebeccapurple', 'rgb(1, 2, 3)', '#11223344']
const NAMES = ['Card', 'Row', 'Item', 'Ünïcode', 'a "quoted" name', "it's"]
const SIZES = ['12', '40', '0.5', '3']
const TEXTS = ['hello', 'Hi & bye', 'line one\nline two', 'ünïcode', '<not a tag>', 'a {b} c']

function randomJSX(random: () => number, depth: number): string {
  if (depth <= 0 || random() < 0.3) return (TEXTS[Math.floor(random() * TEXTS.length)] ?? 'x')
  const pick = <T,>(items: T[]): T => items[Math.floor(random() * items.length)] as T
  const roll = random()
  if (roll < 0.12) return `<Frame name="frag">${randomJSX(random, depth - 1)}</Frame>`
  if (roll < 0.24) {
    return `<>${randomJSX(random, depth - 1)}${randomJSX(random, depth - 1)}</>`
  }
  if (roll < 0.4) {
    const size = pick(SIZES)
    return `<Rectangle w={${size}} h={${Number(size) + 1}} name=${JSON.stringify(pick(NAMES))} bg="${pick(COLORS)}" />`
  }
  if (roll < 0.52) {
    return `<Text name=${JSON.stringify(pick(NAMES))} color={solid("${pick(COLORS)}")}>${randomJSX(random, depth - 1)}</Text>`
  }
  if (roll < 0.6) {
    return `<Ellipse w={${pick(SIZES)}} fill={linearGradient([["#fff", 0], ["#000", 1]], { opacity: 0.5 })} />`
  }
  if (roll < 0.68) {
    return `<Frame w="hug" gap={${pick(SIZES)}} padding={[${pick(SIZES)}, ${pick(SIZES)}]}>{[1, 2].map((i) => <Text key={i}>{i}</Text>)}</Frame>`
  }
  const children = Array.from({ length: Math.floor(random() * 4) }, () => randomJSX(random, depth - 1)).join('')
  const props = random() < 0.4 ? ` w={${pick(SIZES)}} flex="row"` : ''
  return `<Frame name="F${Math.floor(random() * 100)}"${props}>${children}</Frame>`
}

function randomPrograms(count: number): string[] {
  const random = seededRandom(20261212)
  const found: string[] = []
  for (let i = 0; i < count; i++) {
    const jsx = randomJSX(random, 1 + Math.floor(random() * 4))
    const roll = random()
    if (roll < 0.6) found.push(jsx)
    else if (roll < 0.8) found.push(`const n = ${Math.floor(random() * 9)}\nreturn <Frame w={n}>${jsx}</Frame>`)
    else found.push(`const items = ['a', 'b']\nreturn <Frame>{items.map((item) => <Text key={item}>{item}</Text>)}</Frame>`)
  }
  return found
}

/** Every branch and error of `transform.ts`, `render.ts` and `buildComponent`'s comment scan. */
const HAND_CASES = [
  // Held-out failures found by the gate: report the same message the TS driver does.
  '<Frame w={10} h={10} bg={shader({ components: [{ type: \'Swirl\' }], structurXVersion: 2 })} />',
  'const0n = 6\nreturn <Frame w={n}><Rectangle w={3} h={4} /></Frame>',
  "<Frame bg={designVar('Theme'- 'Page')} p={designVar('Density', 'Page')} />",
  '<Frame>{a <0b && <Text>yes</Text>}</Frame>',
  "<Frame mode={designMode('Twin',-'Mode 1')} />",
  '<InstanceZof="Button" Variant="Secondary" State="Default" />',
  '<Button.RooT>ok</Button.Root>',
  "const space = defineVars('Space', { Base: 4 }, { mode: 'Default' })\nconst roomy = defineMode(space, 'Roomy', { aase: 8 })\nreturn <Frame name=\"Card\" flex=\"col\" mode={roomy} p={space.Base} />",

  '<Frame />',
  '<Frame w={1} />',
  '<Frame /><Frame />',
  '<Frame><Text>hi</Text></Frame>',
  'const size = 40\nreturn <Frame w={size} />',
  'const size = 40;\nreturn <Frame w={size} />;',
  'const size = 40',
  'const f = () => { return <Frame /> }',
  'return null',
  'return <Frame />',
  'return (<Frame />)',
  '',
  '   ',
  '\n\n  \n<Frame />',
  '\n\n<Frame />\n\n',
  '<>a</>',
  '<><Frame /></>',
  '<Frame>{a < b}</Frame>',
  '<Frame>{a < b && <Text>yes</Text>}</Frame>',
  '<Frame>{/* a comment */}</Frame>',
  '<Frame>{/* a comment */}<Text>x</Text></Frame>',
  '<Frame><!-- an html comment --></Frame>',
  '<!-- between statements --><Frame />',
  '<Frame name="a<!-- b -->c" />',
  '<Frame>{"<!-- kept -->"}</Frame>',
  '<Frame>\\n  text with \\n newlines  </Frame>',
  '<Text>`backtick {brace}`</Text>',
  '<Frame>{`tpl ${1 + 1}`}</Frame>',
  '<Frame w={1} // trailing comment\n />',
  '<Frame w={1 /* block */} />',
  '<Frame w="string" h={`tpl`} />',
  '<Frame w={1n} />',
  '<Frame w={Infinity} h={NaN} />',
  '<Frame w={-0} />',
  '<Frame bg={solid("#ff0000")} />',
  '<Frame bg={solid("#ff0000", { bogus: true })} />',
  '<Frame bg={solid()} />',
  '<Frame bg={linearGradient([["#fff", 0], ["#000", 1]])} />',
  '<Frame bg={linearGradient([["#fff"]])} />',
  '<Frame bg={dropShadow({ x: 1, y: 2, blur: 3 })} />',
  '<Frame bg={layerBlur({ radius: 4 })} />',
  '<Frame bg={noise({ noiseType: "monotone" })} />',
  '<Frame bg={shader([{ type: "Aurora" }])} />',
  '<Frame bg={shaderSource("@directive fn mainImage", { uniforms: { u: 1 } })} />',
  '<Frame bg={designVar("Brand", "colour")} />',
  '<Frame bg={ref("card")} />',
  '<Frame>{defineVars("Theme", { bg: "#fff" })}</Frame>',
  '<Frame>{defineMode("Dark")}</Frame>',
  '<Frame>{property("Title", "hello")}</Frame>',
  '<Frame flex="row" gap={12} padding={[4, 8]} rounded={6} />',
  '<Frame w="hug" h="fill" />',
  '<Frame w="bad" h={true} />',
  '<Text fontSize={14} fontWeight={600}>hi</Text>',
  '<Span>span</Span><Paragraph>para</Paragraph>',
  '<Button.Root>ok</Button.Root>',
  '<Instance component="Card" State="On" />',
  '<svg><path d="M0 0 L1 1" /></svg>',
  '<Icon name="star" size={16} />',
  'const name: string = "Wrapped"\nreturn <Frame name={name} />',
  'const days: string[] = ["Mo", "Tu"]\nreturn <Frame>{days.map((day) => <Text key={day}>{day}</Text>)}</Frame>',
  'if (true) { return <Frame /> }',
  'return <Frame>{(() => { const days = ["Mo"]; return days.map((day) => <Text>{day}</Text>) })()}</Frame>',
  'return <Frame>{true ? <Text>a</Text> : <Text>b</Text>}</Frame>',
  'return <Frame>{undefined}{null}{false}{0}{""}</Frame>',
  'return <Frame>{{ a: 1 }}</Frame>',
  '<Frame w={1 / 0} h={0 / 0} />',
  '<Frame w={2 ** 10} h={1e21} />',
  '<Frame name="emoji 😀" />',
  '<Frame>😀</Frame>',
  '<Frame>&amp; &lt; &gt;</Frame>',
  '<Frame>\u00a0non breaking\u00a0</Frame>',
  '<MyComponent prop={1} />',
  'return <Frame>{Array.from({ length: 3 }, (_, i) => <Rectangle key={i} w={i} />)}</Frame>',
  'return <Frame>{items.map(({ id, label }) => <Text key={id}>{label.toUpperCase()}</Text>)}</Frame>',
  'const a = 1\nconst b = 2\nconst c = a + b\nreturn <Text>{c}</Text>',
  '/* leading block */\nreturn <Frame />',
  '// leading line\nreturn <Frame />',
  'return <Frame w={1}>{\n  // comment inside braces\n  null\n}</Frame>',
  '<Frame>text</Frame>;',
  'return\n<Frame />',
  'return (<>\n<Frame />\n</>\n)',
  'export default <Frame />',
  '<>',
  '<Frame>',
  '<Frame></Text>',
  'not jsx at all',
  'const x = "<Frame />"',
  'return `<Frame />`',
  'return <Frame>{`<Text>${1}</Text>`}</Frame>',
  'return <Frame w={someUndefinedVariable} />',
  'return <Frame>{(() => { throw new Error("boom") })()}</Frame>',
  'return <Frame>{null.property}</Frame>',
  'return <div />',
  'return <Frame style={{ color: "red" }} />',
  'return <Frame unknownProp={1} />',
  'return <Frame w={"120"} />',
  'return <Frame bg={"not a colour"} />',
  'return <svg fill="none" strokeWidth="2" />',
  'return <Frame>{[<Text key="a">a</Text>, <Text key="b">b</Text>]}</Frame>',
  'return <Frame>{Array.from({ length: 2 }, (_, i) => <Frame key={i} name={`n${i}`} />)}</Frame>',
  'return <Frame name={"a" + "b"} w={[10, 20][0]} />',
  'return <Frame>{items.map((item) => (\n  <Text key={item.id}>\n    {item.label}\n  </Text>\n))}</Frame>',
  'return <Frame>{(() => {\n  const days = ["Mo", "Tu"]\n  return days.map((day) => <Text name={day}>{day}</Text>)\n})()}</Frame>',
  'return <Frame>{condition ? <Text>a</Text> : null}</Frame>',
  'return <Frame>{condition && <Text>a</Text>}</Frame>',
  'return <Frame>{list.length > 0 && <Text>{list.length}</Text>}</Frame>',
  // A tag name carrying a dash: sucrase writes it as `Frame - name` and the engine refuses the
  // assignment, with V8's wording (`Invalid left-hand side in assignment`).
  '<Frame-name="F58"><Frame w="hug" gap={3} padding={[0.5, 0.5]}>{[1, 2].map((i) => <Text key={i}>{i}</Text>)}</Frame></Frame>'
]

const sources: string[] = []
const seen = new Set<string>()
const add = (text: string): void => {
  if (seen.has(text)) return
  seen.add(text)
  sources.push(text)
}

for (const file of readdirSync(TEST_DIR).sort()) {
  if (file.endsWith('.test.ts')) for (const text of snippetsFromTest(join(TEST_DIR, file))) add(text)
}
for (const file of MARKDOWN) for (const text of snippetsFromMarkdown(file)) add(text)
for (const text of HAND_CASES) add(text)
for (const text of randomPrograms(80)) add(text)

const SCRIPTS_SEED = 20261212
const scripts = sources.map((source) => JSON.stringify({ source }))
const programs = sources.map((source) => JSON.stringify({ source, mode: 'program' }))
const invalid = [
  '',
  '{}',
  '{"source": 1}',
  '{"mode": "program"}',
  '{"source": "<Frame />", "mode": "other"}',
  'not json'
]

const write = (path: string, lines: string[]): void => {
  writeFileSync(path, lines.join('\n') + '\n')
  console.log(`${path}: ${lines.length}`)
}

write(
  join(ROOT, 'rust/parity/design-jsx/transform-inputs.jsonl'),
  [
    ...scripts.map((script) => JSON.stringify({ fn: 'runTransformScript', args: [script] })),
    ...programs.map((script) => JSON.stringify({ fn: 'runTransformScript', args: [script] })),
    ...invalid.map((script) => JSON.stringify({ fn: 'runTransformScript', args: [script] }))
  ]
)
write(
  join(ROOT, 'rust/parity/design-jsx/render-inputs.jsonl'),
  [
    ...sources.map((source) =>
      JSON.stringify({ fn: 'runRenderScript', args: [JSON.stringify({ source, seed: SCRIPTS_SEED })] })
    ),
    ...invalid.map((script) => JSON.stringify({ fn: 'runRenderScript', args: [script] }))
  ]
)
