import { shallowRef } from 'vue'

import { IS_TAURI } from '@/constants'

import { confirmDocumentClose, type ClosableDocument, type CloseChoice } from './controller'
import type { ReviewUnsavedChoice } from './native'

export type ClosePromptState =
  | { kind: 'single'; documentName: string }
  | { kind: 'multiple'; count: number }

export const closePrompt = shallowRef<ClosePromptState | null>(null)
let resolvePrompt: ((choice: CloseChoice) => void) | null = null
let pending = Promise.resolve()

export function answerClosePrompt(choice: CloseChoice): void {
  const resolve = resolvePrompt
  resolvePrompt = null
  closePrompt.value = null
  resolve?.(choice)
}

export function requestDocumentClose(document: ClosableDocument, documentName: string) {
  const result = pending.then(() =>
    confirmDocumentClose(document, async () => {
      if (IS_TAURI) {
        const { chooseNativeDocumentClose } = await import('./native')
        return chooseNativeDocumentClose(documentName)
      }
      return new Promise<CloseChoice>((resolve) => {
        resolvePrompt = resolve
        closePrompt.value = { kind: 'single', documentName }
      })
    })
  )
  pending = result.then(
    () => undefined,
    () => undefined
  )
  return result
}

export function requestReviewUnsavedDocuments(count: number): Promise<ReviewUnsavedChoice> {
  const result = pending.then(async (): Promise<ReviewUnsavedChoice> => {
    if (IS_TAURI) {
      const { chooseNativeReviewUnsaved } = await import('./native')
      return chooseNativeReviewUnsaved(count)
    }
    const choice = await new Promise<CloseChoice>((resolve) => {
      resolvePrompt = resolve
      closePrompt.value = { kind: 'multiple', count }
    })
    if (choice === 'save') return 'review'
    return choice
  })
  pending = result.then(
    () => undefined,
    () => undefined
  )
  return result
}
