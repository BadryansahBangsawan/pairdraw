import { afterEach, beforeEach, expect, test } from 'bun:test'

import { toRaw } from 'vue'

import { allRules } from '@pairdraw/core/lint'
import { locale, setLocale } from '@pairdraw/vue/i18n'

import { readAutomationSettings, updateAutomationSettings } from '@/app/settings/automation'
import { appPreferences } from '@/app/settings/preferences/store'
import { getAppTheme, setAppTheme } from '@/app/shell/theme'

/**
 * Preferences automation may read but never change. `chat.alwaysAllow` lets an agent approve its
 * own permission requests, so only the person may turn it on in Settings → AI inside the app.
 */
const PERSON_ONLY_SETTINGS = ['chat.alwaysAllow'] as const

let previousPreferences: typeof appPreferences.value
let previousTheme: ReturnType<typeof getAppTheme>
let previousLocale: ReturnType<typeof locale.get>

beforeEach(() => {
  previousPreferences = structuredClone(toRaw(appPreferences.value))
  previousTheme = getAppTheme()
  previousLocale = locale.get()
})

afterEach(() => {
  appPreferences.value = previousPreferences
  setAppTheme(previousTheme)
  setLocale(previousLocale)
})

test('reads appearance from the theme and locale stores alongside app preferences', () => {
  setAppTheme('light')
  setLocale('de')
  const settings = readAutomationSettings()
  expect(settings.appearance).toEqual({
    theme: 'light',
    language: 'de',
    animations: appPreferences.value.appearance.animations,
    accent: appPreferences.value.appearance.accent
  })
  expect(settings.editing).toEqual(appPreferences.value.editing)
  expect(settings).not.toHaveProperty('version')
})

test('applies a nested partial update and keeps sibling settings', () => {
  const before = readAutomationSettings()
  const after = updateAutomationSettings({
    appearance: { theme: 'auto' },
    editing: { snapping: { pixelGrid: !before.editing.snapping.pixelGrid } },
    chat: { maxAgentSteps: 120 }
  })

  expect(after.appearance).toEqual({ ...before.appearance, theme: 'auto' })
  expect(after.editing.snapping).toEqual({
    ...before.editing.snapping,
    pixelGrid: !before.editing.snapping.pixelGrid
  })
  expect(after.chat).toEqual({ ...before.chat, maxAgentSteps: 120 })
  expect(after.recovery).toEqual(before.recovery)
  expect(appPreferences.value.chat.maxAgentSteps).toBe(120)
  expect(getAppTheme()).toBe('auto')
})

test('changes design check settings and lists them', () => {
  const rule = Object.keys(allRules)[0]
  const after = updateAutomationSettings({
    designCheck: { preset: 'strict', disabledRules: [rule] }
  })
  expect(after.designCheck).toEqual({ preset: 'strict', disabledRules: [rule] })
  expect(appPreferences.value.designCheck.disabledRules).toEqual([rule])
})

test.each([
  [{ appearance: { theme: 'sepia' } }, 'appearance.theme'],
  [{ chat: { maxAgentSteps: 0 } }, 'chat.maxAgentSteps'],
  [{ editing: { snapping: { grid: true } } }, 'editing.snapping.grid'],
  [{ credentials: {} }, 'credentials'],
  [{ designCheck: { disabledRules: ['not-a-rule'] } }, 'designCheck.disabledRules.0'],
  [{ designCheck: { showOnCanvas: false } }, 'designCheck.showOnCanvas']
])('rejects %p without changing anything', (patch, path) => {
  const before = readAutomationSettings()
  expect(() => updateAutomationSettings(patch)).toThrow(`Invalid settings at "${path}"`)
  expect(readAutomationSettings()).toEqual(before)
})

test('changes nudge distances, half-pixel snapping, and Ultralight mode', () => {
  const before = readAutomationSettings()
  const after = updateAutomationSettings({
    editing: { snapping: { halfPixel: true }, nudge: { large: 8 } },
    rendering: { ultralight: true }
  })
  expect(after.editing.snapping).toEqual({ ...before.editing.snapping, halfPixel: true })
  expect(after.editing.nudge).toEqual({ ...before.editing.nudge, large: 8 })
  expect(after.rendering).toEqual({ ...before.rendering, ultralight: true })
  expect(() => updateAutomationSettings({ editing: { nudge: { small: 0 } } })).toThrow(
    'editing.nudge.small'
  )
})

test('sets a preset or custom accent and rejects one that is not a color', () => {
  expect(
    updateAutomationSettings({ appearance: { accent: { kind: 'preset', preset: 'purple' } } })
      .appearance.accent
  ).toEqual({ kind: 'preset', preset: 'purple' })
  expect(
    updateAutomationSettings({ appearance: { accent: { kind: 'custom', color: '#ff6600' } } })
      .appearance.accent
  ).toEqual({ kind: 'custom', color: '#FF6600' })
  expect(() =>
    updateAutomationSettings({ appearance: { accent: { kind: 'custom', color: 'orange' } } })
  ).toThrow('appearance.accent')
  expect(appPreferences.value.appearance.accent).toEqual({ kind: 'custom', color: '#FF6600' })
})

test('sets every settable key the settings read lists, and still rejects a bad value', () => {
  const listed = readAutomationSettings()
  const expected = structuredClone(listed)
  const patch = structuredClone(listed)
  for (const key of PERSON_ONLY_SETTINGS) {
    const [group, name] = key.split('.')
    // The key must be listed, or the exclusion has gone stale.
    const fields = (listed as Record<string, Record<string, unknown>>)[group]
    expect(fields).toHaveProperty(name)
    delete (patch as Record<string, Record<string, unknown>>)[group]?.[name]
  }
  // A key read lists but the patch schema does not know would throw here, which is how the
  // chat.showTokenUsage divergence went unnoticed.
  expect(() => updateAutomationSettings(patch)).not.toThrow()
  expect(readAutomationSettings()).toEqual(expected)
  expect(() => updateAutomationSettings({ chat: { showTokenUsage: 'yes' } })).toThrow(
    'chat.showTokenUsage'
  )
})

test('refuses to let automation turn on alwaysAllow', () => {
  appPreferences.value = {
    ...appPreferences.value,
    chat: { ...appPreferences.value.chat, alwaysAllow: false }
  }
  expect(() => updateAutomationSettings({ chat: { alwaysAllow: true } })).toThrow(
    /chat\.alwaysAllow.*Settings inside the app/
  )
  expect(appPreferences.value.chat.alwaysAllow).toBe(false)
})
