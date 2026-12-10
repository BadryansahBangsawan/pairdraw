/**
 * S3 shader uniform binding scripts: hand-written cases for `bindVariable` on
 * `fills/<n>/uniforms/<name>` and `strokes/<n>/uniforms/<name>` (the binding lands in the paint's
 * source shader entry in `pluginData`), and a fixed-seed generator of layers with image paints,
 * shader entries and uniform bindings.
 */
type Op = Record<string, unknown>

const CLEAR = { r: 0, g: 0, b: 0, a: 0 }
const image = (hash: string) => ({
  type: 'IMAGE',
  color: CLEAR,
  opacity: 1,
  visible: true,
  imageHash: hash,
  imageScaleMode: 'FILL'
})
const solid = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
const imageStroke = (hash: string) => ({ ...image(hash), weight: 1, align: 'CENTER' })
const entry = (value: string, key = 'shader', pluginId = 'pairdraw') => ({ pluginId, key, value })
const shader = (value: unknown, pluginId?: string) => entry(JSON.stringify(value), 'shader', pluginId)

const PLUGIN_DATA = [
  shader({ image: 'img1', source: 'void main() {}', uniforms: { speed: 1, tint: '#ff0000' }, frame: { width: 10, height: 10, preset: 'k' } }),
  shader({ image: 'img2', preset: { components: [{ type: 'Swirl', props: { a: 1 } }] } }),
  shader({ image: 'img3', source: 'stroke', uniformBindings: { a: '0:1', 1: 'z' } }, 'open-pencil'),
  entry('not json'),
  shader({ image: 'gone', source: 'y' }),
  shader({ image: 'img4', source: '' }),
  entry('keep', 'other'),
  shader({ image: 'img1', source: 'duplicate', extra: true })
]

/** Collection 0:3 (mode 0:4) with variables 0:5 COLOR, 0:6 FLOAT, 0:7 BOOLEAN, 0:8 STRING; rectangle 0:9
 * with image fills img1 (source), img2 (preset), img4 (invalid entry), a solid fill and an image
 * stroke img3; rectangle 0:10 with no shader entries. */
const SETUP: Op[] = [
  { op: 'createCollection', name: 'Shaders' },
  { op: 'createVariable', name: 'tint', type: 'COLOR', collectionId: '0:3', value: { r: 0, g: 1, b: 0, a: 1 } },
  { op: 'createVariable', name: 'speed', type: 'FLOAT', collectionId: '0:3', value: 2 },
  { op: 'createVariable', name: 'on', type: 'BOOLEAN', collectionId: '0:3', value: true },
  { op: 'createVariable', name: 'label', type: 'STRING', collectionId: '0:3', value: 'x' },
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:2',
    overrides: {
      fills: [image('img1'), image('img2'), image('img4'), solid, image('')],
      strokes: [imageStroke('img3')],
      pluginData: PLUGIN_DATA
    }
  },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { fills: [image('img1')] } }
]

const node = (id: string): Op => ({ op: 'getNode', id })
const bind = (nodeId: string, field: string, variableId: string): Op => ({ op: 'bindVariable', nodeId, field, variableId })

export const UNIFORM_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  {
    name: 'shader uniform bindings',
    ops: [
      ...SETUP,
      bind('0:9', 'fills/0/uniforms/speed', '0:6'),
      node('0:9'),
      bind('0:9', 'fills/0/uniforms/speed', '0:7'),
      bind('0:9', 'fills/0/uniforms/__proto__', '0:5'),
      bind('0:9', 'fills/00/uniforms/Z9', '0:6'),
      bind('0:9', 'fills/1/uniforms/x', '0:6'),
      bind('0:9', 'fills/2/uniforms/x', '0:6'),
      bind('0:9', 'fills/3/uniforms/x', '0:6'),
      bind('0:9', 'fills/4/uniforms/x', '0:6'),
      node('0:9'),
      bind('0:9', 'strokes/0/uniforms/a_1', '0:5'),
      node('0:9'),
      bind('0:9', 'fills/0/uniforms/text', '0:8'),
      bind('0:9', 'fills/5/uniforms/x', '0:6'),
      bind('0:9', 'fills/99999999999999999999/uniforms/x', '0:6'),
      bind('0:9', 'strokes/1/uniforms/x', '0:6'),
      bind('0:9', 'fills/0/uniforms/9bad', '0:6'),
      bind('0:9', 'fills/0/uniforms/', '0:6'),
      bind('0:9', 'effects/0/uniforms/x', '0:6'),
      bind('0:9', 'fills/0/uniforms/x', 'missing'),
      bind('missing', 'fills/0/uniforms/x', '0:6'),
      { op: 'unbindVariable', nodeId: '0:9', field: 'fills/0/uniforms/speed' },
      bind('0:10', 'fills/0/uniforms/speed', '0:6'),
      { op: 'updateNode', id: '0:10', changes: { fills: [] } },
      bind('0:10', 'fills/0/uniforms/speed', '0:6'),
      node('0:9'),
      { op: 'variablesState' }
    ]
  },
  {
    name: 'shader uniform bindings with listeners and scopes',
    ops: [
      ...SETUP,
      { op: 'onNodeEvents', name: 'seen', events: ['updated'] },
      { op: 'observeNodeChanges', name: 'obs', hooks: ['before'] },
      { op: 'withLayoutMutations', ops: [bind('0:9', 'fills/0/uniforms/speed', '0:6'), bind('0:9', 'fills/1/uniforms/speed', '0:6')] },
      { op: 'applyImportedStateDuring', ops: [bind('0:9', 'fills/0/uniforms/tint', '0:5')] },
      { op: 'onNodeEvents', name: 'boom', events: ['updated'], throws: 'updated' },
      bind('0:9', 'fills/0/uniforms/on', '0:7'),
      node('0:9')
    ]
  }
]

/** A tiny deterministic generator, as `core/generate.ts`'s `prng` is passed in. */
export function generateUniformScripts(seed: number, count: number, length: number, prng: (seed: number) => () => number): Op[][] {
  const rand = prng(seed)
  const int = (n: number) => Math.floor(rand() * n)
  const pick = <T>(list: readonly T[]): T => list[int(list.length)] as T
  const hashes = ['a', 'b', 'c', '']
  const scripts: Op[][] = []
  for (let s = 0; s < count; s += 1) {
    const ops: Op[] = [
      { op: 'createCollection', name: 'C' },
      { op: 'createVariable', name: 'c', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 1, b: 1, a: 1 } },
      { op: 'createVariable', name: 'f', type: 'FLOAT', collectionId: '0:3', value: 1 },
      { op: 'createVariable', name: 'b', type: 'BOOLEAN', collectionId: '0:3', value: false },
      { op: 'createVariable', name: 's', type: 'STRING', collectionId: '0:3', value: 's' }
    ]
    const layers: string[] = []
    let next = 9
    for (let i = 0; i < length; i += 1) {
      const r = rand()
      if (r < 0.25 || layers.length === 0) {
        const paints = Array.from({ length: 1 + int(3) }, () => (rand() < 0.8 ? image(pick(hashes)) : solid))
        const entries = Array.from({ length: int(4) }, () =>
          rand() < 0.6
            ? shader({ image: pick(hashes), source: `s${int(3)}`, ...(rand() < 0.4 ? { uniformBindings: { k: `0:${int(9)}` } } : {}) }, rand() < 0.2 ? 'open-pencil' : undefined)
            : shader({ image: pick(hashes), preset: { components: [{ type: 'Swirl' }] } })
        )
        ops.push({
          op: 'createNode',
          type: pick(['RECTANGLE', 'FRAME', 'ELLIPSE']),
          parent: layers.length > 0 && rand() < 0.3 ? pick(layers) : '0:2',
          overrides: { fills: paints, strokes: rand() < 0.5 ? [] : [imageStroke(pick(hashes))], pluginData: entries }
        })
        layers.push(`0:${next}`)
        next += 1
      } else if (r < 0.85) {
        const list = rand() < 0.75 ? 'fills' : 'strokes'
        const name = pick(['speed', 'tint', 'on', '_x', 'k'])
        ops.push(bind(pick(layers), `${list}/${int(3)}/uniforms/${name}`, `0:${5 + int(4)}`))
      } else if (r < 0.9) {
        ops.push({ op: 'unbindVariable', nodeId: pick(layers), field: `fills/${int(2)}/uniforms/speed` })
      } else if (r < 0.95) {
        ops.push({ op: 'updateNode', id: pick(layers), changes: { fills: [image(pick(hashes))] } })
      } else {
        ops.push(node(pick(layers)))
      }
    }
    ops.push({ op: 'variablesState' })
    scripts.push(ops)
  }
  return scripts
}
