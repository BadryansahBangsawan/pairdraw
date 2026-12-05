import { describe, expect, test } from 'bun:test'

import { runPluginInFrame } from '@/app/plugins/sandbox/evaluate'
import type { PluginHost } from '@/app/plugins/sandbox/host'
import {
  PLUGIN_POINTER_CALL,
  PLUGIN_SANDBOX_CALL,
  PLUGIN_SANDBOX_READY,
  PLUGIN_SANDBOX_RESULT
} from '@/app/plugins/sandbox/schema'
import type { SandboxFrame } from '@/app/runtime/sandbox-frame'

function openFrame() {
  const sent: unknown[] = []
  let handler: ((data: unknown) => void) | undefined
  let disposed = false
  const frame: SandboxFrame = {
    postMessage(message) {
      sent.push(message)
    },
    listen(callback) {
      handler = callback
      queueMicrotask(() => callback({ type: PLUGIN_SANDBOX_READY }))
      return () => {
        handler = undefined
      }
    },
    dispose() {
      disposed = true
    }
  }
  return {
    frame,
    sent,
    disposed: () => disposed,
    send: (data: unknown) => handler?.(data)
  }
}

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, ms)
  })
}

function runIdFrom(sent: readonly unknown[]): string {
  const first = sent[0]
  if (typeof first === 'object' && first !== null && 'id' in first && typeof first.id === 'string') {
    return first.id
  }
  throw new Error('run request message was not sent')
}

describe('plugin sandbox deadline with unawaited pointer call', () => {
  test('an unawaited pointer call does not let a plugin run or call tools past its deadline', async () => {
    const { frame, sent, send, disposed } = openFrame()
    const toolCalls: string[] = []
    let releasePointer: ((points: unknown) => void) | undefined
    const host: PluginHost = {
      call(name) {
        if (name === PLUGIN_POINTER_CALL) {
          return new Promise((resolve) => {
            releasePointer = resolve
          })
        }
        toolCalls.push(name)
        return Promise.resolve({ selection: [] })
      },
      finish: () => undefined
    }

    const run = runPluginInFrame(frame, 'plugin.pointer(); /* keep working */', {
      timeoutMs: 25,
      host
    })
    await Promise.resolve()

    // Plugin starts a pointer wait without awaiting it, then keeps making document calls.
    send({ type: PLUGIN_SANDBOX_CALL, callId: 'p1', name: PLUGIN_POINTER_CALL, args: {} })
    send({ type: PLUGIN_SANDBOX_CALL, callId: 'c1', name: 'get_selection', args: {} })

    // Wait well past the 25 ms deadline while the pointer wait is still unsettled.
    await wait(60)
    send({ type: PLUGIN_SANDBOX_CALL, callId: 'c2', name: 'list_pages', args: {} })
    send({
      type: PLUGIN_SANDBOX_RESULT,
      id: runIdFrom(sent),
      ok: true,
      result: '"escaped-deadline"'
    })

    const outcome = await run
    releasePointer?.(null)

    expect(outcome).toEqual({ ok: false, error: 'Plugin timed out.' })
    expect(toolCalls).not.toContain('list_pages')
    expect(disposed()).toBe(true)
  })
})
