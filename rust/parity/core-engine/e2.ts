/**
 * Parity driver root for slice E2 of the Rust Core engine (`MAP.md` row 2.1): auto layout on a
 * real headless TS `Editor`, chained after every E1 operation (`editor/ops.ts`). The Rust
 * counterpart is `rust/core-editor-e2-rs` on `rust/shared/core-editor` (`src/layout/`), which lays
 * out on taffy (ADR-012, ADR-032).
 *
 * E2 operations:
 * - `computeLayout` (`id`): `computeLayout(graph, id)` (`packages/core/src/layout.ts`).
 * - `computeAllLayouts` (`scopeId`, optional): `computeAllLayouts(graph, scopeId)`.
 * - `runLayoutForNode` (`id`), `runLayoutForParents` (`ids`): the editor's layout runner
 *   (`layout/mutations.ts`), as editor commands call it.
 * - `nudgeSelected` (`dx`, `dy`), `flushNudge`: arrow-key nudges (`editor/nudge.ts`). A run is
 *   recorded when the keys pause; scripts end it with `flushNudge`, `undoAction` or `redoAction`
 *   rather than wait for the timer.
 * - `editorUpdateNode` (`id`, `changes`): the editor's `updateNode` (`editor/nodes.ts`), which
 *   lays out the layer's auto layout and the frames above it after writing the fields. The S1
 *   `updateNode` stays the graph's own write, which lays nothing out.
 *
 * E1's structure commands (`setChildOrder`, the z-order commands, group fits, moves to a page)
 * lay out their auto-layout parents here instead of being refused. No text measurer is installed
 * in a headless editor, so text is sized from its stored box or the estimate.
 */
import { computeAllLayouts, computeLayout } from '../../../packages/core/src/layout.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { nodeFields, num, optionalText, text, textList } from '../scene-graph/core.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

const e2Ops: SliceOps = (name, op, run) => {
  switch (name) {
    case 'computeLayout': {
      const id = text(op, 'id')
      editorOf(run.graph)
      computeLayout(run.graph, id)
      return encode(undefined)
    }
    case 'computeAllLayouts': {
      const scopeId = optionalText(op, 'scopeId')
      editorOf(run.graph)
      computeAllLayouts(run.graph, scopeId)
      return encode(undefined)
    }
    case 'runLayoutForNode': {
      const id = text(op, 'id')
      editorOf(run.graph).editor.runLayoutForNode(id)
      return encode(undefined)
    }
    case 'runLayoutForParents': {
      const ids = textList(op, 'ids')
      editorOf(run.graph).editor.runLayoutForParents(ids)
      return encode(undefined)
    }
    case 'nudgeSelected': {
      const dx = num(op, 'dx')
      const dy = num(op, 'dy')
      editorOf(run.graph).editor.nudgeSelected(dx, dy)
      return encode(undefined)
    }
    case 'flushNudge':
      editorOf(run.graph).editor.flushNudge()
      return encode(undefined)
    case 'editorUpdateNode': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      editorOf(run.graph).editor.updateNode(id, changes)
      return encode(undefined)
    }
    default:
      return undefined
  }
}

/** Runs `script` with the E1 and E2 editor operations on a fresh graph. */
export function runEditorE2Script(script: string): string {
  return runEditorScriptWith(script, e2Ops)
}
