/**
 * Parity driver for `drawioRoot` (`packages/drawio/src/embedded.ts:87`) and `readDrawIORoot`
 * (`packages/drawio/src/read.ts:169`): extracts the draw.io root element from bytes (plain XML,
 * PNG text chunks, or SVG `content`), returns its serialized XML (`xml`) plus the parsed
 * `readDrawIORoot(root, budget)` result (`file`), charging `budget` in place.
 */
import { XMLSerializer } from '../../../packages/drawio/node_modules/@xmldom/xmldom/lib/index.js'

import { drawioRoot } from '../../../packages/drawio/src/embedded.ts'
import type { InflateBudget } from '../../../packages/drawio/src/inflate.ts'
import { readDrawIORoot } from '../../../packages/drawio/src/read.ts'

export interface BudgetInput {
  remaining: number
}

export interface DrawIORootResult {
  xml: string | null
  file: unknown
}

const serializer = new XMLSerializer()

/** `drawioRoot(bytes, budget)` serialized to XML, together with `readDrawIORoot(root, budget)`. */
export function readDrawIORootFromBytes(
  bytes: Uint8Array,
  budget: BudgetInput
): DrawIORootResult {
  const root = drawioRoot(bytes, budget as InflateBudget)
  if (!root) return { xml: null, file: null }
  return {
    xml: serializer.serializeToString(root),
    file: readDrawIORoot(root, budget as InflateBudget)
  }
}
