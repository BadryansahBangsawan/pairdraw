import { InstanceGuardError } from '@pairdraw/scene-graph/slots'

import { reportCommandRefusal } from './refusals'
import { editorCommandMetadata } from './registry'
import { formatShortcut } from './shortcut'
import type { EditorCommand, EditorCommandId, EditorCommandMenuItem } from './types'

export function createEditorCommandActions(commands: Record<EditorCommandId, EditorCommand>) {
  function getCommand(id: EditorCommandId) {
    return commands[id]
  }

  function runCommand(id: EditorCommandId) {
    const command = commands[id]
    if (!command.enabled.value) return
    try {
      command.run()
    } catch (error) {
      // A guard can still refuse at run time (a race, a drag, paste): show that as a toast. Any
      // other error is a real failure and keeps propagating unchanged.
      if (!(error instanceof InstanceGuardError)) throw error
      reportCommandRefusal(error)
    }
  }

  function menuItem(
    id: EditorCommandId,
    shortcut = editorCommandMetadata(id).shortcut
  ): EditorCommandMenuItem {
    const command = getCommand(id)
    return {
      id,
      label: command.label,
      shortcut: formatShortcut(shortcut),
      get disabled() {
        return !command.enabled.value
      },
      action: () => runCommand(id)
    }
  }

  return { getCommand, runCommand, menuItem }
}
