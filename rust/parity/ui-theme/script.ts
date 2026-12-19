/**
 * Parity driver for the UI theme's TS functions: the accent palette derivation
 * (`src/app/shell/accent/palette.ts`), the stored theme setting (`src/app/settings/theme.ts`)
 * and the browser locale match (`packages/vue/src/i18n/locale.ts`). Takes a JSON array of ops and
 * returns a JSON array of results; invalid input returns `{"error":"<kind>"}`.
 */
import {
  accentBaseColor,
  deriveAccentPalette,
  resolveAccentPalette
} from '../../../src/app/shell/accent/palette.ts'
import type { AccentTheme } from '../../../src/app/shell/accent/palette.ts'
import type { AccentPreference } from '../../../src/app/shell/accent/schema.ts'
import { resolveAppTheme } from '../../../src/app/settings/theme.ts'
import { resolveBrowserLocale } from '../../../packages/vue/src/i18n/locale.ts'

const PRESETS = [
  'pairdraw',
  'blue',
  'purple',
  'pink',
  'red',
  'orange',
  'yellow',
  'green',
  'graphite'
]

type ColorValue = { r: number; g: number; b: number; a: number }

function isColor(value: unknown): value is ColorValue {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const record = value as Record<string, unknown>
  return ['r', 'g', 'b', 'a'].every((key) => typeof record[key] === 'number')
}

function isTheme(value: unknown): value is AccentTheme {
  return value === 'dark' || value === 'light'
}

function isPreference(value: unknown): value is AccentPreference {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const record = value as Record<string, unknown>
  if (record.kind === 'preset') return PRESETS.includes(record.preset as string)
  if (record.kind === 'custom') return typeof record.color === 'string'
  return false
}

function invalid(): never {
  throw new Error('invalid input')
}

function runOp(op: Record<string, unknown>): unknown {
  switch (op.op) {
    case 'accentBaseColor': {
      if (!isPreference(op.preference)) invalid()
      return accentBaseColor(op.preference)
    }
    case 'deriveAccentPalette': {
      if (!isColor(op.base) || !isTheme(op.theme)) invalid()
      const selection = op.selection === undefined ? undefined : op.selection
      if (selection !== undefined && !isColor(selection)) invalid()
      return deriveAccentPalette(op.base, op.theme, selection)
    }
    case 'resolveAccentPalette': {
      if (!isPreference(op.preference) || !isTheme(op.theme)) invalid()
      return resolveAccentPalette(op.preference, op.theme)
    }
    case 'resolveAppTheme': {
      if (typeof op.prefersDark !== 'boolean') invalid()
      return resolveAppTheme(op.setting, op.prefersDark)
    }
    case 'resolveBrowserLocale': {
      if (!Array.isArray(op.languages) || !op.languages.every((l) => typeof l === 'string')) {
        invalid()
      }
      return resolveBrowserLocale(op.languages)
    }
    default:
      throw new Error('unknown op')
  }
}

export function runUiThemeScript(script: string): string {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (!Array.isArray(parsed)) return JSON.stringify({ error: 'invalid script' })
  const results: unknown[] = []
  for (const item of parsed) {
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      return JSON.stringify({ error: 'invalid script' })
    }
    const op = item as Record<string, unknown>
    try {
      results.push(runOp(op))
    } catch (error) {
      const message =
        error && typeof error === 'object' && 'message' in error && typeof error.message === 'string'
          ? error.message
          : ''
      if (message === 'unknown op') return JSON.stringify({ error: 'unknown op' })
      return JSON.stringify({ error: 'invalid input' })
    }
  }
  return JSON.stringify(results)
}
