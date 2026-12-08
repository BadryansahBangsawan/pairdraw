import { afterEach, beforeAll, describe, expect, test } from 'bun:test'

import { FIXTURES } from '#core-tests/helpers/fig/fixtures'
import { HEAVY_TEST_TIMEOUT_MS } from '#core-tests/helpers/test-utils'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { initCodec } from '@pairdraw/kiwi/fig/codec'
import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'

function nodeNamed(graph: SceneGraph, name: string, layoutMode?: string): SceneNode {
  const node = [...graph.getAllNodes()].find(
    (candidate) => candidate.name === name && (!layoutMode || candidate.layoutMode === layoutMode)
  )
  if (!node) throw new Error(`No node named ${name}`)
  return node
}

function placement(
  graph: SceneGraph,
  parent: SceneNode
): Array<[string, SceneNode['gridPosition']]> {
  return graph.getChildren(parent.id).map((child) => [child.name, child.gridPosition])
}

beforeAll(async () => {
  await initCodec()
})

// Each real-file case parses the 55 MB material3 fixture; collect the previous graph before the next
// parse so the suite peak is one document, not the sum of every case.
afterEach(() => {
  Bun.gc(true)
})

describe('grids in a Figma file', () => {
  test(
    'read a real frame and keep it through a save and reopen',
    async () => {
      const name = 'Building Blocks/Standard/Icon button toggleable'
      // Keep the parsed graph inside this block: GC can reclaim it before the reopened parse below.
      const prepared = await (async () => {
        const original = await parseFigFile(
          await Bun.file(`${FIXTURES}/material3.fig`).arrayBuffer()
        )
        const frame = nodeNamed(original, name, 'GRID')
        expect(frame.gridTemplateRows).toHaveLength(2)
        expect(frame.gridTemplateColumns).toHaveLength(5)
        expect(frame.gridRowGap).toBe(10)
        expect(frame.gridColumnGap).toBe(10)
        expect(frame.gridTemplateColumns.map((track) => track.sizing)).toEqual([
          'FR',
          'FR',
          'FR',
          'FR',
          'FR'
        ])
        const expected = {
          rows: frame.gridTemplateRows,
          columns: frame.gridTemplateColumns,
          placement: placement(original, frame)
        }
        expect(expected.placement.every(([, cell]) => cell !== null)).toBe(true)
        return { expected, savedBytes: await exportFigFile(original) }
      })()
      Bun.gc(true)

      const reopened = await parseFigFile(prepared.savedBytes.slice().buffer)
      const saved = nodeNamed(reopened, name, 'GRID')
      expect(saved.gridTemplateRows).toEqual(prepared.expected.rows)
      expect(saved.gridTemplateColumns).toEqual(prepared.expected.columns)
      expect(saved.gridRowGap).toBe(10)
      expect(saved.gridColumnGap).toBe(10)
      expect(placement(reopened, saved)).toEqual(prepared.expected.placement)
    },
    HEAVY_TEST_TIMEOUT_MS
  )

  test('write and reopen a cell alignment authored in Pairdraw', async () => {
    const editor = createEditor()
    const frame = editor.graph.createNode('FRAME', editor.state.currentPageId, {
      name: 'Aligned',
      width: 200,
      height: 100,
      layoutMode: 'GRID',
      gridTemplateColumns: [{ sizing: 'FIXED', value: 200 }],
      gridTemplateRows: [{ sizing: 'FIXED', value: 100 }]
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      name: 'Centred cell',
      gridChildHorizontalAlign: 'CENTER',
      gridChildVerticalAlign: 'MAX'
    })
    editor.graph.createNode('RECTANGLE', frame.id, { name: 'Untouched cell' })

    const reopened = await parseFigFile((await exportFigFile(editor.graph)).slice().buffer)
    const centred = nodeNamed(reopened, 'Centred cell')
    expect([centred.gridChildHorizontalAlign, centred.gridChildVerticalAlign]).toEqual([
      'CENTER',
      'MAX'
    ])
    const untouched = nodeNamed(reopened, 'Untouched cell')
    expect([untouched.gridChildHorizontalAlign, untouched.gridChildVerticalAlign]).toEqual([
      'AUTO',
      'AUTO'
    ])
  })

  test('write and reopen tracks, gaps, spans, and placement authored in Pairdraw', async () => {
    const editor = createEditor()
    const page = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', page, {
      name: 'Grid',
      width: 300,
      height: 200,
      layoutMode: 'GRID',
      gridTemplateColumns: [
        { sizing: 'FIXED', value: 96 },
        { sizing: 'FR', value: 1 }
      ],
      gridTemplateRows: [
        { sizing: 'AUTO', value: 0 },
        { sizing: 'FIXED', value: 64 }
      ],
      gridColumnGap: 12,
      gridRowGap: 20
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      name: 'Corner',
      gridPosition: { row: 0, column: 0, rowSpan: 1, columnSpan: 2 }
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      name: 'Tall',
      gridPosition: { row: 1, column: 1, rowSpan: 2, columnSpan: 1 }
    })

    const reopened = await parseFigFile((await exportFigFile(editor.graph)).slice().buffer)
    const saved = nodeNamed(reopened, 'Grid')
    expect(saved.layoutMode).toBe('GRID')
    expect(saved.gridTemplateColumns).toEqual(frame.gridTemplateColumns)
    expect(saved.gridTemplateRows).toEqual(frame.gridTemplateRows)
    expect(saved.gridColumnGap).toBe(12)
    expect(saved.gridRowGap).toBe(20)
    expect(placement(reopened, saved)).toEqual(placement(editor.graph, frame))
  })
})

const GRID_FRAME = 'Building Blocks/Standard/Icon button toggleable'

function recordOf(records: ReturnType<typeof parseFigBuffer>['nodeChanges'], guid?: string) {
  return records.find((record) => {
    const value = record.guid
    return (
      value !== undefined && guid !== undefined && `${value.sessionID}:${value.localID}` === guid
    )
  })
}

describe('editing a grid after import', () => {
  test(
    'moves a child of a real grid to another cell and keeps it through a save',
    async () => {
      const prepared = await (async () => {
        const original = await parseFigFile(
          await Bun.file(`${FIXTURES}/material3.fig`).arrayBuffer()
        )
        const frame = nodeNamed(original, GRID_FRAME, 'GRID')
        const child = original.getChildren(frame.id)[4]
        const childName = child.name
        original.updateNode(child.id, {
          gridPosition: { row: 1, column: 4, rowSpan: 1, columnSpan: 1 }
        })
        return { childName, savedBytes: await exportFigFile(original) }
      })()
      Bun.gc(true)

      const reopened = await parseFigFile(prepared.savedBytes.slice().buffer)
      const saved = nodeNamed(reopened, GRID_FRAME, 'GRID')
      const moved = reopened.getChildren(saved.id).find((node) => node.name === prepared.childName)
      expect(moved?.gridPosition).toEqual({ row: 1, column: 4, rowSpan: 1, columnSpan: 1 })
    },
    HEAVY_TEST_TIMEOUT_MS
  )

  test(
    'switches a real grid to horizontal and clears its grid fields',
    async () => {
      const prepared = await (async () => {
        const original = await parseFigFile(
          await Bun.file(`${FIXTURES}/material3.fig`).arrayBuffer()
        )
        const frame = nodeNamed(original, GRID_FRAME, 'GRID')
        const frameSourceId = frame.source.id ?? undefined
        const childNames = original.getChildren(frame.id).map((child) => child.name)
        original.updateNode(frame.id, { layoutMode: 'HORIZONTAL' })
        return { frameSourceId, childNames, savedBytes: await exportFigFile(original) }
      })()
      Bun.gc(true)

      const records = parseFigBuffer(prepared.savedBytes.slice().buffer).nodeChanges
      const saved = recordOf(records, prepared.frameSourceId)
      expect(saved?.stackMode).toBe('HORIZONTAL')
      expect(saved?.gridRowGap ?? 0).toBe(0)
      expect(saved?.gridColumnGap ?? 0).toBe(0)
      for (const childName of prepared.childNames) {
        const childRecord = records.find(
          (record) =>
            record.name === childName &&
            record.parentIndex?.guid !== undefined &&
            `${record.parentIndex.guid.sessionID}:${record.parentIndex.guid.localID}` ===
              prepared.frameSourceId
        )
        expect(childRecord?.gridRowAnchor ?? { sessionID: 0, localID: 0 }).toEqual({
          sessionID: 0,
          localID: 0
        })
        expect(childRecord?.gridColumnAnchor ?? { sessionID: 0, localID: 0 }).toEqual({
          sessionID: 0,
          localID: 0
        })
      }
    },
    HEAVY_TEST_TIMEOUT_MS
  )

  test('reopens an instance of a grid component with its children in their cells', async () => {
    const editor = createEditor()
    const page = editor.state.currentPageId
    const component = editor.graph.createNode('COMPONENT', page, {
      name: 'Grid component',
      width: 200,
      height: 100,
      layoutMode: 'GRID',
      gridTemplateColumns: [
        { sizing: 'FR', value: 1 },
        { sizing: 'FR', value: 1 }
      ],
      gridTemplateRows: [{ sizing: 'FR', value: 1 }],
      gridColumnGap: 6,
      gridRowGap: 6
    })
    editor.graph.createNode('RECTANGLE', component.id, {
      name: 'Right',
      gridPosition: { row: 0, column: 1, rowSpan: 1, columnSpan: 1 }
    })
    editor.graph.createNode('RECTANGLE', component.id, {
      name: 'Left',
      gridPosition: { row: 0, column: 0, rowSpan: 1, columnSpan: 1 }
    })
    editor.graph.createInstance(component.id, page)

    const reopened = await parseFigFile((await exportFigFile(editor.graph)).slice().buffer)
    const instance = [...reopened.getAllNodes()].find(
      (node) => node.type === 'INSTANCE' && node.name === 'Grid component'
    )
    expect(instance).toBeDefined()
    expect(
      reopened.getChildren(instance?.id ?? '').map((node) => [node.name, node.gridPosition])
    ).toEqual([
      ['Right', { row: 0, column: 1, rowSpan: 1, columnSpan: 1 }],
      ['Left', { row: 0, column: 0, rowSpan: 1, columnSpan: 1 }]
    ])
  })
})
