import valueParser from 'postcss-value-parser'

import { DEFAULT_FONT_FAMILY } from '../constants'
import { percentLength, pixelLength } from '../text/lengths'
import type { TextLength } from '../types'
import { parseCSSNumber } from './values'

/** A CSS escape: hex digits and one optional whitespace, an escaped line break, or any one character. */
const CSS_ESCAPE = /\\(?:([0-9a-fA-F]{1,6})(?:\r\n|[ \t\n\r\f])?|(?:\r\n|[\n\r\f])|([\s\S]))?/gu

/** The largest Unicode code point. */
const MAX_CODE_POINT = 0x10ffff

/** Text with its CSS escapes decoded; an escaped line break continues the line. */
function decodeCSSEscapes(text: string): string {
  return text.replace(CSS_ESCAPE, (_escape, hex: string | undefined, char: string | undefined) => {
    if (hex === undefined) return char ?? ''
    const codePoint = Number.parseInt(hex, 16)
    const surrogate = codePoint >= 0xd800 && codePoint <= 0xdfff
    return codePoint === 0 || surrogate || codePoint > MAX_CODE_POINT
      ? '\uFFFD'
      : String.fromCodePoint(codePoint)
  })
}

/** The index of the first unescaped `stop` character from `from`, or the text's length. */
function unescapedIndexOf(text: string, stop: string, from: number): number {
  let index = from
  while (index < text.length && text[index] !== stop) index += text[index] === '\\' ? 2 : 1
  return index
}

/**
 * The first family of a CSS `font-family` list, without its quotes and escapes. A family is a quoted
 * string or unquoted words, which join with single spaces; a quote opens a string only at the start
 * of the family, so a name list such as draw.io's keeps `O'Reilly`. Null for an empty list.
 */
export function parseCSSFontFamily(value: string | undefined): string | null {
  const text = value?.trimStart()
  if (!text) return null
  const quote = text[0]
  if (quote === '"' || quote === "'") {
    return decodeCSSEscapes(text.slice(1, unescapedIndexOf(text, quote, 1))) || null
  }
  const words = decodeCSSEscapes(text.slice(0, unescapedIndexOf(text, ',', 0)))
  return words.trim().replace(/\s+/gu, ' ') || null
}

/** A CSS identifier: what an unquoted font family's words must each be. */
const CSS_IDENTIFIER = /^(?:--|-?[A-Za-z_\u0080-\u{10FFFF}])[\w\-\u0080-\u{10FFFF}]*$/u

/** Words a family must be quoted to mean as a name: CSS-wide keywords and generic families. */
const FONT_FAMILY_KEYWORDS = new Set([
  'inherit',
  'initial',
  'unset',
  'revert',
  'revert-layer',
  'default',
  'serif',
  'sans-serif',
  'cursive',
  'fantasy',
  'monospace',
  'system-ui',
  'emoji',
  'math',
  'fangsong',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  'ui-rounded'
])

/**
 * A font family as a CSS `font-family` value. Words that are all identifiers stay unquoted, as
 * `Open Sans`; any other name is a CSS string, as `'Source Sans 3'`, since a browser drops a
 * declaration whose unquoted family has a word such as `3` that is no identifier. Single quotes
 * keep the string readable in a `style` attribute and a Tailwind class.
 */
export function formatCSSFontFamily(family: string): string {
  const words = family.split(' ')
  const plain = words.every(
    (word) => CSS_IDENTIFIER.test(word) && !FONT_FAMILY_KEYWORDS.has(word.toLowerCase())
  )
  if (plain) return family
  const escaped = family.replaceAll(/[\p{Cc}'\\]/gu, (char) => {
    if (char === '\0') return '\uFFFD'
    if (char === "'" || char === '\\') return `\\${char}`
    return `\\${char.charCodeAt(0).toString(16)} `
  })
  return `'${escaped}'`
}

/**
 * Every family of a CSS `font-family` list, in order, without quotes and escapes. A quoted family
 * is one name; an unquoted one joins its words with single spaces.
 */
export function parseCSSFontFamilies(value: string | undefined): string[] {
  const text = value?.trim()
  if (!text) return []
  const families: string[] = []
  let current: valueParser.Node[] = []
  for (const node of valueParser(text).nodes) {
    if (node.type === 'div' && node.value === ',') {
      families.push(valueParser.stringify(current))
      current = []
    } else {
      current.push(node)
    }
  }
  families.push(valueParser.stringify(current))
  return families.flatMap((family) => {
    const parsed = parseCSSFontFamily(family)
    return parsed ? [parsed] : []
  })
}

/** CSS generic `font-family` keywords: names no font provider serves, drawn by a concrete face instead. */
export const GENERIC_FONT_FAMILIES: ReadonlySet<string> = new Set([
  'serif',
  'sans-serif',
  'monospace',
  'cursive',
  'fantasy',
  'system-ui',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  'ui-rounded',
  '-apple-system',
  'blinkmacsystemfont',
  'math',
  'emoji',
  'fangsong'
])

/** Whether `family` is a CSS generic keyword rather than a face a provider or the host can load. */
export function isGenericFontFamily(family: string): boolean {
  return GENERIC_FONT_FAMILIES.has(family.trim().toLowerCase())
}

/** The class a CSS generic keyword stands for, when a concrete face of it can draw the text. */
export type GenericFontClass = 'sans-serif' | 'serif' | 'monospace'

/** CSS generic keywords, by the concrete face class they stand for. */
export const GENERIC_FONT_FAMILY_CLASS: Readonly<Record<string, GenericFontClass>> = {
  'sans-serif': 'sans-serif',
  'ui-sans-serif': 'sans-serif',
  'system-ui': 'sans-serif',
  '-apple-system': 'sans-serif',
  blinkmacsystemfont: 'sans-serif',
  serif: 'serif',
  'ui-serif': 'serif',
  monospace: 'monospace',
  'ui-monospace': 'monospace'
}

/** Known system faces of each generic class, best first. The app bundles Inter for sans-serif. */
export const GENERIC_FONT_FAMILIES_BY_CLASS = {
  'sans-serif': [DEFAULT_FONT_FAMILY],
  serif: ['Georgia', 'Times New Roman', 'Times', 'DejaVu Serif', 'Liberation Serif', 'Noto Serif'],
  monospace: [
    'Menlo',
    'SF Mono',
    'Consolas',
    'Courier New',
    'DejaVu Sans Mono',
    'Liberation Mono',
    'Noto Sans Mono',
    'Ubuntu Mono'
  ]
} as const satisfies Record<GenericFontClass, readonly string[]>

/** The concrete face class `family` stands for, or null when its name is no CSS generic keyword. */
export function genericFontFamilyClass(family: string): GenericFontClass | null {
  return GENERIC_FONT_FAMILY_CLASS[family.trim().toLowerCase()] ?? null
}

/** A CSS dimension's number and lowercase unit, or null. */
function dimension(value: string): { number: number; unit: string } | null {
  const parsed = valueParser.unit(value)
  if (!parsed) return null
  const number = Number(parsed.number)
  return Number.isFinite(number) ? { number, unit: parsed.unit.toLowerCase() } : null
}

/**
 * A CSS `line-height` as a text length: a unitless multiple, `em`, or a percent follows the font size,
 * as a percent does in Figma; pixels stay pixels; `normal` is automatic, a null. Undefined for a
 * value it cannot read.
 */
export function parseCSSLineHeight(value: string | undefined): TextLength | null | undefined {
  const trimmed = value?.trim()
  if (!trimmed) return undefined
  if (trimmed === 'normal') return null
  const parsed = dimension(trimmed)
  if (parsed?.unit === '' || parsed?.unit === 'em') return percentLength(parsed.number * 100)
  if (parsed?.unit === '%') return percentLength(parsed.number)
  const pixels = parseCSSNumber(trimmed)
  return pixels === null ? undefined : pixelLength(pixels)
}

/**
 * A CSS `letter-spacing` as a text length: `em` is a percent of the font size, pixels stay pixels,
 * and `normal` is none. Undefined for a value it cannot read.
 */
export function parseCSSLetterSpacing(value: string | undefined): TextLength | undefined {
  const trimmed = value?.trim()
  if (!trimmed) return undefined
  if (trimmed === 'normal') return pixelLength(0)
  const parsed = dimension(trimmed)
  if (parsed?.unit === 'em') return percentLength(parsed.number * 100)
  const pixels = parseCSSNumber(trimmed)
  return pixels === null ? undefined : pixelLength(pixels)
}
