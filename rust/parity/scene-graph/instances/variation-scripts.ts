/**
 * Hand-written S6 driver scripts (`instances/variations.ts`): sets of variations made, read,
 * picked and discarded, with every refusal (`VariationError`) and argument error, and the
 * scaling members on layers inside instances. Plus a fixed-seed generator of variation scripts.
 */
import { isRecord } from '../core/codec.ts'
import { prng } from '../core/generate.ts'
import { runInstancesScript } from '../instances.ts'

type Op = Record<string, unknown>

const mark = (originalId: string, fingerprint?: string) => ({
  pluginId: 'pairdraw',
  key: 'variationSet',
  value: JSON.stringify({ version: 1, originalId, ...(fingerprint === undefined ? {} : { originalFingerprint: fingerprint }) })
})
const RED = { r: 1, g: 0, b: 0, a: 1 }
const fill = (color: object) => ({ type: 'SOLID', color, opacity: 1, visible: true })
const endpoint = (nodeId: string | null) => ({ nodeId, magnet: 'AUTO', position: { x: 0, y: 0 } })
const reaction = (id: string, nodeId: string | null) => ({
  id,
  trigger: { type: 'ON_CLICK', delay: 0 },
  actions: [
    {
      type: 'NODE',
      nodeId,
      navigation: 'NAVIGATE',
      transition: { type: 'DISSOLVE', duration: 0.3 },
      overlayPosition: 'CENTER'
    }
  ]
})

/**
 * Component 0:3 "Button" (rectangle 0:4); frame 0:5 "Card" holding rectangle 0:6, text 0:7,
 * instance 0:8 of Button (copy 0:9) and component 0:10 "Inner" (ellipse 0:11); section 0:12
 * marked as Card's variations, with versions 0:13 "v1" (0:14 bg, 0:15 title, instance 0:16 with
 * 0:17, stand-in instance 0:20 of Inner with 0:21) and 0:22 "v2" (0:23, 0:24, 0:25 with 0:26,
 * stand-in 0:29 with 0:30).
 */
export const VARIATION_BASE: Op[] = [
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Button', width: 100, height: 40 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'bg' } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Card', x: 400 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:5', overrides: { name: 'bg' } },
  { op: 'createNode', type: 'TEXT', parent: '0:5', overrides: { name: 'title', text: 'Hi' } },
  { op: 'createInstance', componentId: '0:3', parent: '0:5' },
  { op: 'createNode', type: 'COMPONENT', parent: '0:5', overrides: { name: 'Inner' } },
  { op: 'createNode', type: 'ELLIPSE', parent: '0:10', overrides: { name: 'dot' } },
  { op: 'createNode', type: 'SECTION', parent: '0:2', overrides: { name: 'Variations', pluginData: [mark('0:5')] } },
  { op: 'copyVersion', sourceId: '0:5', parent: '0:12', overrides: { name: 'v1' } },
  { op: 'copyVersion', sourceId: '0:5', parent: '0:12', overrides: { name: 'v2', x: 300 } }
]

const ALL_IDS = Array.from({ length: 32 }, (_, i) => `0:${i + 1}`)

const READERS = (id: string): Op[] => [
  { op: 'variationSetOf', id },
  { op: 'readVariationSet', id },
  { op: 'variationFingerprint', id },
  { op: 'withStandIn', id },
  { op: 'withStandIn', id, mainId: '0:3' },
  { op: 'withVariationSet', id },
  { op: 'withVariationSet', id, originalId: '0:5', originalFingerprint: 'abc' },
  { op: 'standsIn', id, originalId: '0:10' },
  { op: 'standsIn', id, originalId: '0:3' }
]

const b = (name: string, ops: Op[]) => ({ name, ops: [...VARIATION_BASE, ...ops] })

export const VARIATION_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  { name: 'variation base', ops: VARIATION_BASE },
  b('readers on every layer', [
    ...ALL_IDS.flatMap(READERS),
    { op: 'variationSetsOnPage', pageId: '0:2' },
    { op: 'variationSetsOnPage', pageId: '0:5' },
    { op: 'variationSetsOnPage', pageId: 'nope' },
    { op: 'variationSetForOriginal', originalId: '0:5' },
    { op: 'variationSetForOriginal', originalId: '0:6' },
    { op: 'variationSetForOriginal', originalId: 'nope' },
    { op: 'matchLayers', originalId: '0:5', versionId: '0:13' },
    { op: 'matchLayers', originalId: '0:5', versionId: '0:22' },
    { op: 'matchLayers', originalId: '0:13', versionId: '0:22' },
    { op: 'matchLayers', originalId: '0:3', versionId: '0:8' },
    { op: 'matchLayers', originalId: 'nope', versionId: 'nope' },
    ...['0:12', '0:13', '0:14', '0:20', '0:21', '0:22', '0:5', '0:3'].flatMap((id) => [
      { op: 'versionOf', setOf: '0:13', id },
      { op: 'variationPickProblem', setOf: '0:12', versionId: id },
      { op: 'variationToPick', id }
    ]),
    { op: 'originalChangedSince', setOf: '0:13' },
    { op: 'variationFingerprint', id: 'nope' }
  ]),
  b('argument errors', [
    { op: 'copyVersion' },
    { op: 'copyVersion', sourceId: '0:5' },
    { op: 'copyVersion', sourceId: 'nope', parent: '0:12' },
    { op: 'copyVersion', sourceId: '0:5', parent: 'nope' },
    { op: 'copyVersion', sourceId: '0:5', parent: '0:12', overrides: { x: 'no' } },
    { op: 'standsIn', id: 'nope', originalId: '0:3' },
    { op: 'readVariationSet', id: 'nope' },
    { op: 'withVariationSet', id: '0:12', originalId: 4 },
    { op: 'withStandIn', id: '0:12', mainId: false },
    { op: 'versionOf', setOf: '0:5', id: '0:13' },
    { op: 'versionOf', setOf: '0:13' },
    { op: 'originalChangedSince', setOf: '0:3' },
    { op: 'variationPickProblem', setOf: 'nope', versionId: '0:13' },
    { op: 'variationToPick' },
    { op: 'applyVariation' },
    { op: 'discardVariations', id: 3 },
    { op: 'matchLayers', originalId: '0:5' },
    { op: 'variationSetsOnPage' },
    { op: 'rescaleNodeTree', rootId: '0:8' },
    { op: 'rescaleNodeTreeChanges', id: 'nope', scale: 2 }
  ]),
  b('apply an untouched version', [{ op: 'applyVariation', id: '0:13' }, { op: 'variationSetOf', id: '0:5' }]),
  b('apply through a layer inside a version', [{ op: 'applyVariation', id: '0:21' }]),
  b('apply an edited version', [
    { op: 'updateNode', id: '0:24', changes: { text: 'Hello', fills: [fill(RED)], name: 'heading' } },
    { op: 'updateNode', id: '0:22', changes: { fills: [fill(RED)], opacity: 0.5, cornerRadius: 8, locked: true } },
    { op: 'updateNode', id: '0:23', changes: { width: 300, visible: false } },
    { op: 'insertChildAt', id: '0:23', parent: '0:22', index: 3 },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:22', overrides: { name: 'new dot' } },
    { op: 'deleteNode', id: '0:25' },
    { op: 'matchLayers', originalId: '0:5', versionId: '0:22' },
    { op: 'variationToPick', id: '0:22' },
    { op: 'applyVariation', id: '0:22' },
    { op: 'variationSetOf', id: '0:5' },
    { op: 'getChildren', id: '0:5' }
  ]),
  b('apply a version whose layers swapped places and types', [
    { op: 'reparentNode', id: '0:15', parent: '0:16' },
    { op: 'createNode', type: 'FRAME', parent: '0:13', overrides: { name: 'bg' } },
    { op: 'createNode', type: 'TEXT', parent: '0:13', overrides: { name: 'extra', text: 'x' } },
    { op: 'insertChildAt', id: '0:20', parent: '0:13', index: 0 },
    { op: 'matchLayers', originalId: '0:5', versionId: '0:13' },
    { op: 'applyVariation', id: '0:13' }
  ]),
  b('apply after the stand-in lost its component', [
    { op: 'deleteNode', id: '0:10' },
    { op: 'applyVariation', id: '0:22' }
  ]),
  b('apply with references between layers', [
    { op: 'createNode', type: 'CONNECTOR', parent: '0:13', overrides: { name: 'link', connectorStart: endpoint('0:14'), connectorEnd: endpoint('0:15') } },
    { op: 'updateNode', id: '0:14', changes: { prototypeReactions: [reaction('r1', '0:15'), reaction('r2', null), reaction('r3', '0:3')] } },
    { op: 'updateNode', id: '0:15', changes: { prototypeReactions: [reaction('r4', '0:3')] } },
    { op: 'applyVariation', id: '0:13' }
  ]),
  b('apply with overrides on a kept instance', [
    { op: 'updateNode', id: '0:17', changes: { fills: [fill(RED)] } },
    { op: 'recordInstanceOverride', id: '0:17', fields: ['fills'] },
    { op: 'updateNode', id: '0:16', changes: { opacity: 0.25 } },
    { op: 'recordInstanceOverride', id: '0:16', fields: ['opacity'] },
    { op: 'applyVariation', id: '0:13' }
  ]),
  b('refusals', [
    { op: 'applyVariation', id: '0:5' },
    { op: 'applyVariation', id: '0:12' },
    { op: 'applyVariation', id: 'nope' },
    { op: 'discardVariations', id: '0:5' },
    { op: 'discardVariations', id: 'nope' },
    { op: 'updateNode', id: '0:5', changes: { locked: true } },
    { op: 'variationPickProblem', setOf: '0:12', versionId: '0:13' },
    { op: 'applyVariation', id: '0:13' },
    { op: 'updateNode', id: '0:5', changes: { locked: false } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:12', overrides: { name: 'odd one' } },
    { op: 'applyVariation', id: '0:31' },
    { op: 'variationToPick', id: '0:31' },
    { op: 'reparentNode', id: '0:5', parent: '0:13' },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'applyVariation', id: '0:22' },
    { op: 'discardVariations', id: '0:22' },
    { op: 'getChildren', id: '0:2' }
  ]),
  b('original gone, then discard', [
    { op: 'deleteNode', id: '0:5' },
    { op: 'variationSetOf', id: '0:13' },
    { op: 'variationPickProblem', setOf: '0:13', versionId: '0:13' },
    { op: 'applyVariation', id: '0:13' },
    { op: 'discardVariations', id: '0:14' },
    { op: 'variationSetOf', id: '0:13' }
  ]),
  b('original inside an instance', [
    { op: 'updateNode', id: '0:12', changes: { pluginData: [mark('0:9')] } },
    { op: 'variationPickProblem', setOf: '0:12', versionId: '0:13' },
    { op: 'applyVariation', id: '0:13' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [mark('0:2')] } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [mark('0:13')] } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [mark('0:8')] } },
    { op: 'variationPickProblem', setOf: '0:12', versionId: '0:13' },
    { op: 'applyVariation', id: '0:13' }
  ]),
  b('fingerprints', [
    { op: 'variationFingerprint', id: '0:5' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [mark('0:5', 'f5b6c1e0')] } },
    { op: 'originalChangedSince', setOf: '0:12' },
    { op: 'updateNode', id: '0:5', changes: { x: 999, y: -3 } },
    { op: 'variationFingerprint', id: '0:5' },
    { op: 'updateNode', id: '0:6', changes: { x: 1.5, rotation: 45, opacity: { $num: 'NaN' } } },
    { op: 'updateNode', id: '0:7', changes: { text: 'é 中 😀', visible: false } },
    { op: 'variationFingerprint', id: '0:5' },
    { op: 'variationFingerprint', id: '0:6' },
    { op: 'originalChangedSince', setOf: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [{ pluginId: 'pairdraw', key: 'variationSet', value: '{"version":2,"originalId":"0:5"}' }] } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [{ pluginId: 'open-pencil', key: 'variationSet', value: '{"version":1,"originalId":"0:5","extra":1}' }] } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [{ pluginId: 'pairdraw', key: 'variationSet', value: '{"version":1,"originalId":""}' }] } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'updateNode', id: '0:12', changes: { pluginData: [{ pluginId: 'pairdraw', key: 'variationSet', value: 'not json' }] } },
    { op: 'variationSetOf', id: '0:12' }
  ]),
  b('a component original', [
    { op: 'updateNode', id: '0:3', changes: { componentKey: 'k1', symbolDescription: 'btn' } },
    { op: 'createNode', type: 'SECTION', parent: '0:2', overrides: { pluginData: [mark('0:3')] } },
    { op: 'copyVersion', sourceId: '0:3', parent: '0:31', overrides: { name: 'Button v' } },
    { op: 'updateNode', id: '0:32', changes: { width: 160, symbolDescription: 'changed', fills: [fill(RED)] } },
    { op: 'variationToPick', id: '0:32' },
    { op: 'applyVariation', id: '0:32' },
    { op: 'getInstances', componentId: '0:3' }
  ]),
  b('a component set inside the original', [
    { op: 'createNode', type: 'COMPONENT_SET', parent: '0:5', overrides: { name: 'Set' } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:31', overrides: { name: 'State=On' } },
    { op: 'copyVersion', sourceId: '0:5', parent: '0:12', overrides: { name: 'v3' } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'copyVersion', sourceId: '0:13', parent: '0:12', overrides: { name: 'v1 copy' } },
    { op: 'variationSetOf', id: '0:12' },
    { op: 'applyVariation', id: '0:33' }
  ]),
  b('copy a version and a component into instances', [
    { op: 'copyVersion', sourceId: '0:3', parent: '0:5' },
    { op: 'copyVersion', sourceId: '0:8', parent: '0:12' },
    { op: 'copyVersion', sourceId: '0:10', parent: '0:3' },
    { op: 'copyVersion', sourceId: '0:9', parent: '0:2' },
    { op: 'variationSetOf', id: '0:12' }
  ]),
  b('discard', [
    { op: 'discardVariations', id: '0:21' },
    { op: 'variationSetOf', id: '0:5' },
    { op: 'variationSetsOnPage', pageId: '0:2' }
  ]),
  b('rescale layers inside instances', [
    { op: 'rescaleNodeTreeChanges', id: '0:8', scale: 2 },
    { op: 'rescaleNodeTreeChanges', id: '0:5', scale: 0.5 },
    { op: 'rescaleNodeTreeChanges', id: '0:16', scale: 3 },
    { op: 'rescaleNodeTree', rootId: '0:8', scale: 2 },
    { op: 'rescaleNodeTree', rootId: '0:9', scale: 1.5 },
    { op: 'rescaleNodeTree', rootId: '0:13', scale: 0.25 },
    { op: 'rescaleNodeTree', rootId: '0:3', scale: 2 },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'rescaleNodeTree', rootId: '0:12', scale: 2 },
    { op: 'rescaleNodeTree', rootId: '0:8', scale: 0 },
    { op: 'rescaleNodeTree', rootId: '0:8', scale: { $num: 'NaN' } },
    { op: 'rescaleNodeTree', rootId: 'nope', scale: 2 }
  ])
]

const OPS = [
  'copyVersion',
  'applyVariation',
  'discardVariations',
  'updateNode',
  'createNode',
  'createInstance',
  'deleteNode',
  'reparentNode',
  'variationSetOf',
  'matchLayers',
  'variationToPick',
  'variationFingerprint',
  'rescaleNodeTree'
]

interface NodeInfo {
  id: string
  type: string
  parentId: string | null
}

function readNodes(ops: Op[]): NodeInfo[] {
  const result: unknown = JSON.parse(runInstancesScript(JSON.stringify(ops)))
  const nodes = isRecord(result) && Array.isArray(result.nodes) ? result.nodes : []
  return nodes.flatMap((node: unknown) =>
    isRecord(node) && typeof node.id === 'string' && typeof node.type === 'string'
      ? [{ id: node.id, type: node.type, parentId: typeof node.parentId === 'string' ? node.parentId : null }]
      : []
  )
}

/** Whether `id` is `ancestor` or below it, so copying `ancestor` under `id` would never end. */
function within(nodes: NodeInfo[], id: string, ancestor: string): boolean {
  const parents = new Map(nodes.map((node) => [node.id, node.parentId]))
  for (let at: string | null | undefined = id, steps = 0; at && steps <= nodes.length; at = parents.get(at), steps++)
    if (at === ancestor) return true
  return false
}

/** Random edits and picks on `VARIATION_BASE`, reading the nodes after each op. */
export function generateVariationScripts(seed: number, count: number, length: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const ops: Op[] = [...VARIATION_BASE]
    for (let i = 0; i < length; i++) {
      const nodes = readNodes(ops)
      if (nodes.length > 90) break
      const all = nodes.map((node) => node.id)
      const containers = nodes
        .filter((node) => ['CANVAS', 'FRAME', 'SECTION', 'COMPONENT', 'INSTANCE'].includes(node.type))
        .map((node) => node.id)
      const sections = nodes.filter((node) => node.type === 'SECTION').map((node) => node.id)
      const name = pick(OPS)
      const any = () => pick(all)
      let op: Op
      switch (name) {
        case 'copyVersion': {
          const sourceId = any()
          const parent = sections.length > 0 && random() < 0.7 ? pick(sections) : pick(containers)
          // Copying a layer into itself recurses until the stack runs out (ADR-030).
          if (within(nodes, parent, sourceId)) continue
          op = { op: name, sourceId, parent, overrides: { name: `V${i}` } }
          break
        }
        case 'updateNode':
          op = {
            op: name,
            id: any(),
            changes: pick([{ name: `N${i}` }, { x: Math.floor(random() * 90) }, { width: 10 + Math.floor(random() * 90) }, { opacity: 0.5 }, { visible: false }, { fills: [fill(RED)] }, { locked: random() < 0.5 }])
          }
          break
        case 'createNode':
          op = { op: name, type: pick(['FRAME', 'RECTANGLE', 'TEXT', 'COMPONENT', 'SECTION']), parent: pick(containers), overrides: { name: pick(['bg', 'title', `L${i}`]) } }
          break
        case 'createInstance':
          op = { op: name, componentId: pick(nodes.filter((node) => node.type === 'COMPONENT').map((node) => node.id).concat(['0:3'])), parent: pick(containers) }
          break
        case 'reparentNode':
          op = { op: name, id: any(), parent: pick(containers) }
          break
        case 'matchLayers':
          op = { op: name, originalId: any(), versionId: any() }
          break
        case 'rescaleNodeTree':
          op = { op: name, rootId: any(), scale: pick([0.5, 2, 1.25]) }
          break
        default: {
          // Mostly a version, so picks get past the refusals.
          const versions = nodes.filter((node) => node.parentId !== null && sections.includes(node.parentId)).map((node) => node.id)
          op = { op: name, id: versions.length > 0 && random() < 0.6 ? pick(versions) : any() }
        }
      }
      ops.push(op)
    }
    ops.push({ op: 'variationSetsOnPage', pageId: '0:2' })
    scripts.push(ops)
  }
  return scripts
}
