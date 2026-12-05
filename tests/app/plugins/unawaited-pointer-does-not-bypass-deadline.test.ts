import { describe, expect, test } from 'bun:test'

import {
  PLUGIN_POINTER_BUSY_MESSAGE,
  PLUGIN_POINTER_CANCELLED_MESSAGE
} from '@/app/plugins/messages'
import { runPluginInFrame } from '@/app/plugins/sandbox/evaluate'
import type { PluginHost } from '@/app/plugins/sandbox/host'
import {
  PLUGIN_POINTER_CALL,
  PLUGIN_SANDBOX_CALL,
  PLUGIN_SANDBOX_CALL_RESULT,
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
  if (
    typeof first === 'object' &&
    first !== null &&
    'id' in first &&
    typeof first.id === 'string'
  ) {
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

  test('a plugin that answers while its pointer request is still pending was working, and is timed', async () => {
    const { frame, sent, send } = openFrame()
    const host: PluginHost = {
      call: () =>
        new Promise<never>(() => {
          // Never settles: the host never answers.
        }),
      finish: () => undefined
    }
    const run = runPluginInFrame(frame, 'plugin.pointer(); /* compute */ return 1', {
      timeoutMs: 25,
      host
    })
    await Promise.resolve()

    send({ type: PLUGIN_SANDBOX_CALL, callId: 'p1', name: PLUGIN_POINTER_CALL, args: {} })
    // The plugin computes past its deadline without awaiting the pointer, then returns.
    await wait(60)
    send({ type: PLUGIN_SANDBOX_RESULT, id: runIdFrom(sent), ok: true, result: '1' })

    expect(await run).toEqual({ ok: false, error: 'Plugin timed out.' })
  })

  test('a second pointer request while one is pending is refused without reaching the host', async () => {
    const { frame, sent, send } = openFrame()
    const pointerCalls: string[] = []
    const host: PluginHost = {
      call(name) {
        if (name === PLUGIN_POINTER_CALL) pointerCalls.push(name)
        return new Promise<never>(() => {
          // Never settles: the host never answers.
        })
      },
      finish: () => undefined
    }
    const run = runPluginInFrame(frame, 'plugin.pointer(); plugin.pointer()', {
      timeoutMs: 25,
      host
    })
    await Promise.resolve()

    send({ type: PLUGIN_SANDBOX_CALL, callId: 'p1', name: PLUGIN_POINTER_CALL, args: {} })
    send({ type: PLUGIN_SANDBOX_CALL, callId: 'p2', name: PLUGIN_POINTER_CALL, args: {} })

    expect(pointerCalls).toHaveLength(1)
    expect(sent).toContainEqual({
      type: PLUGIN_SANDBOX_CALL_RESULT,
      callId: 'p2',
      ok: false,
      error: PLUGIN_POINTER_BUSY_MESSAGE
    })
    send({ type: PLUGIN_SANDBOX_RESULT, id: runIdFrom(sent), ok: true, result: '' })
    await run
  })

  test('a plugin awaiting the pointer and a call together is not timed out by a slow drag', async () => {
    const { frame, sent, send } = openFrame()
    let releasePointer: ((points: unknown) => void) | undefined
    const host: PluginHost = {
      call(name) {
        if (name === PLUGIN_POINTER_CALL) {
          return new Promise((resolve) => {
            releasePointer = resolve
          })
        }
        return Promise.resolve({ selection: [] })
      },
      finish: () => undefined
    }
    const run = runPluginInFrame(
      frame,
      'return Promise.all([plugin.pointer(), plugin.call("get_selection", {})])',
      { timeoutMs: 25, host }
    )
    await Promise.resolve()

    send({ type: PLUGIN_SANDBOX_CALL, callId: 'p1', name: PLUGIN_POINTER_CALL, args: {} })
    send({ type: PLUGIN_SANDBOX_CALL, callId: 'c1', name: 'get_selection', args: {} })
    // The person takes longer to drag than the plugin may compute.
    await wait(60)
    releasePointer?.([{ x: 1, y: 2 }])
    await wait(0)
    send({ type: PLUGIN_SANDBOX_RESULT, id: runIdFrom(sent), ok: true, result: '"drawn"' })

    expect(await run).toEqual({ ok: true, result: 'drawn' })
  })

  test('flooding refused pointer requests does not stretch the run deadline', async () => {
    const now = { value: 10_000 }
    const originalNow = Date.now
    Date.now = () => now.value
    const { frame, sent, send, disposed } = openFrame()
    const toolCalls: string[] = []
    const host: PluginHost = {
      call(name) {
        if (name === PLUGIN_POINTER_CALL) {
          return Promise.reject(new Error(PLUGIN_POINTER_CANCELLED_MESSAGE))
        }
        toolCalls.push(name)
        return Promise.resolve({ selection: [] })
      },
      finish: () => undefined
    }
    try {
      const run = runPluginInFrame(
        frame,
        'while (true) { await plugin.pointer().catch(() => {}) }',
        {
          timeoutMs: 50,
          host
        }
      )
      await Promise.resolve()

      for (let i = 0; i < 6; i += 1) {
        send({ type: PLUGIN_SANDBOX_CALL, callId: `p-${i}`, name: PLUGIN_POINTER_CALL, args: {} })
        // Time spent between requesting and receiving the refusal must count against the deadline.
        now.value += 10
        await Promise.resolve()
        await Promise.resolve()
      }

      // 60 ms have elapsed against a 50 ms deadline; any further document call or result must fail.
      send({ type: PLUGIN_SANDBOX_CALL, callId: 'c-late', name: 'get_selection', args: {} })
      send({
        type: PLUGIN_SANDBOX_RESULT,
        id: runIdFrom(sent),
        ok: true,
        result: '"escaped-deadline"'
      })

      expect(await run).toEqual({ ok: false, error: 'Plugin timed out.' })
      expect(toolCalls).not.toContain('get_selection')
      expect(disposed()).toBe(true)
    } finally {
      Date.now = originalNow
    }
  })
})
