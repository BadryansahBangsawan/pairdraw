/**
 * Parity driver for slice E1a of the Rust Core engine (`MAP.md` row 2.1): a real headless TS
 * `Editor` (`createEditor({ graph })`, as `packages/core` tests make one) on the script's graph,
 * driven by the editor operations below. Every S1 operation (`../scene-graph/core.ts`) and the S4,
 * S6 and S3 operations (`instanceOps`, then `variableOps`) stay available, so a script builds its
 * document with them. The Rust counterpart is `rust/core-editor-e1-rs` on `rust/shared/core-editor`.
 *
 * - `editorCreate` makes the editor (once per script); every other editor op needs it.
 * - Selection: `select` (`ids`, `additive`), `clearSelection`, `selectAll`, `selectInverse`,
 *   `enterContainer` (`id`).
 * - Structure: `groupSelected`, `frameSelection`, `ungroupSelected`, `reparentNodes` (`ids`,
 *   `parentId`), `setChildOrder` (`parentId`, `order`, `label`), `bringForward`, `sendBackward`,
 *   `bringToFront`, `sendToBack`, `toggleNodeLock` (`id`), `toggleLock`, `renameNode` (`id`, `name`).
 * - History: `undoAction`, `redoAction`.
 * - Readouts: `editorState` (current page, selection, entered container, undo labels and the
 *   number of `history:changed` events); `editorEvents` drains the `selection:changed` events as
 *   `[selected, previous]` pairs.
 *
 * Not here (later E slices): layout (an auto-layout parent reached by a structure command runs
 * Yoga), path operations, text, components and slots editing, clipboard, pages.
 */
import { createEditor, type Editor } from '../../../packages/core/src/editor/create.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { encode } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  optionalBool,
  optionalText,
  runGraphScriptWith,
  text,
  textList
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

interface EditorRun {
  editor: Editor
  selections: string[]
  historyChanges: number
}

const editors = new WeakMap<SceneGraph, EditorRun>()

/** Editors made during the current script, disposed when it ends. */
const live: Editor[] = []

function editorOf(graph: SceneGraph): EditorRun {
  const found = editors.get(graph)
  if (!found) throw new InvalidOpError('no editor')
  return found
}

const EDITOR_OPS = new Set([
  'select',
  'clearSelection',
  'selectAll',
  'selectInverse',
  'enterContainer',
  'groupSelected',
  'frameSelection',
  'ungroupSelected',
  'reparentNodes',
  'setChildOrder',
  'bringForward',
  'sendBackward',
  'bringToFront',
  'sendToBack',
  'toggleNodeLock',
  'toggleLock',
  'renameNode',
  'undoAction',
  'redoAction',
  'editorState',
  'editorEvents'
])

// eslint-disable-next-line complexity -- one case per operation
function editorOps(name: string, op: Record<string, unknown>, graph: SceneGraph): string {
  const run = editorOf(graph)
  const e = run.editor
  switch (name) {
    case 'select':
      e.select(textList(op, 'ids'), optionalBool(op, 'additive') ?? false)
      return encode(undefined)
    case 'clearSelection':
      e.clearSelection()
      return encode(undefined)
    case 'selectAll':
      e.selectAll()
      return encode(undefined)
    case 'selectInverse':
      e.selectInverse()
      return encode(undefined)
    case 'enterContainer':
      e.enterContainer(text(op, 'id'))
      return encode(undefined)
    case 'groupSelected':
      return encode(e.groupSelected())
    case 'frameSelection':
      return encode(e.frameSelection())
    case 'ungroupSelected':
      e.ungroupSelected()
      return encode(undefined)
    case 'reparentNodes':
      return encode(e.reparentNodes(textList(op, 'ids'), text(op, 'parentId')))
    case 'setChildOrder': {
      const label = optionalText(op, 'label')
      e.setChildOrder(text(op, 'parentId'), textList(op, 'order'), label)
      return encode(undefined)
    }
    case 'bringForward':
      e.bringForward()
      return encode(undefined)
    case 'sendBackward':
      e.sendBackward()
      return encode(undefined)
    case 'bringToFront':
      e.bringToFront()
      return encode(undefined)
    case 'sendToBack':
      e.sendToBack()
      return encode(undefined)
    case 'toggleNodeLock':
      e.toggleNodeLock(text(op, 'id'))
      return encode(undefined)
    case 'toggleLock':
      e.toggleLock()
      return encode(undefined)
    case 'renameNode':
      e.renameNode(text(op, 'id'), text(op, 'name'))
      return encode(undefined)
    case 'undoAction':
      e.undoAction()
      return encode(undefined)
    case 'redoAction':
      e.redoAction()
      return encode(undefined)
    case 'editorState':
      return `{"canRedo":${encode(e.undo.canRedo)},"canUndo":${encode(e.undo.canUndo)},"currentPageId":${encode(e.state.currentPageId)},"enteredContainerId":${encode(e.state.enteredContainerId)},"historyChanges":${run.historyChanges},"redoLabel":${encode(e.undo.redoLabel)},"selectedIds":${encode([...e.state.selectedIds])},"undoLabel":${encode(e.undo.undoLabel)}}`
    case 'editorEvents': {
      const drained = run.selections.splice(0)
      return `[${drained.join(',')}]`
    }
    default:
      throw new InvalidOpError('unknown operation')
  }
}

const coreEngineOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  if (name === 'editorCreate') {
    if (editors.has(g)) throw new InvalidOpError('editor already exists')
    const editor = createEditor({ graph: g })
    const created: EditorRun = { editor, selections: [], historyChanges: 0 }
    editor.onEditorEvent('selection:changed', (selected, previous) => {
      created.selections.push(encode([selected, previous]))
    })
    editor.onEditorEvent('history:changed', () => {
      created.historyChanges++
    })
    editors.set(g, created)
    live.push(editor)
    return encode(undefined)
  }
  if (EDITOR_OPS.has(name)) return editorOps(name, op, g)
  return instanceOps(name, op, run) ?? variableOps(name, op, run)
}

/** Runs `script` with the E1a editor operations on a fresh graph; see the file comment. */
export function runEditorScript(script: string): string {
  try {
    return runGraphScriptWith(script, coreEngineOps)
  } finally {
    for (const editor of live.splice(0)) editor.dispose()
  }
}
