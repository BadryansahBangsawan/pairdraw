/**
 * Writes the recording inputs of `core-library-revision-rs` (`rust/parity/core/library/driver.ts`) as
 * JSON lines on stdout: the hand cases per op, then fixed-seed variations.
 *
 *     node --import=<tsx> rust/parity/core/library/inputs.ts > rust/core-library-revision-rs/inputs.jsonl
 */
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { encode } from '../../scene-graph/core/codec.ts'
import { serializeLibraryRevision } from '../../../../packages/core/src/library/serialization.ts'
import { createLibraryRevision } from '../../../../packages/core/src/library/revision.ts'
import type { ComponentLibraryManifest } from '../../../../packages/core/src/library/types.ts'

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

// Publishing a graph that is itself a published snapshot (the republish flow).
script([
  {
    op: 'republishLibrary',
    input: publishInput(publishGraph([{ key: 'Button' }, { key: 'Card' }]))
  }
])
script([
  {
    op: 'republishLibrary',
    input: publishInput(richGraph('instance'))
  }
])
const editBase = sourceWithComponents([{ key: 'Button', width: 96 }, { key: 'Card', width: 40 }])
const editNext = sourceWithComponents([
  { key: 'Button', width: 144 },
  { key: 'Card', width: 40 },
  { key: 'Badge', width: 20 }
])
script([
  {
    op: 'republishAfterEdit',
    first: publishInput(portableGraph(editBase)),
    sourceGraph: graphRevision(editNext),
    selectedAssetKeys: ['Button'],
    name: 'Acme UI',
    description: '  Updated  ',
    publishedAt: '2026-02-02T00:00:00.000Z'
  }
])
script([
  {
    op: 'republishAfterEdit',
    first: publishInput(portableGraph(editBase)),
    sourceGraph: graphRevision(editNext),
    selectedAssetKeys: ['Button', 'Badge'],
    name: 'Acme UI',
    now: '2030-05-06T07:08:09.123Z'
  }
])

// --- graph-taking library operations --------------------------------------------------------

function graphRevision(graph: SceneGraph, manifest: Record<string, unknown> = {}) {
  return { manifest, graph: portableGraph(graph) }
}

function sourceWithComponents(
  keys: Array<{ key: string; width?: number; name?: string }>,
  extra?: (graph: SceneGraph, page: string, nodes: Record<string, string>) => void
) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]!.id
  const nodes: Record<string, string> = {}
  for (const item of keys) {
    const node = graph.createNode('COMPONENT', page, {
      name: item.name ?? item.key,
      componentKey: item.key,
      width: item.width ?? 40,
      height: 20
    })
    nodes[item.key] = node.id
  }
  extra?.(graph, page, nodes)
  return graph
}

async function realRevisionFor(
  graph: SceneGraph,
  opts: Record<string, unknown> = {}
): Promise<{ manifest: ComponentLibraryManifest; graph: unknown }> {
  const revision = await createLibraryRevision({
    graph,
    libraryId: 'lib.one',
    name: 'Library One',
    previousRevisionId: null,
    publishedAt: '2026-01-01T00:00:00.000Z',
    description: '',
    ...opts
  } as never)
  return portable(revision as never) as unknown as {
    manifest: ComponentLibraryManifest
    graph: unknown
  }
}

function libraryManifest(
  libraryId: string,
  revisionId: string,
  assets: Record<string, unknown>[]
) {
  return {
    schemaVersion: 1,
    libraryId,
    name: 'Library One',
    revisionId,
    previousRevisionId: null,
    publishedAt: '2026-01-01T00:00:00.000Z',
    description: '',
    assets
  }
}

function descriptor(
  key: string,
  sourceNodeId: string,
  extra: Record<string, unknown> = {}
) {
  return {
    key,
    type: 'COMPONENT',
    name: key,
    description: '',
    sourceNodeId,
    contentHash: 'hash',
    ...extra
  }
}

// diffLibraryManifests
{
  const base = libraryManifest('lib.one', 'rev-1', [
    descriptor('Same', 's1'),
    descriptor('Modified', 's2', { contentHash: 'h1' }),
    descriptor('Renamed', 's3', { name: 'Old' }),
    descriptor('Removed', 's4')
  ])
  const next = libraryManifest('lib.one', 'rev-2', [
    descriptor('Same', 't1'),
    descriptor('Modified', 't2', { contentHash: 'h2' }),
    descriptor('Renamed', 't3', { name: 'New' }),
    descriptor('Added', 't5')
  ])
  script([{ op: 'diffLibraryManifests', previous: base, next }])
  script([{ op: 'diffLibraryManifests', previous: base, next: base }])
  script([
    {
      op: 'diffLibraryManifests',
      previous: base,
      next: libraryManifest('lib.two', 'rev-2', [])
    }
  ])
  script([
    {
      op: 'diffLibraryManifests',
      previous: libraryManifest('lib.one', 'r', []),
      next: libraryManifest('lib.one', 'r', [descriptor('A', 's')])
    }
  ])
}

// summarizeLibraryUpdate
{
  const current = { manifest: libraryManifest('lib.one', 'rev-1', [descriptor('A', 's1')]) }
  const latest = {
    manifest: libraryManifest('lib.one', 'rev-2', [
      descriptor('A', 's1', { contentHash: 'h2' })
    ])
  }
  script([{ op: 'summarizeLibraryUpdate', current, latest }])
  script([{ op: 'summarizeLibraryUpdate', current, latest: current }])
  script([
    {
      op: 'summarizeLibraryUpdate',
      current,
      latest: { manifest: libraryManifest('lib.two', 'rev-2', []) }
    }
  ])
}

// libraryUpdateImpact
script([{ op: 'libraryUpdateImpact', updates: [] }])
script([
  {
    op: 'libraryUpdateImpact',
    updates: [
      { instanceId: 'i1', previousComponentId: 'c1', componentId: 'c2', fallback: false },
      { instanceId: 'i2', previousComponentId: 'c1', componentId: 'c2', fallback: true },
      { instanceId: 'i3', previousComponentId: 'c1', componentId: 'c2', fallback: true }
    ]
  }
])

// Graphs with library definitions for lookups, update plans and reference remapping
function libraryDefinitionsGraph() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]!.id
  const source = (libraryId: string, assetKey: string, revisionId: string) => ({
    identity: { libraryId, assetKey, revisionId },
    sourceNodeId: `${assetKey}-source`,
    readOnly: true
  })
  const oldButton = graph.createNode('COMPONENT', page, {
    name: 'Button old',
    componentKey: 'Button',
    librarySource: source('lib.one', 'Button', 'rev-1'),
    componentPropertyValues: { kind: 'primary' },
    width: 40,
    height: 20
  })
  const newButton = graph.createNode('COMPONENT', page, {
    name: 'Button new',
    componentKey: 'Button',
    x: 200,
    librarySource: source('lib.one', 'Button', 'rev-2'),
    componentPropertyValues: { kind: 'primary' },
    width: 42,
    height: 20
  })
  const oldCard = graph.createNode('COMPONENT', page, {
    name: 'Card old',
    componentKey: 'Card',
    librarySource: source('lib.one', 'Card', 'rev-1'),
    componentPropertyValues: { kind: 'small' },
    width: 40,
    height: 20
  })
  const newCard = graph.createNode('COMPONENT', page, {
    name: 'Card new',
    componentKey: 'Card',
    x: 200,
    librarySource: source('lib.one', 'Card', 'rev-2'),
    componentPropertyValues: { kind: 'large' },
    width: 42,
    height: 20
  })
  const oldSet = graph.createNode('COMPONENT_SET', page, {
    name: 'Sizes',
    componentKey: 'Sizes',
    librarySource: source('lib.one', 'Sizes', 'rev-1'),
    width: 80,
    height: 60
  })
  const oldSmall = graph.createNode('COMPONENT', oldSet.id, {
    name: 'Small',
    componentPropertyValues: { size: 's' },
    librarySource: source('lib.one', 'Sizes', 'rev-1'),
    x: 0,
    y: 0,
    width: 20,
    height: 20
  })
  const oldLarge = graph.createNode('COMPONENT', oldSet.id, {
    name: 'Large',
    componentPropertyValues: { size: 'l' },
    librarySource: source('lib.one', 'Sizes', 'rev-1'),
    x: 30,
    y: 0,
    width: 20,
    height: 20
  })
  const newSet = graph.createNode('COMPONENT_SET', page, {
    name: 'Sizes',
    componentKey: 'Sizes',
    x: 300,
    librarySource: source('lib.one', 'Sizes', 'rev-2'),
    width: 80,
    height: 60
  })
  const newMicro = graph.createNode('COMPONENT', newSet.id, {
    name: 'Micro',
    componentPropertyValues: { size: 'm' },
    librarySource: source('lib.one', 'Sizes', 'rev-2'),
    x: 0,
    y: 0,
    width: 20,
    height: 20
  })
  const newSmall = graph.createNode('COMPONENT', newSet.id, {
    name: 'Small',
    componentPropertyValues: { size: 's' },
    librarySource: source('lib.one', 'Sizes', 'rev-2'),
    x: 0,
    y: 10,
    width: 20,
    height: 20
  })
  const newLarge = graph.createNode('COMPONENT', newSet.id, {
    name: 'Large',
    componentPropertyValues: { size: 'l' },
    librarySource: source('lib.one', 'Sizes', 'rev-2'),
    x: 0,
    y: 5,
    width: 20,
    height: 20
  })
  const instanceButton = graph.createNode('INSTANCE', page, {
    name: 'Button instance',
    componentId: oldButton.id,
    x: 0,
    y: 100,
    width: 40,
    height: 20
  })
  const instanceCard = graph.createNode('INSTANCE', page, {
    name: 'Card instance',
    componentId: oldCard.id,
    x: 50,
    y: 100,
    width: 40,
    height: 20
  })
  const instanceSmall = graph.createNode('INSTANCE', page, {
    name: 'Small instance',
    componentId: oldSmall.id,
    x: 100,
    y: 100,
    width: 20,
    height: 20
  })
  const instanceLarge = graph.createNode('INSTANCE', page, {
    name: 'Large instance',
    componentId: oldLarge.id,
    x: 130,
    y: 100,
    width: 20,
    height: 20
  })
  const updateInstance = graph.createNode('INSTANCE', page, {
    name: 'Current instance',
    componentId: newButton.id,
    x: 160,
    y: 100,
    width: 40,
    height: 20
  })
  const plain = graph.createNode('FRAME', page, {
    name: 'Plain',
    x: 0,
    y: 200,
    width: 30,
    height: 30
  })
  return {
    graph,
    page,
    oldButton,
    newButton,
    oldCard,
    newCard,
    oldSet,
    oldSmall,
    oldLarge,
    newSet,
    newMicro,
    newSmall,
    newLarge,
    instanceButton,
    instanceCard,
    instanceSmall,
    instanceLarge,
    updateInstance,
    plain
  }
}
const defGraph = libraryDefinitionsGraph()
const defRevision = graphRevision(defGraph.graph)
const defLatestManifest = libraryManifest('lib.one', 'rev-2', [
  descriptor('Button', 'b2'),
  descriptor('Card', 'c2'),
  descriptor('Sizes', 's2', { type: 'COMPONENT_SET' })
])
const defCurrentManifest = libraryManifest('lib.one', 'rev-1', [
  descriptor('Button', 'b1'),
  descriptor('Card', 'c1'),
  descriptor('Sizes', 's1', { type: 'COMPONENT_SET' })
])

// findLibraryDefinition
script([
  {
    op: 'findLibraryDefinition',
    graph: defRevision,
    libraryId: 'lib.one',
    assetKey: 'Button',
    revisionId: 'rev-1'
  }
])
script([
  {
    op: 'findLibraryDefinition',
    graph: defRevision,
    libraryId: 'lib.one',
    assetKey: 'Button',
    revisionId: 'rev-9'
  }
])
script([
  {
    op: 'findLibraryDefinition',
    graph: defRevision,
    libraryId: 'lib.two',
    assetKey: 'Button',
    revisionId: 'rev-1'
  }
])

// libraryAssetKeyForComponent
script([
  {
    op: 'libraryAssetKeyForComponent',
    graph: defRevision,
    componentId: defGraph.oldButton
  }
])
script([
  {
    op: 'libraryAssetKeyForComponent',
    graph: defRevision,
    componentId: defGraph.plain
  }
])

// planOutdatedLibraryInstances
const latestRevision = { manifest: defLatestManifest, graph: defRevision.graph }
script([
  {
    op: 'planOutdatedLibraryInstances',
    graph: defRevision,
    revision: latestRevision
  }
])
script([
  {
    op: 'planOutdatedLibraryInstances',
    graph: defRevision,
    revision: latestRevision,
    assetKeys: ['Button']
  }
])
script([
  {
    op: 'planOutdatedLibraryInstances',
    graph: defRevision,
    revision: latestRevision,
    instanceIds: [defGraph.instanceSmall, defGraph.instanceLarge]
  }
])
script([
  {
    op: 'planOutdatedLibraryInstances',
    graph: defRevision,
    revision: { manifest: defCurrentManifest, graph: defRevision.graph }
  }
])

// planLibraryInstanceUpdates
script([
  {
    op: 'planLibraryInstanceUpdates',
    graph: defRevision,
    libraryId: 'lib.one',
    previousRevisionId: 'rev-1',
    nextRevisionId: 'rev-2',
    descriptors: defLatestManifest.assets
  }
])
script([
  {
    op: 'planLibraryInstanceUpdates',
    graph: defRevision,
    libraryId: 'lib.one',
    previousRevisionId: 'rev-1',
    nextRevisionId: 'rev-2',
    descriptors: [descriptor('Button', 'b2'), descriptor('Missing', 'm')]
  }
])
script([
  {
    op: 'planLibraryInstanceUpdates',
    graph: defRevision,
    libraryId: 'lib.one',
    previousRevisionId: 'rev-1',
    nextRevisionId: 'rev-9',
    descriptors: defLatestManifest.assets
  }
])

// remapCopiedReferences
{
  const graph = new SceneGraph()
  const page = graph.getPages()[0]!.id
  const master = graph.createNode('COMPONENT', page, {
    name: 'Master',
    componentKey: 'Master',
    width: 20,
    height: 20
  })
  const slave = graph.createNode('COMPONENT', page, {
    name: 'Slave',
    componentKey: 'Slave',
    x: 40,
    width: 20,
    height: 20
  })
  const copy = graph.createNode('INSTANCE', page, {
    name: 'Copy',
    componentId: master.id,
    x: 80,
    width: 20,
    height: 20,
    instanceOverrides: {
      self: new Map<unknown, unknown>([['x', 5]]),
      descendants: new Map<unknown, unknown>([[slave.id, new Map<unknown, unknown>([['y', 7]])]])
    },
    componentPropertyDefinitions: [
      {
        id: 'swap',
        name: 'Swap',
        type: 'INSTANCE_SWAP',
        defaultValue: master.id,
        description: ''
      }
    ],
    componentPropertyAssignments: { swap: slave.id, label: 'hello' }
  })
  const mapped = [
    [master.id, copy.id],
    [slave.id, copy.id]
  ]
  const graphRev = graphRevision(graph)
  script([
    { op: 'remapCopiedReferences', graph: graphRev, mapped, followTextLinks: false }
  ])
  script([
    { op: 'remapCopiedReferences', graph: graphRev, mapped, followTextLinks: true }
  ])
  script([{ op: 'remapCopiedReferences', graph: graphRev, mapped: [] }])
  script([
    {
      op: 'remapCopiedReferences',
      graph: graphRev,
      mapped: [[slave.id, master.id]]
    }
  ])
}

// copyLibraryTree
{
  const source = sourceWithComponents([{ key: 'Root' }], (graph, page, nodes) => {
    const root = graph.getNode(nodes.Root)!
    graph.createNode('FRAME', root.id, { name: 'Child', width: 10, height: 10 })
  })
  const target = new SceneGraph()
  const targetPage = target.getPages()[0]!.id
  script([
    {
      op: 'copyLibraryTree',
      source: graphRevision(source),
      target: graphRevision(target),
      sourceId: source.getPages()[0]!.childIds[0],
      parentId: targetPage,
      mapped: []
    }
  ])
  script([
    {
      op: 'copyLibraryTree',
      source: graphRevision(source),
      target: graphRevision(target),
      sourceId: source.getPages()[0]!.childIds[0],
      parentId: targetPage,
      mapped: []
    }
  ])
}

// An old-format revision whose node is missing textUnderlineOffset: copying it into a target
// graph must give the node the TS default (null), not drop the field.
{
  const oldSource = sourceWithComponents([{ key: 'Legacy' }], (graph, _page, nodes) => {
    graph.createNode('TEXT', nodes.Legacy, { name: 'Label', text: 'hi', width: 10, height: 10 })
  })
  const revision = graphRevision(oldSource)
  revision.graph.nodes = revision.graph.nodes.map(([id, value]) => {
    const node = { ...(value as Record<string, unknown>) }
    delete node.textUnderlineOffset
    return [id, node]
  })
  const target = new SceneGraph()
  script([
    {
      op: 'copyLibraryTree',
      source: revision,
      target: graphRevision(target),
      sourceId: oldSource.getPages()[0]!.childIds[0],
      parentId: target.getPages()[0]!.id,
      mapped: []
    }
  ])
}

// libraryDependencyRoots and materializeLibraryAsset
const richSource = sourceWithComponents(
  [
    { key: 'Button', width: 40 },
    { key: 'Card', width: 100 }
  ],
  (graph, page, nodes) => {
    graph.images.set('img-1', new Uint8Array([1, 2, 3, 4]))
    graph.updateNode(nodes.Button, {
      fills: [{ type: 'IMAGE', imageHash: 'img-1', opacity: 1, visible: true, color: { r: 0, g: 0, b: 0, a: 0 } }]
    })
    const card = graph.getNode(nodes.Card)!
    graph.createNode('INSTANCE', card.id, {
      name: 'Button copy',
      componentId: nodes.Button,
      width: 40,
      height: 20
    })
    const set = graph.createNode('COMPONENT_SET', page, {
      name: 'Sizes',
      componentKey: 'Sizes',
      width: 80,
      height: 40
    })
    graph.createNode('COMPONENT', set.id, {
      name: 'Small',
      componentKey: 'Sizes/Small',
      componentPropertyValues: { size: 's' },
      x: 0,
      y: 0,
      width: 20,
      height: 20
    })
    graph.createNode('COMPONENT', set.id, {
      name: 'Large',
      componentKey: 'Sizes/Large',
      componentPropertyValues: { size: 'l' },
      x: 30,
      y: 0,
      width: 20,
      height: 20
    })
  }
)
const richRevision = await realRevisionFor(richSource)
const buttonDescriptor = richRevision.manifest.assets.find((asset) => asset.key === 'Button')
const sizesDescriptor = richRevision.manifest.assets.find((asset) => asset.key === 'Sizes')
script([
  {
    op: 'libraryDependencyRoots',
    revision: richRevision,
    descriptor: buttonDescriptor
  }
])
script([
  {
    op: 'libraryDependencyRoots',
    revision: richRevision,
    descriptor: descriptor('Missing', 'not-there')
  }
])
script([
  {
    op: 'libraryDependencyRoots',
    revision: richRevision,
    descriptor: descriptor('Card', 'missing-node')
  }
])
const emptyConsumer = new SceneGraph()
script([
  {
    op: 'materializeLibraryAsset',
    consumer: graphRevision(emptyConsumer),
    revision: richRevision,
    assetKey: 'Button'
  }
])
script([
  {
    op: 'materializeLibraryAsset',
    consumer: graphRevision(emptyConsumer),
    revision: richRevision,
    assetKey: 'Sizes'
  }
])
script([
  {
    op: 'materializeLibraryAsset',
    consumer: graphRevision(emptyConsumer),
    revision: richRevision,
    assetKey: 'Card'
  }
])
script([
  {
    op: 'materializeLibraryAsset',
    consumer: graphRevision(emptyConsumer),
    revision: richRevision,
    assetKey: 'Nope'
  }
])
script([
  {
    op: 'materializeLibraryAsset',
    consumer: graphRevision(emptyConsumer),
    revision: richRevision,
    assetKey: '!bad'
  }
])
{
  const badLibrary = {
    manifest: { ...richRevision.manifest, libraryId: '!bad' },
    graph: richRevision.graph
  }
  script([
    {
      op: 'materializeLibraryAsset',
      consumer: graphRevision(emptyConsumer),
      revision: badLibrary,
      assetKey: 'Button'
    }
  ])
}
{
  const consumer = new SceneGraph()
  const page = consumer.getPages()[0]!.id
  consumer.createNode('COMPONENT', page, {
    name: 'Existing Button',
    componentKey: 'Button',
    librarySource: {
      identity: {
        libraryId: 'lib.one',
        assetKey: 'Button',
        revisionId: richRevision.manifest.revisionId
      },
      sourceNodeId: buttonDescriptor.sourceNodeId,
      readOnly: true
    },
    width: 40,
    height: 20
  })
  script([
    {
      op: 'materializeLibraryAsset',
      consumer: graphRevision(consumer),
      revision: richRevision,
      assetKey: 'Button'
    }
  ])
}

// publishableLibraryRoots, existingAssetKey, ensureLibraryAssetKeys, duplicateLibraryAssetKeys
{
  const graph = new SceneGraph()
  const page = graph.getPages()[0]!.id
  graph.createNode('FRAME', page, { name: 'Frame', width: 10, height: 10 })
  graph.createNode('COMPONENT', page, {
    name: 'Button',
    componentKey: 'Button',
    width: 10,
    height: 10
  })
  const set = graph.createNode('COMPONENT_SET', page, {
    name: 'Sizes',
    componentKey: 'Sizes',
    width: 20,
    height: 20
  })
  graph.createNode('COMPONENT', set.id, {
    name: 'Small',
    componentKey: 'Sizes/Small',
    width: 10,
    height: 10
  })
  graph.createNode('COMPONENT', page, {
    name: 'Read only',
    componentKey: 'Locked',
    librarySource: {
      identity: { libraryId: 'lib.one', assetKey: 'Locked', revisionId: 'rev-1' },
      sourceNodeId: 'src',
      readOnly: true
    },
    width: 10,
    height: 10
  })
  const rev = graphRevision(graph)
  script([{ op: 'publishableLibraryRoots', graph: rev }])
  script([
    { op: 'existingAssetKey', node: { componentKey: 'Button' } }
  ])
  script([
    { op: 'existingAssetKey', node: { componentKey: null, sourceLibraryKey: 'LibKey' } }
  ])
  script([{ op: 'existingAssetKey', node: { publishId: 'Pub' } }])
  script([{ op: 'existingAssetKey', node: { componentKey: null, publishId: null } }])
  script([{ op: 'existingAssetKey', node: {} }])
  script([{ op: 'existingAssetKey', node: { componentKey: '' } }])
}
{
  const graph = new SceneGraph()
  const page = graph.getPages()[0]!.id
  graph.createNode('COMPONENT', page, { name: '  My Button!  ', width: 10, height: 10 })
  graph.createNode('COMPONENT', page, { name: 'My Button', width: 10, height: 10 })
  graph.createNode('COMPONENT', page, { name: 'Existing', componentKey: 'Existing', width: 10, height: 10 })
  const graph2 = graph
  const rev = graphRevision(graph)
  script([{ op: 'ensureLibraryAssetKeys', graph: rev }])
  script([
    {
      op: 'ensureLibraryAssetKeys',
      graph: rev,
      assetNodeIds: [graph2.getPages()[0]!.childIds[0]]
    }
  ])
}
{
  const graph = sourceWithComponents([{ key: 'Dup' }, { key: 'Dup' }])
  script([{ op: 'duplicateLibraryAssetKeys', graph: graphRevision(graph) }])
  script([{ op: 'duplicateLibraryAssetKeys', graph: defRevision }])
  script([
    { op: 'duplicateLibraryAssetKeys', graph: graphRevision(new SceneGraph()) }
  ])
}

// readSourceLibraryPublication / writeSourceLibraryPublication
{
  const graph = new SceneGraph()
  script([
    { op: 'readSourceLibraryPublication', graph: graphRevision(graph) }
  ])
  const publication = {
    libraryId: 'lib.one',
    revisionId: 'rev-1',
    name: 'Library One',
    catalogSource: 'local'
  }
  script([
    {
      op: 'writeSourceLibraryPublication',
      graph: graphRevision(graph),
      publication
    }
  ])
  const graphWithPublication = new SceneGraph()
  const root = graphWithPublication.getNode(graphWithPublication.rootId)!
  graphWithPublication.updateNode(root.id, {
    pluginData: [
      {
        pluginId: 'pairdraw',
        key: 'sourceLibraryPublication',
        value: JSON.stringify(publication)
      }
    ]
  })
  script([
    { op: 'readSourceLibraryPublication', graph: graphRevision(graphWithPublication) }
  ])
  const graphWithInvalid = new SceneGraph()
  graphWithInvalid.updateNode(graphWithInvalid.rootId, {
    pluginData: [
      {
        pluginId: 'pairdraw',
        key: 'sourceLibraryPublication',
        value: JSON.stringify({ libraryId: 'lib.one' })
      }
    ]
  })
  script([
    { op: 'readSourceLibraryPublication', graph: graphRevision(graphWithInvalid) }
  ])
  script([
    {
      op: 'writeSourceLibraryPublication',
      graph: graphRevision(graphWithPublication),
      publication: { libraryId: 'lib.two', revisionId: 'rev-9', name: 'Two' }
    }
  ])
}

// discoverPublishableLibraryChanges / createSelectiveLibraryRevision
const previousSelective = await realRevisionFor(
  sourceWithComponents([{ key: 'A', width: 40 }, { key: 'B', width: 40 }, { key: 'C', width: 40 }])
)
const currentSelective = sourceWithComponents([
  { key: 'A', width: 60 },
  { key: 'B', width: 40 },
  { key: 'D', width: 80 }
])
script([
  {
    op: 'discoverPublishableLibraryChanges',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective)
  }
])
script([
  {
    op: 'discoverPublishableLibraryChanges',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective)
  }
])
script([
  {
    op: 'discoverPublishableLibraryChanges',
    previous: {
      manifest: { ...previousSelective.manifest, libraryId: '!bad' },
      graph: previousSelective.graph
    },
    sourceGraph: graphRevision(currentSelective)
  }
])
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective),
    selectedAssetKeys: ['A'],
    name: 'Library One'
  }
])
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective),
    selectedAssetKeys: ['A', 'C'],
    name: 'Selective Library',
    description: '  About  ',
    publishedAt: '2026-02-02T00:00:00.000Z'
  }
])
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective),
    selectedAssetKeys: ['D'],
    name: 'Added Only',
    now: '2030-05-06T07:08:09.123Z'
  }
])
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective),
    selectedAssetKeys: ['B'],
    name: 'No Changes'
  }
])
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: previousSelective,
    sourceGraph: graphRevision(currentSelective),
    selectedAssetKeys: [],
    name: 'Nothing'
  }
])

// MemoryLibraryCatalog and publishBasicsLibrary
const catalogSourceGraph = sourceWithComponents([{ key: 'A' }, { key: 'B' }])
const catalogInput = publishInput(portableGraph(catalogSourceGraph))
const catalogRevisionId = (
  await createLibraryRevision({
    graph: catalogSourceGraph,
    libraryId: 'lib.one',
    name: 'Library One',
    previousRevisionId: null,
    publishedAt: '2026-01-01T00:00:00.000Z',
    description: ''
  } as never)
).manifest.revisionId
script([
  {
    op: 'memoryCatalog',
    actions: [{ action: 'list' }, { action: 'get', libraryId: 'none' }]
  }
])
script([
  {
    op: 'memoryCatalog',
    actions: [
      { action: 'publish', input: catalogInput },
      { action: 'list' },
      { action: 'get', libraryId: 'lib.one' },
      { action: 'get', libraryId: 'lib.one', revisionId: catalogRevisionId },
      { action: 'get', libraryId: 'lib.one', revisionId: 'nope' },
      { action: 'get', libraryId: 'missing' },
      { action: 'publish', input: catalogInput }
    ]
  }
])
script([
  {
    op: 'memoryCatalog',
    actions: [
      { action: 'publish', input: catalogInput },
      {
        action: 'publish',
        input: { ...catalogInput, previousRevisionId: catalogRevisionId, publishedAt: '2026-02-01T00:00:00.000Z', name: 'Library Two' }
      },
      { action: 'list' },
      { action: 'get', libraryId: 'lib.one' },
      { action: 'get', libraryId: 'lib.one', revisionId: catalogRevisionId }
    ]
  }
])
script([
  {
    op: 'memoryCatalog',
    actions: [
      { action: 'publish', input: { ...catalogInput, libraryId: '!bad' } },
      { action: 'publish', input: { ...catalogInput, previousRevisionId: 'stale' } }
    ]
  }
])
script([{ op: 'publishBasicsLibrary' }])
script([{ op: 'publishBasicsLibrary', publishedAt: '2026-03-03T00:00:00.000Z' }])

// errorPredicates
{
  const validRevision = await publish(['Button', 'Card'])
  script([{ op: 'errorPredicates', revision: validRevision }])
  const brokenRevision = structuredClone(validRevision)
  const brokenManifest = brokenRevision.manifest as ComponentLibraryManifest
  brokenManifest.revisionId = 'bad'
  script([{ op: 'errorPredicates', revision: brokenRevision }])
}

// Snapshot copy fields that leave a property undefined and an unknown extra key.
script([{ op: 'createRevision', input: brokenPublish((node) => { delete node.styleRuns }) }])
script([{ op: 'createRevision', input: brokenPublish((node) => { delete node.strokes }) }])
script([{ op: 'createRevision', input: brokenPublish((node) => { delete node.fills }) }])
const extraKeyBase = await realRevisionFor(
  sourceWithComponents([{ key: 'A', width: 40 }, { key: 'B', width: 40 }])
)
const extraKeySource = graphRevision(
  sourceWithComponents([{ key: 'A', width: 60 }, { key: 'B', width: 40 }])
)
const extraKeyNodes = extraKeySource.graph.nodes as [string, Record<string, unknown>][]
const extraKeyTarget = extraKeyNodes.find(([, value]) => value.type === 'COMPONENT')
if (extraKeyTarget) {
  const target = extraKeyTarget[1]
  const rebuilt: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(target)) {
    rebuilt[key] = value
    if (key === 'bottomLeftRadius') rebuilt['independentCorner-'] = false
  }
  for (const key of Object.keys(target)) delete target[key]
  Object.assign(target, rebuilt)
}
script([
  {
    op: 'createSelectiveLibraryRevision',
    previous: extraKeyBase,
    sourceGraph: extraKeySource,
    selectedAssetKeys: ['A'],
    name: 'Extra Key'
  }
])
{
  // A raw source field the typed decoder cannot hold survives an update that edits another
  // nested source field (`editedFields`).
  const graph = graphRevision(new SceneGraph())
  const root = graph.graph.nodes[0][1] as Record<string, unknown>
  ;(root.source as Record<string, unknown>).orderKey = 0
  script([
    {
      op: 'writeSourceLibraryPublication',
      graph,
      publication: { libraryId: 'lib.one', revisionId: 'rev-1', name: 'Library One' }
    }
  ])
}
{
  // Missing copied optional field and an unknown non-identifier key nested in node metadata.
  const source = sourceWithComponents([{ key: 'Copy' }])
  const revision = graphRevision(source)
  revision.graph.nodes = revision.graph.nodes.map(([id, value]) => {
    const node = { ...(value as Record<string, unknown>) }
    if (node.type === 'COMPONENT') {
      delete node.connectorControlPoints
      node.connectorCantrolPoints = []
      const fig = (node.source as Record<string, unknown>).fig as Record<string, unknown>
      delete fig.derivedSymbolDataLayoutVersion
      fig['deriveéSymbolDataLayoutVersion'] = null
    }
    return [id, node]
  })
  const target = new SceneGraph()
  script([
    {
      op: 'copyLibraryTree',
      source: revision,
      target: graphRevision(target),
      sourceId: source.getPages()[0]!.childIds[0],
      parentId: target.getPages()[0]!.id,
      mapped: []
    }
  ])
}
{
  // An activeMode key that names no collection: TS keeps the input map as given, without the
  // collection's default mode.
  const revision = structuredClone(deserializeCase(['Var'], true).revision) as {
    graph: { activeMode: unknown }
  }
  revision.graph.activeMode = [['ghost', 'mode']]
  script([{ op: 'roundTripRevision', revision: sortedKeys(revision) }])
}
{
  // A copied child without `type`: createDefaultNode throws before the copy exists.
  const input = publishInput(publishGraph([{ key: 'Broken', children: 1 }]))
  const nodes = input.graph.nodes as [string, Record<string, unknown>][]
  const target = nodes.find(([, node]) => node.type === 'RECTANGLE')
  if (target) delete target[1].type
  script([{ op: 'createRevision', input }])
}

process.stdout.write(`${rows.join('\n')}\n`)
