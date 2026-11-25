import type { Editor } from '@pairdraw/core'
import { detectCodeText } from '@pairdraw/core/io/formats/code'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import { filesMessages } from '@pairdraw/vue/i18n'

import { buildCodeLayers } from '@/app/code/code-styler'
import { toast } from '@/app/shell/ui'

import { pastePoint } from './point'

type CodePasteReport = Awaited<ReturnType<Editor['pasteCode']>>['report']

/** Whether pasted text is JSX or HTML markup this app reads as layers. */
export function isCodeText(text: string): boolean {
  return detectCodeText(text) !== null
}

/**
 * Paste JSX, TSX, or HTML source as editable layers. False when the text is not code or draws
 * nothing, so the paste falls back to a text layer as any other text does.
 */
export async function pasteCodeText(
  editor: Editor,
  text: string,
  cursorPos?: Vector
): Promise<boolean> {
  if (!isCodeText(text)) return false
  let layers: Awaited<ReturnType<typeof buildCodeLayers>>
  try {
    layers = await buildCodeLayers(text, editor.graph)
  } catch {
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
