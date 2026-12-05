import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import type { PermissionOption, RequestPermissionRequest } from '@agentclientprotocol/sdk'
import { toRaw } from 'vue'

import {
  permissionQueue,
  rejectCurrentPermission,
  requestPermissionFromUser
} from '@/app/ai/agents/acp/permission'
import { alwaysAllow } from '@/app/ai/chat/preferences'
import { appPreferences } from '@/app/settings/preferences/store'

/**
 * Seam: the one place every agent's permission request reaches the person.
 * Catches a request that still waits for the dialog while Settings → AI always allows, and an
 * allowance the agent would remember after the setting is turned off, and a plan approved
 * without the person. Misses how an agent reacts to the answer.
 */

function request(options: PermissionOption[]): RequestPermissionRequest {
  return {
    sessionId: 'session-1',
    toolCall: { toolCallId: 'call-1', title: 'Run npm test' },
    options
  }
}

const ALLOW_ONCE: PermissionOption = { optionId: 'once', kind: 'allow_once', name: 'Allow' }
const ALLOW_ALWAYS: PermissionOption = { optionId: 'always', kind: 'allow_always', name: 'Always' }
const REJECT: PermissionOption = { optionId: 'no', kind: 'reject_once', name: 'Reject' }

const savedPreferences = structuredClone(toRaw(appPreferences.value))

describe('always allow', () => {
  beforeEach(() => {
    permissionQueue.value = []
  })

  afterEach(() => {
    appPreferences.value = structuredClone(savedPreferences)
    // Answer what a test left waiting, so no timeout outlives it.
    while (permissionQueue.value.length > 0) rejectCurrentPermission()
  })

  test('is off until the person turns it on', () => {
    expect(alwaysAllow.value).toBe(false)
  })

  test('answers an agent request with allow once, without asking', async () => {
    alwaysAllow.value = true
    const response = await requestPermissionFromUser(request([REJECT, ALLOW_ALWAYS, ALLOW_ONCE]))
    expect(response.outcome).toEqual({ outcome: 'selected', optionId: 'once' })
    expect(permissionQueue.value).toHaveLength(0)
  })

  test('takes allow always when the agent offers no allow once', async () => {
    alwaysAllow.value = true
    const response = await requestPermissionFromUser(request([REJECT, ALLOW_ALWAYS]))
    expect(response.outcome).toEqual({ outcome: 'selected', optionId: 'always' })
  })

  test('still asks when the agent offers nothing to allow', () => {
    alwaysAllow.value = true
    void requestPermissionFromUser(request([REJECT]))
    expect(permissionQueue.value).toHaveLength(1)
  })

  test('still asks before an agent leaves plan mode', () => {
    alwaysAllow.value = true
    void requestPermissionFromUser({
      sessionId: 'session-1',
      toolCall: { toolCallId: 'call-2', title: 'Ready to code?', kind: 'switch_mode' },
      options: [ALLOW_ONCE, REJECT]
    })
    expect(permissionQueue.value).toHaveLength(1)
  })

  test('asks again once it is turned off', () => {
    alwaysAllow.value = true
    alwaysAllow.value = false
    void requestPermissionFromUser(request([ALLOW_ONCE, REJECT]))
    expect(permissionQueue.value).toHaveLength(1)
  })
})
