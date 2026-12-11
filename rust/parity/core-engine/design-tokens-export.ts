/**
 * Parity driver for `exportDesignTokens` (`packages/core/src/io/formats/design-tokens/export.ts`),
 * the W3C design-token export the CLI's `tokens --format dtcg` writes. S1 operations build the
 * graph and `variableOps` adds collections, modes and bindings; a final `exportDesignTokens` op
 * returns the files and issues.
 */
import { exportDesignTokens } from '../../../packages/core/src/io/formats/design-tokens/export.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith, type ExtraOps } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'

const exportOps: ExtraOps = (name, op, run) => {
  if (name !== 'exportDesignTokens') return variableOps(name, op, run)
  return encode(exportDesignTokens(run.graph) as unknown)
}

/** Runs `script` with the export op plus the S1 and variable operations. */
export function runDesignTokensScript(script: string): string {
  return runGraphScriptWith(script, exportOps)
}
