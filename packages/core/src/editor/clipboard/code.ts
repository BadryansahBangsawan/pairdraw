import type { SceneGraph } from '@pairdraw/scene-graph'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { EditorContext } from '#core/editor/types'
import { bindCodeTokens, codeLayerNodes } from '#core/io/formats/code'

import type { PasteDependencies } from './paste/dependencies'
import { placePastedLayers } from './paste/run'

/** What a pasted code layer tree could not keep, plus what the target document bound. */
export interface CodePasteReport {
  placeholders: number
  componentsAsFrames: number
  droppedProps: number
  approximations: number
  imagesAsPlaceholders: number
  layers: number
  variantsStripped: number
  tokensBound: number
  tokensAmbiguous: number
}

export interface CodePasteResult {
  ids: string[]
  report: CodePasteReport
}

/**
 * Paste of the layers a pasted JSX or HTML source draws: the target document's variables bind to
 * matching colours and numbers first, then the layers land as any foreign paste does, in one undo
 * step, and the report says what the paste could not keep.
 */
export function createCodePasteActions(ctx: EditorContext, deps: PasteDependencies) {
  async function pasteCode(
    source: SceneGraph,
    report: CodePasteReport,
    cursorPos?: Vector
  ): Promise<CodePasteResult> {
    const created = placePastedLayers(ctx, deps, source, 'Paste code', cursorPos, (ids) => {
      // Bound after the transfer: the layers now hold the document's own variable IDs.
      bindCodeTokens(codeLayerNodes(ctx.graph, ids), ctx.graph, report)
    })
    if (created.length === 0) return { ids: created, report }
    await deps.loadFontsForNodes(created)
    ctx.requestRender()
    return { ids: created, report }
  }

  return { pasteCode }
}
