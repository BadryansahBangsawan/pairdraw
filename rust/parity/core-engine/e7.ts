/**
 * Parity driver root for slice E7 of the Rust Core engine (`MAP.md` row 2.1): the variable and
 * design memory actions of the editor (`editor/variables.ts`, `editor/design-memory.ts`) on a real
 * headless TS `Editor`, chained after every E1 operation (`editor/ops.ts`). The Rust counterpart is
 * `rust/core-editor-e7-rs` on `rust/shared/core-editor` (`src/e7/`).
 *
 * Operations (each named after the editor method it calls, `editor` in front where the name is a
 * `SceneGraph` operation of slice S3 too). Collections, variables and modes are given whole, with
 * their ids, so scripts do not depend on generated ids:
 * - Collections: `editorAddCollection` (`collection`), `editorRenameCollection` (`id`, `name`),
 *   `editorRemoveCollection` (`id`).
 * - Variables: `editorAddVariable` (`variable`), `editorRemoveVariable` (`id`),
 *   `editorSetVariableOrder` (`collectionId`, `order`), `editorDuplicateVariable` (`id`, `name`),
 *   `editorRenameVariable` (`id`, `name`), `editorUpdateVariableValue` (`id`, `modeId`, `value`,
 *   `coalesceKey`), `editorUpdateVariableToken` (`id`, `patch`: `unit`, `expressions`, `scopes`,
 *   `codeSyntax`, `description`, `hiddenFromPublishing`; a key set to `{"$undefined":true}`
 *   clears the field).
 * - Modes: `editorAddMode` (`collectionId`, `name`), `editorRemoveMode`, `editorRenameMode`,
 *   `editorSetDefaultMode`, `editorDuplicateMode` (`collectionId`, `modeId`), `editorSetActiveMode`,
 *   `editorSetModeCondition` (`collectionId`, `modeId`, `condition`), `editorSetModeAttribute`
 *   (`collectionId`, `name`).
 * - `editorRefreshVariables` (`variables` or `subtrees`), `editorVariableCounts`.
 * - Design memory: `editorSetDesignMemory` (`memory`, `label`), `editorDesignMemory`.
 * - Lint: `lint` (`preset`, `rules`, `config`: `extends` and `rules` of severities or
 *   `{severity, options}` with number options, `rootIds`) runs `createLinter(..).lintGraph(graph)`
 *   and returns its messages with their undefined members left out.
 * - Icons: `editorSetIconColor` (`frameId`, and the colour as numbers `r`, `g`, `b`, `a`).
 *
 * Read the result with `variablesState` (slice S3), `editorState` and `editorView`.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  num,
  type Op,
  optionalText,
  text,
  textList
} from '../scene-graph/core.ts'
import { checkCollection, checkValue, checkVariable } from '../scene-graph/variables/check.ts'
import { createLinter } from '../../../packages/core/src/lint/linter.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

type LintRules = Record<string, string | { severity: string; options?: Record<string, number> }>

/** `config` of `lint`: `extends` (a preset id or a list of them) and `rules`, checked for shape. */
function lintConfig(op: Op): { extends?: string | string[]; rules?: LintRules } | undefined {
  const raw = decode(op.config)
  if (raw === undefined || raw === null) return undefined
  const bad = (what: string) => new InvalidOpError(`"config" ${what}`)
  if (typeof raw !== 'object' || Array.isArray(raw)) throw bad('must be an object')
  const config: { extends?: string | string[]; rules?: LintRules } = {}
  const given = Reflect.get(raw, 'extends')
  if (given !== undefined) {
    if (typeof given === 'string') config.extends = given
    else if (Array.isArray(given) && given.every((id) => typeof id === 'string'))
      config.extends = given
    else throw bad('.extends must be a string or a list of strings')
  }
  const rules = Reflect.get(raw, 'rules')
  if (rules !== undefined) {
    if (typeof rules !== 'object' || rules === null || Array.isArray(rules))
      throw bad('.rules must be an object')
    const checked: LintRules = {}
    for (const id of Object.keys(rules)) {
      const rule = Reflect.get(rules, id)
      if (typeof rule === 'string') {
        checked[id] = rule
        continue
      }
      if (typeof rule !== 'object' || rule === null || Array.isArray(rule))
        throw bad(`.rules.${id} must be a severity or an object`)
      const severity = Reflect.get(rule, 'severity')
      if (typeof severity !== 'string') throw bad(`.rules.${id}.severity must be a string`)
      const options = Reflect.get(rule, 'options')
      if (options === undefined) {
        checked[id] = { severity }
        continue
      }
      if (typeof options !== 'object' || options === null || Array.isArray(options))
        throw bad(`.rules.${id}.options must be an object`)
      const numbers: Record<string, number> = {}
      for (const key of Object.keys(options)) {
        const value = Reflect.get(options, key)
        if (typeof value !== 'number') throw bad(`.rules.${id}.options.${key} must be a number`)
        numbers[key] = value
      }
      checked[id] = { severity, options: numbers }
    }
    config.rules = checked
  }
  return config
}

/** The `lint` operation: a run of the linter, its messages without their undefined members. */
function lintOp(op: Op, graph: SceneGraph): string {
  const preset = optionalText(op, 'preset')
  const rules = op.rules === undefined || op.rules === null ? undefined : textList(op, 'rules')
  const config = lintConfig(op)
  const rootIds = textList(op, 'rootIds')
  const linter = createLinter({
    ...(preset === undefined ? {} : { preset }),
    ...(rules === undefined ? {} : { rules }),
    ...(config === undefined ? {} : { config: config as never })
  })
  const result = linter.lintGraph(graph, rootIds)
  const messages = result.messages.map((message) => {
    const out: Record<string, unknown> = {
      ruleId: message.ruleId,
      severity: message.severity,
      message: message.message,
      nodeId: message.nodeId,
      nodeName: message.nodeName,
      nodePath: message.nodePath
    }
    for (const key of ['suggest', 'data', 'fix', 'suggestions'] as const)
      if (message[key] !== undefined) out[key] = message[key]
    return out
  })
  return encode({
    messages,
    errorCount: result.errorCount,
    warningCount: result.warningCount,
    infoCount: result.infoCount
  })
}

/** `patch` of `updateVariableToken`: only the six token fields, each of the type it holds. */
function tokenPatch(op: Op): Record<string, unknown> {
  const raw = decode(op.patch)
  const bad = (what: string) => new InvalidOpError(`"patch" ${what}`)
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) throw bad('must be an object')
  const patch: Record<string, unknown> = {}
  for (const key of Object.keys(raw)) {
    const value: unknown = Reflect.get(raw, key)
    switch (key) {
      case 'unit':
      case 'description':
        if (value !== undefined && typeof value !== 'string')
          throw bad(`.${key} must be a string or undefined`)
        break
      case 'scopes':
        if (value !== undefined && !Array.isArray(value))
          throw bad('.scopes must be a list or undefined')
        break
      case 'expressions':
      case 'codeSyntax':
        if (
          value !== undefined &&
          (typeof value !== 'object' || value === null || Array.isArray(value))
        )
          throw bad(`.${key} must be an object or undefined`)
        break
      case 'hiddenFromPublishing':
        if (typeof value !== 'boolean') throw bad('.hiddenFromPublishing must be a boolean')
        break
      default:
        throw bad(`.${key} is not a token field`)
    }
    patch[key] = value
  }
  return patch
}

/** The scope `refreshVariables` takes: `variables` or `subtrees`. */
function bindingScope(op: Op): { variables: string[] } | { subtrees: string[] } {
  if (op.variables !== undefined && op.subtrees !== undefined)
    throw new InvalidOpError('give "variables" or "subtrees", not both')
  if (op.subtrees !== undefined) return { subtrees: textList(op, 'subtrees') }
  return { variables: textList(op, 'variables') }
}

const e7Ops: SliceOps = (name, op, run) => {
  switch (name) {
    case 'editorAddCollection': {
      const collection = checkCollection(decode(op.collection))
      editorOf(run.graph).editor.addCollection(collection)
      return encode(undefined)
    }
    case 'editorRenameCollection': {
      const id = text(op, 'id')
      const newName = text(op, 'name')
      editorOf(run.graph).editor.renameCollection(id, newName)
      return encode(undefined)
    }
    case 'editorRemoveCollection': {
      const id = text(op, 'id')
      editorOf(run.graph).editor.removeCollection(id)
      return encode(undefined)
    }
    case 'editorAddVariable': {
      const variable = checkVariable(decode(op.variable))
      editorOf(run.graph).editor.addVariable(variable)
      return encode(undefined)
    }
    case 'editorRemoveVariable': {
      const id = text(op, 'id')
      editorOf(run.graph).editor.removeVariable(id)
      return encode(undefined)
    }
    case 'editorSetVariableOrder': {
      const collectionId = text(op, 'collectionId')
      const order = textList(op, 'order')
      editorOf(run.graph).editor.setVariableOrder(collectionId, order)
      return encode(undefined)
    }
    case 'editorDuplicateVariable': {
      const id = text(op, 'id')
      const newName = text(op, 'name')
      return encode(editorOf(run.graph).editor.duplicateVariable(id, newName))
    }
    case 'editorRenameVariable': {
      const id = text(op, 'id')
      const newName = text(op, 'name')
      editorOf(run.graph).editor.renameVariable(id, newName)
      return encode(undefined)
    }
    case 'editorAddMode': {
      const collectionId = text(op, 'collectionId')
      const modeName = optionalText(op, 'name')
      return encode(editorOf(run.graph).editor.addMode(collectionId, modeName))
    }
    case 'editorRemoveMode': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      editorOf(run.graph).editor.removeMode(collectionId, modeId)
      return encode(undefined)
    }
    case 'editorRenameMode': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      const newName = text(op, 'name')
      editorOf(run.graph).editor.renameMode(collectionId, modeId, newName)
      return encode(undefined)
    }
    case 'editorSetDefaultMode': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      editorOf(run.graph).editor.setDefaultMode(collectionId, modeId)
      return encode(undefined)
    }
    case 'editorDuplicateMode': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      return encode(editorOf(run.graph).editor.duplicateMode(collectionId, modeId))
    }
    case 'editorSetActiveMode': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      editorOf(run.graph).editor.setActiveMode(collectionId, modeId)
      return encode(undefined)
    }
    case 'editorUpdateVariableValue': {
      const id = text(op, 'id')
      const modeId = text(op, 'modeId')
      const value = checkValue(decode(op.value), '(value)')
      const coalesceKey = optionalText(op, 'coalesceKey')
      editorOf(run.graph).editor.updateVariableValue(id, modeId, value, coalesceKey)
      return encode(undefined)
    }
    case 'editorUpdateVariableToken': {
      const id = text(op, 'id')
      const patch = tokenPatch(op)
      editorOf(run.graph).editor.updateVariableToken(id, patch)
      return encode(undefined)
    }
    case 'editorSetModeCondition': {
      const collectionId = text(op, 'collectionId')
      const modeId = text(op, 'modeId')
      const condition = optionalText(op, 'condition')
      editorOf(run.graph).editor.setModeCondition(collectionId, modeId, condition)
      return encode(undefined)
    }
    case 'editorSetModeAttribute': {
      const collectionId = text(op, 'collectionId')
      const attribute = optionalText(op, 'name')
      editorOf(run.graph).editor.setModeAttribute(collectionId, attribute)
      return encode(undefined)
    }
    case 'editorRefreshVariables': {
      const scope = bindingScope(op)
      editorOf(run.graph).editor.refreshVariables(scope)
      return encode(undefined)
    }
    case 'editorVariableCounts': {
      const e = editorOf(run.graph).editor
      return encode([e.getCollectionCount(), e.getVariableCount()])
    }
    case 'editorSetDesignMemory': {
      const raw = decode(op.memory)
      if (raw !== null && (typeof raw !== 'object' || Array.isArray(raw)))
        throw new InvalidOpError('"memory" must be an object or null')
      const label = optionalText(op, 'label')
      const memory = raw as Parameters<
        ReturnType<typeof editorOf>['editor']['setDesignMemory']
      >[0]
      const e = editorOf(run.graph).editor
      if (label === undefined) e.setDesignMemory(memory)
      else e.setDesignMemory(memory, label)
      return encode(undefined)
    }
    case 'lint':
      return lintOp(op, run.graph)
    case 'editorSetIconColor': {
      const frameId = text(op, 'frameId')
      const color = { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
      editorOf(run.graph).editor.setIconColor(frameId, color)
      return encode(undefined)
    }
    case 'editorDesignMemory':
      return encode(editorOf(run.graph).editor.designMemory() ?? undefined)
    default:
      return undefined
  }
}

/** Runs `script` with the E1 and E7 editor operations on a fresh graph. */
export function runEditorE7Script(script: string): string {
  return runEditorScriptWith(script, e7Ops)
}
