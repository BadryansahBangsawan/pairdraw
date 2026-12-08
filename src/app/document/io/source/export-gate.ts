/**
 * Per-document export gate shared by autosave, explicit Save, Save As, recovery, and drafts.
 * Serializes full document builds so two exports never overlap in memory on the same document.
 */
export type ExportGate = <T>(run: () => Promise<T>) => Promise<T>

export function createExportGate(): ExportGate {
  let tail: Promise<void> = Promise.resolve()

  return function runExport<T>(run: () => Promise<T>): Promise<T> {
    const next = tail.then(run)
    tail = next.then(
      () => undefined,
      () => undefined
    )
    return next
  }
}
