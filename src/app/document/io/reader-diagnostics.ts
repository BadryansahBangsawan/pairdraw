import {
  readerDiagnosticComponents,
  type FigReaderDiagnostic,
  type ReaderDiagnosticComponent
} from '@pairdraw/core/io/formats/fig'
import type { SceneGraph } from '@pairdraw/scene-graph'

import { notificationMessages } from '@/app/i18n/notifications'
import { toast } from '@/app/shell/ui'

/**
 * Kinds a person can do something about: a missing component or slot content, or a property value
 * the file no longer names. Unsupported variable types or expressions, and the slot ownership the
 * reader repaires, are feature gaps or already fixed, so the app stays quiet about them.
 */
const ACTIONABLE: ReadonlySet<FigReaderDiagnostic['kind']> = new Set([
  'component',
  'slot-content',
  'property',
  'assignment',
  'binding'
])

/** The components whose records a person can act on, largest first. */
export function actionableReaderDiagnosticComponents(
  graph: SceneGraph
): readonly ReaderDiagnosticComponent[] {
  return readerDiagnosticComponents(graph, ACTIONABLE)
}

/** What a person can act on, as one count, for callers that only need the total. */
export function actionableReaderDiagnosticCount(graph: SceneGraph): number {
  return actionableReaderDiagnosticComponents(graph).reduce(
    (total, component) => total + component.count,
    0
  )
}

/** One quiet notice after opening a Figma file the reader could only partly use. */
export function reportReaderDiagnostics(documentName: string, graph: SceneGraph): void {
  const components = actionableReaderDiagnosticComponents(graph)
  if (components.length === 0) return
  const messages = notificationMessages.get()
  const top = components.slice(0, 3).map((component) => component.name)
  const more = components.length - top.length
  const names =
    more > 0
      ? `${top.join(', ')} ${messages.readerDiagnosticsMore({ count: more })}`
      : top.join(', ')
  const library = components.some((component) => component.reasons.includes('library-not-loaded'))
  const notice =
    components.length === 1
      ? messages.readerDiagnosticsOne({ name: documentName, components: names })
      : messages.readerDiagnosticsMany({
          name: documentName,
          count: components.length,
          components: names
        })
  toast.warning(library ? `${notice} ${messages.readerDiagnosticsLibrary}` : notice)
}
