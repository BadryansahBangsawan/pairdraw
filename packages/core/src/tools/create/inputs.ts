import * as v from 'valibot'

import { toolNumber } from '#core/tools/schema'

/** The parent and position every import tool accepts, with the tool's own position wording. */
export function insertionInput(xDescription: string, yDescription: string) {
  return {
    parent_id: v.optional(v.pipe(v.string(), v.description('Parent node ID (default: the page)'))),
    x: v.optional(toolNumber(v.pipe(v.number(), v.description(xDescription)))),
    y: v.optional(toolNumber(v.pipe(v.number(), v.description(yDescription))))
  }
}
