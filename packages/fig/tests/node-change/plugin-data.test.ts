import { describe, expect, test } from 'bun:test'

import {
  extractBoundVariables,
  extractExportSettings,
  extractLibrarySource,
  extractTextPathBox
} from '#fig/node-change/plugin-data'

import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { clampExportScale } from '@pairdraw/scene-graph/export-scale'
import { PAIRDRAW_PLUGIN_DATA, PAIRDRAW_PLUGIN_ID } from '@pairdraw/scene-graph/plugin-data'

function withPluginValue(key: string, value: string, extra: NodeChange = {}): NodeChange {
  return { ...extra, pluginData: [{ pluginID: PAIRDRAW_PLUGIN_ID, key, value }] }
}

describe('Pairdraw plugin data readers', () => {
  test('textPathBox requires finite numbers and a positive size', () => {
    const box = { x: 1, y: 2, width: 30, height: 40 }
    expect(
      extractTextPathBox(withPluginValue(PAIRDRAW_PLUGIN_DATA.textPathBox.key, JSON.stringify(box)))
    ).toEqual(box)
    for (const value of [
      '{not json',
      'null',
      JSON.stringify({ ...box, width: 0 }),
      JSON.stringify({ ...box, x: '1' })
    ]) {
      expect(
        extractTextPathBox(withPluginValue(PAIRDRAW_PLUGIN_DATA.textPathBox.key, value))
      ).toBeNull()
    }
  })

  test('bound variables keep string entries and drop the rest', () => {
    const value = JSON.stringify({ opacity: 'VariableID:1:2', width: 3 })
    expect(
      extractBoundVariables(withPluginValue(PAIRDRAW_PLUGIN_DATA.boundVariables.key, value))
    ).toEqual({
      opacity: 'VariableID:1:2'
    })
    for (const malformed of ['{not json', '["VariableID:1:2"]', '"VariableID:1:2"']) {
      expect(
        extractBoundVariables(withPluginValue(PAIRDRAW_PLUGIN_DATA.boundVariables.key, malformed))
      ).toEqual({})
    }
  })

  test("reads Figma's own effect and grid aliases into the same paths", () => {
    const alias = (sessionID: number, localID: number) => ({
      dataType: 'ALIAS',
      resolvedDataType: 'FLOAT',
      value: { alias: { guid: { sessionID, localID } } }
    })
    const nc: NodeChange = {
      effects: [
        {
          type: 'DROP_SHADOW',
          colorVar: alias(1, 1),
          radiusVar: alias(1, 2),
          spreadVar: alias(1, 3),
          xVar: alias(1, 4),
          yVar: alias(1, 5)
        }
      ],
      layoutGrids: [
        {
          numSectionsVar: alias(1, 6),
          offsetVar: alias(1, 7),
          sectionSizeVar: alias(1, 8),
          gutterSizeVar: alias(1, 9)
        }
      ]
    }
    expect(extractBoundVariables(nc)).toEqual({
      'effects/0/color': '1:1',
      'effects/0/radius': '1:2',
      'effects/0/spread': '1:3',
      'effects/0/offsetX': '1:4',
      'effects/0/offsetY': '1:5',
      'layoutGrids/0/count': '1:6',
      'layoutGrids/0/offset': '1:7',
      'layoutGrids/0/sectionSize': '1:8',
      'layoutGrids/0/gutterSize': '1:9'
    })
  })

  test("Figma's own alias wins over a plugin-data binding that disagrees", () => {
    const plugin = JSON.stringify({ 'effects/0/color': '8:8', 'effects/0/radius': '9:9' })
    const nc: NodeChange = {
      effects: [
        {
          type: 'DROP_SHADOW',
          colorVar: {
            dataType: 'ALIAS',
            resolvedDataType: 'COLOR',
            value: { alias: { guid: { sessionID: 2, localID: 3 } } }
          },
          radiusVar: {
            dataType: 'ALIAS',
            resolvedDataType: 'FLOAT',
            value: { alias: { guid: { sessionID: 1, localID: 2 } } }
          }
        }
      ]
    }
    expect(
      extractBoundVariables(withPluginValue(PAIRDRAW_PLUGIN_DATA.boundVariables.key, plugin, nc))
    ).toEqual({ 'effects/0/color': '2:3', 'effects/0/radius': '1:2' })
  })

  test('export settings clamp scales and fall back to native settings when any entry is invalid', () => {
    const native: NodeChange = {
      exportSettings: [{ imageType: 'SVG', constraint: { type: 'CONTENT_SCALE', value: 1 } }]
    }
    expect(
      extractExportSettings(
        withPluginValue(
          PAIRDRAW_PLUGIN_DATA.exportSettings.key,
          JSON.stringify([{ scale: 1000, format: 'png' }])
        )
      )
    ).toEqual([{ scale: clampExportScale(1000), format: 'png' }])
    for (const value of [
      '{not json',
      JSON.stringify({ scale: 1, format: 'png' }),
      JSON.stringify([
        { scale: 2, format: 'png' },
        { scale: 1, format: 'gif' }
      ])
    ]) {
      expect(
        extractExportSettings(
          withPluginValue(PAIRDRAW_PLUGIN_DATA.exportSettings.key, value, native)
        )
      ).toEqual([{ scale: 1, format: 'svg' }])
    }
  })

  test('library source defaults its optional fields and rejects a malformed identity', () => {
    const identity = { libraryId: 'lib', assetKey: 'button', revisionId: 'r1' }
    expect(
      extractLibrarySource(
        withPluginValue(
          PAIRDRAW_PLUGIN_DATA.librarySource.key,
          JSON.stringify({ identity, readOnly: 'yes' })
        )
      )
    ).toEqual({ identity, sourceNodeId: null, readOnly: false })
    expect(
      extractLibrarySource(
        withPluginValue(
          PAIRDRAW_PLUGIN_DATA.librarySource.key,
          JSON.stringify({ identity, sourceNodeId: '1:2', readOnly: true })
        )
      )
    ).toEqual({ identity, sourceNodeId: '1:2', readOnly: true })
    for (const value of [
      '{not json',
      JSON.stringify({ identity: { ...identity, revisionId: 1 } })
    ]) {
      expect(
        extractLibrarySource(withPluginValue(PAIRDRAW_PLUGIN_DATA.librarySource.key, value))
      ).toBeNull()
    }
  })
})
