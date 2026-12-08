import { expect, test } from 'bun:test'

import { commonMessages, filesMessages } from '@pairdraw/vue/i18n'

import { chooseNativeDocumentClose, chooseNativeReviewUnsaved } from '@/app/document/close/native'

type DialogCall = { message: string; options?: { title?: string; buttons?: unknown } }

function dialogReturning(result: string) {
  const calls: DialogCall[] = []
  return {
    calls,
    show: async (message: string, options?: DialogCall['options']) => {
      calls.push({ message, options })
      return result
    }
  }
}

test('maps the native Save, Don’t Save, and Cancel results to close choices', async () => {
  const files = filesMessages.get()
  const common = commonMessages.get()
  expect(await chooseNativeDocumentClose('Untitled', dialogReturning(common.save).show)).toBe(
    'save'
  )
  expect(await chooseNativeDocumentClose('Untitled', dialogReturning(files.discard).show)).toBe(
    'discard'
  )
  expect(await chooseNativeDocumentClose('Untitled', dialogReturning(common.cancel).show)).toBe(
    'cancel'
  )
  expect(await chooseNativeDocumentClose('Untitled', dialogReturning('Unexpected').show)).toBe(
    'cancel'
  )
})

test('offers the localized buttons and names the document in the title', async () => {
  const files = filesMessages.get()
  const common = commonMessages.get()
  const dialog = dialogReturning(common.cancel)
  await chooseNativeDocumentClose('Brand kit', dialog.show)
  expect(dialog.calls[0]?.options?.title).toBe(files.saveBeforeClosing({ name: 'Brand kit' }))
  expect(dialog.calls[0]?.options?.buttons).toEqual({
    yes: common.save,
    no: files.discard,
    cancel: common.cancel
  })
})

test('maps the native multi-document Review Changes, Discard Changes, and Cancel results', async () => {
  const files = filesMessages.get()
  const common = commonMessages.get()
  expect(await chooseNativeReviewUnsaved(3, dialogReturning(files.reviewChanges).show)).toBe(
    'review'
  )
  expect(await chooseNativeReviewUnsaved(3, dialogReturning(files.discardChanges).show)).toBe(
    'discard'
  )
  expect(await chooseNativeReviewUnsaved(3, dialogReturning(common.cancel).show)).toBe('cancel')
  const dialog = dialogReturning(common.cancel)
  await chooseNativeReviewUnsaved(3, dialog.show)
  expect(dialog.calls[0]?.options?.title).toBe(files.reviewUnsavedDocuments({ count: 3 }))
  expect(dialog.calls[0]?.options?.buttons).toEqual({
    yes: files.reviewChanges,
    no: files.discardChanges,
    cancel: common.cancel
  })
})
