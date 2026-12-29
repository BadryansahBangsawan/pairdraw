import { log } from '../runtime.ts'

export function copySelectionProperties(_store: unknown): Promise<void> {
  log('stub:copySelectionProperties')
  return Promise.resolve()
}

export function pasteClipboardProperties(_store: unknown): Promise<void> {
  log('stub:pasteClipboardProperties')
  return Promise.resolve()
}
