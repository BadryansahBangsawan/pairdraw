import { afterAll, expect, test } from 'bun:test'

import { commonMessages, filesMessages, setLocale } from '@pairdraw/vue/i18n'

import { notificationMessages } from '@/app/i18n/notifications'

const stops = [
  commonMessages.listen(() => undefined),
  filesMessages.listen(() => undefined),
  notificationMessages.listen(() => undefined)
]
afterAll(() => {
  for (const stop of stops) stop()
})

/** Waits for the locale's catalogs: the stores load translations after the locale changes. */
async function until<T>(read: () => T, ready: (value: T) => boolean): Promise<T> {
  for (let attempt = 0; attempt < 500; attempt++) {
    const value = read()
    if (ready(value)) return value
    await Bun.sleep(1)
  }
  throw new Error('translations did not load')
}

async function use(locale: 'en' | 'pl' | 'ru', cancel: string) {
  setLocale(locale)
  await until(
    () => commonMessages.get().cancel,
    (value) => value === cancel
  )
  return {
    files: filesMessages.get(),
    notifications: notificationMessages.get()
  }
}

test('Russian picks few for 2–4, many for 5–20, and one for 21', async () => {
  const { files, notifications } = await use('ru', 'Отмена')
  expect(files.designSystemComponents(1)).toBe('1 компонент')
  expect(files.designSystemComponents(2)).toBe('2 компонента')
  expect(files.designSystemComponents(4)).toBe('4 компонента')
  expect(files.designSystemComponents(5)).toBe('5 компонентов')
  expect(files.designSystemComponents(20)).toBe('20 компонентов')
  expect(files.designSystemComponents(21)).toBe('21 компонент')
  expect(files.designSystemComponents(22)).toBe('22 компонента')
  expect(notifications.penDroppedEffects(2)).toContain('2 эффекта')
  expect(notifications.penDroppedEffects(5)).toContain('5 эффектов')
  expect(notifications.penDroppedEffects(21)).toContain('Эффект шума')
})

test('Polish picks few for 2–4, many for 5–20, and one for 21', async () => {
  const { files, notifications } = await use('pl', 'Anuluj')
  expect(files.designSystemComponents(1)).toBe('1 komponent')
  expect(files.designSystemComponents(2)).toBe('2 komponenty')
  expect(files.designSystemComponents(4)).toBe('4 komponenty')
  expect(files.designSystemComponents(5)).toBe('5 komponentów')
  expect(files.designSystemComponents(22)).toBe('22 komponenty')
  expect(files.designSystemComponents(21)).toBe('21 komponentów')
  expect(notifications.penDroppedEffects(2)).toContain('2 efekty')
  expect(notifications.penDroppedEffects(5)).toContain('5 efektów')
  expect(notifications.penDroppedEffects(21)).toContain('21 efektów')
})

test('English keeps its one and many forms', async () => {
  const { files, notifications } = await use('en', 'Cancel')
  expect(files.designSystemComponents(1)).toBe('1 component')
  expect(files.designSystemComponents(2)).toBe('2 components')
  expect(files.designSystemComponents(21)).toBe('21 components')
  expect(notifications.penDroppedEffects(2)).toContain('2 noise and texture effects')
  expect(notifications.penDroppedEffects(1)).toContain('A noise or texture effect')
})
