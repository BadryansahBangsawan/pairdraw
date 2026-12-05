import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import { Window } from 'happy-dom'
import { effectScope } from 'vue'

import { diagnostics } from '@/app/diagnostics'
import { useCopyDiagnostics } from '@/app/diagnostics/copy'

const DOM_GLOBALS = ['window', 'document', 'navigator'] as const

function installDom(clipboard: Partial<Clipboard> | undefined, execCommandResult = false) {
  const dom = new Window()
  const saved = new Map<string, PropertyDescriptor | undefined>()
  const fakeNavigator = {
    userAgent: 'TestBrowser',
    language: 'en-US',
    ...(clipboard !== undefined ? { clipboard } : {})
  }
  const fakeDocument = dom.document
  Object.defineProperty(fakeDocument, 'execCommand', {
    configurable: true,
    value: () => execCommandResult
  })

  const overrides: Record<(typeof DOM_GLOBALS)[number], unknown> = {
    window: dom,
    document: fakeDocument,
    navigator: fakeNavigator
  }

  for (const name of DOM_GLOBALS) {
    saved.set(name, Object.getOwnPropertyDescriptor(globalThis, name))
    Object.defineProperty(globalThis, name, {
      configurable: true,
      writable: true,
      value: overrides[name]
    })
  }

  return async () => {
    for (const [name, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor)
      else Reflect.deleteProperty(globalThis, name)
    }
    await dom.happyDOM.close()
  }
}

describe('useCopyDiagnostics', () => {
  let cleanupDom: (() => Promise<void>) | null = null

  beforeEach(async () => {
    await diagnostics.clear()
  })

  afterEach(async () => {
    if (cleanupDom) {
      await cleanupDom()
      cleanupDom = null
    }
  })

  test('does not mark copied and reports an error when clipboard write rejects', async () => {
    const denied = new Error('Clipboard write denied')
    cleanupDom = installDom(
      {
        writeText: () => Promise.reject(denied),
        write: () => Promise.reject(denied)
      },
      false
    )

    let errors = 0
    const scope = effectScope()
    try {
      const state = scope.run(() =>
        useCopyDiagnostics(() => {
          errors += 1
        })
      )
      if (!state) throw new Error('Expected scope result')

      await state.copyDiagnostics()

      expect(state.copied.value).toBe(false)
      expect(errors).toBe(1)
    } finally {
      scope.stop()
    }
  })

  test('does not mark copied and reports an error when the Clipboard API is unavailable', async () => {
    cleanupDom = installDom(undefined, false)

    let errors = 0
    const scope = effectScope()
    try {
      const state = scope.run(() =>
        useCopyDiagnostics(() => {
          errors += 1
        })
      )
      if (!state) throw new Error('Expected scope result')

      await state.copyDiagnostics()

      expect(state.copied.value).toBe(false)
      expect(errors).toBe(1)
    } finally {
      scope.stop()
    }
  })

  test('marks copied temporarily and writes the JSON report when clipboard write succeeds', async () => {
    let written = ''
    cleanupDom = installDom({
      writeText: async (text: string) => {
        written = text
      }
    })

    let errors = 0
    const scope = effectScope()
    try {
      const state = scope.run(() =>
        useCopyDiagnostics(
          () => {
            errors += 1
          },
          { copiedDuring: 30 }
        )
      )
      if (!state) throw new Error('Expected scope result')

      await state.copyDiagnostics()

      expect(errors).toBe(0)
      expect(state.copied.value).toBe(true)
      expect(JSON.parse(written)).toMatchObject({
        environment: { shell: 'browser' },
        events: []
      })

      await new Promise<void>((resolve) => {
        setTimeout(resolve, 60)
      })
      expect(state.copied.value).toBe(false)
    } finally {
      scope.stop()
    }
  })

  test('clears a previous copied confirmation if a subsequent copy fails', async () => {
    let shouldFail = false
    cleanupDom = installDom({
      writeText: async () => {
        if (shouldFail) throw new Error('Clipboard write denied')
      }
    })

    let errors = 0
    const scope = effectScope()
    try {
      const state = scope.run(() =>
        useCopyDiagnostics(
          () => {
            errors += 1
          },
          { copiedDuring: 500 }
        )
      )
      if (!state) throw new Error('Expected scope result')

      await state.copyDiagnostics()
      expect(state.copied.value).toBe(true)

      shouldFail = true
      await state.copyDiagnostics()
      expect(state.copied.value).toBe(false)
      expect(errors).toBe(1)
    } finally {
      scope.stop()
    }
  })
})
