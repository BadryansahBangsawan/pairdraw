/**
 * Resolves the UI's design tokens and string catalog from the TypeScript sources at the frozen
 * reference: the Tailwind v4 design system the app builds with (`src/app.css`, `src/theme/tokens.css`,
 * `tw-animate-css`), the light-theme CSS overrides, the body typography, the markdown token
 * aliases, the focus palette derivation, the motion constants, the z-order ladder, and the i18n
 * message defaults and locale catalogs (`packages/vue/src/i18n`, `src/app/i18n/notifications`).
 *
 * Used by `generate.ts` (writes the Rust crate's data) and by `compare.ts` / the driver
 * (`script.ts`) to prove the Rust crate holds the same values.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { __unstable__loadDesignSystem } from 'tailwindcss'

import { messageDefaults } from '../../../packages/vue/src/i18n/messages.ts'
import { notificationMessageDefaults } from '../../../src/app/i18n/notifications/index.ts'
import {
  AVAILABLE_LOCALES,
  LOCALE_DIR_NAMES,
  LOCALE_LABELS,
  TRANSLATED_LOCALES
} from '../../../packages/vue/src/i18n/locale.ts'
import {
  motionStyles,
  drillInTransition,
  feedbackTransition,
  swapTransition
} from '../../../src/theme/motion/styles.ts'
import { motionTransitions } from '../../../src/theme/motion/transitions.ts'

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..')

function read(path: string): string {
  return readFileSync(resolve(ROOT, path), 'utf8')
}

// ---------------------------------------------------------------------------------------------
// A small CSS block reader for the plain declaration blocks the tokens live in.

function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '')
}

type Block = { prelude: string; body: string }

function topLevelBlocks(css: string): Block[] {
  const blocks: Block[] = []
  let index = 0
  while (index < css.length) {
    while (index < css.length && /\s/.test(css[index]!)) index++
    if (index >= css.length) break
    const start = index
    while (index < css.length && css[index] !== '{' && css[index] !== ';') index++
    if (index >= css.length) break
    if (css[index] === ';') {
      index++
      continue
    }
    const open = index
    const prelude = css.slice(start, open).trim()
    let depth = 0
    let close = open
    for (; close < css.length; close++) {
      if (css[close] === '{') depth++
      else if (css[close] === '}') {
        depth--
        if (depth === 0) break
      }
    }
    blocks.push({ prelude, body: css.slice(open + 1, close) })
    index = close + 1
  }
  return blocks
}

function trimValue(value: string): string {
  return value.replace(/\s+/g, ' ').trim()
}

/** Declarations at the top level of a block body, nested rules skipped. */
function declarations(body: string): [string, string][] {
  const parts: string[] = []
  let depth = 0
  let start = 0
  for (let i = 0; i < body.length; i++) {
    const ch = body[i]
    if (ch === '{' || ch === '(') depth++
    else if (ch === '}' || ch === ')') depth--
    else if (ch === ';' && depth === 0) {
      parts.push(body.slice(start, i))
      start = i + 1
    }
  }
  parts.push(body.slice(start))
  const out: [string, string][] = []
  for (const part of parts) {
    const colon = part.indexOf(':')
    if (colon === -1) continue
    const name = part.slice(0, colon).trim()
    if (!name || name.startsWith('@')) continue
    out.push([name, trimValue(part.slice(colon + 1))])
  }
  return out
}

function blockWith(css: string, prelude: string): Block {
  const block = topLevelBlocks(css).find((candidate) => candidate.prelude === prelude)
  if (!block) throw new Error(`no CSS block ${JSON.stringify(prelude)}`)
  return block
}

// ---------------------------------------------------------------------------------------------
// Tailwind v4 design system

function packageFile(id: string): string {
  const match = id.match(/^((?:@[^/]+\/)?[^/]+)(?:\/(.*))?$/)
  if (!match) throw new Error(`bad package id ${id}`)
  const pkg = match[1]!
  const rest = match[2] ?? ''
  const pkgDir = resolve(ROOT, 'node_modules', pkg)
  const manifest = JSON.parse(readFileSync(resolve(pkgDir, 'package.json'), 'utf8')) as {
    exports?: Record<string, unknown>
    style?: string
    main?: string
  }
  const entry =
    rest === ''
      ? (manifest.exports?.['.'] ?? manifest.style ?? manifest.main)
      : manifest.exports?.[`./${rest}`]
  let file: string | undefined
  if (typeof entry === 'string') file = entry
  else if (entry && typeof entry === 'object') {
    const record = entry as Record<string, unknown>
    const chosen = record.style ?? record.import ?? record.default ?? Object.values(record)[0]
    if (typeof chosen === 'string') file = chosen
  }
  return resolve(pkgDir, file ?? rest ?? 'index.css')
}

async function loadStylesheet(id: string, base: string) {
  const path =
    id.startsWith('.') || id.startsWith('/') ? resolve(base, id) : packageFile(id)
  return { path, base: dirname(path), content: readFileSync(path, 'utf8') }
}

async function designSystem() {
  // The app's CSS entry, minus the markdown renderer's own stylesheet (its tokens are read below).
  const css = `@import 'tailwindcss';\n@import 'tw-animate-css';\n@import './src/theme/tokens.css';\n`
  return __unstable__loadDesignSystem(css, {
    base: ROOT,
    from: resolve(ROOT, 'src/app.css'),
    loadStylesheet
  })
}

// ---------------------------------------------------------------------------------------------
// Tokens

export const EASINGS: Record<string, string> = {
  'ease-in': 'cubic-bezier(0.4, 0, 1, 1)',
  'ease-out': 'cubic-bezier(0, 0, 0.2, 1)',
  'ease-in-out': 'cubic-bezier(0.4, 0, 0.2, 1)'
}

function scanZOrder(): number[] {
  const values = new Set<number>()
  const scan = (text: string) => {
    for (const match of text.matchAll(/(?:^|[\s'"`])z-\[(\d+)\]/g)) values.add(Number(match[1]))
    for (const match of text.matchAll(/(?:^|[\s'"`])z-(\d+)(?![\d[])/g)) values.add(Number(match[1]))
  }
  const walk = (dir: string) => {
    for (const entry of readdirSync(resolve(ROOT, dir))) {
      const path = `${dir}/${entry}`
      const stat = statSync(resolve(ROOT, path))
      if (stat.isDirectory()) walk(path)
      else if (path.endsWith('.ts')) scan(readFileSync(resolve(ROOT, path), 'utf8'))
    }
  }
  walk('src/theme')
  scan(read('src/components/shell/AppToaster.vue'))
  scan(read('src/components/cloud-portal/layout/PortalToaster.vue'))
  return [...values].sort((a, b) => a - b)
}

function durationFrom(classes: string, pattern: RegExp, label: string): number {
  const match = classes.match(pattern)
  if (!match) throw new Error(`no duration for ${label}`)
  return Number(match[1])
}

export interface MotionDocument {
  transitions: {
    immediate: { duration: number }
    quick: { duration: number }
    layout: { type: string; damping: number; stiffness: number }
  }
  durations: Record<string, number | string>
}

function resolveMotion(): MotionDocument {
  const { quick, immediate, layout } = motionTransitions
  const overlay = motionStyles.overlay
  const floating = motionStyles.floating
  return {
    transitions: {
      immediate: { duration: immediate.duration },
      quick: { duration: quick.duration },
      layout: { type: layout.type, damping: layout.damping, stiffness: layout.stiffness }
    },
    durations: {
      overlayOpenMs: durationFrom(overlay, /data-\[state=open\]:duration-(\d+)/, 'overlay open'),
      overlayCloseMs: durationFrom(overlay, /data-\[state=closed\]:duration-(\d+)/, 'overlay close'),
      overlayOpenEase: 'ease-out',
      overlayCloseEase: 'ease-in',
      floatingMs: durationFrom(floating, /duration-(\d+)/, 'floating'),
      floatingEase: 'ease-out',
      popupMs: 150,
      drillInEnterMs: drillInTransition.duration.enter,
      drillInLeaveMs: drillInTransition.duration.leave,
      swapEnterMs: durationFrom(swapTransition.enterActiveClass, /duration-(\d+)/, 'swap enter'),
      swapLeaveMs: durationFrom(swapTransition.leaveActiveClass, /duration-(\d+)/, 'swap leave'),
      feedbackMs: durationFrom(feedbackTransition.enterActiveClass, /duration-(\d+)/, 'feedback')
    }
  }
}

export type TokenDocument = {
  dark: Record<string, string>
  light: Record<string, string>
  base: Record<string, string>
  fontFace: Record<string, string>
  markdown: Record<string, string>
  motion: MotionDocument
  zOrder: Record<string, number>
  easings: Record<string, string>
}

/** The z-order ladder of the Vue theme and shell, by layer. */
export const Z_ORDER: Record<string, number> = {
  base: 0,
  overlay: 10,
  panelOverlay: 20,
  floating: 30,
  dialogOverlay: 40,
  dialog: 50,
  popover: 100,
  select: 110,
  toast: 9999
}

export async function resolveTokens(): Promise<TokenDocument> {
  const ds = await designSystem()
  const dark: Record<string, string> = {}
  for (const [key, entry] of ds.theme.entries()) {
    dark[key] = trimValue(entry.value)
  }
  const tokensCss = stripComments(read('src/theme/tokens.css'))
  for (const [name, value] of declarations(blockWith(tokensCss, ':root').body)) {
    dark[name] = value
  }
  const light: Record<string, string> = { ...dark }
  for (const [name, value] of declarations(blockWith(tokensCss, "html[data-theme='light']").body)) {
    light[name] = value
  }
  const appCss = stripComments(read('src/app.css'))
  const body = declarations(blockWith(appCss, 'body').body)
  const base: Record<string, string> = {}
  for (const name of ['font-family', 'font-size', 'letter-spacing', 'color', 'background']) {
    const found = body.find(([key]) => key === name)
    if (!found) throw new Error(`body has no ${name}`)
    base[name] = found[1]
  }
  const fontFace: Record<string, string> = {}
  for (const [name, value] of declarations(blockWith(appCss, '@font-face').body)) {
    fontFace[name] = value
  }
  const markdownCss = stripComments(read('src/theme/markdown/markdown.css'))
  const markdown: Record<string, string> = {}
  for (const [name, value] of declarations(blockWith(markdownCss, '.stream-markdown').body)) {
    markdown[name] = value
  }
  const shiki = declarations(
    topLevelBlocks(markdownCss).find((block) => block.prelude === '.markdown-content')!.body
  )
  for (const [name, value] of shiki) {
    if (name.startsWith('--')) markdown[name] = value
  }
  const zOrderValues = scanZOrder()
  const ladder = [...new Set(Object.values(Z_ORDER))].sort((a, b) => a - b)
  if (JSON.stringify(ladder) !== JSON.stringify(zOrderValues)) {
    throw new Error(`z-order ladder ${ladder} differs from the app's classes ${zOrderValues}`)
  }
  return {
    dark,
    light,
    base,
    fontFace,
    markdown,
    motion: resolveMotion(),
    zOrder: Z_ORDER,
    easings: EASINGS
  }
}

// ---------------------------------------------------------------------------------------------
// Strings

export type EncodedMessage =
  | { kind: 'text'; text: string }
  | { kind: 'params'; template: string }
  | { kind: 'count'; forms: Record<string, string> }
export type EncodedTranslation =
  | { kind: 'text'; text: string }
  | { kind: 'plural'; forms: Record<string, string> }

function stringRecord(value: unknown): Record<string, string> | null {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  const out: Record<string, string> = {}
  for (const [key, entry] of Object.entries(value)) {
    if (typeof entry !== 'string') return null
    out[key] = entry
  }
  return out
}

function encodeDefault(value: unknown): EncodedMessage {
  if (typeof value === 'string') return { kind: 'text', text: value }
  if (value && typeof value === 'object' && 'input' in value) {
    if (typeof value.input === 'string') return { kind: 'params', template: value.input }
    const forms = stringRecord(value.input)
    if (forms) return { kind: 'count', forms }
  }
  throw new Error(`unknown message default ${JSON.stringify(value)}`)
}

function encodeTranslation(value: unknown): EncodedTranslation {
  if (typeof value === 'string') return { kind: 'text', text: value }
  const forms = stringRecord(value)
  if (forms) return { kind: 'plural', forms }
  throw new Error(`unknown translation ${JSON.stringify(value)}`)
}

/** Namespace file under `locales/<dir>/` (`tools/checks/i18n/src/check-locales.ts`). */
const LOCALE_FILE_NAMES: Record<string, string> = {
  chatContext: 'chat-context',
  chatUsage: 'chat-usage',
  cloud: 'cloud/editor',
  cloudPortal: 'cloud/portal',
  designCheck: 'design-check',
  designMemory: 'design-memory',
  variables: 'variables/panel',
  variableTypes: 'variables/types'
}

export type StringsDocument = {
  defaults: Record<string, Record<string, EncodedMessage>>
  notifications: Record<string, EncodedMessage>
  locales: Record<string, Record<string, Record<string, EncodedTranslation>>>
  localeInfo: {
    availableLocales: string[]
    translatedLocales: string[]
    localeDirNames: Record<string, string>
    localeLabels: Record<string, string>
    localeStorageKey: string
  }
}

export function resolveStrings(): StringsDocument {
  const defaults: Record<string, Record<string, EncodedMessage>> = {}
  for (const [namespace, messages] of Object.entries(messageDefaults)) {
    const encoded: Record<string, EncodedMessage> = {}
    for (const [key, value] of Object.entries(messages)) encoded[key] = encodeDefault(value)
    defaults[namespace] = encoded
  }
  const notifications: Record<string, EncodedMessage> = {}
  for (const [key, value] of Object.entries(notificationMessageDefaults)) {
    notifications[key] = encodeDefault(value)
  }
  const locales: StringsDocument['locales'] = {}
  for (const code of TRANSLATED_LOCALES) {
    const dir = LOCALE_DIR_NAMES[code]
    const catalog: Record<string, Record<string, EncodedTranslation>> = {}
    for (const namespace of Object.keys(messageDefaults)) {
      const file = LOCALE_FILE_NAMES[namespace] ?? namespace
      const json = JSON.parse(
        read(`packages/vue/src/i18n/locales/${dir}/${file}.json`)
      ) as Record<string, unknown>
      const encoded: Record<string, EncodedTranslation> = {}
      for (const [key, value] of Object.entries(json)) encoded[key] = encodeTranslation(value)
      catalog[namespace] = encoded
    }
    const notificationJson = JSON.parse(
      read(`src/app/i18n/notifications/locales/${dir}.json`)
    ) as Record<string, unknown>
    const encodedNotifications: Record<string, EncodedTranslation> = {}
    for (const [key, value] of Object.entries(notificationJson)) {
      encodedNotifications[key] = encodeTranslation(value)
    }
    catalog.notifications = encodedNotifications
    locales[code] = catalog
  }
  const localeSource = read('packages/vue/src/i18n/locale.ts')
  const localeStorageKey = /LOCALE_STORAGE_KEY = '([^']+)'/.exec(localeSource)?.[1]
  if (!localeStorageKey) throw new Error('locale storage key not found')
  return {
    defaults,
    notifications,
    locales,
    localeInfo: {
      availableLocales: [...AVAILABLE_LOCALES],
      translatedLocales: [...TRANSLATED_LOCALES],
      localeDirNames: { ...LOCALE_DIR_NAMES },
      localeLabels: { ...LOCALE_LABELS },
      localeStorageKey
    }
  }
}
