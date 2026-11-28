import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { SceneGraph } from '@pairdraw/scene-graph'
import { PAIRDRAW_PLUGIN_DATA } from '@pairdraw/scene-graph/plugin-data'

function setup() {
  const graph = new SceneGraph()
  const collection = graph.createCollection('Tokens')
  const radius = graph.createVariable('Radius', 'FLOAT', collection.id, 24)
  const gutter = graph.createVariable('Gutter', 'FLOAT', collection.id, 32)
  const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
    name: 'Bound',
    width: 40,
    height: 40,
    effects: [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 0.5 },
        offset: { x: 1, y: 2 },
        radius: 3,
        spread: 0,
        visible: true
      }
    ],
    layoutGrids: [
      { pattern: 'GRID', alignment: 'STRETCH', count: 2, gutterSize: 10, offset: 0, sectionSize: 10 }
    ]
  })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  editor.bindVariable(node.id, 'effects/0/radius', radius.id)
  editor.bindVariable(node.id, 'layoutGrids/0/gutterSize', gutter.id)
  return { graph, node, radius, gutter }
}

describe('effect and layout-grid bindings in a .fig file', () => {
  test('writes aliases where Figma keeps them and reads a file that has only those', async () => {
    const { graph, node } = setup()
    const saved = graph.getNode(node.id)!
    saved.pluginData = saved.pluginData.filter(
      (entry) => entry.key !== PAIRDRAW_PLUGIN_DATA.boundVariables.key
    )
    const bytes = await exportFigFile(graph)

    const record = (
      parseFigBuffer(new Uint8Array(bytes).slice().buffer as ArrayBuffer).nodeChanges as {
        name?: string
        effects?: { radiusVar?: { value?: { alias?: { guid?: unknown } } } }[]
        layoutGrids?: {
          numSectionsVar?: { value?: { alias?: { guid?: unknown } } }
          gutterSizeVar?: { value?: { alias?: { guid?: unknown } } }
        }[]
      }[]
    ).find((entry) => entry.name === 'Bound')
    expect(record?.effects?.[0]?.radiusVar?.value?.alias?.guid).toBeDefined()
    expect(record?.layoutGrids?.[0]?.gutterSizeVar?.value?.alias?.guid).toBeDefined()
    // Only the field with a binding gets an alias; the rest stay plain numbers.
    expect(record?.layoutGrids?.[0]?.numSectionsVar).toBeUndefined()

    const reopened = await parseFigFile(new Uint8Array(bytes))
    const back = [...reopened.nodes.values()].find((candidate) => candidate.name === 'Bound')
    expect(back?.boundVariables['effects/0/radius']).toBeDefined()
    expect(back?.boundVariables['layoutGrids/0/gutterSize']).toBeDefined()
  })

  test('writes only the radius alias for a blur effect', async () => {
    const graph = new SceneGraph()
    const collection = graph.createCollection('Tokens')
    const radius = graph.createVariable('Radius', 'FLOAT', collection.id, 12)
    const spread = graph.createVariable('Spread', 'FLOAT', collection.id, 2)
    const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
      name: 'Blurred',
      effects: [
        {
          type: 'LAYER_BLUR',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 0, y: 0 },
          radius: 4,
          spread: 0,
          visible: true
        }
      ]
    })
    const editor = createEditor({ graph, skipInitialGraphSetup: true })
    editor.bindVariable(node.id, 'effects/0/radius', radius.id)
    // Forced past the API, as a crafted file or an old build could.
    const saved = graph.getNode(node.id)!
    saved.boundVariables = { ...saved.boundVariables, 'effects/0/spread': spread.id }

    const bytes = await exportFigFile(graph)
    const record = (
      parseFigBuffer(new Uint8Array(bytes).slice().buffer as ArrayBuffer).nodeChanges as {
        name?: string
        effects?: {
          radiusVar?: { value?: { alias?: { guid?: unknown } } }
          spreadVar?: unknown
          xVar?: unknown
          yVar?: unknown
        }[]
      }[]
    ).find((entry) => entry.name === 'Blurred')
    expect(record?.effects?.[0]?.radiusVar?.value?.alias?.guid).toBeDefined()
    expect(record?.effects?.[0]?.spreadVar).toBeUndefined()
    expect(record?.effects?.[0]?.xVar).toBeUndefined()
    expect(record?.effects?.[0]?.yVar).toBeUndefined()
  })

  test('round-trip through a fresh reader and follow the variable afterwards', async () => {
    const { graph, node, radius, gutter } = setup()
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 24 })

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(new Uint8Array(bytes))
    const saved = [...reopened.nodes.values()].find((candidate) => candidate.name === 'Bound')
    expect(saved?.boundVariables['effects/0/radius']).toBe(radius.id)
    expect(saved?.boundVariables['layoutGrids/0/gutterSize']).toBe(gutter.id)
    expect(saved?.effects[0]).toMatchObject({ radius: 24 })
    expect(saved?.layoutGrids[0]).toMatchObject({ gutterSize: 32 })

    const editor = createEditor({ graph: reopened, skipInitialGraphSetup: true })
    editor.updateVariableValue(radius.id, reopened.variableCollections.get(radius.collectionId)!.defaultModeId, 40)
    editor.updateVariableValue(gutter.id, reopened.variableCollections.get(gutter.collectionId)!.defaultModeId, 60)
    expect(reopened.getNode(saved!.id)?.effects[0]).toMatchObject({ radius: 40 })
    expect(reopened.getNode(saved!.id)?.layoutGrids[0]).toMatchObject({ gutterSize: 60 })
  })
})
