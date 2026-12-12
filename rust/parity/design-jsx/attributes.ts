/**
 * Parity driver for `parseJSXAttributes` (`packages/design-jsx/src/attributes.ts`): a script is
 * `{"source": "..."}`, and the reply is `{"ok": [{"name", "source"}]}` or `{"error": message}`.
 *
 * The Rust port scans attributes against the JSX grammar's recovery rules; this driver lets the
 * recording compare it case by case with the original's Lezer parse.
 */
import { parseJSXAttributes } from '../../../packages/design-jsx/src/attributes.ts'

export function runAttributesScript(script: string): string {
  let source = 'undefined'
  try {
    const parsed: unknown = JSON.parse(script)
    if (parsed && typeof parsed === 'object' && 'source' in parsed) source = String(parsed.source)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    return JSON.stringify({ ok: parseJSXAttributes(source) })
  } catch (error) {
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  }
}
