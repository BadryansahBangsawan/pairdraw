import { message } from '@tauri-apps/plugin-dialog'
import type { MessageDialogOptions, MessageDialogResult } from '@tauri-apps/plugin-dialog'

import { commonMessages, filesMessages } from '@pairdraw/vue/i18n'

import type { CloseChoice } from './controller'

export type ReviewUnsavedChoice = 'review' | 'discard' | 'cancel'

export type NativeMessageDialog = (
  message: string,
  options?: MessageDialogOptions
) => Promise<MessageDialogResult>

/** Desktop uses the platform alert so the choice matches the rest of the operating system. */
export async function chooseNativeDocumentClose(
  documentName: string,
  show: NativeMessageDialog = message
): Promise<CloseChoice> {
  const files = filesMessages.get()
  const common = commonMessages.get()
  const result = await show(files.saveBeforeClosingDescription, {
    title: files.saveBeforeClosing({ name: documentName }),
    kind: 'warning',
    buttons: { yes: common.save, no: files.discard, cancel: common.cancel }
  })
  if (result === common.save) return 'save'
  if (result === files.discard) return 'discard'
  return 'cancel'
}

/** macOS NSDocumentController reviewUnsavedDocuments summary alert when quitting with 2+ dirty documents. */
export async function chooseNativeReviewUnsaved(
  count: number,
  show: NativeMessageDialog = message
): Promise<ReviewUnsavedChoice> {
  const files = filesMessages.get()
  const common = commonMessages.get()
  const result = await show(files.reviewUnsavedDocumentsDescription, {
    title: files.reviewUnsavedDocuments({ count }),
    kind: 'warning',
    buttons: { yes: files.reviewChanges, no: files.discardChanges, cancel: common.cancel }
  })
  if (result === files.reviewChanges) return 'review'
  if (result === files.discardChanges) return 'discard'
  return 'cancel'
}
