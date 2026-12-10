/**
 * Parity driver for slice S7 of the Rust SceneGraph (history): every S1 operation (`core.ts`) and
 * the S3 variable operations (`variables.ts`), plus an `UndoManager` (`undo.ts`) and the
 * mutation-impact recorders (`mutation-impact.ts`) on the script's graph. The Rust counterpart is
 * `rust/sg-history-graph-rs`.
 *
 * - An undo entry is `{label, forward: [ops], inverse: [ops], coalesceKey?, name?}`: running a
 *   side runs its nested operations as a scope does, and `name` lets later operations find the
 *   entry (`undoStateOf`, `undoPeek`). The manager is made by `undoCreate` (`limit`, and `marks`
 *   to take the graph's edited-field marks); `onChange` calls are counted.
 * - Settling hooks (`undoOnBeforeHistory`) run their nested operations; open edits and parked
 *   histories are kept by name.
 * - A mutation-impact recorder (`impactStart`) records until `impactStop`; `impactPause` sets what
 *   its `shouldRecord` answers.
 *
 * Not here: `collectSceneMutation` (async: it unbinds after the script ends), the checkpoints
 * (`checkpoint.ts`) and the graph transfer (`transfer/`).
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  createSceneMutationImpact,
  mutationLayoutScopeIds,
  recordSceneMutations,
  type SceneMutationImpact
} from '../../../packages/scene-graph/src/mutation-impact.ts'
import { type UndoEntry, type UndoHistory, UndoManager } from '../../../packages/scene-graph/src/undo.ts'
import { encode } from './core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  opList,
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  type ScriptRun,
  text
} from './core.ts'
import { variableOps } from './variables.ts'

interface Recorder {
  impact: SceneMutationImpact
  unbind: () => void
  paused: boolean
}

interface HistoryState {
  manager: UndoManager | null
  changes: number
  names: Map<string, UndoEntry>
  entryNames: Map<UndoEntry, string>
  parked: Map<string, UndoHistory>
  edits: Map<string, () => void>
  hooks: Map<string, () => void>
  recorders: Map<string, Recorder>
}

const states = new WeakMap<SceneGraph, HistoryState>()

function stateOf(graph: SceneGraph): HistoryState {
  let state = states.get(graph)
  if (!state) {
    state = {
      manager: null,
      changes: 0,
      names: new Map(),
      entryNames: new Map(),
      parked: new Map(),
      edits: new Map(),
      hooks: new Map(),
      recorders: new Map()
    }
    states.set(graph, state)
  }
  return state
}

function managerOf(state: HistoryState): UndoManager {
  if (!state.manager) throw new InvalidOpError('no undo manager')
  return state.manager
}

function objectField(op: Op, key: string): Op {
  const value = op[key]
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new InvalidOpError(`"${key}" must be an object`)
  return { ...value }
}

/** The entry an op carries in `entry`, its sides running nested operations. */
function entryOf(state: HistoryState, op: Op, run: ScriptRun): UndoEntry {
  const given = objectField(op, 'entry')
  const label = text(given, 'label')
  const forward = opList({ ops: given.forward })
  const inverse = opList({ ops: given.inverse })
  const coalesceKey = optionalText(given, 'coalesceKey')
  const name = optionalText(given, 'name')
  const entry: UndoEntry = {
    label,
    forward: () => run.runNested(forward),
    inverse: () => run.runNested(inverse),
    ...(coalesceKey === undefined ? {} : { coalesceKey })
  }
  if (name !== undefined) {
    state.names.set(name, entry)
    state.entryNames.set(entry, name)
  }
  return entry
}

function named<T>(map: Map<string, T>, op: Op, what: string): T {
  const found = map.get(text(op, 'name'))
  if (found === undefined) throw new InvalidOpError(`no such ${what}`)
  return found
}

function peeked(state: HistoryState, entry: UndoEntry | undefined): string {
  if (!entry) return 'null'
  return encode([entry.label, state.entryNames.get(entry) ?? null, entry.coalesceKey ?? null])
}

function recorderList(impact: SceneMutationImpact): string {
  return encode([
    [...impact.changedNodeIds],
    [...impact.previousParentIds],
    [...impact.currentParentIds],
    [...impact.createdNodeIds],
    [...impact.deletedNodeIds]
  ])
}

// eslint-disable-next-line complexity -- one case per operation
const historyOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  const state = stateOf(g)
  switch (name) {
    case 'undoCreate': {
      const limit = optionalNum(op, 'limit')
      const marks = optionalBool(op, 'marks') ?? false
      if (state.manager) throw new InvalidOpError('undo manager already exists')
      state.manager = new UndoManager({
        ...(limit === undefined ? {} : { limit }),
        onChange: () => {
          state.changes++
        },
        ...(marks
          ? {
              marks: {
                take: () => g.takeSourceMarks(),
                add: (id: string, fields: readonly string[]) => g.addSourceMarks(id, fields),
                remove: (id: string, fields: readonly string[]) => g.removeSourceMarks(id, fields),
                preserve: (replay: () => void) => {
                  g.preserveSourceMetadataDuring(replay)
                }
              }
            }
          : {})
      })
      return encode(undefined)
    }
    case 'undoExecute':
    case 'undoApply': {
      const manager = managerOf(state)
      manager.execute(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoPush':
    case 'undoRecord': {
      const manager = managerOf(state)
      manager.record(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoPushStep': {
      const manager = managerOf(state)
      manager.pushStep(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoUndo':
      return encode(managerOf(state).undo())
    case 'undoRedo':
      return encode(managerOf(state).redo())
    case 'undoBeginBatch': {
      const manager = managerOf(state)
      manager.beginBatch(text(op, 'label'), optionalText(op, 'coalesceKey'))
      return encode(undefined)
    }
    case 'undoCommitBatch':
      managerOf(state).commitBatch()
      return encode(undefined)
    case 'undoRollbackBatch':
      managerOf(state).rollbackBatch()
      return encode(undefined)
    case 'undoDiscardBatches':
      managerOf(state).discardBatches()
      return encode(undefined)
    case 'undoRunBatch': {
      const manager = managerOf(state)
      const label = text(op, 'label')
      const ops = opList(op)
      const coalesceKey = optionalText(op, 'coalesceKey')
      manager.runBatch(label, () => run.runNested(ops), coalesceKey)
      return encode(undefined)
    }
    case 'undoClear':
      managerOf(state).clear()
      return encode(undefined)
    case 'undoTakeHistory': {
      const manager = managerOf(state)
      state.parked.set(text(op, 'name'), manager.takeHistory())
      return encode(undefined)
    }
    case 'undoAdoptHistory': {
      const manager = managerOf(state)
      const parked = op.name === undefined ? undefined : named(state.parked, op, 'history')
      manager.adoptHistory(parked)
      return encode(undefined)
    }
    case 'undoPushIntoParked': {
      const manager = managerOf(state)
      const parked = named(state.parked, op, 'history')
      state.parked.set(text(op, 'name'), manager.pushIntoParked(parked, entryOf(state, op, run)))
      return encode(undefined)
    }
    case 'undoParked': {
      const parked = named(state.parked, op, 'history')
      return encode([parked.undo.map((entry) => entry.label), parked.redo.map((entry) => entry.label)])
    }
    case 'undoExtendLastStep': {
      const manager = managerOf(state)
      return encode(manager.extendLastStep(entryOf(state, op, run)))
    }
    case 'undoOpenEdit': {
      const manager = managerOf(state)
      const editName = text(op, 'name')
      if (state.edits.has(editName)) throw new InvalidOpError(`edit "${editName}" already exists`)
      state.edits.set(editName, manager.openEdit())
      return encode(undefined)
    }
    case 'undoCloseEdit':
      named(state.edits, op, 'edit')()
      return encode(undefined)
    case 'undoOnBeforeHistory': {
      const manager = managerOf(state)
      const hookName = text(op, 'name')
      const ops = opList(op)
      if (state.hooks.has(hookName)) throw new InvalidOpError(`hook "${hookName}" already exists`)
      state.hooks.set(hookName, manager.onBeforeHistory(() => run.runNested(ops)))
      return encode(undefined)
    }
    case 'undoOffBeforeHistory': {
      const off = named(state.hooks, op, 'hook')
      state.hooks.delete(text(op, 'name'))
      off()
      return encode(undefined)
    }
    case 'undoState': {
      const manager = managerOf(state)
      return `{"canRedo":${encode(manager.canRedo)},"canUndo":${encode(manager.canUndo)},"changes":${state.changes},"isBatching":${encode(manager.isBatching)},"isRecording":${encode(manager.isRecording)},"isReplaying":${encode(manager.isReplaying)},"redoLabel":${encode(manager.redoLabel)},"undoLabel":${encode(manager.undoLabel)}}`
    }
    case 'undoPeek': {
      const manager = managerOf(state)
      const depth = optionalNum(op, 'depth')
      const redo = optionalBool(op, 'redo') ?? false
      return peeked(state, redo ? manager.peekRedo(depth) : manager.peekUndo(depth))
    }
    case 'undoStateOf': {
      const manager = managerOf(state)
      return encode(manager.stateOf(named(state.names, op, 'entry')))
    }
    // mutation-impact.ts
    case 'impactStart': {
      const recorderName = text(op, 'name')
      if (state.recorders.has(recorderName)) throw new InvalidOpError(`recorder "${recorderName}" already exists`)
      const recorder: Recorder = { impact: createSceneMutationImpact(), unbind: () => undefined, paused: false }
      recorder.unbind = recordSceneMutations(g, recorder.impact, () => !recorder.paused)
      state.recorders.set(recorderName, recorder)
      return encode(undefined)
    }
    case 'impactPause': {
      const recorder = named(state.recorders, op, 'recorder')
      recorder.paused = optionalBool(op, 'paused') ?? true
      return encode(undefined)
    }
    case 'impactStop':
      named(state.recorders, op, 'recorder').unbind()
      return encode(undefined)
    case 'impactRead':
      return recorderList(named(state.recorders, op, 'recorder').impact)
    case 'impactLayoutScope':
      return encode(mutationLayoutScopeIds(named(state.recorders, op, 'recorder').impact))
    default:
      return variableOps(name, op, run)
  }
}

/** Runs `script` with the S1, S3 and S7 operations on a fresh graph; see the file comment. */
export function runHistoryScript(script: string): string {
  return runGraphScriptWith(script, historyOps)
}
