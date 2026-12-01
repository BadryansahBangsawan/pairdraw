import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import * as v from 'valibot'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { setRadius } from '#core/tools/modify/geometry'
import { setFill, setStroke } from '#core/tools/modify/paint'
import { getCSS } from '#core/tools/read/css'

function doc() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const box = figma.createRectangle()
  box.resize(100, 60)
  return { graph, figma, box }
}

describe('set_radius takes CSS shorthand', () => {
  test('four values read clockwise from the top left', () => {
    const { graph, figma, box } = doc()

    setRadius.execute(figma, v.parse(setRadius.input, { id: box.id, radius: '12px 12px 4px 0' }))

    const node = expectDefined(graph.getNode(box.id), 'box')
    expect([
      node.topLeftRadius,
      node.topRightRadius,
      node.bottomRightRadius,
      node.bottomLeftRadius
    ]).toEqual([12, 12, 4, 0])
  })

  test('a number still sets every corner', () => {
    const { graph, figma, box } = doc()

    setRadius.execute(figma, v.parse(setRadius.input, { id: box.id, radius: 8 }))

    expect(expectDefined(graph.getNode(box.id), 'box').cornerRadius).toBe(8)
  })

  test('refuses more values than corners', () => {
    const { figma, box } = doc()

    const result = setRadius.execute(
      figma,
      v.parse(setRadius.input, { id: box.id, radius: '1px 2px 3px 4px 5px' })
    ) as { error?: string }

    expect(result.error).toBe('"radius" takes 1 to 4 lengths, got 5')
  })
})

describe('set_fill takes a token name', () => {
  function tokenDoc(name = 'color/brand', hex = { r: 0.31, g: 0.275, b: 0.898, a: 1 }) {
    const { graph, figma, box } = doc()
    const collection = graph.createCollection('Theme')
    const variable = graph.createVariable(name, 'COLOR', collection.id, hex)
    return { graph, figma, box, variable, collection }
  }

  test('binds the fill to the token instead of painting it', () => {
    const { graph, figma, box, variable } = tokenDoc()

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'var(--color/brand)' })
    )

    expect(result).toMatchObject({ bound: 'color/brand' })
    const node = expectDefined(graph.getNode(box.id), 'box')
    expect(node.boundVariables['fills/0/color']).toBe(variable.id)
    expect(node.fills[0]).toMatchObject({ type: 'SOLID', color: { r: 0.31, g: 0.275, b: 0.898 } })
  })

  test('a token that does not exist is refused, naming where tokens live', () => {
    const { graph, figma, box } = doc()
    const before = expectDefined(graph.getNode(box.id), 'box').fills

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'var(--color/missing)' })
    ) as { error?: string }

    expect(result.error).toContain('color/missing')
    expect(result.error).toContain('find_variables')
    expect(expectDefined(graph.getNode(box.id), 'box').fills).toEqual(before)
  })

  test('a name two variables share is refused, listing both', () => {
    const { graph, figma, box } = tokenDoc()
    const before = expectDefined(graph.getNode(box.id), 'box').fills
    const second = graph.createCollection('Dark')
    graph.createVariable('color/brand', 'COLOR', second.id, { r: 0, g: 0, b: 0, a: 1 })

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'var(--color/brand)' })
    ) as { error?: string }

    expect(result.error).toContain('2 variables named "color/brand"')
    expect(expectDefined(graph.getNode(box.id), 'box').fills).toEqual(before)
  })

  test('a token shared with a gradient is refused, never painted solid', () => {
    const { graph, figma, box } = tokenDoc()
    const before = expectDefined(graph.getNode(box.id), 'box').fills

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, {
        id: box.id,
        gradient: 'top-bottom',
        color: 'var(--color/brand)',
        color_end: '#FFFFFF'
      })
    ) as { error?: string }

    expect(result.error).toContain('gradient')
    expect(expectDefined(graph.getNode(box.id), 'box').fills).toEqual(before)
  })

  test('a token as the gradient end is refused, never painted solid', () => {
    const { graph, figma, box } = tokenDoc('color/end')
    const before = expectDefined(graph.getNode(box.id), 'box').fills

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, {
        id: box.id,
        gradient: 'left-right',
        color: '#4F46E5',
        color_end: 'var(--color/end)'
      })
    ) as { error?: string }

    expect(result.error).toContain('gradient')
    expect(expectDefined(graph.getNode(box.id), 'box').fills).toEqual(before)
  })

  test('a token name with a space binds, as get_css writes it', () => {
    const { graph, figma, box, variable } = tokenDoc('Brand Primary')

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'var(--Brand Primary, #4F46E5)' })
    )

    expect(result).toMatchObject({ bound: 'Brand Primary' })
    expect(expectDefined(graph.getNode(box.id), 'box').boundVariables['fills/0/color']).toBe(
      variable.id
    )
  })

  test('a hex colour still paints as before', () => {
    const { graph, figma, box } = doc()

    setFill.execute(figma, v.parse(setFill.input, { id: box.id, color: '#ff0000' }))

    expect(expectDefined(graph.getNode(box.id), 'box').fills[0]).toMatchObject({
      type: 'SOLID',
      color: { r: 1, g: 0, b: 0 }
    })
  })
})

describe('set_fill takes the colours get_css writes in a Display P3 document', () => {
  /** A box in a document whose stored components are Display P3. */
  function p3Doc() {
    const graph = new SceneGraph()
    graph.documentColorSpace = 'display-p3'
    const figma = new FigmaAPI(graph)
    const box = figma.createRectangle()
    box.resize(100, 60)
    return { graph, figma, box }
  }

  function fillOf(graph: SceneGraph, id: string) {
    return expectDefined(graph.getNode(id), 'box').fills[0]
  }

  test('a color(display-p3 …) string stores the components it names', () => {
    const { graph, figma, box } = p3Doc()

    setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'color(display-p3 1 0.2 0.1)' })
    )

    expect(fillOf(graph, box.id)).toMatchObject({
      type: 'SOLID',
      color: { r: 1, g: 0.2, b: 0.1 }
    })
  })

  test('a token whose fallback is a p3 colour still binds', () => {
    const { graph, figma, box } = p3Doc()
    const collection = graph.createCollection('Theme')
    const variable = graph.createVariable('color/brand', 'COLOR', collection.id, {
      r: 1,
      g: 0,
      b: 0,
      a: 1
    })

    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'var(--color/brand, color(display-p3 1 0 0))' })
    )

    expect(result).toMatchObject({ bound: 'color/brand' })
    expect(expectDefined(graph.getNode(box.id), 'box').boundVariables['fills/0/color']).toBe(
      variable.id
    )
    expect(fillOf(graph, box.id)).toMatchObject({ color: { r: 1, g: 0, b: 0 } })
  })

  test('the wide-gamut colour get_css wrote paints back unchanged', () => {
    const { graph, figma, box } = p3Doc()
    const wide = { r: 1, g: 0.2, b: 0.1, a: 1 }
    box.fills = [{ type: 'SOLID', color: { ...wide }, opacity: 1, visible: true }]
    const css = (getCSS.execute(figma, { id: box.id, depth: 0 }) as { css: string }).css
    const written = expectDefined(/bg:([^;}]+)/.exec(css)?.[1], 'bg')
    expect(written).toBe('color(display-p3 1 0.2 0.1)')

    const other = figma.createRectangle()
    setFill.execute(figma, v.parse(setFill.input, { id: other.id, color: written }))

    expect(fillOf(graph, other.id)).toMatchObject({
      color: { r: wide.r, g: wide.g, b: wide.b }
    })
  })
})

describe('set_fill paints', () => {
  const read = (figma: FigmaAPI, id: string): string => {
    const result = getCSS.execute(figma, { id, depth: 0 }) as { css?: string }
    if (typeof result.css !== 'string') throw new Error('no css')
    return result.css
  }

  test('a translucent colour stores its alpha as the paint opacity and reads back the same', () => {
    const { graph, figma, box } = doc()
    setFill.execute(figma, v.parse(setFill.input, { id: box.id, color: 'rgba(255, 0, 0, 0.5)' }))

    const fill = expectDefined(graph.getNode(box.id), 'box').fills[0]
    expect(fill.type).toBe('SOLID')
    if (fill.type !== 'SOLID') throw new Error('not a solid')
    expect(fill.opacity).toBe(0.5)
    expect(fill.color.a).toBe(1)
    expect(read(figma, box.id)).toContain('bg:rgba(255, 0, 0, 0.5)')
  })

  test('a Display P3 translucent colour round-trips', () => {
    const graph = new SceneGraph()
    graph.documentColorSpace = 'display-p3'
    const figma = new FigmaAPI(graph)
    const box = figma.createRectangle()
    setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, color: 'color(display-p3 1 0 0 / 0.5)' })
    )
    expect(read(figma, box.id)).toContain('bg:color(display-p3 1 0 0 / 0.5)')
  })

  test('a linear gradient string writes three stops, positions, and reads back unchanged', () => {
    const { graph, figma, box } = doc()
    box.resize(100, 50)
    const string = 'linear-gradient(180deg, #FF0000 0%, #00FF00 40%, #0000FF 100%)'
    setFill.execute(figma, v.parse(setFill.input, { id: box.id, gradient: string }))

    const fill = expectDefined(graph.getNode(box.id), 'box').fills[0]
    expect(fill.type).toBe('GRADIENT_LINEAR')
    if (fill.type !== 'GRADIENT_LINEAR') throw new Error('not linear')
    const stops = expectDefined(fill.gradientStops, 'gradient stops')
    expect(stops.map((stop) => stop.position)).toEqual([0, 0.4, 1])
    expect(read(figma, box.id)).toContain(`bg:${string}`)
  })

  test('a 45 degree gradient on a non-square layer reads back as 45 degrees', () => {
    const { figma, box } = doc()
    box.resize(100, 50)
    setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, gradient: 'linear-gradient(45deg, #FF0000, #0000FF)' })
    )
    expect(read(figma, box.id)).toContain('bg:linear-gradient(45deg, #FF0000 0%, #0000FF 100%)')
  })

  test('a diamond gradient string writes a diamond fill and reads back the same string', () => {
    const { graph, figma, box } = doc()
    setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, gradient: 'diamond-gradient(#FF0000, #0000FF)' })
    )
    const fill = expectDefined(graph.getNode(box.id), 'box').fills[0]
    expect(fill.type).toBe('GRADIENT_DIAMOND')
    expect(read(figma, box.id)).toContain('bg:diamond-gradient(#FF0000 0%, #0000FF 100%)')
  })

  test('a gradient on a zero-sized layer is refused instead of writing a NaN transform', () => {
    const { graph, figma, box } = doc()
    // The Figma API clamps a resize to a hairline; a scene node can hold a true zero.
    expectDefined(graph.getNode(box.id), 'box').width = 0
    const result = setFill.execute(
      figma,
      v.parse(setFill.input, { id: box.id, gradient: 'linear-gradient(180deg, #FF0000, #0000FF)' })
    )
    expect(result).toMatchObject({ error: expect.stringContaining('width') })
  })

  test('a token inside a gradient string is refused', () => {
    const { figma, box } = doc()
    const result = setFill.execute(
      figma,
      v.parse(setFill.input, {
        id: box.id,
        gradient: 'linear-gradient(180deg, var(--color/brand), #0000FF)'
      })
    )
    expect(result).toMatchObject({ error: expect.stringContaining('token') })
  })

  test('a radial gradient string is refused with the JSX helper it needs', () => {
    const { figma, box } = doc()
    const result = setFill.execute(
      figma,
      v.parse(setFill.input, {
        id: box.id,
        gradient: 'radial-gradient(circle 50px at 50% 50%, #FF0000, #0000FF)'
      })
    )
    expect(result).toMatchObject({ error: expect.stringContaining('angularGradient') })
  })

  test('neither colour nor gradient and a gradient with colours are refused', () => {
    const { figma, box } = doc()
    expect(setFill.execute(figma, v.parse(setFill.input, { id: box.id }))).toMatchObject({
      error: expect.stringContaining('Provide color')
    })
    expect(
      setFill.execute(
        figma,
        v.parse(setFill.input, {
          id: box.id,
          color: '#FF0000',
          gradient: 'linear-gradient(180deg, #FF0000, #0000FF)'
        })
      )
    ).toMatchObject({ error: expect.stringContaining('carries its own colours') })
  })
})

describe('set_stroke and gradient stop details', () => {
  test('a translucent stroke stores its alpha as the paint opacity', () => {
    const { graph, figma, box } = doc()
    setStroke.execute(
      figma,
      v.parse(setStroke.input, { id: box.id, color: 'rgba(0, 0, 0, 0.5)', weight: 2 })
    )
    const stroke = expectDefined(graph.getNode(box.id), 'box').strokes[0]
    expect(stroke.type).toBe('SOLID')
    if (stroke.type !== 'SOLID') throw new Error('not a solid')
    expect(stroke.opacity).toBe(0.5)
    expect(stroke.color.a).toBe(1)
    const result = getCSS.execute(figma, { id: box.id, depth: 0 }) as { css?: string }
    expect(result.css).toContain('border:2px rgba(0, 0, 0, 0.5)')
  })

  test('colour functions in stops keep their commas, and gaps spend evenly', () => {
    const { graph, figma, box } = doc()
    const string =
      'linear-gradient(180deg, rgba(255, 0, 0, 0.5) 0%, #00FF00, color(display-p3 0 0 1) 100%)'
    setFill.execute(figma, v.parse(setFill.input, { id: box.id, gradient: string }))
    const fill = expectDefined(graph.getNode(box.id), 'box').fills[0]
    expect(fill.type).toBe('GRADIENT_LINEAR')
    if (fill.type !== 'GRADIENT_LINEAR') throw new Error('not linear')
    const stops = expectDefined(fill.gradientStops, 'gradient stops')
    expect(stops.map((stop) => stop.position)).toEqual([0, 0.5, 1])
    expect(stops[0]?.color.a).toBe(0.5)
  })
})
