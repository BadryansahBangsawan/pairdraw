import type { DesignDocument } from '@pairdraw/dom-css'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { EditorContext } from '#core/editor/types'
import { sceneGraphFromStyledHTML } from '#core/io/formats/html/layers'

import type { PasteDependencies } from './paste/dependencies'
import { placePastedLayers } from './paste/run'

export interface StyledPasteOptions {
  /** The name of the pasted layer when the content is one box, such as a captured page's title. */
  name?: string
}

/**
 * Paste of a styled DOM, such as web HTML the app styled or a web capture: layers built by
 * `sceneGraphFromStyledHTML`, placed as a paste from another application is, in one undo step.
 */
export function createStyledPasteActions(ctx: EditorContext, deps: PasteDependencies) {
  /** Pastes the styled DOM as layers and returns their ids; none when it draws nothing. */
  async function pasteStyledDocument(
    styled: DesignDocument,
    cursorPos?: Vector,
    options: StyledPasteOptions = {}
  ): Promise<string[]> {
    const source = sceneGraphFromStyledHTML(styled)
    const page = source.getPages().at(0)
    const rootIds = page?.childIds ?? []
    if (rootIds.length === 0) return []
    const [onlyRoot] = rootIds
    if (options.name && rootIds.length === 1 && onlyRoot) {
      source.updateNode(onlyRoot, { name: options.name })
    }

    const created = placePastedLayers(ctx, deps, source, 'Paste', cursorPos)
    if (created.length === 0) return created
    await deps.loadFontsForNodes(created)
    ctx.requestRender()
    return created
  }

  return { pasteStyledDocument }
}
