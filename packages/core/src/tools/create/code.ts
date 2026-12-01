import * as v from 'valibot'

import { tokenStylesheet } from '@pairdraw/dom-css/export'
import type { SceneGraph } from '@pairdraw/scene-graph'

import { prepareSlotInsertion } from '#core/figma-api/slots'
import { bindCodeTokens, codeLayerNodes, readCodeDocument } from '#core/io/formats/code'
import { findPageId } from '#core/io/subgraph'
import { defineTool, toolFailure } from '#core/tools/schema'

import { insertionInput } from './inputs'
import { insertionParent, placeGraphLayers } from './place'

interface ImportCodeArgs {
  code: string
  css?: string
  language?: 'auto' | 'jsx' | 'html'
  tailwind?: boolean
}

/** The layers a call's code draws, with the document's own tokens as its theme. */
async function readImportCode(graph: SceneGraph, args: ImportCodeArgs) {
  const tailwind = args.tailwind !== false
  const tokens = tailwind ? await tokenStylesheet(graph, { format: 'tailwind' }) : undefined
  return readCodeDocument(args.code, {
    css: args.css,
    tokensCSS: tokens?.css,
    kind: args.language === 'auto' ? undefined : args.language,
    tailwind
  })
}

export const importCode = defineTool({
  name: 'import_code',
  description:
    'Import React or JSX source with Tailwind classes or inline styles, or HTML with CSS, as editable layers. Nothing in the pasted code runs: components it does not define become named frames and expressions it cannot know become placeholder text. css adds a stylesheet (a project globals.css); without x and y the layers go to the right of what the parent already holds. Returns the ids of the top-level layers and what the import could not keep.',
  execution: { kind: 'async', mutation: 'document' },
  content: 'imported',
  input: v.strictObject({
    code: v.pipe(
      v.string(),
      v.nonEmpty(),
      v.description('JSX, TSX, or HTML source: a component, a fragment, or a whole document')
    ),
    css: v.optional(
      v.pipe(v.string(), v.description('Extra CSS applied after the code’s own styles'))
    ),
    language: v.optional(
      v.pipe(
        v.picklist(['auto', 'jsx', 'html']),
        v.description('How to read the code; auto detects it (default)')
      )
    ),
    tailwind: v.optional(
      v.pipe(
        v.boolean(),
        v.description('Compile Tailwind classes; true unless the paste carries no Tailwind')
      )
    ),
    ...insertionInput('X of the imported content', 'Y of the imported content')
  }),
  execute: async (figma, args) => {
    const { graph, parentId } = insertionParent(figma, args.parent_id)
    prepareSlotInsertion(graph, parentId, 'import_code')
    const parent = graph.getNode(parentId)
    if (!parent || (parent.type !== 'CANVAS' && !findPageId(graph, parentId))) {
      return { error: `Parent "${parentId}" not found` }
    }
    let source: SceneGraph
    let report: Awaited<ReturnType<typeof readImportCode>>['report']
    try {
      const read = await readImportCode(graph, args)
      source = read.graph
      report = read.report
    } catch (error) {
      return toolFailure(error)
    }
    const placed = placeGraphLayers(graph, parentId, source, args, (ids) => {
      // Bound after the transfer: the layers now hold the document's own variable IDs.
      bindCodeTokens(codeLayerNodes(graph, ids), graph, report)
    })
    if (!placed) return { error: 'The code draws no layers' }
    return { ...placed, report }
  }
})
