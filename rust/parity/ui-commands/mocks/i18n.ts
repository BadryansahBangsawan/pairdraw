import { ui } from './runtime.ts'

const menu = {
  value: new Proxy({} as Record<string, string>, {
    has: () => true,
    get: (_target, key) => `@${String(key)}`
  })
}

export function useI18n() {
  return {
    menu,
    locale: { value: ui.locale },
    availableLocales: ui.availableLocales,
    localeLabels: ui.localeLabels,
    setLocale: (locale: string) => {
      ui.locale = locale
    }
  }
}
