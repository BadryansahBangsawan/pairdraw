import { describe, expect, test } from 'bun:test'

import { Window as HappyWindow } from 'happy-dom'

import { DEFAULT_THEME, resolveAppTheme, THEME_STORAGE_KEY } from '@/app/settings/theme'
import { createAppThemeStorage } from '@/app/shell/theme'

import { asDouble } from '#tests/helpers/doubles'

describe('stored theme', () => {
  test('keep a chosen dark or light theme, whatever the system prefers', () => {
    expect(resolveAppTheme('dark', false)).toBe('dark')
    expect(resolveAppTheme('light', true)).toBe('light')
  })

  test('follow the system when set to auto', () => {
    expect(resolveAppTheme('auto', true)).toBe('dark')
    expect(resolveAppTheme('auto', false)).toBe('light')
  })

  test('is dark when nothing usable was chosen, whatever the system prefers', () => {
    for (const setting of [null, undefined, 'sepia', 1]) {
      expect(resolveAppTheme(setting, true)).toBe('dark')
      expect(resolveAppTheme(setting, false)).toBe('dark')
    }
  })

  test('normalizes invalid stored theme values on initial load and cross-tab storage events', () => {
    const dom = new HappyWindow()
    const storage = asDouble<InstanceType<typeof dom.Storage>>(Reflect.get(dom, 'localStorage'))
    const hadStorage = Object.hasOwn(globalThis, 'Storage')
    const previousStorage = globalThis.Storage
    globalThis.Storage = asDouble<typeof Storage>(dom.Storage)

    try {
      storage.setItem(THEME_STORAGE_KEY, 'sepia')
      const storedTheme = createAppThemeStorage(asDouble<Window>(dom))
      expect(storedTheme.value).toBe(DEFAULT_THEME)

      storage.setItem(THEME_STORAGE_KEY, 'light')
      dom.dispatchEvent(
        new dom.StorageEvent('storage', {
          key: THEME_STORAGE_KEY,
          newValue: 'light',
          storageArea: storage
        })
      )
      expect(storedTheme.value).toBe('light')

      storage.setItem(THEME_STORAGE_KEY, 'sepia')
      dom.dispatchEvent(
        new dom.StorageEvent('storage', {
          key: THEME_STORAGE_KEY,
          newValue: 'sepia',
          storageArea: storage
        })
      )
      expect(storedTheme.value).toBe(DEFAULT_THEME)
    } finally {
      dom.happyDOM.abort()
      if (hadStorage) globalThis.Storage = previousStorage
      else Reflect.deleteProperty(globalThis, 'Storage')
    }
  })
})
