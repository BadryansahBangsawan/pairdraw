import * as v from 'valibot'

export const SAVE_FAILURE_CODES = [
  'locked',
  'read_only',
  'disk_full',
  'volume_missing',
  'permission_denied',
  'invalid_input',
  'unknown'
] as const

export type SaveFailureCode = (typeof SAVE_FAILURE_CODES)[number]

/** A save that did not land. The editor keeps this until a later save does. */
export type SaveFailure = {
  error: string
  code?: SaveFailureCode
}

export class DocumentWriteError extends Error {
  readonly code: SaveFailureCode

  constructor(code: SaveFailureCode, message: string) {
    super(message)
    this.name = 'DocumentWriteError'
    this.code = code
  }
}

const structuredWriteErrorSchema = v.object({
  code: v.picklist(SAVE_FAILURE_CODES),
  message: v.string()
})

/** Parses a structured IPC write error into a `DocumentWriteError`, or returns null. */
export function parseDocumentWriteError(error: unknown): DocumentWriteError | null {
  if (error instanceof DocumentWriteError) return error
  const parsed = v.safeParse(structuredWriteErrorSchema, error)
  if (parsed.success) return new DocumentWriteError(parsed.output.code, parsed.output.message)
  return null
}

function saveFailureFromError(error: unknown): SaveFailure {
  const structured = parseDocumentWriteError(error)
  if (structured) {
    return structured.code === 'unknown'
      ? { error: structured.message }
      : { code: structured.code, error: structured.message }
  }
  if (error instanceof DOMException) {
    if (error.name === 'QuotaExceededError') return { code: 'disk_full', error: error.message }
    if (error.name === 'NotAllowedError') return { code: 'permission_denied', error: error.message }
    if (error.name === 'NotFoundError') return { code: 'volume_missing', error: error.message }
  }
  return { error: error instanceof Error ? error.message : String(error) }
}

/** Records a save failure for the document. The UI owns the wording and where it stays. */
export function reportSaveFailure(
  state: { saveFailure?: SaveFailure | null },
  error: unknown
): SaveFailure {
  const failure = saveFailureFromError(error)
  state.saveFailure = failure
  return failure
}

/** Drops the failure notice after a save that replaced the document. */
export function clearSaveFailure(state: { saveFailure?: SaveFailure | null }): void {
  if (state.saveFailure != null) state.saveFailure = null
}

export type SaveFailureMessages = {
  saveFailed: (params: { name: string; error: string }) => string
  saveFailedLocked: (params: { name: string }) => string
  saveFailedReadOnly: (params: { name: string }) => string
  saveFailedDiskFull: (params: { name: string }) => string
  saveFailedVolumeMissing: (params: { name: string }) => string
  saveFailedPermissionDenied: (params: { name: string }) => string
}

/** Formats a save failure into a plain-language heading and optional technical detail. */
export function describeSaveFailure(
  messages: SaveFailureMessages,
  documentName: string,
  failure: SaveFailure
): { heading: string; detail: string | null } {
  const name = documentName || 'Untitled'
  switch (failure.code) {
    case 'locked':
      return { heading: messages.saveFailedLocked({ name }), detail: failure.error || null }
    case 'read_only':
      return { heading: messages.saveFailedReadOnly({ name }), detail: failure.error || null }
    case 'disk_full':
      return { heading: messages.saveFailedDiskFull({ name }), detail: failure.error || null }
    case 'volume_missing':
      return { heading: messages.saveFailedVolumeMissing({ name }), detail: failure.error || null }
    case 'permission_denied':
      return {
        heading: messages.saveFailedPermissionDenied({ name }),
        detail: failure.error || null
      }
    default:
      return { heading: messages.saveFailed({ name, error: failure.error }), detail: null }
  }
}
