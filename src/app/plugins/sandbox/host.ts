/**
 * The host side of a plugin's tool calls: the only way a plugin reaches the document. Every call
 * is a tool the app already has, its capability is checked against the plugin's grants, and every
 * write the run makes lands in one undo step.
 */
import { uniq } from 'es-toolkit'
import { watch } from 'vue'

import { ALL_TOOLS, toolFailure, type ToolDef } from '@pairdraw/core/tools'

import * as figmaFactory from '@/app/automation/bridge/figma-factory'
import type { EditorStore } from '@/app/editor/session/create'

import { authorizePluginCall } from '../grants'
import {
  PLUGIN_DISABLED_MESSAGE,
  PLUGIN_RUN_ENDED_MESSAGE,
  pluginCallDeniedMessage,
  pluginCallUnknownMessage,
  pluginRunMissingMessage
} from '../messages'
import { beginPluginPointer } from '../pointer'
import type { InstalledPlugin } from '../schema'
import { PLUGIN_POINTER_CALL } from './schema'

const PLUGIN_ASYNC_TOOL_MESSAGE = 'Plugins cannot call a tool that runs asynchronously.'

/** What a plugin's `plugin.call` reaches: the tool it named, or why the host refused. */
type PluginHostCall = (name: string, args: unknown) => Promise<unknown>

export interface PluginHost {
  call: PluginHostCall
  /** Ends the run: commits what it changed as one step, or puts all of it back when it failed. */
  finish(failed: boolean): void
}

function refusal(error: unknown): never {
  throw error instanceof Error ? error : new Error(String(error))
}

/**
 * Opens one plugin run against the document: a plugin's reads answer at once, its writes join a
 * single undo step closed by `finish`, and a call it was not granted fails without editing.
 * `readPlugins` is read for every call, so disabling or removing the plugin during its run
 * takes its grants away at once instead of letting the run keep what it started with.
 */
export function createPluginHost(
  store: EditorStore,
  plugins: readonly InstalledPlugin[],
  id: string,
  readPlugins: () => readonly InstalledPlugin[] = () => plugins
): PluginHost {
  const figma = figmaFactory.makeFigmaFromStore(store)
  store.undo.beginBatch(`Plugin: ${id}`)
  // The canvas pointer belongs to this run and this document: a cancelled sequence closes it
  // for the rest of the run, and the document leaving the screen cancels it.
  const pointer = beginPluginPointer(id, store)
  // Disabling or removing the plugin gives back a pointer it is waiting for, so the capture
  // layer goes and the next drag is the editor's; the run's deadline runs again.
  const stopRevocation = watch(
    () => readPlugins().some((plugin) => plugin.id === id && plugin.enabled),
    (allowed) => {
      if (!allowed) pointer.release()
    },
    { flush: 'sync' }
  )
  // A call the plugin started without awaiting it can still be running when the run ends, such
  // as when its deadline passes. It must not edit after the run committed or rolled back.
  let finished = false

  function assertAuthorized(def: ToolDef): void {
    for (const capability of uniq(def.capabilities)) {
      if (authorizePluginCall(readPlugins(), id, capability) !== 'allowed') {
        refusal(new Error(pluginCallDeniedMessage(capability)))
      }
    }
  }

  async function call(name: string, args: unknown): Promise<unknown> {
    if (finished) refusal(new Error(PLUGIN_RUN_ENDED_MESSAGE))
    // The pointer is not a document tool: it resolves when the canvas sequence ends.
    if (name === PLUGIN_POINTER_CALL) {
      const plugin = readPlugins().find((item) => item.id === id)
      if (!plugin) refusal(new Error(pluginRunMissingMessage(id)))
      if (!plugin.enabled) refusal(new Error(PLUGIN_DISABLED_MESSAGE))
      return pointer.request()
    }
    const def = ALL_TOOLS.find((tool) => tool.name === name)
    if (!def) refusal(new Error(pluginCallUnknownMessage(name)))
    assertAuthorized(def)
    try {
      return await perform(def, args)
    } catch (error) {
      return refusal(toolFailure(error).error)
    }
  }

  async function perform(def: ToolDef, args: unknown): Promise<unknown> {
    const values =
      typeof args === 'object' && args !== null ? Object.fromEntries(Object.entries(args)) : {}
    // Reads and writes share this check. Returning early for a tool that does not edit
    // skipped it, so an asynchronous read still ran.
    if (!def.mutates) {
      // A read that can answer from memory answers at once; one that would load a page first
      // is refused before any load starts, so no promise is left to reject unhandled.
      if (def.executeSync) {
        const answer = def.executeSync(figma, values)
        if (answer !== undefined) return answer
        refusal(new Error(PLUGIN_ASYNC_TOOL_MESSAGE))
      }
      if (def.execution.kind === 'async') refusal(new Error(PLUGIN_ASYNC_TOOL_MESSAGE))
      return def.execute(figma, values)
    }
    if (def.execution.kind === 'async') refusal(new Error(PLUGIN_ASYNC_TOOL_MESSAGE))
    await def.loadFonts(figma, values)
    if (finished) refusal(new Error(PLUGIN_RUN_ENDED_MESSAGE))
    assertAuthorized(def)
    const pageId = store.state.currentPageId
    return store.recordEdit({ label: `Plugin: ${def.name}`, pageId }, () =>
      store.runMutationWithLayout(() => def.execute(figma, values), pageId)
    )
  }

  return {
    call,
    finish(failed) {
      if (finished) return
      finished = true
      stopRevocation()
      pointer.release()
      if (failed) store.undo.rollbackBatch()
      else store.undo.commitBatch()
      store.requestRender()
    }
  }
}
