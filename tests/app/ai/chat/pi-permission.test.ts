import { afterEach, expect, test } from 'bun:test'

import { toRaw } from 'vue'

import { alwaysAllow, piPermissionMode } from '@/app/ai/chat/preferences'
import { appPreferences } from '@/app/settings/preferences/store'

/**
 * Seam: the tool permission Pi starts with. Pi never asks in the chat, so Always allow reaches
 * it here. Catches Pi still refusing commands while Always allow is on. Misses Pi itself.
 */

const savedPreferences = structuredClone(toRaw(appPreferences.value))

afterEach(() => {
  appPreferences.value = structuredClone(savedPreferences)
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
