import { describe, expect, test } from 'bun:test'

import { importedDocument, parsePenDocument, parsePenFile, writePenDocument } from '@pairdraw/pen'
import type { PenNode } from '@pairdraw/pen'
import { SceneGraph } from '@pairdraw/scene-graph'
import type { NodeType, SceneNode } from '@pairdraw/scene-graph'
import { swapInstanceComponent } from '@pairdraw/scene-graph/instances'

import { expectDefined, getNodeOrThrow } from './helpers/assert'
import { parseDocument } from './helpers/document'

/** A graph with one page and one child built by `seed`, and the child's id. */
function graphWith(type: NodeType, fields: Partial<SceneNode>): { graph: SceneGraph; id: string } {
  const graph = new SceneGraph()
  const page = expectDefined(graph.getPages()[0], 'page')
  const node = graph.createNode(type, page.id, fields)
  return { graph, id: node.id }
}

/** The written node with this id, from the serialized document. */
function writtenNode(text: string, id: string) {
  const document = parsePenDocument(text)
  const walk = (nodes: readonly PenNode[] | undefined): PenNode | undefined => {
    for (const node of nodes ?? []) {
      if (node.id === id) return node
      const found = walk(node.children)
      if (found) return found
    }
    return undefined
  }
  return expectDefined(walk(document.children), `node ${id}`)
}

function reopenedNode(text: string, id: string): SceneNode {
  const graph = parsePenFile(text)
  return expectDefined(
    [...graph.getAllNodes()].find((node) => node.id === id),
    `node ${id}`
  )
}

describe('whole-node pen fields', () => {
  test('writes clip on a frame without auto layout', () => {
    const { graph, id } = graphWith('FRAME', { name: 'Card', clipsContent: true })
    const text = writePenDocument(graph)
    expect(writtenNode(text, id).clip).toBe(true)
    expect(reopenedNode(text, id).clipsContent).toBe(true)
  })

  test('keeps clip on a layout frame as before', () => {
    const { graph, id } = graphWith('FRAME', {
      clipsContent: true,
      layoutMode: 'VERTICAL',
      itemSpacing: 8
    })
    const text = writePenDocument(graph)
    expect(writtenNode(text, id).clip).toBe(true)
    expect(reopenedNode(text, id).clipsContent).toBe(true)
  })

  test('a frame without clip writes no clip field', () => {
    const { graph, id } = graphWith('FRAME', { name: 'Card' })
    expect(writtenNode(writePenDocument(graph), id).clip).toBeUndefined()
  })

  test('writes the arc fields of an ellipse, and reads them back', () => {
    const arcData = {
      startingAngle: (-90 * Math.PI) / 180,
      endingAngle: (90 * Math.PI) / 180,
      innerRadius: 0.5
    }
    const { graph, id } = graphWith('ELLIPSE', { name: 'Ring', width: 400, height: 400 })
    graph.updateNode(id, { arcData })
    const text = writePenDocument(graph)
    const written = writtenNode(text, id)
    expect(written.innerRadius).toBe(0.5)
    expect(written.startAngle).toBe(90)
    expect(written.sweepAngle).toBe(-180)
    const reopened = reopenedNode(text, id).arcData
    expect(reopened).not.toBeNull()
    expect(reopened?.innerRadius).toBeCloseTo(0.5, 6)
    expect(reopened?.startingAngle).toBeCloseTo(arcData.startingAngle, 6)
    expect(reopened?.endingAngle).toBeCloseTo(arcData.endingAngle, 6)
  })

  test('a hand-written arc reopens unchanged', () => {
    const text = JSON.stringify({
      version: '2.21',
      children: [
        {
          id: 'ring',
          type: 'ellipse',
          width: 400,
          height: 400,
          innerRadius: 0.18,
          startAngle: 90,
          sweepAngle: -180
        }
      ]
    })
    const graph = parsePenFile(text)
    const node = expectDefined(
      [...graph.getAllNodes()].find((candidate) => candidate.id === 'ring')
    )
    expect(node.arcData?.innerRadius).toBeCloseTo(0.18, 6)
    expect(node.arcData?.startingAngle).toBeCloseTo((-90 * Math.PI) / 180, 6)
    expect(node.arcData?.endingAngle).toBeCloseTo((90 * Math.PI) / 180, 6)
    // Writing it back reproduces the same three pen fields.
    const written = writtenNode(writePenDocument(graph), 'ring')
    expect(written.innerRadius).toBe(0.18)
    expect(written.startAngle).toBe(90)
    expect(written.sweepAngle).toBe(-180)
  })

  test('a full ellipse writes no arc fields', () => {
    const { graph, id } = graphWith('ELLIPSE', { name: 'Dot', width: 40, height: 40 })
    const text = writePenDocument(graph)
    const written = writtenNode(text, id)
    expect(written.innerRadius).toBeUndefined()
    expect(written.startAngle).toBeUndefined()
    expect(written.sweepAngle).toBeUndefined()
    expect(reopenedNode(text, id).arcData).toBeNull()
  })

  test('writes a polygon point count the reader would otherwise default', () => {
    const { graph, id } = graphWith('POLYGON', { name: 'Star', pointCount: 7 })
    const text = writePenDocument(graph)
    expect(writtenNode(text, id).polygonCount).toBe(7)
    expect(reopenedNode(text, id).pointCount).toBe(7)
  })

  test('a three-point polygon keeps the reader default and no field', () => {
    const { graph, id } = graphWith('POLYGON', { name: 'Triangle', pointCount: 3 })
    const text = writePenDocument(graph)
    expect(writtenNode(text, id).polygonCount).toBeUndefined()
    expect(reopenedNode(text, id).pointCount).toBe(3)
  })
})

/** A reusable component, plus a consumer ref of it, in one file. */
function consumerDocument(descendants?: Record<string, Record<string, unknown>>) {
  const children: PenNode[] = [
    {
      id: 'button',
      type: 'frame',
      reusable: true,
      width: 120,
      height: 40,
      children: [
        {
          id: 'panel',
          type: 'frame',
          width: 10,
          height: 10,
          clip: false,
          children: [{ id: 'label', type: 'text', content: 'Pay' }]
        }
      ]
    }
  ]
  const ref: PenNode = { id: 'cta', type: 'ref', ref: 'button' }
  if (descendants) ref.descendants = descendants as never
  children.push(ref)
  return parseDocument(children)
}

/** The `descendants` the writer gives the ref in this file. */
function writtenDescendants(text: string) {
  const document = parsePenDocument(text)
  return document.children.find((node) => node.id === 'cta')?.descendants
}

/** The first copy of the given kind under the ref, in the reopened graph. */
function reopenedCopy(text: string, kind: SceneNode['type']): SceneNode {
  const graph = parsePenFile(text)
  const cta = expectDefined(
    [...graph.getAllNodes()].find((node) => node.id === 'cta'),
    'cta'
  )
  const walk = (nodes: readonly SceneNode[]): SceneNode | undefined => {
    for (const node of nodes) {
      if (node.type === kind) return node
      const found = walk(graph.getChildren(node.id))
      if (found) return found
    }
    return undefined
  }
  return expectDefined(walk(graph.getChildren(cta.id)), `a ${kind} copy`)
}

describe('instance override fields', () => {
  test('writes a name an instance override sets', () => {
    const graph = consumerDocument({ label: { name: 'Caption' } })
    const text = writePenDocument(graph)
    expect(writtenDescendants(text)).toEqual({ 'panel/label': { name: 'Caption' } })
    expect(reopenedCopy(text, 'TEXT').name).toBe('Caption')
  })

  test('writes a clip override', () => {
    const graph = consumerDocument({ panel: { clip: true } })
    const text = writePenDocument(graph)
    expect(writtenDescendants(text)).toEqual({ panel: { clip: true } })
    expect(reopenedCopy(text, 'FRAME').clipsContent).toBe(true)
  })

  test('writes the text growth an override sets', () => {
    const graph = consumerDocument({ label: { textGrowth: 'fixed-width' } })
    const text = writePenDocument(graph)
    expect(writtenDescendants(text)).toEqual({ 'panel/label': { textGrowth: 'fixed-width' } })
    expect(reopenedCopy(text, 'TEXT').textAutoResize).toBe('HEIGHT')
  })

  test('writes an override set to the value its component already has', () => {
    const graph = consumerDocument({ label: { content: 'Pay' } })
    expect(writtenDescendants(writePenDocument(graph))).toEqual({
      'panel/label': { content: 'Pay' }
    })
  })

  test('writes a width an override sets on a layer the layout does not size', () => {
    const graph = consumerDocument({ panel: { width: 50 } })
    const text = writePenDocument(graph)
    expect(writtenDescendants(text)).toEqual({ panel: { width: 50 } })
    expect(reopenedCopy(text, 'FRAME').width).toBe(50)
  })

  test('writes no placement, layout, or derived fields into descendants', () => {
    const graph = consumerDocument({ label: { name: 'Caption', content: 'Total' } })
    const descendants = writtenDescendants(writePenDocument(graph)) ?? {}
    const denied = [
      'x',
      'y',
      'rotation',
      'flipX',
      'flipY',
      'layoutPosition',
      'layout',
      'gap',
      'padding',
      'justifyContent',
      'alignItems',
      'layoutIncludeStroke',
      'viewBox',
      'geometry',
      'fillRule',
      'reusable',
      'slot',
      'placeholder',
      'ref'
    ]
    for (const value of Object.values(descendants)) {
      for (const key of denied) expect(value).not.toHaveProperty(key)
    }
    const label = expectDefined(descendants['panel/label'], 'label override')
    expect(label.name).toBe('Caption')
    expect(label.content).toBe('Total')
  })

  test('an instance without overrides writes no descendants and is unchanged by a rewrite', () => {
    const graph = consumerDocument()
    const first = writePenDocument(graph)
    expect(writtenDescendants(first)).toBeUndefined()
    expect(writePenDocument(parsePenFile(first))).toBe(first)
  })
})

/** A component holding an instance of another component, and a consumer ref of the outer one. */
function nestedDocument(descendants?: Record<string, Record<string, unknown>>) {
  const children: PenNode[] = [
    {
      id: 'labelComp',
      type: 'frame',
      reusable: true,
      width: 40,
      height: 20,
      children: [{ id: 'label', type: 'text', content: 'Pay' }]
    },
    {
      id: 'button',
      type: 'frame',
      reusable: true,
      width: 120,
      height: 40,
      children: [{ id: 'inner', type: 'ref', ref: 'labelComp' }]
    }
  ]
  const ref: PenNode = { id: 'cta', type: 'ref', ref: 'button' }
  if (descendants) ref.descendants = descendants as never
  children.push(ref)
  return parseDocument(children)
}

describe('nested instance overrides', () => {
  test('writes a same-file nested override as a flat path and reopens it', () => {
    const graph = nestedDocument({ 'inner/label': { content: 'Buy' } })
    const warnings: string[] = []
    const text = writePenDocument(graph, { warnings })
    const descendants = writtenDescendants(text) ?? {}
    expect(descendants['inner/label']).toEqual({ content: 'Buy' })
    const reopened = parsePenFile(text)
    const cta = getNodeOrThrow(reopened, 'cta')
    expect(cta.type).toBe('INSTANCE')
    const inner = expectDefined(
      reopened.getChildren(cta.id).find((node) => node.type === 'INSTANCE'),
      'nested instance'
    )
    expect(reopened.getChildren(inner.id).find((node) => node.type === 'TEXT')?.text).toBe('Buy')
    expect(warnings.filter((warning) => warning.includes('left out')).length).toBe(0)
  })

  test('leaves an imported nested override out, because its ids are not in the file', () => {
    const library = {
      version: '2.21',
      children: [
        {
          id: 'labelComp',
          type: 'frame',
          reusable: true,
          width: 40,
          height: 20,
          children: [{ id: 'label', type: 'text', content: 'Pay' }]
        },
        {
          id: 'button',
          type: 'frame',
          reusable: true,
          width: 120,
          height: 40,
          children: [{ id: 'inner', type: 'ref', ref: 'labelComp' }]
        }
      ]
    }
    const imports = new Map([
      ['ui', importedDocument('ui', '../library/ui.lib.pen', library, new Map())]
    ])
    const graph = parseDocument(
      [
        {
          id: 'cta',
          type: 'ref',
          ref: 'ui:button',
          descendants: { 'ui:inner/ui:label': { content: 'Buy' } }
        }
      ],
      { imports: { ui: '../library/ui.lib.pen' } },
      { imports }
    )
    const warnings: string[] = []
    const text = writePenDocument(graph, { warnings })
    const document = parsePenDocument(text)
    expect(document.children.find((node) => node.id === 'cta')?.type).toBe('ref')
    expect(warnings.filter((warning) => warning.includes('left out')).length).toBe(1)
  })

  test('flattens a nested component swap the file cannot name, with one warning', () => {
    const graph = nestedDocument({ inner: { type: 'ref', ref: 'labelComp' } })
    const warnings: string[] = []
    const text = writePenDocument(graph, { warnings })
    // The component a nested instance swaps to is materialized under an internal id, so the file
    // cannot name it; the instance keeps what it shows instead of a wrong ref.
    const document = parsePenDocument(text)
    expect(document.children.find((node) => node.id === 'cta')?.type).toBe('frame')
    expect(warnings.filter((warning) => warning.includes('detached')).length).toBe(1)
  })

  test('flattens a swap the file cannot name, with one warning', () => {
    const graph = nestedDocument()
    const cta = getNodeOrThrow(graph, 'cta')
    const inner = expectDefined(
      graph.getChildren(cta.id).find((node) => node.type === 'INSTANCE'),
      'nested instance'
    )
    const page = expectDefined(graph.getPages()[0], 'page')
    const ghost = graph.createNode('COMPONENT', page.id, { name: 'Ghost', width: 10, height: 10 })
    const realId = ghost.id
    // The swap names a component, then the document loses it: the file cannot name the swap.
    swapInstanceComponent(graph, inner.id, realId)
    graph.deleteNode(realId)
    const warnings: string[] = []
    const text = writePenDocument(graph, { warnings })
    const document = parsePenDocument(text)
    expect(document.children.find((node) => node.id === 'cta')?.type).toBe('frame')
    expect(warnings.filter((warning) => warning.includes('detached')).length).toBe(1)
  })
})

describe('a swapped icon that carries fields of its own', () => {
  test('keeps the instance link and writes the glyph with the fields it can name', () => {
    const library = {
      version: '2.21',
      children: [
        {
          id: 'button',
          type: 'frame',
          reusable: true,
          width: 64,
          height: 24,
          children: [
            { id: 'glyph', type: 'icon', library: 'lucide', icon: 'moon', width: 16, height: 16 }
          ]
        }
      ]
    }
    const imports = new Map([
      ['ui', importedDocument('ui', '../library/ui.lib.pen', library, new Map())]
    ])
    const graph = parseDocument(
      [
        {
          id: 'cta',
          type: 'ref',
          ref: 'ui:button',
          descendants: { 'ui:glyph': { icon: 'star', library: 'lucide', fill: '#FF0000' } }
        }
      ],
      { imports: { ui: '../library/ui.lib.pen' } },
      { imports }
    )
    const warnings: string[] = []
    const document = parsePenDocument(writePenDocument(graph, { warnings }))
    const cta = document.children.find((node) => node.id === 'cta')
    expect(cta?.type).toBe('ref')
    expect(cta?.descendants?.['ui:glyph']).toMatchObject({ icon: 'star' })
    expect(warnings.filter((warning) => warning.includes('detached')).length).toBe(0)
  })
})

describe('the override field table', () => {
  test('every pen field is either writable or on the denylist, and the denylist matches the spec', async () => {
    const { PEN_DENIED_OVERRIDE_FIELDS, PEN_OVERRIDE_FIELDS } = await import('../src/write')
    const { PEN_PROPERTY_FIELDS } = await import('../src/nodes')
    for (const field of PEN_PROPERTY_FIELDS) {
      expect(PEN_DENIED_OVERRIDE_FIELDS.has(field) || PEN_OVERRIDE_FIELDS.includes(field)).toBe(
        true
      )
    }
    expect([...PEN_DENIED_OVERRIDE_FIELDS].sort()).toEqual(
      [
        'alignItems',
        'fillRule',
        'flipX',
        'flipY',
        'gap',
        'geometry',
        'innerRadius',
        'justifyContent',
        'layout',
        'layoutIncludeStroke',
        'layoutPosition',
        'padding',
        'placeholder',
        'polygonCount',
        'ref',
        'reusable',
        'rotation',
        'slot',
        'startAngle',
        'sweepAngle',
        'viewBox',
        'x',
        'y'
      ].sort()
    )
  })
})

describe('byte identity', () => {
  test('a layout frame that clips writes its clip and stays stable across a rewrite', () => {
    const { graph, id } = graphWith('FRAME', {
      clipsContent: true,
      layoutMode: 'VERTICAL',
      itemSpacing: 8
    })
    const first = writePenDocument(graph)
    expect(writtenNode(first, id).clip).toBe(true)
    expect(writePenDocument(parsePenFile(first))).toBe(first)
  })

  test('turning clip on a non-layout frame adds the clip field and nothing else', () => {
    const { graph, id } = graphWith('FRAME', { name: 'Card' })
    const before = writePenDocument(graph)
    graph.updateNode(id, { clipsContent: true })
    const after = writePenDocument(graph)
    expect(after.replace(/\n\s*"clip": true,/, '')).toBe(before)
  })
})

describe('nested overrides the decision singled out', () => {
  test('two instances of one component keep their own nested overrides apart', () => {
    const graph = parseDocument([
      {
        id: 'labelComp',
        type: 'frame',
        reusable: true,
        width: 40,
        height: 20,
        children: [{ id: 'label', type: 'text', content: 'Pay' }]
      },
      {
        id: 'button',
        type: 'frame',
        reusable: true,
        width: 120,
        height: 40,
        children: [{ id: 'inner', type: 'ref', ref: 'labelComp' }]
      },
      {
        id: 'ctaA',
        type: 'ref',
        ref: 'button',
        descendants: { 'inner/label': { content: 'Buy' } }
      },
      {
        id: 'ctaB',
        type: 'ref',
        ref: 'button',
        descendants: { 'inner/label': { content: 'Sell' } }
      }
    ])
    const document = parsePenDocument(writePenDocument(graph))
    const a = document.children.find((node) => node.id === 'ctaA')?.descendants?.['inner/label']
    const b = document.children.find((node) => node.id === 'ctaB')?.descendants?.['inner/label']
    expect(a).toEqual({ content: 'Buy' })
    expect(b).toEqual({ content: 'Sell' })

    const reopened = parsePenFile(writePenDocument(graph))
    const textOf = (refId: string) => {
      const cta = getNodeOrThrow(reopened, refId)
      const inner = expectDefined(
        reopened.getChildren(cta.id).find((node) => node.type === 'INSTANCE'),
        `nested instance of ${refId}`
      )
      return reopened.getChildren(inner.id).find((node) => node.type === 'TEXT')?.text
    }
    expect(textOf('ctaA')).toBe('Buy')
    expect(textOf('ctaB')).toBe('Sell')
  })

  test('a nameable glyph swap plus a deeper override keeps the ref and counts the override', () => {
    const graph = parseDocument([
      {
        id: 'labelComp',
        type: 'frame',
        reusable: true,
        width: 40,
        height: 20,
        children: [{ id: 'label', type: 'text', content: 'Pay' }]
      },
      {
        id: 'button',
        type: 'frame',
        reusable: true,
        width: 120,
        height: 40,
        children: [{ id: 'inner', type: 'ref', ref: 'labelComp' }]
      },
      {
        // An icon layer inside a component makes the reader generate an icon component with a
        // pen/iconOrigin entry; that generated component is the only nameable glyph swap target.
        id: 'glyphHolder',
        type: 'frame',
        reusable: true,
        width: 16,
        height: 16,
        children: [
          { id: 'glyph', type: 'icon', library: 'lucide', icon: 'star', width: 16, height: 16 }
        ]
      },
      { id: 'cta', type: 'ref', ref: 'button' }
    ])
    const cta = getNodeOrThrow(graph, 'cta')
    const inner = expectDefined(
      graph.getChildren(cta.id).find((node) => node.type === 'INSTANCE'),
      'nested instance'
    )
    const oldLabelId = expectDefined(graph.getChildren(inner.id)[0], 'nested label copy').id
    const holder = expectDefined(graph.getNode('glyphHolder'), 'glyph holder')
    const iconComponentId = expectDefined(
      graph.getChildren(holder.id).find((node) => node.type === 'INSTANCE')?.componentId,
      'generated icon component'
    )

    swapInstanceComponent(graph, inner.id, iconComponentId)
    // The override the swap cannot name: recorded under the copy the glyph no longer has. The
    // scene-graph instance helpers are not public exports, so the map goes in through updateNode.
    const overrides = inner.instanceOverrides
    graph.updateNode(inner.id, {
      instanceOverrides: {
        ...overrides,
        descendants: new Map([...overrides.descendants, [oldLabelId, new Map([['content', true]])]])
      }
    })

    const warnings: string[] = []
    const text = writePenDocument(graph, { warnings })
    expect(writtenDescendants(text)?.['inner']).toEqual({ icon: 'star', library: 'lucide' })
    expect(parsePenDocument(text).children.find((node) => node.id === 'cta')?.type).toBe('ref')
    expect(getNodeOrThrow(parsePenFile(text), 'cta')?.type).toBe('INSTANCE')
    expect(warnings.filter((warning) => warning.includes('left out'))).toEqual([
      'Instance overrides a Pencil.dev file cannot name were left out (1); the instance still links to its component.'
    ])
    expect(warnings.filter((warning) => warning.includes('detached')).length).toBe(0)
  })
})
