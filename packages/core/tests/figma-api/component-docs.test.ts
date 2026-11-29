import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { FigmaAPI } from '#core/figma-api'
import type { FigmaComponentNode } from '#core/figma-api/node-types'

test('component proxies expose description and documentation links', () => {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const component = figma.createComponent()
  component.name = 'Button'
  const proxy = component as FigmaComponentNode

  proxy.description = 'The primary action on a page.'
  proxy.documentationLinks = [{ uri: 'https://example.com/button' }]
  expect(proxy.description).toBe('The primary action on a page.')
  expect(proxy.descriptionMarkdown).toBe('The primary action on a page.')
  expect(proxy.documentationLinks).toEqual([{ uri: 'https://example.com/button' }])

  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  const set = graph.createNode('COMPONENT_SET', page.id, { name: 'Buttons' })
  const setProxy = figma.getNodeById(set.id) as FigmaComponentNode
  setProxy.description = 'All button variants.'
  expect(setProxy.description).toBe('All button variants.')
})
