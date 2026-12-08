import type { SceneGraph } from '@pairdraw/scene-graph'
import type { UndoEntry, UndoManager } from '@pairdraw/scene-graph/undo'

import {
  applyDocumentChange,
  isEmptyDocumentChange,
  recordDocumentChange,
  restoreDocumentChange,
  type DocumentChange,
  type DocumentChangeRecorder
} from '#core/editor/history/document-change'
import type { EditorContext } from '#core/editor/types'

export interface RecordEditOptions {
  /** The undo step's label. */
  label: string
  /** The page the edit is made from; it is recorded wherever in the document it lands. */
  pageId?: string
  /** False for an edit that records its own steps, such as an atomic tool's. */
  push?: boolean
  /**
   * Records the step on its own, settling any batch first, rather than as part of an open batch.
   * An edit that finishes after an await needs this: a batch open by then belongs to another
   * edit, such as a picker drag. `recordEditAsync` always does.
   */
  ownStep?: boolean
  /**
   * Puts back everything the edit changed when it throws, so a failed agent call or script leaves
   * the document as it found it and records no step. Undoing it costs what the edit touched, not
   * a copy of the document. Without it, or when something else wrote to the document while the
   * edit ran, what the edit did before it threw stays as one step.
   */
  rollbackOnThrow?: boolean
  /**
   * Whether nothing outside the editor's history wrote to the document since the edit began, such
   * as a collaborator. Asked once the edit has thrown; false records the edit's step instead of a
   * rollback that would revert those writes too. Writes the history sees are checked anyway.
   */
  canRollBack?: () => boolean
  /**
   * Receives what the edit changed, also when it fails, before its step closes. An edit rolled
   * back after it threw changed nothing.
   */
  onRecorded?: (change: DocumentChange) => void
  /**
   * Judges what the edit changed once it finished without throwing. An error it returns fails
   * the edit: with `rollbackOnThrow` the edit is put back and the error thrown, as the design
   * memory refuses an agent's off-system values. When the edit cannot be put back, its step is
   * recorded and nothing is thrown, so the caller reports the error some other way.
   */
  verify?: (change: DocumentChange) => Error | null
}

function unchanged(pageId: string): DocumentChange {
  return {
    pageId,
    pageIds: [],
    created: [],
    deleted: [],
    updated: [],
    children: { before: [], after: [] },
    variables: [],
    collections: []
  }
}

/**
 * The undo step of a recorded change. Built outside the edit's own scope, so the step keeps only
 * the change: not the edit's recording state, nor its options, whose `onRecorded` can hold the
 * step before it and so every step back to the first, past the history limit.
 */
function changeStep(ctx: EditorContext, label: string, change: DocumentChange): UndoEntry {
  return {
    label,
    forward: () => restoreDocumentChange(ctx, change, 'after'),
    inverse: () => restoreDocumentChange(ctx, change, 'before')
  }
}

/** How many edits that await are running in each history. */
const runningEdits = new WeakMap<UndoManager, number>()

/** The recorders of edits still open in each editor, which anyone else's edit waits outside. */
const openRecorders = new WeakMap<EditorContext, Set<DocumentChangeRecorder>>()

function keepOpenRecorder(ctx: EditorContext, recorder: DocumentChangeRecorder): void {
  let recorders = openRecorders.get(ctx)
  if (!recorders) {
    recorders = new Set()
    openRecorders.set(ctx, recorders)
  }
  recorders.add(recorder)
}

function releaseOpenRecorder(ctx: EditorContext, recorder: DocumentChangeRecorder): void {
  const recorders = openRecorders.get(ctx)
  if (!recorders) return
  recorders.delete(recorder)
  if (recorders.size === 0) openRecorders.delete(ctx)
}

/**
 * Runs a separate edit, or an undo or redo, while the edits that are still open treat what it
 * changes as someone else's: their steps leave it alone. The edit is synchronous, so nothing it
 * runs interleaves with their awaits.
 */
export function withOpenEditsPaused<T>(
  ctx: EditorContext,
  run: () => T,
  own?: DocumentChangeRecorder
): T {
  const recorders = [...(openRecorders.get(ctx) ?? [])].filter((recorder) => recorder !== own)
  for (const recorder of recorders) recorder.pause()
  try {
    return run()
  } finally {
    for (const recorder of recorders) recorder.resume()
  }
}

/**
 * Watches, while an edit awaits, for writes it does not own: a step recorded, undone, or redone,
 * another edit or a batch open, or text being edited. They land in the edit's change, so rolling
 * it back would revert them too. Returns the function that stops watching and tells.
 */
function watchOtherWrites(ctx: EditorContext): () => boolean {
  const { undo } = ctx
  const running = runningEdits.get(undo) ?? 0
  let others = running > 0 || undo.isRecording || ctx.state.editingTextId !== null
  runningEdits.set(undo, running + 1)
  const stop = ctx.onEditorEvent('history:changed', () => {
    others = true
  })
  return () => {
    stop()
    const left = (runningEdits.get(undo) ?? 1) - 1
    runningEdits.set(undo, left)
    return others || left > 0 || undo.isBatching || ctx.state.editingTextId !== null
  }
}

/**
 * Puts the document back as it was before a failed edit, keeping the selection the edit left
 * alone; false when that failed too, and the edit's step is then recorded instead, so what it did
 * stays undoable.
 */
function rollBack(ctx: EditorContext, graph: SceneGraph, change: DocumentChange): boolean {
  try {
    if (ctx.graph !== graph) {
      // The document the edit ran in is no longer shown, so only its graph goes back.
      applyDocumentChange(graph, change, 'before')
      return true
    }
    restoreDocumentChange(ctx, change, 'before', { keepSelection: true })
  } catch {
    return false
  }
  // The document is back where its history left it, so what follows the history, such as its
  // unsaved state, settles as after an undo.
  ctx.emitEditorEvent('history:changed')
  return true
}

function begin(ctx: EditorContext, options: RecordEditOptions, awaits = false) {
  const graph = ctx.graph
  const pageId = options.pageId ?? ctx.state.currentPageId
  const recorder = recordDocumentChange(graph, pageId)
  if (awaits) keepOpenRecorder(ctx, recorder)
  // A synchronous edit runs alone; one that awaits shares the document while it waits.
  const othersWrote = awaits ? watchOtherWrites(ctx) : () => false
  const finish = (threw: boolean) => {
    if (awaits) releaseOpenRecorder(ctx, recorder)
    const others = othersWrote()
    const change = recorder.finish()
    const empty = isEmptyDocumentChange(change)
    const refusal = !threw && !empty && options.verify ? options.verify(change) : null
    const failed = threw || refusal !== null
    if (
      failed &&
      options.rollbackOnThrow &&
      !empty &&
      !others &&
      options.canRollBack?.() !== false &&
      rollBack(ctx, graph, change)
    ) {
      options.onRecorded?.(unchanged(pageId))
      if (refusal) throw refusal
      return
    }
    // An edit that changed nothing, such as a read-only script, leaves no empty step behind.
    if (options.push !== false && !empty) {
      const entry = changeStep(ctx, options.label, change)
      if (ctx.graph !== graph) {
        // The document the edit began on was swapped away while it awaited: its step stays with
        // that document, and the one now open never carries an edit it did not see.
        ctx.parkStep(graph, entry)
      } else if (options.ownStep) ctx.undo.pushStep(entry)
      else ctx.undo.push(entry)
    }
    options.onRecorded?.(change)
  }
  return { finish, recorder }
}

/**
 * Runs a synchronous edit as one undo step of everything it changed in the document, also when
 * it throws part way, so what it did stays undoable, unless `rollbackOnThrow` puts it back. Its
 * step is recorded in the same task as its changes, as the document's unsaved state expects of an
 * edit, and joins a batch open around it.
 */
export function recordEdit<T>(ctx: EditorContext, options: RecordEditOptions, run: () => T): T {
  const { finish, recorder } = begin(ctx, options)
  let failed = true
  try {
    // An edit that awaits meanwhile keeps what this one changes out of its step.
    const result = withOpenEditsPaused(ctx, run, recorder)
    failed = false
    return result
  } finally {
    finish(failed)
  }
}

/**
 * Runs an edit that awaits before it finishes, such as an agent's tool call that loads fonts or
 * runs a layout, as one undo step. The edit stays open until its step is recorded, so the changes
 * it makes meanwhile count as its own rather than as edits outside the history. An edit made
 * elsewhere while it runs, such as the user's, lands in the same step: nothing tells whose write
 * is whose across an await. So `rollbackOnThrow` rolls back only an edit nothing else wrote
 * beside, as far as the history and `canRollBack` can tell, and otherwise records its step. An
 * edit that can compute first and apply in one go records only the apply with `recordEdit`
 * instead.
 */
export async function recordEditAsync<T>(
  ctx: EditorContext,
  options: RecordEditOptions,
  run: () => Promise<T>
): Promise<T> {
  // Capturing can throw; the edit opens only once it has, so a failure never leaves it open.
  const { finish } = begin(ctx, { ...options, ownStep: true }, true)
  const close = ctx.undo.openEdit()
  let failed = true
  try {
    const result = await run()
    failed = false
    return result
  } finally {
    try {
      finish(failed)
    } finally {
      close()
    }
  }
}
