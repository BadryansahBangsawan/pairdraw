import type { Editor } from '@pairdraw/core'
import {
  CODE_TOO_LARGE,
  detectCode,
  type PasteCodeKind,
  type ReadCodeResult
} from '@pairdraw/core/io/formats/code'
import { CodeTooLargeError } from '@pairdraw/dom-css'
import type { SceneGraph } from '@pairdraw/scene-graph'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import { filesMessages } from '@pairdraw/vue/i18n'

import { buildCodeLayers } from '@/app/code/code-styler'
import { toast } from '@/app/shell/ui'

import { pastePoint } from './point'

type CodePasteReport = Awaited<ReturnType<Editor['pasteCode']>>['report']

/** How a host builds the layers a paste draws, from the code and the document's tokens. */
export type CodeBuilder = (
  code: string,
  tokensSource: SceneGraph,
  kind: PasteCodeKind
) => Promise<Pick<ReadCodeResult, 'graph' | 'report'>>

export interface PasteCodeOptions {
  /** Read the text as markup even when detection would keep it a text layer. */
  force?: boolean
  /** The builder the host supplies; the app's browser styler by default. */
  build?: CodeBuilder
}

/** Whether pasted text is JSX or HTML markup this app reads as layers. */
export function isCodeText(text: string): boolean {
  const detection = detectCode(text)
  return detection === 'jsx' || detection === 'html'
}

/** Whether a paste would route to the code path, including source it only refuses by size. */
export function isCodePasteText(text: string): boolean {
  return detectCode(text) !== null
}

/**
 * Paste JSX, TSX, or HTML source as editable layers. False when the text is not code or draws
 * nothing, so the paste falls back to a text layer as any other text does; a paste past the size
 * this reads is refused with a toast instead. `force` reads any text as markup, the way the menu's
 * Paste as code does.
 */
export async function pasteCodeText(
  editor: Editor,
  text: string,
  cursorPos?: Vector,
  options: PasteCodeOptions = {}
): Promise<boolean> {
  const detection = detectCode(text)
  if (detection === CODE_TOO_LARGE) {
    toast.error(filesMessages.get().codePasteTooLarge)
    return true
  }
  const kind = detection ?? (options.force ? 'html' : null)
  if (!kind) return false
  const build = options.build ?? buildCodeLayers
  let layers: Awaited<ReturnType<CodeBuilder>>
  try {
    layers = await build(text, editor.graph, kind)
  } catch (error) {
    if (error instanceof CodeTooLargeError) {
      toast.error(filesMessages.get().codePasteTooLarge)
      return true
    }
    // Unreadable source is ordinary text; it must never make a paste do nothing.
    return false
  }
  const page = layers.graph.getPages().at(0)
  if (!page || page.childIds.length === 0) return false
  const { ids, report } = await editor.pasteCode(
    layers.graph,
    layers.report,
    pastePoint(editor, cursorPos)
  )
  if (ids.length === 0) return false
  announcePaste(report)
  return true
}

/** One toast with what the paste kept and what it could not, so a large paste stays truthful. */
function announcePaste(report: CodePasteReport): void {
  const messages = filesMessages.get()
  const parts = [messages.codePasteLayers({ count: report.layers })]
  if (report.componentsAsFrames > 0) {
    parts.push(messages.codePasteComponents({ count: report.componentsAsFrames }))
  }
  if (report.placeholders > 0) {
    parts.push(messages.codePastePlaceholders({ count: report.placeholders }))
  }
  if (report.droppedProps + report.variantsStripped > 0) {
    const dropped = report.droppedProps + report.variantsStripped
    parts.push(messages.codePasteDropped({ count: dropped }))
  }
  if (report.tokensBound > 0) {
    parts.push(messages.codePasteTokens({ count: report.tokensBound }))
  }
  if (report.imagesAsPlaceholders > 0) {
    parts.push(messages.codePasteImages({ count: report.imagesAsPlaceholders }))
  }
  toast.info(parts.join(' · '))
}
