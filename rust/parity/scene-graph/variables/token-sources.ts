/**
 * Hand-written S3 token-source scripts: links read from the document node's plugin data, rekeyed
 * onto renamed variables and modes, and written back with paths that are not relative dropped.
 */
type Op = Record<string, unknown>

const PLUGIN = 'pairdraw'
const entry = (value: string, key = 'tokenSources', pluginId = PLUGIN) => ({ pluginId, key, value })
const stored = (value: unknown) => entry(JSON.stringify(value))
const seed = (pluginData: unknown[]): Op => ({
  op: 'updateNode',
  id: '0:1',
  changes: { pluginData }
})
const read: Op = { op: 'readTokenSources' }
const root: Op = { op: 'getNode', id: '0:1' }

const link = (extra: object = {}) => ({
  id: 'L1',
  kind: 'css',
  name: 'tokens.css',
  snapshot: { 'old:1': { 'old:m': 'sig-a' } },
  ...extra
})

/** Collection 0:3 "Brand" (modes 0:4, 0:5 "Dark"), variables size 0:6 and color 0:7. */
const SETUP: Op[] = [
  { op: 'createCollection', name: 'Brand' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 1 },
  { op: 'createVariable', name: 'color', type: 'STRING', collectionId: '0:3', value: 'x' }
]

const LINKS: unknown[] = [
  link(),
  link({ path: 'styles/tokens.css', syncedAt: '2026-12-10T18:00:00Z', extra: 1 }),
  link({ path: '/abs' }),
  link({ path: 'C:\\x' }),
  link({ path: '~/x' }),
  link({ path: 'file:x' }),
  link({ path: '' }),
  link({ path: 'a'.repeat(1025) }),
  link({ path: 'a/b:c' }),
  link({ syncedAt: '2026-12-10' }),
  link({ syncedAt: '2026-12-10 18:00:00.123456789 +07:30' }),
  link({ syncedAt: '2026-12-10T18:00:00+0730' }),
  link({ syncedAt: '2026-12-10T18:00:00+07' }),
  link({ syncedAt: '2026-12-10T18:00:00+07:' }),
  link({ syncedAt: '2026-12-32T18:00:00Z' }),
  link({ id: '' }),
  link({ id: 'x'.repeat(64) }),
  link({ id: 'x'.repeat(65) }),
  link({ kind: 'scss' }),
  link({ name: 'n'.repeat(257) }),
  link({ name: '' }),
  link({ snapshot: { a: { b: 1 } } }),
  link({ snapshot: [{ 0: 's' }] }),
  link({ snapshot: { __proto__x: {}, constructor: { m: 's' }, 2: { 1: 'b', 0: 'a' } } }),
  link({ names: { a: 'Brand/size' }, currentNames: { a: 'Brand/size' }, modes: { Brand: { m: 'Dark' } } }),
  link({ names: { a: 1 } }),
  link({ modes: { Brand: 'Dark' } }),
  { id: 'L', kind: 'dtcg', name: 'x' },
  null,
  'text',
  [1]
]

const stateOps = [read, root, { op: 'variablesState' }]
const s = (name: string, ops: Op[]) => ({ name, ops: [...SETUP, ...ops, ...stateOps] })

export const TOKEN_SOURCE_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  s('token sources read', [
    read,
    ...LINKS.flatMap((value) => [seed([stored([value])]), read]),
    seed([stored(LINKS)]),
    read,
    seed([entry('not json')]),
    read,
    seed([entry('{"a":1}')]),
    read,
    seed([entry(JSON.stringify(link()), 'tokenSources', 'figma-plugin'), entry('[]', 'other')]),
    read,
    seed([entry('[]', 'tokenSources', 'figma-plugin'), stored([link({ id: 'second' })])]),
    read,
    seed([entry(JSON.stringify([link({ id: 'legacy' })]), 'tokenSources', 'open-pencil')]),
    read,
    seed([stored([link({ id: 'A' })]), stored([link({ id: 'B' })])]),
    read
  ]),
  s('token sources write', [
    { op: 'setTokenSources', sources: [] },
    root,
    seed([entry('keep', 'other'), stored([link()]), entry('x', 'k', 'another')]),
    { op: 'setTokenSources', sources: [link({ id: 'A' }), link({ id: 'B', path: 'ok.css' })] },
    root,
    read,
    {
      op: 'setTokenSources',
      sources: [link({ id: 'A' }), link({ id: 'B', path: 'ok.css' }), link({ id: 'C' }), link({ id: 'D' }), link({ id: 'E' })],
      paths: ['/abs', 'C:/x', 'rel/x.css', null, 3]
    },
    root,
    read,
    { op: 'setTokenSources', sources: [] },
    root,
    read,
    { op: 'setTokenSources', sources: 'nope' },
    { op: 'setTokenSources' }
  ]),
  s('token sources rekey', [
    { op: 'createCollection', name: 'Other' },
    { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:8', value: 1 },
    { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:8', value: 2 },
    { op: 'createCollection', name: '' },
    { op: 'createVariable', name: 'blank', type: 'FLOAT', collectionId: '0:12', value: 1 },
    {
      op: 'rekeyTokenSources',
      sources: [
        link(),
        link({ names: { 'old:1': 'Brand/size' } }),
        link({ names: { 'old:1': 'Brand/size', 'old:2': 'Brand/gone' }, currentNames: { 'old:1': 'Brand/color' } }),
        link({
          snapshot: { 'old:1': { 'old:m': 'a', 'old:d': 'b', 'old:x': 'c' }, 'old:2': { 'old:m': 'z' }, '0:6': { 'old:d': 'y' } },
          names: { 'old:1': 'Brand/size', 'old:2': 'Brand/color', 'old:3': 'Brand/none' },
          modes: { Brand: { 'old:m': 'Mode 1', 'old:d': 'Dark', 'old:x': 'Missing' }, Other: { 'old:m': 'Mode 1' } }
        }),
        link({ snapshot: { 'old:1': { 'old:m': 'a' } }, names: { 'old:1': 'Other/size' }, modes: { Other: { 'old:m': 'Mode 1' } } }),
        link({ snapshot: { 'old:1': { 'old:m': 'a' } }, currentNames: { 'old:1': '/blank' }, modes: { '': { 'old:m': 'Mode 1' } } }),
        link({ names: { 'old:1': 'Brand/size' }, path: 'p.css', syncedAt: '2026-12-10T18:00:00Z', extra: true }),
        link({ names: {}, currentNames: { 'old:1': 'Brand/size' } }),
        link({ currentNames: {}, names: { 'old:1': 'Brand/size' } }),
        link({ snapshot: { 'old:1': { 'old:m': 'a' }, 'old:2': { 'old:m': 'b' } }, names: { 'old:1': 'Brand/size', 'old:2': 'Brand/size' } }),
        link({ snapshot: {}, names: { 'old:1': 'Brand/size' }, modes: {} })
      ]
    },
    { op: 'updateVariable', id: '0:6', mutator: 'rename', name: 'renamed' },
    { op: 'rekeyTokenSources', sources: [link({ names: { 'old:1': 'Brand/size' }, currentNames: { 'old:1': 'Brand/renamed' } })] },
    { op: 'rekeyTokenSources', sources: [3] },
    { op: 'rekeyTokenSources', sources: {} }
  ])
]

const GENERATED_NAMES = ['Brand/size', 'Brand/color', 'Brand/gone', 'Other/size', 'x']
const GENERATED_MODES = ['Mode 1', 'Dark', 'Missing']

/** Fixed-seed token-source scripts: random links rekeyed, written and read back. */
export function generateTokenSourceScripts(
  seed: number,
  count: number,
  rand: (seed: number) => () => number
): Op[][] {
  const next = rand(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(next() * list.length)] as T
  const ids = ['old:1', 'old:2', 'old:3', '0:6', '0:7']
  const modeIds = ['old:m', 'old:d', '0:4', '0:5']
  const record = <T>(keys: readonly string[], value: () => T) =>
    Object.fromEntries(keys.filter(() => next() < 0.5).map((key) => [key, value()]))
  const randomLink = (index: number) => ({
    id: `L${index}`,
    kind: pick(['css', 'folder', 'dtcg']),
    name: pick(['a.css', 'tokens', '']),
    ...(next() < 0.3 ? { path: pick(['x.css', '/abs', 'c:/x', 'dir/y.json']) } : {}),
    snapshot: record(ids, () => record(modeIds, () => pick(['s1', 's2']))),
    ...(next() < 0.7 ? { names: record(ids, () => pick(GENERATED_NAMES)) } : {}),
    ...(next() < 0.4 ? { currentNames: record(ids, () => pick(GENERATED_NAMES)) } : {}),
    ...(next() < 0.6 ? { modes: record(['Brand', 'Other'], () => record(modeIds, () => pick(GENERATED_MODES))) } : {})
  })
  const scripts: Op[][] = []
  for (let i = 0; i < count; i++) {
    const sources = Array.from({ length: 1 + Math.floor(next() * 3) }, (_, index) => randomLink(index))
    scripts.push([
      ...SETUP,
      { op: 'createCollection', name: 'Other' },
      { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:8', value: 1 },
      { op: 'rekeyTokenSources', sources },
      { op: 'setTokenSources', sources },
      ...stateOps
    ])
  }
  return scripts
}
