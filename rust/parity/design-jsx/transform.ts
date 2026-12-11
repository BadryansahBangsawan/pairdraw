/**
 * Parity driver for `transformDesignJSXExpression` and `transformDesignJSXProgram`
 * (`packages/design-jsx/src/transform.ts`), the JSX half of the `render` tool that ADR-019 runs
 * in QuickJS. The Rust counterpart is `rust/design-jsx-transform-rs` on
 * `rust/shared/js-sandbox`, which runs the same TypeScript modules as the vendored bundle.
 *
 * The script is `{"source": string, "mode"?: "expression" | "program"}`. The result is
 * `{"ok": {"code": string, "lineOffset"?: number}}` — `lineOffset` only in `program` mode — or
 * `{"error": message}` with the message the original throws. An invalid script is
 * `{"error": "invalid script"}` on both sides, so `record`'s changed strings reach the fixed
 * rejection rather than a JS `TypeError`.
 */
import * as v from 'valibot'

import {
  transformDesignJSXExpression,
  transformDesignJSXProgram
} from '../../../packages/design-jsx/src/transform.ts'

const scriptSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({
    source: v.string(),
    mode: v.optional(v.picklist(['expression', 'program']))
  })
)

/** Runs one transform from a `{"source", "mode"?}` script. */
export function runTransformScript(script: string): string {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return JSON.stringify({ error: 'invalid script' })
  const { source, mode } = parsed.output
  try {
    if (mode === 'program') {
      const program = transformDesignJSXProgram(source)
      return JSON.stringify({ ok: { code: program.code, lineOffset: program.lineOffset } })
    }
    return JSON.stringify({ ok: { code: transformDesignJSXExpression(source) } })
  } catch (error) {
    // Read `.message` off the thrown value: the original throws `Error` under Node and QuickJS both.
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  }
}
