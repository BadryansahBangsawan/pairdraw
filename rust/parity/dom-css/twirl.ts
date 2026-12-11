/**
 * Parity driver for `twirlwind` 0.4.1 (`packages/dom-css/node_modules/twirlwind`), the Tailwind
 * class serializer `packages/dom-css/src/export/html.ts` and `behaviours/states/tailwind.ts` call.
 * The Rust counterpart is `rust/twirlwind-rs` on `rust/shared/twirlwind`.
 *
 * One op per script:
 * - `twirl`: `{ css: string, options? }` → `twirl(css, options)` (a class-name string).
 * - `convert`: the same input → `convert(css, options)`, the full result (`className`, `classes`,
 *   `exact`, `arbitrary`, `unmatched`).
 *
 * Options are the library's own: `theme.colors`, `theme.variables`, `allowArbitraryValues`,
 * `allowArbitraryProperties`, `compression` (`safe` | `none`), `sort` (`grouped` | `input`),
 * `colorMatch` (`exact` | `none`) and `numericMultipliers` (`integer` | `all`). A member of
 * another type fails the op with `InvalidOp`.
 */
// @ts-expect-error -- the package's types resolve only through its own package entry.
import { twirl } from '../../../packages/dom-css/node_modules/twirlwind/dist/index.mjs'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import type { Op } from '../scene-graph/core.ts'

/** `twirl.convert`, the same call without joining the classes. */
const convert = (twirl as unknown as {
  convert: (css: string, options?: unknown) => unknown
}).convert

interface TwirlOptions {
  theme?: { colors?: Record<string, string>; variables?: string[] }
  allowArbitraryValues?: boolean
  allowArbitraryProperties?: boolean
  compression?: 'safe' | 'none'
  sort?: 'grouped' | 'input'
  colorMatch?: 'exact' | 'none'
  numericMultipliers?: 'integer' | 'all'
}

function member(value: unknown, what: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(`${what} must be an object`)
  return value
}

function textMember(value: Record<string, unknown>, key: string): string {
  const item = value[key]
  if (typeof item !== 'string') throw new Error(`"${key}" must be a string`)
  return item
}

function boolMember(value: Record<string, unknown>, key: string): boolean {
  const item = value[key]
  if (typeof item !== 'boolean') throw new Error(`"${key}" must be a boolean`)
  return item
}

function enumMember<T extends string>(
  value: Record<string, unknown>,
  key: string,
  choices: readonly T[]
): T | undefined {
  const item = value[key]
  if (item === undefined) return undefined
  if (typeof item !== 'string' || !choices.includes(item as T))
    throw new Error(`"${key}" must be ${choices.join(' or ')}`)
  return item as T
}

function optionsOf(op: Op): TwirlOptions {
  const raw = op.options
  if (raw === undefined) return {}
  const value = member(raw, '"options"')
  const options: TwirlOptions = {}
  if (value.theme !== undefined) {
    const theme = member(value.theme, '"theme"')
    const colors: Record<string, string> = {}
    if (theme.colors !== undefined) {
      for (const [key, color] of Object.entries(member(theme.colors, '"colors"'))) {
        if (typeof color !== 'string') throw new Error('"colors" values must be text')
        colors[key] = color
      }
    }
    const variables: string[] = []
    if (theme.variables !== undefined) {
      if (!Array.isArray(theme.variables) || theme.variables.some((item) => typeof item !== 'string'))
        throw new Error('"variables" must be a list of strings')
      variables.push(...theme.variables)
    }
    options.theme = { colors, variables }
  }
  if (value.allowArbitraryValues !== undefined)
    options.allowArbitraryValues = boolMember(value, 'allowArbitraryValues')
  if (value.allowArbitraryProperties !== undefined)
    options.allowArbitraryProperties = boolMember(value, 'allowArbitraryProperties')
  const compression = enumMember(value, 'compression', ['safe', 'none'] as const)
  if (compression !== undefined) options.compression = compression
  const sort = enumMember(value, 'sort', ['grouped', 'input'] as const)
  if (sort !== undefined) options.sort = sort
  const colorMatch = enumMember(value, 'colorMatch', ['exact', 'none'] as const)
  if (colorMatch !== undefined) options.colorMatch = colorMatch
  const numericMultipliers = enumMember(value, 'numericMultipliers', ['integer', 'all'] as const)
  if (numericMultipliers !== undefined) options.numericMultipliers = numericMultipliers
  return options
}

function run(op: Op): unknown {
  const css = textMember(op, 'css')
  const options = optionsOf(op)
  if (op.fn === 'twirl') return twirl(css, options)
  if (op.fn === 'convert') return convert(css, options)
  throw new Error(`unknown fn "${String(op.fn)}"`)
}

/** Runs `script`, one twirlwind call. */
export function runTwirlScript(script: string): string {
  let parsed: unknown
  // V8's parse message quotes the input, which may hold a lone surrogate a recording cannot
  // carry; both sides fail an unreadable script with the same fixed message.
  try {
    parsed = JSON.parse(script)
  } catch {
    throw new Error('InvalidOp: the script must be an object')
  }
  try {
    if (!isRecord(parsed)) throw new Error('the script must be an object')
    return encode(run(parsed as Op))
  } catch (error) {
    throw new Error(`InvalidOp: ${error instanceof Error ? error.message : String(error)}`)
  }
}
