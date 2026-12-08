import type { ClosableDocument } from './controller'
import { requestDocumentClose, requestReviewUnsavedDocuments } from './prompt'

interface OpenDocument extends ClosableDocument {
  state: { documentName: string }
  persistRecoveryNow(): Promise<void>
  discardRecovery(): Promise<void>
}

export async function confirmAllDocuments(
  getDocuments: () => OpenDocument[],
  confirm: typeof requestDocumentClose = requestDocumentClose,
  reviewMultiple: typeof requestReviewUnsavedDocuments = requestReviewUnsavedDocuments
): Promise<boolean> {
  const documents = getDocuments()
  const discarded = new Set<OpenDocument>()
  function canClose() {
    const current = getDocuments()
    return (
      current.length === documents.length &&
      current.every(
        (document) =>
          documents.includes(document) && (discarded.has(document) || !document.hasUnsavedChanges())
      )
    )
  }
  const dirty = documents.filter((document) => document.hasUnsavedChanges())
  if (dirty.length >= 2) {
    const review = await reviewMultiple(dirty.length)
    if (review === 'cancel') return false
    if (review === 'discard') {
      for (const document of dirty) discarded.add(document)
    } else {
      for (const document of dirty) {
        const choice = await confirm(document, document.state.documentName)
        if (choice === 'cancel') return false
        if (choice === 'discard') discarded.add(document)
      }
    }
  } else if (dirty.length === 1) {
    const [only] = dirty
    const choice = await confirm(only, only.state.documentName)
    if (choice === 'cancel') return false
    if (choice === 'discard') discarded.add(only)
  }
  if (!canClose()) return false
  for (const document of documents) {
    if (discarded.has(document)) await document.discardRecovery()
    else await document.persistRecoveryNow()
  }
  return canClose()
}
