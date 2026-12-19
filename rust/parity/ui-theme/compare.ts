/**
 * Proves the `ui-theme` crate holds the exact values the TypeScript sources resolve to:
 * compiles nothing, loads the built `ui-theme-rs` driver module and compares its
 * `tokensDocument` and `stringsDocument` with `sources.ts` (the Tailwind v4 design system, the
 * light-theme overrides, the body typography, the font face, the markdown aliases, the motion
 * constants, the z-order ladder, the easing curves, the message defaults and every locale
 * catalog). Prints the count of differences and exits non-zero when any exists.
 *
 * Run from the worktree root after `cargo build` of `rust/ui-theme-rs`:
 *   env -u CI bun rust/parity/ui-theme/compare.ts
 */
import { createRequire } from 'node:module'

import { resolveStrings, resolveTokens } from './sources.ts'

interface DriverModule {
  runUiThemeScript(script: string): string
}

const require = createRequire(import.meta.url)
const driver = require('../../ui-theme-rs/index.cjs') as DriverModule

function describe(value: unknown): string {
  const text = JSON.stringify(value)
  return text.length > 120 ? `${text.slice(0, 117)}...` : text
}

function compare(ts: unknown, rust: unknown, path: string, differences: string[]): number {
  let checked = 0
  if (Array.isArray(ts) || Array.isArray(rust)) {
    if (!Array.isArray(ts) || !Array.isArray(rust)) {
      differences.push(`${path}: TS is ${describe(ts)}, Rust is ${describe(rust)}`)
      return 1
    }
    if (ts.length !== rust.length) {
      differences.push(`${path}: TS has ${ts.length} items, Rust has ${rust.length}`)
    }
    const shared = Math.min(ts.length, rust.length)
    for (let index = 0; index < shared; index++) {
      checked += compare(ts[index], rust[index], `${path}[${index}]`, differences)
    }
    return checked
  }
  if (ts && typeof ts === 'object' && rust && typeof rust === 'object') {
    const tsRecord = ts as Record<string, unknown>
    const rustRecord = rust as Record<string, unknown>
    const keys = new Set([...Object.keys(tsRecord), ...Object.keys(rustRecord)])
    for (const key of keys) {
      if (!(key in tsRecord)) {
        differences.push(`${path}.${key}: missing in TS, Rust has ${describe(rustRecord[key])}`)
        continue
      }
      if (!(key in rustRecord)) {
        differences.push(`${path}.${key}: missing in Rust, TS has ${describe(tsRecord[key])}`)
        continue
      }
      checked += compare(tsRecord[key], rustRecord[key], `${path}.${key}`, differences)
    }
    return checked
  }
  checked += 1
  if (ts !== rust) {
    differences.push(
      `${path}: TS ${describe(ts)} != Rust ${describe(rust)}`
    )
  }
  return checked
}

const tokens = await resolveTokens()
const strings = resolveStrings()
const output = driver.runUiThemeScript(
  JSON.stringify([{ op: 'tokensDocument' }, { op: 'stringsDocument' }])
)
const decoded: unknown = JSON.parse(output)
if (!Array.isArray(decoded) || decoded.length !== 2) {
  console.error(`ui-theme driver returned ${describe(decoded)}`)
  process.exit(1)
}
const [rustTokens, rustStrings] = decoded

const differences: string[] = []
const tokenValues = compare(tokens, rustTokens, 'tokens', differences)
const stringValues = compare(strings, rustStrings, 'strings', differences)

const darkCount = Object.keys(tokens.dark).length
const lightCount = Object.keys(tokens.light).length
const defaultKeys = Object.values(strings.defaults).reduce(
  (sum, namespace) => sum + Object.keys(namespace).length,
  0
)
const localeKeys = Object.values(strings.locales).reduce(
  (outer, catalog) =>
    outer +
    Object.values(catalog).reduce((inner, namespace) => inner + Object.keys(namespace).length, 0),
  0
)
console.log(
  `tokens: ${darkCount} dark, ${lightCount} light, ${Object.keys(strings.defaults).length} namespaces / ${defaultKeys} default messages, ${Object.keys(strings.notifications).length} notifications, ${Object.keys(strings.locales).length} locales / ${localeKeys} translations`
)
console.log(`compared ${tokenValues + stringValues} values, ${differences.length} differences`)
for (const difference of differences.slice(0, 20)) console.log(`  ${difference}`)
process.exit(differences.length === 0 ? 0 : 1)
