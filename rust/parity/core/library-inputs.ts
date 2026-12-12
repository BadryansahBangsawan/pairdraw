/**
 * Writes the recording inputs of `core-library-revision-rs` (`rust/parity/core/library.ts`) as
 * JSON lines on stdout: the hand cases per op, then fixed-seed variations.
 *
 *     node --import=<tsx> rust/parity/core/library-inputs.ts > rust/core-library-revision-rs/inputs.jsonl
 */
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { serializeLibraryRevision } from '../../../packages/core/src/library/serialization.ts'
import { createLibraryRevision } from '../../../packages/core/src/library/revision.ts'

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runLibraryScript', args: [JSON.stringify(ops)] }))

const map = (entries: [unknown, unknown][]) => ({ $map: entries })
const bytes = (...values: number[]) => ({ $bytes: values })
const PNG = bytes(137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13)

const node = (id: string, overrides: Record<string, unknown> = {}) => ({
  id,
  type: 'RECTANGLE',
  parentId: null,
  childIds: [],
  source: { id: null },
  name: `Node ${id}`,
  x: 0,
  y: 0,
  width: 10,
  height: 10,
  ...overrides
})

function revision(overrides: Record<string, unknown> = {}) {
  return {
    manifest: {
      schemaVersion: 1,
      libraryId: 'lib.one',
      name: 'Library One',
      revisionId: 'rev-1',
      previousRevisionId: null,
      publishedAt: '2026-01-01T00:00:00.000Z',
      description: '',
      assets: [
        {
          key: 'Button',
          type: 'COMPONENT',
          name: 'Button',
          description: '',
          sourceNodeId: '0:3',
          contentHash: 'abc123'
        }
      ],
      ...(overrides.manifest as object)
    },
    graph: {
      rootId: '0:1',
      nodes: map([
        ['0:1', node('0:1', { type: 'ROOT' })],
        ['0:3', node('0:3', { childIds: ['0:4'] })]
      ]),
      images: map([['hash-1', PNG]]),
      variables: map([
        [
          '0:5',
          { id: '0:5', collectionId: '0:6', valuesByMode: { '0:7': 8 } }
        ]
      ]),
      variableCollections: map([
        ['0:6', { id: '0:6', modes: [{ modeId: '0:7', name: 'Light' }], variableIds: ['0:5'] }]
      ]),
      activeMode: map([['0:6', '0:7']]),
      documentColorSpace: 'srgb',
      ...(overrides.graph as object)
    }
  }
}

// encodeStoredLibraryRevision
script([{ op: 'encodeStoredRevision', revision: revision() }])
script([{ op: 'encodeStoredRevision', revision: revision({ graph: { nodes: map([]) } }) }])
script([
  {
    op: 'encodeStoredRevision',
    revision: revision({
      graph: {
        images: map([
          ['hash-2', bytes()],
          ['hash-3', bytes(1, 2, 3)]
        ])
      }
    })
  }
])
script([
  {
    op: 'encodeStoredRevision',
    revision: revision({
      manifest: { name: 'Name with $pairdrawType and $bytes keys' },
      graph: { rootId: '0:1', activeMode: map([]) }
    })
  }
])
script([
  {
    op: 'encodeStoredRevision',
    revision: revision({
      graph: { nodes: map([['0:9', node('0:9', { $pairdrawType: 'pairdraw/map' })]]) }
    })
  }
])
script([{ op: 'encodeStoredRevision', revision: {} }])
script([{ op: 'encodeStoredRevision' }])

// deserializeLibraryRevision: real graphs serialized, node objects as parity markers
function deserializeCase(names: string[], withVariables = false) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0] ?? graph.addPage('Page')
  for (const [index, name] of names.entries()) {
    const node = graph.createNode('FRAME', page.id, { name, width: 20 + index, height: 10 })
    graph.createNode('RECTANGLE', node.id, { name: `${name} child`, width: 5, height: 5 })
  }
  // A revision also carries its variable tables; one round trip proves they survive the typed
  // graph as well as the node fields do.
  if (withVariables) {
    const collection = graph.createCollection('Theme')
    graph.createVariable('Size', 'FLOAT', collection.id, 8)
  }
  const manifest = revision().manifest
  const serialized = serializeLibraryRevision({ manifest, graph } as never)
  const nodes = serialized.graph.nodes as [string, unknown][]
  return {
    revision: {
      manifest,
      graph: {
        rootId: serialized.graph.rootId,
        nodes: nodes.map(([id, node]) => [id, JSON.parse(encode(node))]),
        images: serialized.graph.images.map(([hash, bytes]) => [hash, { $bytes: [...bytes] }]),
        variables: serialized.graph.variables,
        variableCollections: serialized.graph.variableCollections,
        activeMode: serialized.graph.activeMode,
        documentColorSpace: serialized.graph.documentColorSpace
      }
    }
  }
}
script([{ op: 'deserializeRevision', ...deserializeCase(['Frame']) }])
script([{ op: 'deserializeRevision', ...deserializeCase(['A', 'B', 'C']) }])
script([{ op: 'deserializeRevision', ...deserializeCase([]) }])
let deserializeSeed = 0x9e3779b9
const deserializeRandom = () => {
  deserializeSeed = (deserializeSeed + 0x6d2b79f5) | 0
  let t = Math.imul(deserializeSeed ^ (deserializeSeed >>> 15), 1 | deserializeSeed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
for (let round = 0; round < 300; round++) {
  const count = Math.floor(deserializeRandom() * 4)
  script([
    {
      op: 'deserializeRevision',
      ...deserializeCase(
        Array.from({ length: count }, (_, i) => (round % 5 === 0 ? '' : `S${round}-${i}`))
      )
    }
  ])
}

// serializeLibraryRevision from the typed graph (`serialize_typed_revision`). The typed graph
// writes its fields in canonical (sorted) order, so the input nodes are sorted too: the
// round-trip then compares the values, not the order a real graph happens to store.
function sortedKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortedKeys)
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value)
        .sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0))
        .map(([key, entry]) => [key, sortedKeys(entry)])
    )
  }
  return value
}
script([
  { op: 'roundTripRevision', revision: sortedKeys(deserializeCase(['Frame']).revision) }
])
script([
  { op: 'roundTripRevision', revision: sortedKeys(deserializeCase(['A', 'B', 'C']).revision) }
])
const roundTripImage = deserializeCase(['Pictured']).revision as {
  graph: { images: unknown[] }
}
roundTripImage.graph.images = [['h', { $bytes: [1, 2, 3] }]]
script([{ op: 'roundTripRevision', revision: sortedKeys(roundTripImage) }])
script([
  { op: 'roundTripRevision', revision: sortedKeys(deserializeCase(['Var'], true).revision) }
])

// serializeLibraryRevision
script([{ op: 'serializeRevision', revision: revision() }])
script([{ op: 'serializeRevision', revision: revision({ graph: { nodes: map([]) } }) }])
script([{ op: 'serializeRevision', revision: revision({ graph: { images: map([['h', bytes(1, 2, 3)]]) } }) }])
script([{ op: 'serializeRevision', revision: revision({ graph: { variables: map([]), variableCollections: map([]) } }) }])
script([{ op: 'serializeRevision', revision: revision({ graph: { activeMode: map([['c', 'm']]) } }) }])
script([{ op: 'serializeRevision', revision: {} }])
script([{ op: 'serializeRevision' }])

// decodeStoredLibraryValue
script([
  {
    op: 'decodeStoredValue',
    value: {
      $pairdrawType: 'pairdraw/map',
      entries: [
        ['a', { $pairdrawType: 'pairdraw/object', value: { x: 1 } }],
        ['b', bytes(1, 2, 3)],
        ['c', [{ $bytes: 'AQID' }]]
      ]
    }
  }
])
script([{ op: 'decodeStoredValue', value: { $bytes: 'AQID' } }])
script([{ op: 'decodeStoredValue', value: { $bytes: 'not base64!' } }])
script([{ op: 'decodeStoredValue', value: { $pairdrawType: 'pairdraw/map', entries: [] } }])
script([{ op: 'decodeStoredValue', value: [1, 'two', null, true] }])
script([{ op: 'decodeStoredValue' }])

// storedLibraryRevisionSchema
const stored = {
  manifest: revision().manifest,
  graph: {
    rootId: '0:1',
    nodes: [
      ['0:1', node('0:1', { type: 'ROOT' })],
      ['0:3', node('0:3')]
    ],
    images: [['hash-1', { $pairdrawType: 'pairdraw/object', value: {} }]],
    variables: [['0:5', { id: '0:5', collectionId: '0:6', valuesByMode: {} }]],
    variableCollections: [['0:6', { id: '0:6', modes: [], variableIds: [] }]],
    activeMode: [],
    documentColorSpace: 'srgb'
  }
}
script([{ op: 'parseStoredRevisionSchema', value: stored }])
script([
  {
    op: 'parseStoredRevisionSchema',
    value: { ...stored, graph: { ...stored.graph, documentColorSpace: 'cmyk' } }
  }
])
script([
  {
    op: 'parseStoredRevisionSchema',
    value: { ...stored, graph: { ...stored.graph, nodes: [['0:1', { id: '0:1' }]] } }
  }
])
script([
  {
    op: 'parseStoredRevisionSchema',
    value: { ...stored, manifest: { ...stored.manifest, schemaVersion: 2 } }
  }
])
script([
  {
    op: 'parseStoredRevisionSchema',
    value: { ...stored, manifest: { ...stored.manifest, extra: true }, graph: { ...stored.graph, extra: 1 } }
  }
])
script([{ op: 'parseStoredRevisionSchema', value: { $bytes: 'AQID' } }])

// librarySummarySchema and storedLibraryLatestManifestSchema
script([
  {
    op: 'parseLibrarySummarySchema',
    value: {
      libraryId: 'lib',
      name: 'Lib',
      latestRevisionId: 'rev',
      publishedAt: '2026-01-01T00:00:00.000Z',
      assetCount: 3
    }
  }
])
script([
  {
    op: 'parseLibrarySummarySchema',
    value: { libraryId: 'lib', name: 'Lib', latestRevisionId: 'rev', publishedAt: 'x', assetCount: -1 }
  }
])
script([
  {
    op: 'parseLibrarySummarySchema',
    value: { libraryId: 'lib', name: 'Lib', latestRevisionId: 'rev', publishedAt: 'x', assetCount: 1.5 }
  }
])
script([
  {
    op: 'parseLibrarySummarySchema',
    value: { libraryId: 'lib', name: 'Lib', latestRevisionId: 'rev', publishedAt: 'x' }
  }
])
script([
  {
    op: 'parseStoredLatestManifestSchema',
    value: {
      schemaVersion: 1,
      summary: {
        libraryId: 'lib',
        name: 'Lib',
        latestRevisionId: 'rev',
        publishedAt: 'x',
        assetCount: 0
      }
    }
  }
])
script([
  { op: 'parseStoredLatestManifestSchema', value: { schemaVersion: 1, summary: null } }
])
script([{ op: 'nope' }])
script([1])

// generated variations: fixed seed over manifest and node counts
let seed = 0x1b873593
function random(): number {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
for (let round = 0; round < 24; round++) {
  const count = Math.floor(random() * 4)
  const nodes = Array.from({ length: count }, (_, i) => [
    `0:${10 + i}`,
    node(`0:${10 + i}`, { width: random() * 100, name: random() < 0.5 ? '' : `N${i}` })
  ]) as [unknown, unknown][]
  const coded = revision({
    manifest: { name: `Lib ${round}`, revisionId: `rev-${round}` },
    graph: {
      nodes: map(nodes),
      images: map(round % 2 === 0 ? [['h', PNG]] : []),
      activeMode: map([])
    }
  })
  if (round % 2 === 0) script([{ op: 'encodeStoredRevision', revision: coded }])
  else
    script([
      {
        op: 'parseStoredRevisionSchema',
        value: { manifest: coded.manifest, graph: { ...stored.graph, nodes } }
      }
    ])
}

// more generated cases: serialize/encode over varied portable revisions and schema parses
for (let round = 0; round < 10; round++) {
  const count = 1 + Math.floor(random() * 3)
  const nodes = Array.from({ length: count }, (_, i) => [
    `n${i}`,
    node(`n${i}`, { name: round % 3 === 0 ? '' : `N${round}-${i}`, width: 1 + random() * 50 })
  ]) as [unknown, unknown][]
  const coded = revision({
    manifest: { name: `Round ${round}`, revisionId: `r-${round}` },
    graph: {
      nodes: map(nodes),
      images: map(round % 2 === 0 ? [['img', bytes(1, 2, round)]] : []),
      variables: map([['v', { id: 'v', collectionId: 'c', valuesByMode: {} }]]),
      variableCollections: map([['c', { id: 'c', modes: [], variableIds: ['v'] }]]),
      activeMode: map([['c', 'm']])
    }
  })
  script([{ op: 'serializeRevision', revision: coded }])
  script([{ op: 'encodeStoredRevision', revision: coded }])
  script([
    {
      op: 'parseStoredRevisionSchema',
      value: {
        manifest: coded.manifest,
        graph: {
          rootId: `n${round}`,
          nodes,
          images: [],
          variables: [],
          variableCollections: [],
          activeMode: [],
          documentColorSpace: round % 2 === 0 ? 'srgb' : 'display-p3'
        }
      }
    }
  ])
}

// 10 more hand-shaped cases, so the recording keeps the coverage the gate has seen
for (let round = 0; round < 10; round++) {
  const manifest = revision({ manifest: { name: `Extra ${round}`, revisionId: `x-${round}` } }).manifest
  script([{ op: 'encodeStoredRevision', revision: { manifest, graph: revision().graph } }])
  script([{ op: 'serializeRevision', revision: { manifest, graph: revision().graph } }])
}

// validateLibraryRevision: revisions the real publish builds, then one rule broken at a time
function portable(revision: { manifest: unknown; graph: SceneGraph }) {
  const serialized = serializeLibraryRevision(revision as never)
  return {
    manifest: serialized.manifest,
    graph: {
      rootId: serialized.graph.rootId,
      nodes: serialized.graph.nodes.map(([id, node]) => [id, JSON.parse(encode(node))]),
      images: serialized.graph.images.map(([hash, bytes]) => [hash, { $bytes: [...bytes] }]),
      variables: serialized.graph.variables,
      variableCollections: serialized.graph.variableCollections,
      activeMode: serialized.graph.activeMode,
      documentColorSpace: serialized.graph.documentColorSpace
    }
  }
}

async function publish(keys: string[]) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0] ?? graph.addPage('Page')
  for (const [index, key] of keys.entries()) {
    graph.createNode('COMPONENT', page.id, {
      name: key,
      componentKey: key,
      width: 40 + index,
      height: 20
    })
  }
  return portable(
    (await createLibraryRevision({
      graph,
      libraryId: 'lib.one',
      name: 'Library One',
      previousRevisionId: null,
      publishedAt: '2026-01-01T00:00:00.000Z',
      description: ''
    } as never)) as never
  )
}

const valid = await publish(['Button', 'Card'])
script([{ op: 'validateRevision', revision: valid }])
script([{ op: 'validateRevision', revision: await publish([]) }])
const mutate = (change: (revision: typeof valid) => void) => {
  const copy = structuredClone(valid)
  change(copy)
  script([{ op: 'validateRevision', revision: copy }])
}
mutate((revision) => {
  ;(revision.manifest as { assets: { contentHash: string }[] }).assets[0].contentHash = 'deadbeef'
})
mutate((revision) => {
  ;(revision.manifest as { assets: unknown[] }).assets.push(
    structuredClone((revision.manifest as { assets: unknown[] }).assets[0])
  )
})
mutate((revision) => {
  ;(revision.manifest as { assets: { type: string }[] }).assets[0].type = 'COMPONENT_SET'
})
mutate((revision) => {
  ;(revision.manifest as { assets: { sourceNodeId: string }[] }).assets[0].sourceNodeId = '9:999'
})
mutate((revision) => {
  ;(revision.manifest as { revisionId: string }).revisionId = 'nope'
})
// A renamed manifest member reads as `undefined`, which the canonical hash leaves out.
const renamedPrevious = structuredClone(valid)
const renamedManifest = renamedPrevious.manifest as Record<string, unknown>
delete renamedManifest.previousRevisionId
renamedManifest.p0eviousRevisionId = null
script([{ op: 'validateRevision', revision: renamedPrevious }])
// A null key reaches the mismatch message as `String(null)`; the cast breaks the field on purpose.
const nullKey = structuredClone(valid)
const nullAsset = nullKey.manifest.assets[0] as unknown as { key: unknown }
nullAsset.key = null
script([{ op: 'validateRevision', revision: nullKey }])
// An invalid key on the node reaches `assetKey` before the hash comparison.
const invalidKey = structuredClone(valid)
invalidKey.manifest.assets[0].key = 'é-bad'
const invalidNode = invalidKey.graph.nodes.find(
  ([, node]) => node.id === invalidKey.manifest.assets[0].sourceNodeId
)
if (invalidNode) invalidNode[1].componentKey = 'é-bad'
script([{ op: 'validateRevision', revision: invalidKey }])
for (let round = 0; round < 100; round++) {
  const count = 1 + Math.floor(deserializeRandom() * 3)
  script([
    {
      op: 'validateRevision',
      revision: await publish(
        Array.from({ length: count }, (_, i) => `K${round}-${i}`)
      )
    }
  ])
}


// createLibraryRevision: publish over real graphs, node objects as parity markers
function portableGraph(graph: SceneGraph) {
  const serialized = serializeLibraryRevision({ manifest: revision().manifest, graph } as never).graph
  return {
    rootId: serialized.rootId,
    nodes: serialized.nodes.map(([id, node]) => [id, JSON.parse(encode(node))]),
    images: serialized.images.map(([hash, bytes]) => [hash, { $bytes: [...bytes] }]),
    variables: serialized.variables,
    variableCollections: serialized.variableCollections,
    activeMode: serialized.activeMode,
    documentColorSpace: serialized.documentColorSpace
  }
}

function publishGraph(spec: { key?: string; set?: string; children?: number }[]) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0] ?? graph.addPage('Page')
  for (const [index, item] of spec.entries()) {
    const node = graph.createNode(item.set ? 'COMPONENT_SET' : 'COMPONENT', page.id, {
      name: item.key ?? item.set ?? `Node ${index}`,
      ...(item.key ? { componentKey: item.key } : {}),
      ...(item.set ? { componentKey: item.set } : {}),
      width: 50,
      height: 30
    })
    for (let child = 0; child < (item.children ?? 0); child++) {
      const inner = graph.createNode('RECTANGLE', node.id, {
        name: `${item.key ?? item.set} child ${child}`,
        width: 10,
        height: 10
      })
      graph.createNode('TEXT', inner.id, { name: `label ${child}`, text: 'hello', width: 10, height: 10 })
    }
  }
  return portableGraph(graph)
}
const publishInput = (graph: ReturnType<typeof portableGraph>, extra: Record<string, unknown> = {}) => ({
  graph,
  libraryId: 'lib.one',
  name: 'Library One',
  previousRevisionId: null,
  publishedAt: '2026-01-01T00:00:00.000Z',
  description: '',
  ...extra
})
script([{ op: 'createRevision', input: publishInput(publishGraph([{ key: 'Button' }])) }])
script([{ op: 'createRevision', input: publishInput(publishGraph([{ key: 'Button', children: 2 }, { key: 'Card' }])) }])
script([
  {
    op: 'createRevision',
    input: publishInput(publishGraph([{ set: 'Set', children: 1 }, { key: 'Loose' }]))
  }
])
script([
  {
    op: 'createRevision',
    input: publishInput(publishGraph([{ key: 'Kept' }, { key: 'Dropped' }]), {
      assetNodeIds: ['0:3'],
      name: '  Trimmed  ',
      description: '  About  '
    })
  }
])
script([
  { op: 'createRevision', input: publishInput(publishGraph([{ key: 'Prev' }]), { previousRevisionId: 'rev-1' }) }
])
script([
  { op: 'createRevision', input: publishInput(publishGraph([{ key: 'Bad' }]), { libraryId: '!bad' }) }
])
// Node fields the TS copy helpers cannot read, kept as hand cases for the gate's draws.
function brokenPublish(change: (node: Record<string, unknown>) => void) {
  const input = publishInput(publishGraph([{ key: 'Broken' }]))
  const nodes = input.graph.nodes as [string, Record<string, unknown>][]
  const target = nodes.find(([, node]) => node.type === 'COMPONENT')
  if (target) change(target[1])
  return input
}
script([
  { op: 'createRevision', input: brokenPublish((node) => { node.childIds = 5 }) }
])
script([
  { op: 'createRevision', input: brokenPublish((node) => { delete node.instanceOverrides }) }
])
script([
  {
    op: 'createRevision',
    input: brokenPublish((node) => { node.instanceOverrides = { self: { $map: [] } } })
  }
])
script([
  { op: 'createRevision', input: brokenPublish((node) => { delete node.effects }) }
])
script([
  { op: 'createRevision', input: brokenPublish((node) => { node.pluginData = 5 }) }
])
// A create input whose graph is missing: TS reads `revision.graph.rootId` first.
script([
  {
    op: 'createRevision',
    input: { libraryId: 'lib.one', name: 'Library One', grAph: publishGraph([{ key: 'Button' }]) }
  }
])
// TS reads `node.parentId &&`, so an empty parent id publishes nothing.
script([
  { op: 'createRevision', input: brokenPublish((node) => { node.parentId = '' }) }
])
for (let round = 0; round < 100; round++) {
  const spec = Array.from({ length: 1 + Math.floor(deserializeRandom() * 3) }, (_, i) => ({
    key: `R${round}-${i}`,
    children: Math.floor(deserializeRandom() * 3)
  }))
  script([{ op: 'createRevision', input: publishInput(publishGraph(spec)) }])
}


// createLibraryRevision: instance dependencies and image fills
function richGraph(kind: 'image' | 'instance' | 'variant') {
  const graph = new SceneGraph()
  const page = graph.getPages()[0] ?? graph.addPage('Page')
  if (kind === 'image') {
    graph.images.set('img-hash', new Uint8Array([1, 2, 3, 4]))
    graph.createNode('COMPONENT', page.id, {
      name: 'Pictured',
      componentKey: 'Pictured',
      width: 50,
      height: 50,
      fills: [{ type: 'IMAGE', imageHash: 'img-hash', opacity: 1 }]
    })
  }
  if (kind === 'instance') {
    const component = graph.createNode('COMPONENT', page.id, {
      name: 'Master',
      componentKey: 'Master',
      width: 30,
      height: 30
    })
    const frame = graph.createNode('FRAME', page.id, { name: 'Host', width: 100, height: 100 })
    graph.createNode('INSTANCE', frame.id, {
      name: 'Master instance',
      componentId: component.id,
      width: 30,
      height: 30
    })
  }
  if (kind === 'variant') {
    const set = graph.createNode('COMPONENT_SET', page.id, {
      name: 'Sizes',
      componentKey: 'Sizes',
      width: 60,
      height: 40
    })
    graph.createNode('COMPONENT', set.id, {
      name: 'Sizes large',
      componentKey: 'Sizes/Large',
      width: 60,
      height: 40
    })
  }
  return portableGraph(graph)
}
for (const kind of ['image', 'instance', 'variant'] as const) {
  script([{ op: 'createRevision', input: publishInput(richGraph(kind)) }])
}

process.stdout.write(`${rows.join('\n')}\n`)
