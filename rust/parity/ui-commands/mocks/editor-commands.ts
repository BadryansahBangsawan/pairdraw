import { ui } from './runtime.ts'

export { EDITOR_COMMAND_METADATA, editorCommandMetadata } from '../../../../packages/vue/src/editor/commands/registry.ts'
export { formatShortcut, shortcutPlatform } from '../../../../packages/vue/src/editor/commands/shortcut.ts'

interface CommandStub {
  id: string
  label: string
  enabled: { readonly value: boolean }
  run: () => void
}

export function useEditorCommands() {
  const commands = new Proxy({} as Record<string, CommandStub>, {
    get: (_target, property) => {
      const id = String(property)
      return {
        id,
        label: id,
        enabled: {
          get value() {
            return ui.commandEnabled[id] ?? true
          }
        },
        run: () => undefined
      }
    }
  })
  return {
    commands,
    menuItem: (id: string, shortcut?: string) => ({
      id,
      label: id,
      shortcut: typeof shortcut === 'string' ? shortcut : undefined,
      disabled: !(ui.commandEnabled[id] ?? true),
      action: () => undefined
    }),
    otherPages: {
      value: ui.otherPages.map((page) => ({ id: page.id, name: page.name }))
    },
    moveSelectionToPage: (_pageId: string) => undefined
  }
}
