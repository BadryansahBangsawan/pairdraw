import { isDesignClipboardHTML } from '@/app/editor/clipboard/html'
import { getInMemoryClipboardHTML } from '@/app/editor/clipboard/memory'
import { readTauriClipboardText } from '@/app/tauri/clipboard'
import { isTauri } from '@/app/tauri/env'

/** The browser's asynchronous clipboard, where this context has one. */
function browserClipboard(): Pick<Clipboard, 'read' | 'readText'> | undefined {
  if (typeof navigator === 'undefined') return undefined
  const { clipboard } = navigator as Partial<Navigator>
  return typeof clipboard?.read === 'function' || typeof clipboard?.readText === 'function'
    ? (clipboard as Pick<Clipboard, 'read' | 'readText'>)
    : undefined
}

/** The design layers on the system clipboard, or the last copy made here when it cannot be read. */
export async function readClipboardHTML(
  clipboard: Pick<Clipboard, 'read'> | undefined = browserClipboard()
): Promise<string | null> {
  if (isTauri()) {
    try {
      const text = await readTauriClipboardText()
      if (isDesignClipboardHTML(text ?? '')) return text
      const memory = getInMemoryClipboardHTML(text ?? '')
      return memory && isDesignClipboardHTML(memory) ? memory : null
    } catch (error) {
      console.warn('Tauri clipboard read failed', error)
      const memory = getInMemoryClipboardHTML()
      return memory && isDesignClipboardHTML(memory) ? memory : null
    }
  }

  if (clipboard) {
    try {
      const items = await clipboard.read()
      for (const item of items) {
        if (!item.types.includes('text/html')) continue
        const text = await (await item.getType('text/html')).text()
        if (text && isDesignClipboardHTML(text)) return text
      }
      // A readable clipboard without design layers holds something newer than our last copy.
      return null
    } catch (error) {
      console.warn('System clipboard read failed', error)
    }
  }

  const memory = getInMemoryClipboardHTML()
  return memory && isDesignClipboardHTML(memory) ? memory : null
}

/** The plain text on the system clipboard, or null when there is none to read. */
export async function readClipboardText(): Promise<string | null> {
  if (isTauri()) {
    try {
      return await readTauriClipboardText()
    } catch (error) {
      console.warn('Tauri clipboard read failed', error)
      return null
    }
  }
  const clipboard = browserClipboard() as Partial<Clipboard> | undefined
  if (typeof clipboard?.readText === 'function') {
    try {
      return await clipboard.readText()
    } catch (error) {
      console.warn('System clipboard read failed', error)
    }
  }
  return null
}
