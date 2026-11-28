import { beforeAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { registerTestFont, solidFill } from '#core-tests/helpers/figma-api'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI, type FigmaNodeProxy } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

beforeAll(() => registerTestFont())

/** A component holding a rectangle and a text layer, and an instance showing it. */
function setup() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const component = figma.createComponent()
  component.name = 'Card'
  component.resize(120, 80)
  const box = expectDefined(figma.createRectangle(), 'rectangle')
  box.name = 'Box'
  box.fills = [solidFill({ r: 0, g: 1, b: 0, a: 1 })]
  component.appendChild(box)
  const label = expectDefined(figma.createText(), 'text')
  label.name = 'Label'
  label.characters = 'Main'
  component.appendChild(label)
  const instance = expectDefined(component.createInstance(), 'instance')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  const [copyBox, copyLabel] = instance.children as FigmaNodeProxy[]
  return { editor, instance, copyBox, copyLabel }
}

const fillColor = (node: FigmaNodeProxy) => {
  const fills = node.fills
  if (!Array.isArray(fills)) return undefined
  const [fill] = fills as { color?: { r: number; g: number; b: number } }[]
  return fill?.color
}

describe('resetting the changes on one layer of an instance', () => {
  test('reports which layers carry their own changes', () => {
    const { editor, copyBox, copyLabel } = setup()
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(false)
    copyLabel.characters = 'Changed'
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(true)
    expect(editor.layerHasOverrides(copyBox.id)).toBe(false)
  })

  test('gives one layer back its component value and leaves the other changes', () => {
    const { editor, instance, copyBox, copyLabel } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    copyLabel.characters = 'Changed'

    editor.resetLayerOverrides(copyLabel.id)

    expect(copyLabel.characters).toBe('Main')
    expect(fillColor(copyBox)).toEqual({ r: 1, g: 0, b: 0 })
    expect(editor.instanceHasOverrides(instance.id)).toBe(true)
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(false)

    editor.undoAction()
    expect(copyLabel.characters).toBe('Changed')
  })
})
