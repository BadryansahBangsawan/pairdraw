import type { ClipboardImageResolution, ClipboardPatternSources, Editor } from '@pairdraw/core'
import { filesMessages } from '@pairdraw/vue/i18n'

import { toast } from '@/app/shell/ui'

export function notifyClipboardImageResolution({
  total,
  missing,
  fetchAttempted
}: ClipboardImageResolution) {
  const messages = filesMessages.get()
  if (!fetchAttempted) {
    toast.warning(
      total === 1
        ? messages.clipboardImageUnavailableWeb
        : messages.clipboardImagesUnavailableWeb({ count: total })
    )
    return
  }

  toast.error(
    missing === 1
      ? messages.clipboardImageFetchFailed
      : messages.clipboardImagesFetchFailed({ count: missing })
  )
}

export function notifyMissingPatternSources({ missing }: ClipboardPatternSources) {
  const messages = filesMessages.get()
  toast.warning(
    missing === 1
      ? messages.clipboardPatternSourceMissing
      : messages.clipboardPatternSourcesMissing({ count: missing })
  )
}

export function bindClipboardNotifications(editor: Editor) {
  const stops = [
    editor.onEditorEvent('clipboard:images-missing', notifyClipboardImageResolution),
    editor.onEditorEvent('clipboard:pattern-sources-missing', notifyMissingPatternSources)
  ]
  return () => {
    for (const stop of stops) stop()
  }
}
