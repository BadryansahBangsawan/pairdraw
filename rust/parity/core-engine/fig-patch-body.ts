import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { runGraphScriptWith, type ExtraOps } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'
import { figOps, resetFigFiles } from './e9/fig-io.ts'
import {
  editPatchable,
  openPatchable,
  recordPatchOp,
  resetPatchable,
  savePatchable
} from './e9/fig-patch.ts'
import { pendingWrites, settleFigWrites } from './e9/fig-write.ts'

const PEN_ID_SESSION = 2

function tablesOf(graph: SceneGraph, run: Parameters<ExtraOps>[2]): string {
  const view = Object.create(run) as typeof run
  Object.defineProperty(view, 'graph', { value: graph })
  return variableOps('variablesState', {}, view) ?? '{}'
}

const patchOps: ExtraOps = (name, op, run) => {
  switch (name) {
    case 'figOpenPatchable':
      return openPatchable(op)
    case 'figPatchEdit':
      return editPatchable(op, run)
    case 'figPatchSave':
      return savePatchable(op, (graph) => tablesOf(graph, run))
    case 'figRecordPatch':
      return recordPatchOp(op)
    default:
      return figOps(name, op)
  }
}

export async function runFigPatchScript(script: string): Promise<string> {
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(PEN_ID_SESSION)
  resetFigFiles()
  resetPatchable()
  pendingWrites.length = 0
  const out = runGraphScriptWith(script, patchOps)
  return settleFigWrites(out)
}
