import { expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import * as v from 'valibot'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { setMinMax } from '#core/tools/modify'

test('sets a size limit and removes it with null', () => {
  const figma = new FigmaAPI(new SceneGraph())
  const frame = figma.createFrame()
  frame.resize(100, 40)

  setMinMax.execute(figma, v.parse(setMinMax.input, { id: frame.id, min_width: 80, min_height: 50 }))
  const limited = expectDefined(figma.graph.getNode(frame.id), 'frame')
  expect([limited.minWidth, limited.minHeight]).toEqual([80, 50])

  setMinMax.execute(figma, v.parse(setMinMax.input, { id: frame.id, min_width: null }))
  const cleared = expectDefined(figma.graph.getNode(frame.id), 'frame')
  expect([cleared.minWidth ?? null, cleared.minHeight]).toEqual([null, 50])
})
