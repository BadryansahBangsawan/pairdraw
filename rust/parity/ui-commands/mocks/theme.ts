import { ui } from './runtime.ts'

export function useAppTheme() {
  return {
    theme: {
      get value() {
        return ui.theme
      }
    },
    setTheme: (theme: 'light' | 'dark' | 'auto') => {
      ui.theme = theme
    }
  }
}
