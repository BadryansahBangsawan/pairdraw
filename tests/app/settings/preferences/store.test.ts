import { describe, expect, test } from 'bun:test'

import { Window as HappyWindow } from 'happy-dom'
import { reactive, toRaw } from 'vue'

import { chatColumnOpen } from '@/app/ai/chat/panel'
import {
  alwaysAllow,
  animateAIEdits,
  canvasPrompt,
  changePreviewSize,
  compactAutomatically,
  maxAgentSteps,
  reasoningDisplay,
  showTokenUsage,
  turnRenders
} from '@/app/ai/chat/preferences'
import type { ToolbarLayout } from '@/app/editor/toolbar/layout'
import { recentFilesLimit } from '@/app/recent-files/preferences'
import { updateAutomationSettings } from '@/app/settings/automation'
import {
  appPreferences,
  createAppPreferences,
  DEFAULT_APP_PREFERENCES,
  parseAppPreferences,
  updateAccentPreference,
  updateAISetupState,
  updateAnimationPreference,
  updateCanvasRenderingMode,
  updateCommentPreferences,
  updateDesignCheckPreferences,
  updateNavigationPreferences,
  updateNotificationPreferences,
  updateNudgePreferences,
  updatePromptPreferences,
  updateRecoveryEnabled,
  updateRenderingPreferences,
  updateSnappingPreferences,
  updateToolbarLayout,
  updateViewPreferences,
  updateWorkspacePreferences,
  updateZoomSpeed
} from '@/app/settings/preferences/store'

import { asDouble } from '#tests/helpers/doubles'

describe('parseAppPreferences', () => {
  test('starts from the defaults when nothing usable is stored', () => {
    for (const stored of [undefined, null, 'preferences', [], {}]) {
      expect(parseAppPreferences(stored)).toEqual(DEFAULT_APP_PREFERENCES)
    }
  })

  test('keeps a valid recent files limit and defaults missing or invalid limits to ten', () => {
    expect(parseAppPreferences({}).files.recentLimit).toBe(10)
    expect(parseAppPreferences({ files: { recentLimit: 25 } }).files.recentLimit).toBe(25)
    for (const recentLimit of [undefined, null, '25', 0, -1, 2.5, 1001, Infinity, Number.NaN]) {
      expect(parseAppPreferences({ files: { recentLimit } }).files.recentLimit).toBe(10)
    }
  })

  test('drops the sharing answers that earlier versions stored', () => {
    const stored = { sharing: { dailyPing: true, usageStats: 'granted' } }
    expect(parseAppPreferences(stored)).toEqual(DEFAULT_APP_PREFERENCES)
  })

  test('keeps valid choices and defaults only the fields that are not', () => {
    const preferences = parseAppPreferences({
      appearance: { animations: 'off' },
      chat: { reasoningDisplay: 'sometimes', changePreviewSize: 'large', maxAgentSteps: 'many' },
      editing: { snapping: { geometry: false, objects: 'yes' } },
      rendering: 'tiled'
    })
    expect(preferences.appearance.animations).toBe('off')
    expect(preferences.chat).toEqual({
      ...DEFAULT_APP_PREFERENCES.chat,
      changePreviewSize: 'large'
    })
    expect(preferences.editing.snapping).toEqual({
      ...DEFAULT_APP_PREFERENCES.editing.snapping,
      geometry: false
    })
    expect(preferences.rendering).toEqual(DEFAULT_APP_PREFERENCES.rendering)
  })

  test('keeps each disabled design check rule once and drops what is not a rule name', () => {
    const { designCheck } = parseAppPreferences({
      designCheck: { preset: 'strict', disabledRules: ['contrast', 7, 'contrast', 'spacing'] }
    })
    expect(designCheck).toEqual({ preset: 'strict', disabledRules: ['contrast', 'spacing'] })
  })

  test('loads design check preferences saved with the removed canvas marks setting', () => {
    const { designCheck } = parseAppPreferences({
      designCheck: { showOnCanvas: false, preset: 'accessibility', disabledRules: ['spacing'] }
    })
    expect(designCheck).toEqual({ preset: 'accessibility', disabledRules: ['spacing'] })
  })

  test('drops the removed Ask before changes setting and leaves Always allow off', () => {
    const { chat } = parseAppPreferences({ chat: { approveActions: true } })
    expect(chat).not.toHaveProperty('approveActions')
    expect(chat.alwaysAllow).toBe(false)
  })

  test('a fresh profile starts on the Pairdraw accent', () => {
    for (const stored of [undefined, {}, { appearance: {} }]) {
      expect(parseAppPreferences(stored).appearance.accent).toEqual({
        kind: 'preset',
        preset: 'pairdraw'
      })
    }
  })

  test('keeps a preset or a custom accent and falls back to the default for anything else', () => {
    const accent = (value: unknown) =>
      parseAppPreferences({ appearance: { accent: value } }).appearance.accent
    expect(accent({ kind: 'preset', preset: 'green' })).toEqual({ kind: 'preset', preset: 'green' })
    expect(accent({ kind: 'custom', color: '#ff6600' })).toEqual({
      kind: 'custom',
      color: '#FF6600'
    })
    for (const invalid of [
      { kind: 'preset', preset: 'teal' },
      { kind: 'custom', color: 'orange' },
      { kind: 'custom', color: '#f60' },
      '#ff6600'
    ]) {
      expect(accent(invalid)).toEqual(DEFAULT_APP_PREFERENCES.appearance.accent)
    }
    const preferences = parseAppPreferences({ appearance: { animations: 'off', accent: 'teal' } })
    expect(preferences.appearance.animations).toBe('off')
  })

  test('remembers that guided AI setup was finished or skipped', () => {
    expect(parseAppPreferences({ onboarding: { aiSetup: 'done' } }).onboarding.aiSetup).toBe('done')
    expect(parseAppPreferences({ onboarding: { aiSetup: 'later' } }).onboarding.aiSetup).toBe(
      'pending'
    )
  })

  test('keeps a listed zoom speed and defaults any other value to 1', () => {
    expect(parseAppPreferences({ navigation: { zoomSpeed: 0.25 } }).navigation.zoomSpeed).toBe(0.25)
    for (const zoomSpeed of [undefined, '0.5', 0, 0.3, 5, Number.NaN]) {
      expect(parseAppPreferences({ navigation: { zoomSpeed } }).navigation.zoomSpeed).toBe(1)
    }
  })

  test('keeps nudge distances within range and defaults the rest to Figma’s 1 and 10', () => {
    expect(DEFAULT_APP_PREFERENCES.editing.nudge).toEqual({ small: 1, large: 10 })
    expect(
      parseAppPreferences({ editing: { nudge: { small: 0.5, large: 8 } } }).editing.nudge
    ).toEqual({ small: 0.5, large: 8 })
    // Values off the presets and between whole pixels are kept, as Settings can type them.
    expect(
      parseAppPreferences({ editing: { nudge: { small: 0.25, large: 1.5 } } }).editing.nudge
    ).toEqual({ small: 0.25, large: 1.5 })
    for (const small of [undefined, '2', 0, -1, 0.05, 1001, Infinity, Number.NaN]) {
      expect(parseAppPreferences({ editing: { nudge: { small } } }).editing.nudge.small).toBe(1)
    }
  })

  test('keeps half-pixel snapping beside the other snapping choices', () => {
    expect(DEFAULT_APP_PREFERENCES.editing.snapping.halfPixel).toBe(false)
    const { snapping } = parseAppPreferences({
      editing: { snapping: { halfPixel: true, pixelGrid: false } }
    }).editing
    expect(snapping).toEqual({ geometry: true, objects: true, pixelGrid: false, halfPixel: true })
    expect(
      parseAppPreferences({ editing: { snapping: { halfPixel: 'yes' } } }).editing.snapping
        .halfPixel
    ).toBe(false)
  })

  test('keeps wheel zoom choices off unless turned on', () => {
    expect(parseAppPreferences({}).navigation).toEqual({
      zoomSpeed: 1,
      wheelZoom: false,
      invertZoom: false
    })
    expect(
      parseAppPreferences({ navigation: { zoomSpeed: 2, wheelZoom: true, invertZoom: 'on' } })
        .navigation
    ).toEqual({ zoomSpeed: 2, wheelZoom: true, invertZoom: false })
  })

  test('remembers the pixel grid, Ultralight mode, and which side panels are open', () => {
    const preferences = parseAppPreferences({
      view: { pixelGrid: false },
      rendering: { ultralight: true },
      workspace: { layersOpen: true, propertiesOpen: 'no' }
    })
    expect(preferences.view).toEqual({ pixelGrid: false, layoutGrids: true })
    expect(preferences.rendering).toEqual({ canvasMode: 'retained', ultralight: true })
    // An unreadable choice falls back to the default: the canvas starts without its side panels,
    // and a build that no longer has a properties panel drops its old key.
    expect(preferences.workspace).toEqual({ layersOpen: true })
    expect(parseAppPreferences({}).workspace).toEqual({ layersOpen: false })
    expect(parseAppPreferences({}).view.pixelGrid).toBe(true)
    expect(parseAppPreferences({}).view.layoutGrids).toBe(true)
    expect(parseAppPreferences({}).rendering.ultralight).toBe(false)
  })

  test('changing one navigation or rendering choice keeps the others', () => {
    const stored = structuredClone(toRaw(appPreferences.value))
    try {
      updateNavigationPreferences({ wheelZoom: true })
      updateZoomSpeed(0.5)
      expect(appPreferences.value.navigation).toEqual({
        ...stored.navigation,
        zoomSpeed: 0.5,
        wheelZoom: true
      })
      updateRenderingPreferences({ ultralight: true })
      updateCanvasRenderingMode('tiled')
      expect(appPreferences.value.rendering).toEqual({ canvasMode: 'tiled', ultralight: true })
    } finally {
      appPreferences.value = stored
    }
  })

  test('keeps settings a newer build stored, so saving here does not erase them', () => {
    const stored = {
      chat: { followAgents: false, voiceInput: true },
      onboarding: { aiSetup: 'pending', tour: 'seen' },
      sync: { enabled: true }
    }
    expect(parseAppPreferences(stored)).toMatchObject(stored)
    const saved = structuredClone(toRaw(appPreferences.value))
    try {
      appPreferences.value = parseAppPreferences(stored)
      updateZoomSpeed(2)
      updateAISetupState('done')
      expect(appPreferences.value).toMatchObject({
        chat: { voiceInput: true },
        onboarding: { aiSetup: 'done', tour: 'seen' },
        sync: { enabled: true }
      })
    } finally {
      appPreferences.value = saved
    }
  })

  test('keeps comment view choices and drops an unknown sort order', () => {
    const { comments } = parseAppPreferences({
      comments: { showOnCanvas: false, showResolved: true, sort: 'loudest' }
    })
    expect(comments).toEqual({
      ...DEFAULT_APP_PREFERENCES.comments,
      showOnCanvas: false,
      showResolved: true
    })
  })
})

test('changing a Settings → AI choice leaves preferences cloneable', () => {
  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    maxAgentSteps.value = 50
    reasoningDisplay.value = 'expanded'
    changePreviewSize.value = 'large'
    animateAIEdits.value = !animateAIEdits.value
    canvasPrompt.value = !canvasPrompt.value
    alwaysAllow.value = true
    turnRenders.value = !turnRenders.value
    compactAutomatically.value = !compactAutomatically.value
    showTokenUsage.value = !showTokenUsage.value
    chatColumnOpen.value = !chatColumnOpen.value
    expect(() => structuredClone(toRaw(appPreferences.value))).not.toThrow()
    expect(appPreferences.value.chat.maxAgentSteps).toBe(50)
    expect(appPreferences.value.chat.columnOpen).toBe(chatColumnOpen.value)
  } finally {
    appPreferences.value = saved
  }
})

test('changing the animation preference leaves preferences cloneable', () => {
  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    updateAnimationPreference('off')
    updateRenderingPreferences({ ultralight: true })
    expect(() => structuredClone(toRaw(appPreferences.value))).not.toThrow()
    expect(appPreferences.value.appearance.animations).toBe('off')
    expect(appPreferences.value.rendering.ultralight).toBe(true)
  } finally {
    appPreferences.value = saved
  }
})

test('toggling recovery updates the preference without throwing', () => {
  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    expect(() => updateRecoveryEnabled(false)).not.toThrow()
    expect(appPreferences.value.recovery.enabled).toBe(false)
  } finally {
    appPreferences.value = saved
  }
})

test('updating accent, notifications, snapping, nudge, and toolbar leaves preferences cloneable', () => {
  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    updateAccentPreference({ kind: 'preset', preset: 'green' })
    updateAISetupState('done')
    updateNotificationPreferences({ agentFinished: true })
    updatePromptPreferences({ review: 'keep concise', design: { mode: 'replace', text: 'strict' } })
    updateNavigationPreferences({ wheelZoom: true })
    updateNudgePreferences({ small: 2 })
    updateViewPreferences({ pixelGrid: false })
    updateWorkspacePreferences({ layersOpen: true })
    updateSnappingPreferences({ halfPixel: true })
    updateDesignCheckPreferences({ preset: 'strict', disabledRules: ['contrast'] })
    updateCommentPreferences({ showResolved: true })
    updateToolbarLayout(structuredClone(DEFAULT_APP_PREFERENCES.toolbar))
    recentFilesLimit.value = 15
    updateAutomationSettings({
      appearance: { animations: 'off', accent: { kind: 'preset', preset: 'purple' } },
      recovery: { enabled: false },
      chat: { maxAgentSteps: 50 }
    })
    expect(() => structuredClone(toRaw(appPreferences.value))).not.toThrow()
  } finally {
    appPreferences.value = saved
  }
})

test('keeps unknown toolbar keys saved by a newer build', () => {
  const parsed = parseAppPreferences({
    toolbar: { groups: [['SELECT']], hidden: [], futureOption: true }
  })
  expect(parsed.toolbar).toMatchObject({ futureOption: true })

  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    appPreferences.value = parsed
    updateToolbarLayout(structuredClone(DEFAULT_APP_PREFERENCES.toolbar))
    expect(appPreferences.value.toolbar).toMatchObject({ futureOption: true })
  } finally {
    appPreferences.value = saved
  }
})

test('normalizes partial, invalid, or malformed cross-tab storage events', () => {
  const dom = new HappyWindow()
  const storage = asDouble<InstanceType<typeof dom.Storage>>(Reflect.get(dom, 'localStorage'))
  const hadStorage = Object.hasOwn(globalThis, 'Storage')
  const previousStorage = globalThis.Storage
  globalThis.Storage = asDouble<typeof Storage>(dom.Storage)

  try {
    storage.setItem(
      'pairdraw:preferences:v1',
      JSON.stringify({ appearance: { animations: 'off' } })
    )
    const preferences = createAppPreferences(asDouble<Window>(dom))
    expect(preferences.value).toEqual({
      ...DEFAULT_APP_PREFERENCES,
      appearance: { ...DEFAULT_APP_PREFERENCES.appearance, animations: 'off' }
    })

    const dispatchStorage = (newValue: string) => {
      storage.setItem('pairdraw:preferences:v1', newValue)
      dom.dispatchEvent(
        new dom.StorageEvent('storage', {
          key: 'pairdraw:preferences:v1',
          newValue,
          storageArea: storage
        })
      )
    }

    dispatchStorage('{}')
    expect(preferences.value).toEqual(DEFAULT_APP_PREFERENCES)

    dispatchStorage('null')
    expect(preferences.value).toEqual(DEFAULT_APP_PREFERENCES)

    dispatchStorage(
      JSON.stringify({
        appearance: { animations: 'invalid', accent: { kind: 'preset', preset: 'green' } }
      })
    )
    expect(preferences.value).toEqual({
      ...DEFAULT_APP_PREFERENCES,
      appearance: { animations: 'system', accent: { kind: 'preset', preset: 'green' } }
    })

    dispatchStorage('not-json')
    expect(preferences.value).toEqual(DEFAULT_APP_PREFERENCES)
  } finally {
    dom.happyDOM.abort()
    if (hadStorage) globalThis.Storage = previousStorage
    else Reflect.deleteProperty(globalThis, 'Storage')
  }
})
test('unwraps unknown nested toolbar keys mixed with an edit', () => {
  const future = reactive({ options: ['fake-option'], nested: { keep: true } })
  const saved = structuredClone(toRaw(appPreferences.value))
  try {
    updateToolbarLayout({
      ...structuredClone(DEFAULT_APP_PREFERENCES.toolbar),
      futureOption: future
    } as ToolbarLayout)
    expect(() => structuredClone(toRaw(appPreferences.value))).not.toThrow()
    const stored = appPreferences.value.toolbar as ToolbarLayout & { futureOption?: unknown }
    expect(toRaw(stored.futureOption)).toEqual({
      options: ['fake-option'],
      nested: { keep: true }
    })
  } finally {
    appPreferences.value = saved
  }
})

describe('autosave preference', () => {
  test('saves a local file by default and keeps the menu opt-out', () => {
    expect(parseAppPreferences({}).files.autosave).toBe(true)
    expect(parseAppPreferences({ files: { autosave: false } }).files.autosave).toBe(false)
    expect(parseAppPreferences({ files: { autosave: 'no' } }).files.autosave).toBe(true)
  })
})
