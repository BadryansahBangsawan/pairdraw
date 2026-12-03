import { describe, expect, test } from 'bun:test'

import type { CompanionUpdateState } from '@/app/ai/agents/setup/update'
import type { MCPFailure } from '@/app/automation/mcp/failure'
import { mcpFailureAlertMode } from '@/components/settings/mcp/failure-alert'

const outdated: MCPFailure = { code: 'outdated', detail: '0.21.1' }

describe('mcpFailureAlertMode', () => {
  test('shows an outdated server updating while the app updates it', () => {
    expect(mcpFailureAlertMode(outdated, 'updating')).toBe('updating')
  })

  test('says the update failed only after an automatic update failed', () => {
    expect(mcpFailureAlertMode(outdated, 'failed')).toBe('update-failed')
    expect(mcpFailureAlertMode(outdated, 'idle')).toBe('error')
    expect(mcpFailureAlertMode(outdated, 'updated')).toBe('error')
  })

  test('never presents a missing server as updating', () => {
    const states: CompanionUpdateState[] = ['idle', 'updating', 'updated', 'failed']
    for (const state of states) {
      expect(mcpFailureAlertMode({ code: 'not-installed' }, state)).toBe('error')
    }
  })
})
