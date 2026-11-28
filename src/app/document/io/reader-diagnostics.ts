import { readerDiagnosticCounts } from '@pairdraw/core/io/formats/fig'
import type { SceneGraph } from '@pairdraw/scene-graph'

import { notificationMessages } from '@/app/i18n/notifications'
import { toast } from '@/app/shell/ui'

/**
 * Kinds a person can do something about: a missing component or slot content, or a property value
 * the file no longer names. Unsupported variable types or expressions, and the slot ownership the
 * reader repaires, are feature gaps or already fixed, so the app stays quiet about them.
 */
const ACTIONABLE = new Set(['component', 'slot-content', 'property', 'assignment', 'binding'])

/** What a person can act on, as one count for the single notice after opening. */
export function actionableReaderDiagnosticCount(graph: SceneGraph): number {
  return readerDiagnosticCounts(graph)
    .filter((entry) => ACTIONABLE.has(entry.kind))
    .reduce((total, entry) => total + entry.count, 0)
}

/** One quiet notice after opening a Figma file the reader could only partly use. */
export function reportReaderDiagnostics(documentName: string, graph: SceneGraph): void {
  const count = actionableReaderDiagnosticCount(graph)
  if (count === 0) return
  const messages = notificationMessages.get()
  toast.warning(
    count === 1
      ? messages.readerDiagnosticsOne({ name: documentName })
      : messages.readerDiagnosticsMany({ name: documentName, count })
  )
}
