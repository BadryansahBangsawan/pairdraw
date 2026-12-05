import 'fake-indexeddb/auto'
import { afterEach, expect, test } from 'bun:test'

import { computed, ref, toRaw } from 'vue'

import type { AIProviderID } from '@pairdraw/core/constants'

import { alwaysAllow, piPermissionMode } from '@/app/ai/chat/preferences'
import { createChatSessionManager } from '@/app/ai/chat/session'
import type { HarnessChatTransport } from '@/app/ai/transports/pi'
import type { EditorStore } from '@/app/editor/active-store'
import { appPreferences } from '@/app/settings/preferences/store'

import { asDouble } from '#tests/helpers/doubles'
import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

/**
 * Seams: the tool permission Pi starts with, and when a Pi chat starts Pi again. Pi never asks
 * in the chat and takes its permission only when its session starts, so Always allow reaches it
 * there. Catches Pi still refusing commands while Always allow is on, and a running Pi chat that
 * keeps the old permission after the setting changes. Misses Pi itself.
 */

const savedPreferences = structuredClone(toRaw(appPreferences.value))

afterEach(async () => {
  appPreferences.value = structuredClone(savedPreferences)
  await clearTauriMocks()
})

test("Pi keeps its profile's tool permission while Always allow is off", () => {
  expect(piPermissionMode('allow-reads')).toBe('allow-reads')
  expect(piPermissionMode(undefined)).toBe('allow-edits')
})

test('Pi may use every tool while Always allow is on', () => {
  alwaysAllow.value = true
  expect(piPermissionMode('allow-reads')).toBe('allow-all')
  expect(piPermissionMode(undefined)).toBe('allow-all')
})

/** A Pi chat whose sessions are recorded instead of started. */
function piChat() {
  const started: string[] = []
  let stopped = 0
  const editor = asDouble<EditorStore>({})
  const manager = createChatSessionManager({
    isConfigured: computed(() => true),
    isACPProvider: computed(() => false),
    isHarnessProvider: computed(() => true),
    providerID: ref<AIProviderID>('harness:pi'),
    credentialsReady: Promise.resolve(),
    getActiveEditorStore: () => editor,
    agents: {
      createPiTransport: async (sessionId) => {
        started.push(sessionId)
        return asDouble<HarnessChatTransport>({
          stop: async () => {
            stopped++
          }
        })
      }
    }
  })
  return { manager, started, stopped: () => stopped }
}

test('a running Pi chat starts Pi again once Always allow changes, and only then', async () => {
  await mockTauriIPC(() => null)
  const { manager, started, stopped } = piChat()
  const conversation = crypto.randomUUID()

  const first = await manager.ensureChat([], conversation)
  expect(await manager.ensureChat(undefined, conversation)).toBe(first)
  expect(started).toHaveLength(1)

  alwaysAllow.value = true
  const allowed = await manager.ensureChat(undefined, conversation)
  expect(allowed).not.toBe(first)
  expect(started).toHaveLength(2)
  expect(stopped()).toBe(1)

  alwaysAllow.value = false
  expect(await manager.ensureChat(undefined, conversation)).not.toBe(allowed)
  expect(started).toHaveLength(3)
})
