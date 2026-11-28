import { describe, expect, test } from 'bun:test'

import { failureHasProviderSettingsAction } from '@/app/ai/chat/failure'

describe('where a failed chat reply sends the person', () => {
  test('a provider account without credit opens its settings, not a retry that fails again', () => {
    expect(failureHasProviderSettingsAction('insufficient-credit')).toBe(true)
    expect(failureHasProviderSettingsAction('authentication')).toBe(true)
    expect(failureHasProviderSettingsAction('forbidden')).toBe(true)
    expect(failureHasProviderSettingsAction('model-not-found')).toBe(true)
    expect(failureHasProviderSettingsAction('plan-forbidden')).toBe(true)
    expect(failureHasProviderSettingsAction('sign-in-expired')).toBe(true)
    expect(failureHasProviderSettingsAction('rate-limit')).toBe(false)
    expect(failureHasProviderSettingsAction('request-failed')).toBe(false)
    expect(failureHasProviderSettingsAction('timeout')).toBe(false)
  })
})
