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
 * - `wrapInAutoLayout`: wraps the selected layers in a new auto layout frame
 *   (`editor/structure/auto-layout-wrap.ts`) and returns its id, or null.
 * - `editorUpdateNode` (`id`, `changes`): the editor's `updateNode` (`editor/nodes.ts`), which
 *   lays out the layer's auto layout and the frames above it after writing the fields. The S1
 *   `updateNode` stays the graph's own write, which lays nothing out.
 *
 * - `beginNodePreview` (`label`, optional), `cancelNodePreviews`: node previews
 *   (`editor/node-preview.ts`). The driver keeps the preview `beginNodePreview` returned last;
 *   `previewUpdate` (`id`, `changes`), `previewCommit` and `previewCancel` call it (nothing
 *   when none was begun), and `previewClosed` returns whether it is closed (`true` when none).
 * - `setLayoutMode` (`id`, `mode`), `setLayoutPositioning` (`ids`, `positioning`),
 *   `setGridPlacement` (`ids`, optional `column`, `row`, `columnSpan`, `rowSpan`),
 *   `removeGridTrack` (`id`, `prop`, `index`): the layout-mode actions (`editor/layout-mode.ts`).
 *   An enum argument outside its type fails as `InvalidOp: "<key>" must be one of <values>`.
 * - `evaluateNumberExpression` (`expression`, `current`, optional `max` and `mixed`),
 *   `clampNumberValue` (`value`, optional `min`, `max`), `normalizeNumberValue` (`value`): what a
 *   Design panel number field makes of typed text (`packages/vue/src/controls/number-expression`).
 * - `panelNumber` (`value`), `panelPosition` (`id`), `panelRotation` (`id`), `panelPositionChange`
 *   (`id`, `axis`, `value`), `panelRotationChange` (`id`, `degrees`): the Design panel's numbers
 *   (`packages/core/src/geometry/figma.ts`); null for a missing layer.
 * - `reorderChildWithUndo` (`id`, `parentId`, `index`): the layers panel's drop
 *   (`editor/structure/reorder.ts`), one `Reorder` step that may reparent the layer.
 *
 * E1's structure commands (`setChildOrder`, the z-order commands, group fits, moves to a page)
 * lay out their auto-layout parents here instead of being refused. No text measurer is installed
 * in a headless editor, so text is sized from its stored box or the estimate.
 */
import type { NodePreview } from '../../../packages/core/src/editor/node-preview.ts'
import {
  panelNumber,
  panelPosition,
  panelPositionChange,
  panelRotation,
  panelRotationChange
} from '../../../packages/core/src/geometry/figma.ts'
import { computeAllLayouts, computeLayout } from '../../../packages/core/src/layout.ts'
import {
  clampNumberValue,
  evaluateNumberExpression,
  normalizeNumberValue
} from '../../../packages/vue/src/controls/number-expression/evaluate.ts'
import type { GridPosition } from '../../../packages/scene-graph/src/types.ts'
import { encode } from '../scene-graph/core/codec.ts'
import {
  nodeFields,
  num,
  optionalBool,
  optionalNum,
  optionalText,
  text,
  textList
} from '../scene-graph/core.ts'
import { oneOf } from './e2/args.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

/** The preview `beginNodePreview` returned last, per editor. */
const previews = new WeakMap<object, NodePreview>()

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
    case 'wrapInAutoLayout':
      return encode(editorOf(run.graph).editor.wrapInAutoLayout())
    case 'editorUpdateNode': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      editorOf(run.graph).editor.updateNode(id, changes)
      return encode(undefined)
    }
    case 'beginNodePreview': {
      const label = optionalText(op, 'label') ?? 'Update'
      const editor = editorOf(run.graph).editor
      previews.set(editor, editor.beginNodePreview(label))
      return encode(undefined)
    }
    case 'cancelNodePreviews':
      editorOf(run.graph).editor.cancelNodePreviews()
      return encode(undefined)
    case 'previewUpdate': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      previews.get(editorOf(run.graph).editor)?.update(id, changes)
      return encode(undefined)
    }
    case 'previewCommit':
      previews.get(editorOf(run.graph).editor)?.commit()
      return encode(undefined)
    case 'previewCancel':
      previews.get(editorOf(run.graph).editor)?.cancel()
      return encode(undefined)
    case 'previewClosed':
      return encode(previews.get(editorOf(run.graph).editor)?.closed ?? true)
    case 'setLayoutMode': {
      const id = text(op, 'id')
      const mode = oneOf(op, 'mode', ['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID'] as const)
      editorOf(run.graph).editor.setLayoutMode(id, mode)
      return encode(undefined)
    }
    case 'setLayoutPositioning': {
      const ids = textList(op, 'ids')
      const positioning = oneOf(op, 'positioning', ['AUTO', 'ABSOLUTE'] as const)
      editorOf(run.graph).editor.setLayoutPositioning(ids, positioning)
      return encode(undefined)
    }
    case 'setGridPlacement': {
      const ids = textList(op, 'ids')
      const patch: Partial<GridPosition> = {}
      const column = optionalNum(op, 'column')
      const row = optionalNum(op, 'row')
      const columnSpan = optionalNum(op, 'columnSpan')
      const rowSpan = optionalNum(op, 'rowSpan')
      if (column !== undefined) patch.column = column
      if (row !== undefined) patch.row = row
      if (columnSpan !== undefined) patch.columnSpan = columnSpan
      if (rowSpan !== undefined) patch.rowSpan = rowSpan
      editorOf(run.graph).editor.setGridPlacement(ids, patch)
      return encode(undefined)
    }
    case 'removeGridTrack': {
      const id = text(op, 'id')
      const prop = oneOf(op, 'prop', ['gridTemplateColumns', 'gridTemplateRows'] as const)
      const index = num(op, 'index')
      editorOf(run.graph).editor.removeGridTrack(id, prop, index)
      return encode(undefined)
    }
    case 'evaluateNumberExpression': {
      const expression = text(op, 'expression')
      const current = num(op, 'current')
      const max = optionalNum(op, 'max')
      const mixed = optionalBool(op, 'mixed')
      return encode(evaluateNumberExpression(expression, { current, max, mixed }))
    }
    case 'clampNumberValue':
      return encode(clampNumberValue(num(op, 'value'), optionalNum(op, 'min'), optionalNum(op, 'max')))
    case 'normalizeNumberValue':
      return encode(normalizeNumberValue(num(op, 'value')))
    case 'panelNumber':
      return encode(panelNumber(num(op, 'value')))
    case 'panelPosition': {
      const node = run.graph.getNode(text(op, 'id'))
      return encode(node ? panelPosition(node, run.graph) : null)
    }
    case 'panelRotation': {
      const node = run.graph.getNode(text(op, 'id'))
      return encode(node ? panelRotation(node, run.graph) : null)
    }
    case 'panelPositionChange': {
      const id = text(op, 'id')
      const axis = oneOf(op, 'axis', ['x', 'y'] as const)
      const value = num(op, 'value')
      const node = run.graph.getNode(id)
      return encode(node ? panelPositionChange(node, run.graph, axis, value) : null)
    }
    case 'panelRotationChange': {
      const id = text(op, 'id')
      const degrees = num(op, 'degrees')
      const node = run.graph.getNode(id)
      return encode(node ? panelRotationChange(node, run.graph, degrees) : null)
    }
    case 'reorderChildWithUndo': {
      const id = text(op, 'id')
      const parentId = text(op, 'parentId')
      const index = num(op, 'index')
      editorOf(run.graph).editor.reorderChildWithUndo(id, parentId, index)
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
