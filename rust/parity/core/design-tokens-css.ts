/**
 * Parity driver for `packages/core/src/io/formats/design-tokens/css/`: `readCSSDesignTokens`
 * (`read.ts`) on a graph seeded by the slice interpreter's ops, and the three value exports of
 * `values.ts`. `namesFont`/`formatCSSColor` are proven in `core-design-tokens-css-rs`.
 *
 * The graph read runs the seed ops with `variableOps`, then a `__readCSSDesignTokens` op on the
 * same graph, and returns the last result. The Rust port does the same through `sg-script`.
 */
import type { SceneGraph } from '@pairdraw/scene-graph'
import { type ColorProfile } from '../../../packages/scene-graph/src/types.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import { type ExtraOps, type Op, runGraphScriptWith, text } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'
import {
  readCSSDesignTokens,
  type CSSTokenReadOptions
} from '../../../packages/core/src/io/formats/design-tokens/css/read.ts'
import {
  readCSSTokenValue as readCSSTokenValueOriginal,
  rewriteCSSTokenValue as rewriteCSSTokenValueOriginal,
  sameCSSTokenValue as sameCSSTokenValueOriginal,
  type CSSTokenValue
} from '../../../packages/core/src/io/formats/design-tokens/css/values.ts'

export interface ReadTokensInput {
  /** Graph ops for the slice interpreter (`variableOps`), run on a fresh graph first. */
  ops: unknown[]
  css: string
  file?: string
  profile?: string
  /** `resolveExpression`, keyed `css|unit`. */
  resolve?: Record<string, number>
}

export interface ValueOptions {
  font?: boolean
  profile?: string
}

/** Only the two document profiles reach the reader; anything else keeps its default. */
function profileOf(value: unknown): ColorProfile | undefined {
  return value === 'srgb' || value === 'display-p3' ? value : undefined
}

function fileOf(value: unknown): string | undefined {
  return typeof value === 'string' ? value : undefined
}

function resolveOf(value: unknown): Record<string, number> | undefined {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined
  return value as Record<string, number>
}

const tokensOps: ExtraOps = (name, op: Op, run) => {
  if (name !== '__readCSSDesignTokens') return variableOps(name, op, run)
  const options: CSSTokenReadOptions = {
    file: fileOf(op.file),
    profile: profileOf(op.profile)
  }
  const resolve = resolveOf(op.resolve)
  if (resolve) options.resolveExpression = (css, unit) => resolve[`${css}|${unit}`]
  return encode(readCSSDesignTokens(run.graph as SceneGraph, text(op, 'css'), options))
}

/** The stylesheet's tokens on the graph the ops build. */
export function readTokens(input: ReadTokensInput): unknown {
  if (!input || !Array.isArray(input.ops)) throw new Error('ops must be an array')
  const read = {
    op: '__readCSSDesignTokens',
    css: input.css,
    file: input.file,
    profile: input.profile,
    resolve: input.resolve
  }
  const output = JSON.parse(runGraphScriptWith(JSON.stringify([...input.ops, read]), tokensOps)) as {
    error?: string
    results?: { ok?: unknown; error?: string }[]
  }
  if (output.error) throw new Error(output.error)
  const last = output.results?.[output.results.length - 1]
  if (!last) throw new Error('no result')
  if (last.error !== undefined) throw new Error(last.error)
  return decode(last.ok ?? null)
}

/** `readCSSTokenValue(css, { font, profile })`. */
export function readCSSTokenValue(css: string, options: ValueOptions | null): unknown {
  const font = options?.font === true
  const profile = profileOf(options?.profile)
  return readCSSTokenValueOriginal(css, { font, ...(profile ? { profile } : {}) })
}

/** `sameCSSTokenValue(a, b)`. */
export function sameCSSTokenValue(a: unknown, b: unknown): boolean {
  return sameCSSTokenValueOriginal(a as CSSTokenValue, b as CSSTokenValue)
}

/** `rewriteCSSTokenValue(previous, next, nextCSS, profile)`. */
export function rewriteCSSTokenValue(
  previous: unknown,
  next: unknown,
  nextCSS: string,
  profile: string | null
): string {
  return rewriteCSSTokenValueOriginal(
    previous as CSSTokenValue,
    next as CSSTokenValue,
    nextCSS,
    profileOf(profile)
  )
}
