import { refAutoReset } from '@vueuse/core'

import { writeTauriClipboardText } from '@/app/tauri/clipboard'
import { isTauri } from '@/app/tauri/env'

import { diagnosticsEnvironment } from './environment'
import { diagnostics } from './recorder'

function hasWriteText(value: unknown): value is Pick<Clipboard, 'writeText'> {
  return (
    typeof value === 'object' &&
    value !== null &&
    'writeText' in value &&
    typeof value.writeText === 'function'
  )
}

/**
 * Writes text to the system clipboard and throws when the write is rejected or unsupported.
 * VueUse's `useClipboard` swallows write errors, ignores `execCommand('copy')`'s boolean
 * result, and marks `copied` true anyway, which hides copy failures from the user.
 */
export async function writeClipboardText(text: string): Promise<void> {
  if (isTauri()) {
    await writeTauriClipboardText(text)
    return
  }
  // TypeScript's DOM lib types `navigator.clipboard` as always present, but insecure contexts omit it.
  const clipboard: unknown =
    typeof navigator === 'undefined' ? undefined : Reflect.get(navigator, 'clipboard')
  if (!hasWriteText(clipboard)) {
    throw new Error('Clipboard API is unavailable')
  }
  await clipboard.writeText(text)
}

/** Exports the scrubbed diagnostics report and copies it to the system clipboard. */
export async function copyDiagnosticsReport(): Promise<void> {
  await writeClipboardText(await diagnostics.export(diagnosticsEnvironment()))
}

/**
 * Manages the Copy diagnostics action and its temporary "Copied" confirmation state.
 * Enters the copied state only after the clipboard write resolves; invokes `onError` on failure.
 */
export function useCopyDiagnostics(onError: () => void, options: { copiedDuring?: number } = {}) {
  const copied = refAutoReset(false, options.copiedDuring ?? 1500)
  let request = 0

  async function copyDiagnostics(): Promise<boolean> {
    const current = ++request
    copied.value = false
    try {
      await copyDiagnosticsReport()
      if (current === request) copied.value = true
      return true
    } catch {
      if (current === request) copied.value = false
      onError()
      return false
    }
  }

  return { copied, copyDiagnostics }
}
