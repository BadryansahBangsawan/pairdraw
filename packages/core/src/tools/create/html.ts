import * as v from 'valibot'

import type { SceneGraph } from '@pairdraw/scene-graph'

import { prepareSlotInsertion } from '#core/figma-api/slots'
import { sceneGraphFromStyledHTMLAsync } from '#core/io/formats/html/layers'
import { findPageId } from '#core/io/subgraph'
import { getHTMLToolHost } from '#core/tools/html-host'
import { defineTool, toolFailure } from '#core/tools/schema'

import { insertionInput } from './inputs'
import { insertionParent, placeGraphLayers } from './place'

function yieldTask(): Promise<void> {
  if (typeof MessageChannel !== 'undefined') {
    return new Promise((resolve) => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => {
        channel.port1.close()
        channel.port2.close()
        resolve()
      }
      channel.port2.postMessage(undefined)
    })
  }
  return new Promise((resolve) => setTimeout(resolve, 0))
}

export const importHTML = defineTool({
  name: 'import_html',
  description:
    'Import HTML and CSS as editable layers in the open document, styled as a browser styles them: flex and grid become auto layout, and text, fills, borders, radii, shadows, and images carry over. <style> blocks in the HTML apply; css adds a stylesheet; tailwind compiles the Tailwind classes the markup uses. Without x and y the layers go to the right of what the parent already holds. Returns the ids of the top-level layers.',
  execution: { kind: 'async', mutation: 'document' },
  content: 'imported',
  input: v.strictObject({
    html: v.pipe(
      v.string(),
      v.nonEmpty(),
      v.description('HTML markup: a fragment or a whole document with <style> blocks')
    ),
    css: v.optional(v.pipe(v.string(), v.description('Extra CSS applied after the HTML’s own'))),
    tailwind: v.optional(
      v.pipe(v.boolean(), v.description('Compile the Tailwind utility classes the markup uses')),
      false
    ),
    ...insertionInput('X of the imported content', 'Y of the imported content')
  }),
  execute: async (figma, args) => {
    const { graph, parentId } = insertionParent(figma, args.parent_id)
    prepareSlotInsertion(graph, parentId, 'import_html')
    const host = getHTMLToolHost(graph)
    if (!host) {
      return { error: 'import_html needs a CSS runtime, which this environment does not provide' }
    }
    const parent = graph.getNode(parentId)
    if (!parent || (parent.type !== 'CANVAS' && !findPageId(graph, parentId))) {
      return { error: `Parent "${parentId}" not found` }
    }
    const yieldTurn = () => graph.waitOutsideEdit(Promise.resolve().then(yieldTask))
    let source: SceneGraph
    try {
      const styled = await graph.waitOutsideEdit(
        host.style(args.html, {
          cssText: args.css,
          tailwind: args.tailwind
        })
      )
      await yieldTurn()
      source = await sceneGraphFromStyledHTMLAsync(styled, { yieldTurn })
    } catch (error) {
      return toolFailure(error)
    }
    await yieldTurn()
    if (!graph.getNode(parentId)) {
      return { error: `Parent "${parentId}" not found` }
    }
    const placed = placeGraphLayers(graph, parentId, source, args, undefined, true)
    if (!placed) return { error: 'The HTML has no content to import' }
    return placed
  }
})
