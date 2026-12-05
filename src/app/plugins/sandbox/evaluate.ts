/**
 * The host side of the plugin sandbox: one installed plugin's source goes to a fresh opaque-origin
 * frame, which runs it in a fresh worker under the same deadline and blocked network as a script
 * node, and the frame is torn down on every path. Calls the plugin makes reach the document only
 * through the host, which checks each against the plugin's grants and closes one undo step.
 */
import * as v from 'valibot'

import { IS_BROWSER } from '@pairdraw/core/constants'

import type { EditorStore } from '@/app/editor/session/create'
import {
  PLUGIN_CALL_TOO_LARGE_MESSAGE,
  PLUGIN_CALL_UNAVAILABLE_MESSAGE,
  PLUGIN_DISABLED_MESSAGE,
  PLUGIN_RESULT_INVALID_MESSAGE,
  PLUGIN_RESULT_TOO_LARGE_MESSAGE,
  PLUGIN_RUN_RUNNING_MESSAGE,
  pluginRunMissingMessage
} from '@/app/plugins/messages'
import { createPluginHost, type PluginHost } from '@/app/plugins/sandbox/host'
import {
  PLUGIN_SANDBOX_CALL,
  PLUGIN_SANDBOX_CALL_RESULT,
  PLUGIN_POINTER_CALL,
  PLUGIN_RESULT_MAX_CHARS,
  PLUGIN_SANDBOX_READY,
  PLUGIN_SANDBOX_RUN,
  pluginFrameMessageSchema,
  pluginRunResultSchema
} from '@/app/plugins/sandbox/schema'
import { PLUGIN_RUN_READY_TIMEOUT_MS, PLUGIN_RUN_TIMEOUT_MS } from '@/app/plugins/sandbox/types'
import type { InstalledPlugin } from '@/app/plugins/schema'
import {
  runInSandboxFrame,
  type SandboxDeadline,
  type SandboxFrame,
  type SandboxFrameFactory
} from '@/app/runtime/sandbox-frame'

/** What a plugin run produced: the value the plugin returned, already parsed, or an error. */
export type PluginRunOutcome = { ok: true; result: unknown } | { ok: false; error: string }

/** Whether a plugin run is open; `runInstalledPlugin` refuses a second one while it is. */
let activeRun = false

/**
 * Opens the one plugin run this app allows at a time. Returns the function that ends it, or
 * `null` when a run is already open: the run owns an undo batch and may hold the canvas
 * pointer, and a second batch would nest inside the first's.
 */
export function beginPluginRun(): (() => void) | null {
  if (activeRun) return null
  activeRun = true
  let open = true
  return () => {
    if (!open) return
    open = false
    activeRun = false
  }
}

export interface PluginRunOptions {
  timeoutMs?: number
  readyTimeoutMs?: number
  /** The frame to run in; the app's iframe when missing. */
  frame?: SandboxFrameFactory
  /** The document the plugin's calls reach; without it every call it makes fails. */
  store?: EditorStore
  /**
   * The installed list as it is now, read for every call. The app passes the store's live list,
   * so disabling or removing the plugin during its run takes its grants away.
   */
  readPlugins?: () => readonly InstalledPlugin[]
}

function parseResultText(text: string): unknown {
  return text === '' ? undefined : v.parse(v.pipe(v.string(), v.parseJson(), v.unknown()), text)
}

type PluginCrossing = { ok: true; text: string } | { ok: false; reason: 'too-large' | 'invalid' }

/**
 * JSON text for a value that can cross back to the plugin, or why it cannot.
 * `undefined` crosses as empty text, the same as a program that returned nothing.
 */
function fitsPluginCrossing(value: unknown): PluginCrossing {
  try {
    const serialized: unknown = JSON.stringify(value)
    if (serialized === undefined) return { ok: true, text: '' }
    if (typeof serialized !== 'string') return { ok: false, reason: 'invalid' }
    if (serialized.length > PLUGIN_RESULT_MAX_CHARS) return { ok: false, reason: 'too-large' }
    return { ok: true, text: serialized }
  } catch {
    return { ok: false, reason: 'invalid' }
  }
}

/** Run one plugin source in a fresh frame, with the host's deadline and its tool calls. */
export function runPluginInFrame(
  frame: SandboxFrame,
  source: string,
  options: { timeoutMs?: number; readyTimeoutMs?: number; host?: PluginHost | null } = {}
): Promise<PluginRunOutcome> {
  const request = { id: crypto.randomUUID(), source }
  const host = options.host ?? null
  // The user can hold the pointer for longer than a run may compute, so that wait is not timed.
  let deadline: SandboxDeadline | null = null
  const activePointerPauses = new Set<() => void>()
  const resumePointerPauses = () => {
    for (const release of activePointerPauses) release()
  }
  return runInSandboxFrame<PluginRunOutcome>(frame, {
    request: { type: PLUGIN_SANDBOX_RUN, ...request },
    ready(data, runDeadline) {
      deadline = runDeadline
      const parsed = v.safeParse(pluginFrameMessageSchema, data)
      return parsed.success && parsed.output.type === PLUGIN_SANDBOX_READY
    },
    // A plugin's call is answered by the host, which checks it and performs it; the run goes on.
    handle(data, reply) {
      const parsed = v.safeParse(pluginFrameMessageSchema, data)
      if (!parsed.success || parsed.output.type !== PLUGIN_SANDBOX_CALL) return false
      const call = parsed.output
      const waiting = call.name === PLUGIN_POINTER_CALL
      // A non-pointer call means the plugin kept running instead of awaiting `plugin.pointer()`,
      // so resume any paused pointer deadline immediately.
      if (!waiting) resumePointerPauses()
      const answer = (
        result:
          | { callId: string; ok: true; result: string }
          | { callId: string; ok: false; error: string }
      ) => reply({ type: PLUGIN_SANDBOX_CALL_RESULT, ...result })
      if (!host) {
        answer({ callId: call.callId, ok: false, error: PLUGIN_CALL_UNAVAILABLE_MESSAGE })
        return true
      }
      // Arguments cross as JSON text too. An oversized call is refused before the tool runs,
      // so the editor does not receive or stringify a payload the worker would drop.
      if (call.args !== undefined && !fitsPluginCrossing(call.args).ok) {
        answer({ callId: call.callId, ok: false, error: PLUGIN_CALL_TOO_LARGE_MESSAGE })
        return true
      }
      let releasePause: (() => void) | undefined
      if (waiting) {
        deadline?.pause()
        const release = () => {
          if (!activePointerPauses.delete(release)) return
          deadline?.resume()
        }
        activePointerPauses.add(release)
        releasePause = release
      }
      void (async () => {
        try {
          const result = await host.call(call.name, call.args)
          // A result that cannot cross as JSON text is a failed call, not a silent `undefined`.
          const crossing = fitsPluginCrossing(result)
          if (!crossing.ok) {
            answer({
              callId: call.callId,
              ok: false,
              error:
                crossing.reason === 'too-large'
                  ? PLUGIN_RESULT_TOO_LARGE_MESSAGE
                  : PLUGIN_RESULT_INVALID_MESSAGE
            })
            return
          }
          answer({ callId: call.callId, ok: true, result: crossing.text })
        } catch (error) {
          answer({
            callId: call.callId,
            ok: false,
            error: error instanceof Error ? error.message : String(error)
          })
        } finally {
          releasePause?.()
        }
      })()
      return true
    },
    read(data) {
      const parsed = v.safeParse(pluginRunResultSchema, data)
      if (!parsed.success) return null
      const message = parsed.output
      if (message.id !== request.id) return null
      if (!message.ok) return { ok: false, error: message.error }
      try {
        return { ok: true, result: parseResultText(message.result) }
      } catch (error) {
        return { ok: false, error: error instanceof Error ? error.message : String(error) }
      }
    },
    timeoutMs: options.timeoutMs ?? PLUGIN_RUN_TIMEOUT_MS,
    readyTimeoutMs: options.readyTimeoutMs ?? PLUGIN_RUN_READY_TIMEOUT_MS,
    timeoutResult: { ok: false, error: 'Plugin timed out.' },
    readyTimeoutResult: { ok: false, error: 'Plugin sandbox did not become ready.' }
  })
}

/**
 * Run one installed plugin by id. A missing or disabled plugin runs nothing, and the frame module
 * loads here rather than at import time, so this module stays usable outside a browser. The host
 * closes the run's one undo step whether the plugin returned or failed.
 *
 * One run at a time: each run opens an undo batch and may take the canvas pointer, and a second
 * run's batch would nest inside the first's, so a rollback in one could take the other's edits.
 */
export async function runInstalledPlugin(
  plugins: readonly InstalledPlugin[],
  id: string,
  options: PluginRunOptions = {}
): Promise<PluginRunOutcome> {
  const plugin = plugins.find((item) => item.id === id)
  if (!plugin) return { ok: false, error: pluginRunMissingMessage(id) }
  if (!plugin.enabled) return { ok: false, error: PLUGIN_DISABLED_MESSAGE }
  const endRun = beginPluginRun()
  if (!endRun) return { ok: false, error: PLUGIN_RUN_RUNNING_MESSAGE }
  let host: PluginHost | null = null
  let failed = true
  try {
    if (!IS_BROWSER) return { ok: false, error: 'Plugins require a browser.' }
    host = options.store ? createPluginHost(options.store, plugins, id, options.readPlugins) : null
    const frame = options.frame
      ? options.frame()
      : await import('@/app/plugins/sandbox/iframe').then(({ createPluginFrame }) =>
          createPluginFrame()
        )
    const outcome = await runPluginInFrame(frame, plugin.source, { ...options, host })
    failed = !outcome.ok
    return outcome
  } finally {
    // The host also gives the canvas pointer back when the run ends.
    try {
      host?.finish(failed)
    } finally {
      // Closing the undo step can throw; the next run must still be able to start.
      endRun()
    }
  }
}
