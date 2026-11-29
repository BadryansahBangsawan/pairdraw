import { commandRefusal, clearCommandRefusal } from '@pairdraw/vue/editor/commands'
import { commandMessages } from '@pairdraw/vue/i18n'

import { useActionToast } from '@/app/shell/toast/action'

/**
 * Shows a short localized toast when a command was refused by the instance guard, instead of
 * leaving the thrown guard message in the console. `show` is injectable for tests.
 */
export function useCommandRefusalToast(show?: (label: string) => void) {
  const { showActionToast } = useActionToast()
  const notify = show ?? showActionToast
  // Nanostores subscribe runs synchronously on each refusal; the locale store is read at that
  // moment so the toast follows the active language.
  return commandRefusal.subscribe((value) => {
    if (!value) return
    notify(commandMessages.get().lockedInsideInstance)
    clearCommandRefusal()
  })
}
