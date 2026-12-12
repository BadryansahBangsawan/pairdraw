/**
 * Parity driver for the JavaScript evaluation half of the `render` tool
 * (`packages/design-jsx/src/render.ts:235` `buildComponent`, `mini-react.ts`, `tree.ts`
 * `resolveToTree`): a JSX string in, the resolved `TreeNode` tree and the helper warnings out.
 * The Rust counterpart is `rust/design-jsx-render-rs` on `rust/shared/js-sandbox`, which runs
 * the same TypeScript modules as the vendored bundle.
 *
 * The script is `{"source": string, "seed"?: number}`; `seed` freezes `crypto.getRandomValues` so
 * a shader helper's image id is reproducible, and a missing seed uses the recording's fixture
 * seed (ADR-024: the driver never renders from an unpinned RNG, or a held-out draw that drops
 * the key would compare a random id). The result is `{"ok": {"tree": TreeNode,
 * "warnings": string[]}}` or `{"error": message}` with the message the original throws. An invalid
 * script is `{"error": "invalid script"}` on both sides. The graph-dependent prop warnings
 * (`unsupportedPropWarnings`) are not part of this driver: they need a scene graph.
 *
 * V8 words a call on a non-function with the callee's source (`items.map is not a function`);
 * QuickJS has no callee at that point and says `not a function`. That V8-only text is dropped so
 * the same failure compares equal on both engines: `not a function` / `not a constructor`.
 */
import * as v from 'valibot'

import * as React from '../../../packages/design-jsx/src/mini-react.ts'
import { buildComponent } from '../../../packages/design-jsx/src/render.ts'
import { resolveToTree } from '../../../packages/design-jsx/src/tree.ts'

/** The seed every script uses unless it names one; the builder writes it too. */
const DEFAULT_SEED = 20261212

const scriptSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({ source: v.string(), seed: v.optional(v.number()) })
)

/**
 * `crypto.getRandomValues` with splitmix32 output, so a shader helper's image id is the same in
 * the recording, the Rust driver and the sandbox. Byte for byte the sandbox's `__jsx_seeded_random`.
 */
function seededGetRandomValues(seed: number): (view: ArrayBufferView) => void {
  let state = seed >>> 0
  return (view) => {
    const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength)
    for (let i = 0; i < bytes.length; i++) {
      state = (state + 0x6d2b79f5) >>> 0
      let t = state
      t = Math.imul(t ^ (t >>> 15), t | 1)
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      bytes[i] = (t ^ (t >>> 14)) & 0xff
    }
  }
}

/** Runs one render from a `{"source"}` script. */
export function runRenderScript(script: string): string {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return JSON.stringify({ error: 'invalid script' })
  const { source } = parsed.output
  const seed = parsed.output.seed ?? DEFAULT_SEED
  const original = globalThis.crypto.getRandomValues
  const fill = seededGetRandomValues(seed)
  globalThis.crypto.getRandomValues = ((view: ArrayBufferView) => {
    if (view) fill(view)
    return view
  }) as Crypto['getRandomValues']
  const warnings: string[] = []
  try {
    const Component = buildComponent(source, warnings)
    const element = React.createElement(Component, null)
    const tree = resolveToTree(element)
    if (!tree) throw new Error('JSX must return a Figma element (Frame, Text, etc)')
    return JSON.stringify({ ok: { tree, warnings } })
  } catch (error) {
    // Read `.message` off the thrown value: the original throws `Error` under Node and QuickJS both.
    const message = (error as { message?: unknown } | null)?.message
    if (typeof message !== 'string') return JSON.stringify({ error: String(error) })
    return JSON.stringify({ error: message.replace(/^.+ is not a (function|constructor)$/, 'not a $1') })
  } finally {
    globalThis.crypto.getRandomValues = original
  }
}
