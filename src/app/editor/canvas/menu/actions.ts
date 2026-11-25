import type { Ref } from 'vue'

import { nodeToXPath } from '@pairdraw/core/xpath'
import { codeMessages, filesMessages } from '@pairdraw/vue/i18n'

import { acceptsDocumentPrompts, runPromptInDocument } from '@/app/ai/chat/entry/run'
import { stickyPrompt } from '@/app/ai/chat/entry/sticky'
import { exploreVariationsOf } from '@/app/ai/explore/variations'
import type { EditorStore } from '@/app/editor/active-store'
import { reportNothingToCopy } from '@/app/editor/clipboard/notice'
import { pasteCodeText } from '@/app/editor/clipboard/paste/code'
import {
  pasteClipboardToReplace,
  pasteClipboardToReplaceInInstance
} from '@/app/editor/clipboard/paste/replace'
import { copyLayersAsPNG } from '@/app/editor/clipboard/png'
import {
  copySelectionProperties,
  pasteClipboardProperties
} from '@/app/editor/clipboard/properties'
import { readClipboardText } from '@/app/editor/clipboard/read'
import { executeClipboardCommand } from '@/app/editor/clipboard/system'
import { copyPendingText, createTextClipboard } from '@/app/editor/clipboard/text'
import {
  canEditImageBackground,
  canGenerateImageFill,
  openImageAIPrompt,
  removeImageBackground
} from '@/app/editor/image-ai'
import { canVectorizeImageNode, vectorizeImageNode } from '@/app/editor/vectorize'
import { notificationMessages } from '@/app/i18n/notifications'
import { toast } from '@/app/shell/ui'

export function createCanvasMenuActions(store: EditorStore, selectedIds: Ref<Set<string>>) {
  const copyText = createTextClipboard()

  function ids() {
    return [...selectedIds.value]
  }

  function cursorPosition() {
    const { cursorCanvasX: ccx, cursorCanvasY: ccy } = store.state
    return ccx != null && ccy != null ? { x: ccx, y: ccy } : undefined
  }

  function execCommand(cmd: 'copy' | 'cut' | 'paste') {
    void executeClipboardCommand(store, cmd, cursorPosition()).then((ok) => {
      if (!ok) toast.error(notificationMessages.get().clipboardAccessBlocked)
      return undefined
    })
  }

  /** Paste the clipboard's code as layers, even when detection would keep it text. */
  async function pasteAsCode() {
    const text = await readClipboardText()
    if (!text?.trim()) {
      toast.error(notificationMessages.get().clipboardMissingDesignData)
      return
    }
    if (await pasteCodeText(store, text, cursorPosition(), { force: true })) return
    toast.error(filesMessages.get().codePasteUnreadable)
  }

  /** Keep the clipboard's text as one text layer, even when it looks like code. */
  async function pasteAsText() {
    const text = await readClipboardText()
    if (!text?.trim()) {
      toast.error(notificationMessages.get().clipboardMissingDesignData)
      return
    }
    const cursor = cursorPosition()
    await store.pastePlainText(text, cursor?.x, cursor?.y)
  }

  async function clipboardWrite(text: string | null, label: string) {
    if (!text) {
      reportNothingToCopy()
      return
    }
    await copyText(text, label)
  }

  async function copyNodeId() {
    const nodeIds = ids()
    if (nodeIds.length === 0) return
    const messages = notificationMessages.get()
    await clipboardWrite(
      nodeIds.join(', '),
      nodeIds.length > 1 ? messages.nodeIDs : messages.nodeID
    )
  }

  async function copyXPath() {
    const nodeIds = ids()
    if (nodeIds.length === 0) return
    const xpaths = nodeIds
      .map((id) => nodeToXPath(store.graph, id))
      .filter((xpath): xpath is string => xpath !== null)
    if (xpaths.length === 0) return
    const messages = notificationMessages.get()
    await clipboardWrite(xpaths.join('\n'), xpaths.length > 1 ? messages.xPaths : messages.xPath)
  }

  function copyAsPNG() {
    return copyLayersAsPNG(store, ids())
  }

  /**
   * The selection as HTML, which takes a moment to write: the clipboard write starts at once with
   * the markup still on its way, as browsers allow a write only during the click. A failed write
   * is reported from how the markup settles, since the browser can refuse the write before the
   * markup is ready: blocked access when markup came, the render error when it failed, and
   * nothing when the selection draws nothing.
   */
  async function copyAsHTML() {
    const nodeIds = ids()
    if (nodeIds.length === 0) return
    const html = store.copySelectionAsHTML(nodeIds)
    const markup = html.then((value) => {
      if (!value) throw new Error('Nothing to copy as HTML')
      return value
    })
    // A browser that refuses the write before it listens leaves this promise unobserved; the
    // outcome is read from `html` below, so sink its rejection rather than surface it as unhandled.
    void markup.catch(() => undefined)
    try {
      await copyPendingText(markup, 'HTML')
    } catch (error: unknown) {
      const settled = await html.then(
        (value) => ({ value }),
        (renderError: unknown) => ({ renderError })
      )
      const messages = notificationMessages.get()
      if ('renderError' in settled) {
        const { renderError } = settled
        console.warn('Copy as HTML failed', renderError)
        toast.error(
          codeMessages.get().copyFailed({
            error: renderError instanceof Error ? renderError.message : String(renderError)
          })
        )
      } else if (settled.value === null) {
        reportNothingToCopy()
      } else {
        console.warn('Copy as HTML failed', error)
        toast.error(messages.clipboardAccessBlocked)
      }
    }
  }

  /** The prompt the selected sticky notes make, or null; reactive to the selection and scene. */
  function stickyPromptText(): string | null {
    void selectedIds.value
    void store.state.sceneVersion
    if (!acceptsDocumentPrompts(store)) return null
    return stickyPrompt(store.graph, ids())
  }

  async function runStickyPrompt() {
    const text = stickyPromptText()
    if (text) await runPromptInDocument(store, text)
  }

  return {
    ids,
    execCommand,
    pasteAsCode: () => void pasteAsCode(),
    pasteAsText: () => void pasteAsText(),
    pasteToReplace: () => pasteClipboardToReplace(store),
    /** Whether the selection holds a layer the clipboard can replace inside its instance. */
    canReplaceInInstance: () => {
      void selectedIds.value
      void store.state.sceneVersion
      return store.replaceableInstanceLayers(ids()).length > 0
    },
    replaceInInstance: () => pasteClipboardToReplaceInInstance(store),
    copyProperties: () => copySelectionProperties(store),
    pasteProperties: () => pasteClipboardProperties(store),
    clipboardWrite,
    copyNodeId,
    copyXPath,
    copyAsPNG,
    copyAsHTML,
    /** Whether the selection is one layer the chat can make versions of, beside it. */
    canExploreVariations: () => {
      void store.state.sceneVersion
      const [id, ...rest] = ids()
      return (
        !!id && rest.length === 0 && acceptsDocumentPrompts(store) && store.canCreateVariations(id)
      )
    },
    exploreVariations: () => {
      const [id] = ids()
      if (id) exploreVariationsOf(store, id)
    },
    canRunStickyPrompt: () => stickyPromptText() !== null,
    runStickyPrompt,
    canVectorizeImage: () => {
      void selectedIds.value
      return canVectorizeImageNode(store)
    },
    vectorizeImage: async () => {
      const nodeId = ids()[0]
      if (nodeId) await vectorizeImageNode(store, nodeId)
    },
    canEditImageBackground: () => {
      void selectedIds.value
      return canEditImageBackground(store)
    },
    canGenerateImageFill: () => {
      void selectedIds.value
      return canGenerateImageFill(store)
    },
    removeImageBackground: async () => {
      const nodeId = ids()[0]
      if (nodeId) await removeImageBackground(store, nodeId)
    },
    replaceImageBackground: () => openImageAIPrompt(store, 'replace-background'),
    generateImageFill: () => openImageAIPrompt(store, 'generate-fill')
  }
}
