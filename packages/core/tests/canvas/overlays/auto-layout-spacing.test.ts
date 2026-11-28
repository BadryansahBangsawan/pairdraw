import { describe, expect, test } from 'bun:test'

import { autoLayoutSpacingBands } from '#core/canvas/overlays/auto-layout-hover'
import { SceneGraph } from '@pairdraw/scene-graph'

/** A 300 × 100 row with four pads and three 40 × 20 children, 12 apart. */
function row() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Row',
    width: 300,
    height: 100,
    layoutMode: 'HORIZONTAL',
    paddingTop: 10,
    paddingRight: 20,
    paddingBottom: 10,
    paddingLeft: 30,
    itemSpacing: 12
  })
  const child = (name: string, x: number, extra: Record<string, unknown> = {}) =>
    graph.createNode('RECTANGLE', frame.id, {
      name,
      x,
      y: 10,
      width: 40,
      height: 20,
      ...extra
    })
  return { graph, frame, child }
}

describe('auto layout spacing bands', () => {
  test('covers every padding side and the gaps between children', () => {
    const { graph, frame, child } = row()
    child('A', 30)
    child('B', 82)
    child('C', 134)

    const bands = autoLayoutSpacingBands(graph, frame.id)
    expect(bands?.padding.map((band) => [band.side, band.value])).toEqual([
      ['top', 10],
      ['right', 20],
      ['bottom', 10],
      ['left', 30]
    ])
    expect(bands?.gaps.map((band) => [band.axis, band.index, band.value])).toEqual([
      ['primary', 0, 12],
      ['primary', 1, 12]
    ])
    expect(bands?.gaps.map((band) => [band.rect.x, band.rect.width])).toEqual([
      [70, 12],
      [122, 12]
    ])
  })

  test('leaves hidden and absolutely positioned children out of the gaps', () => {
    const hidden = row()
    hidden.child('A', 30)
    hidden.child('B', 82, { visible: false })
    hidden.child('C', 134)
    const hiddenBands = autoLayoutSpacingBands(hidden.graph, hidden.frame.id)
    // The hidden middle child leaves one gap between the two that remain.
    expect(hiddenBands?.gaps).toHaveLength(1)
    expect(hiddenBands?.padding).toHaveLength(4)

    const absolute = row()
    absolute.child('A', 30)
    absolute.child('B', 200, { layoutPositioning: 'ABSOLUTE' })
    const absoluteBands = autoLayoutSpacingBands(absolute.graph, absolute.frame.id)
    expect(absoluteBands?.gaps).toEqual([])
  })

  test('adds the gap between wrapped lines', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      name: 'Wrap',
      width: 300,
      height: 200,
      layoutMode: 'HORIZONTAL',
      layoutWrap: 'WRAP',
      itemSpacing: 12,
      counterAxisSpacing: 8
    })
    for (const [name, x, y] of [
      ['A', 0, 0],
      ['B', 52, 0],
      ['C', 0, 60],
      ['D', 52, 60]
    ] as const) {
      graph.createNode('RECTANGLE', frame.id, { name, x, y, width: 40, height: 20 })
    }
    const bands = autoLayoutSpacingBands(graph, frame.id)
    expect(bands?.gaps.filter((band) => band.axis === 'counter').map((band) => band.value)).toEqual([
      8
    ])
  })

  test('has no bands for a layer that is not a flow layout', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const plain = graph.createNode('FRAME', page.id, { name: 'Plain', width: 100, height: 100 })
    expect(autoLayoutSpacingBands(graph, plain.id)).toBeNull()
    expect(autoLayoutSpacingBands(graph, 'missing')).toBeNull()
  })
})
