/**
 * Parity driver for `arrangeBoxes` (`packages/core/src/layout/arrange/boxes.ts`), the one unit of
 * `layout/arrange/` that is data-only: boxes, groups and edges in, their arrangement out. The
 * graph side (`layers.ts`, `apply.ts`, `routes.ts`) stays TS. The Rust counterpart is
 * `rust/arrange-boxes-rs` on `rust/shared/js-sandbox` (elkjs 0.12.0 in QuickJS, ADR-019).
 *
 * The script is `{"input": ArrangeInput}`. The result is `{"ok": {boxes, groups, edges}}` with each
 * map encoded as `[id, value]` pairs in insertion order, or `{"error": message}` when the script is
 * not a valid input or the layout throws. The shape is checked here and in Rust the same way, so
 * `record`'s changed strings reach both sides' fixed rejection rather than a JS `TypeError`.
 */
import * as v from 'valibot'

import {
  arrangeBoxes,
  type Arrangement,
  type ArrangeInput
} from '../../../packages/core/src/layout/arrange/boxes.ts'

const vectorSchema = v.object({ x: v.number(), y: v.number() })
const sizeSchema = v.object({ width: v.number(), height: v.number() })
const memberSchema = v.object({
  id: v.string(),
  group: v.optional(v.string()),
  position: v.optional(vectorSchema)
})
const boxSchema = v.object({
  id: v.string(),
  group: v.optional(v.string()),
  position: v.optional(vectorSchema),
  width: v.number(),
  height: v.number()
})
const edgeSchema = v.object({
  id: v.string(),
  from: v.string(),
  to: v.string(),
  label: v.optional(sizeSchema)
})
const inputSchema = v.object({
  layout: v.picklist(['spread', 'compact', 'pack', 'flow', 'tree', 'radial', 'network']),
  direction: v.optional(v.picklist(['TB', 'BT', 'LR', 'RL'])),
  spacing: v.optional(v.number()),
  boxes: v.array(boxSchema),
  groups: v.array(memberSchema),
  edges: v.array(edgeSchema)
})
const scriptSchema = v.pipe(v.string(), v.parseJson(), v.object({ input: inputSchema }))

function encode(arrangement: Arrangement): unknown {
  return {
    boxes: [...arrangement.boxes],
    groups: [...arrangement.groups],
    edges: [...arrangement.edges]
  }
}

/** Runs one arrangement from a `{"input": ArrangeInput}` script. */
export async function runArrangeBoxesScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return JSON.stringify({ error: 'invalid script' })
  const input = parsed.output.input as ArrangeInput
  // ELK keys its graph by id: two members with one id make it throw a Java identity error that
  // names its internal `$H` counters, which no port can reproduce through JSON. The driver's
  // domain is inputs with one id per box, group and edge; anything else is rejected here.
  const memberIds = [...input.boxes, ...input.groups].map((member) => member.id)
  const edgeIds = input.edges.map((edge) => edge.id)
  if (
    new Set(memberIds).size !== memberIds.length ||
    new Set(edgeIds).size !== edgeIds.length
  ) {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const arrangement = await arrangeBoxes(input)
    return JSON.stringify({ ok: encode(arrangement) })
  } catch (error) {
    // Read `.message` off the thrown value: elkjs rejects with an `Error` under Node and
    // QuickJS both.
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  }
}
