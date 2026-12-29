/**
 * Parity driver for `importStyleRuns` (`packages/fig/src/node-change/style/runs.ts`) and
 * `textRunVariableBindings` (`packages/fig/src/node-change/variable/bindings.ts`): resolves
 * variable color aliases in the fills from a plain table `colors` and resets the module-level
 * resolver in a `finally`.
 */
import { importStyleRuns } from '../../../../../packages/fig/src/node-change/style/runs.ts'
import { textRunVariableBindings } from '../../../../../packages/fig/src/node-change/variable/bindings.ts'
import type { NodeChange } from '../../../../../packages/kiwi/src/fig/codec.ts'

import { withVariableColors, type VariableColorTable } from '../../resolver.ts'

/** `importStyleRuns(nc)` with variable color aliases looked up in `colors`. */
export function importStyleRunsWith(nc: unknown, colors?: VariableColorTable): unknown[] {
  return withVariableColors(colors, () => importStyleRuns(nc as NodeChange))
}

/** `textRunVariableBindings(override)`. */
export function textRunVariableBindingsOf(override: unknown): unknown {
  return textRunVariableBindings(override as NodeChange)
}
