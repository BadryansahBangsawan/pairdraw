/**
 * Parity driver for `compileTailwindCSS` (`packages/dom-css/src/import/tailwind.ts`), the
 * Tailwind v4 stylesheet compile `tailwindJSXToSceneGraph` runs. Rust runs the same compiler in
 * the QuickJS sandbox (ADR-019); the script is `{"css"?: string, "classes": string[]}`.
 */
import { compileTailwindCSS } from '../../../packages/dom-css/src/import/tailwind.ts'

export async function runTailwindCompile(script: string): Promise<string> {
  try {
    const input = JSON.parse(script) as { css?: string; classes: string[] }
    if (!Array.isArray(input.classes)) return '{"error":"invalid script"}'
    if (input.css !== undefined && typeof input.css !== 'string') {
      return '{"error":"invalid script"}'
    }
    if (input.classes.some((entry) => typeof entry !== 'string')) {
      return '{"error":"invalid script"}'
    }
    return await compileTailwindCSS(input.classes, { css: input.css })
  } catch {
    return '{"error":"invalid script"}'
  }
}
