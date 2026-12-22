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
 * - Styles (`editor/styles.ts`): `editorCreateStyleFromSelection` (`kind`, `name`) returns the new
 *   style node's id or null, `editorCanCreateStyle` (`kind`), `editorUpdateSharedStyle` (`styleId`,
 *   `kind`, `changes`) returns `{styleId, layerIds}` or null; `kind` is fill, stroke, text, effect
 *   or grid. Style source ids come from `crypto.randomUUID`, which each script runs with stubbed to
 *   a counter, as `e5.ts` does.
 * - Design tokens: `editorUnlinkTokenSource` (`id`); the import and sync read files (slice E9).
 * - Lint fixes: `editorApplyLintFixes` (`requests`, a list of `{nodeId, fix}`) returns how many
 *   applied. A fix is `{kind: 'set', changes}` with numbers for the fields `SET_FIELDS` names,
 *   `{kind: 'bind-variable', path, variableId}` on a paint colour or a number field a lint rule
 *   binds, `{kind: 'convert-to-frame'}` or `{kind: 'delete'}`; anything else is refused.
 *
 * Read the result with `variablesState` (slice S3), `editorState` and `editorView`.
 */
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { NodeType, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import * as v from 'valibot'
import { createEditor, type Editor } from '../../../packages/core/src/editor/create.ts'
import type { IconProvider } from '../../../packages/core/src/icons/provider.ts'
import { placeIcon, swapIcon } from '../../../packages/core/src/icons/render.ts'
import type { IconData } from '../../../packages/core/src/icons/types.ts'
import type { IconOptions } from '../../../packages/scene-graph/src/icons/schema.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import { encodeNode, InvalidOpError, nodeFields, num, type Op, optionalBool, optionalText, text, textList } from '../scene-graph/core.ts'
import { canonicalNodeFields } from '../scene-graph/types/check.ts'
import { iconTableProblem } from './editor/ops.ts'
import { checkCollection, checkValue, checkVariable } from '../scene-graph/variables/check.ts'
import type { LintFixRequest } from '../../../packages/core/src/lint/fixes.ts'
import { createLinter } from '../../../packages/core/src/lint/linter.ts'
import { checkDesignValues } from '../../../packages/core/src/design-memory/check.ts'
import { describeDesignMemory } from '../../../packages/core/src/design-memory/describe.ts'
import { currentDesignRules } from '../../../packages/core/src/design-memory/document.ts'
import { cachedDesignMemory } from '../../../packages/scene-graph/src/design-memory/model.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

type LintRules = Record<string, string | { severity: string; options?: Record<string, number> }>

/** `editorCreate`'s icon `name`, from the driver's table. */
function iconData(icons: Record<string, unknown>, name: string): IconData {
  const icon = icons[name]
  if (icon === undefined || typeof icon !== 'object' || icon === null)
    throw new InvalidOpError(`unknown icon "${name}"`)
  return icon as IconData
}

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
    case 'editorPlaceIcon': {
      const editorRun = editorOf(run.graph)
      const name = text(op, 'name')
      const icon = iconData(editorRun.icons, name)
      const color = { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
      const overrides = op.overrides === undefined ? undefined : (op.overrides as Partial<SceneNode>)
      const identity = optionalBool(op, 'identity') ?? true
      const frame = placeIcon(run.graph, text(op, 'parentId'), icon, {
        size: num(op, 'size'),
        color,
        overrides,
        identity
      })
      return encodeNode(frame)
    }
    case 'editorSwapIcon': {
      const editorRun = editorOf(run.graph)
      const name = text(op, 'name')
      const icon = iconData(editorRun.icons, name)
      const frameId = text(op, 'frameId')
      swapIcon(run.graph, frameId, icon)
      const frame = run.graph.getNode(frameId)
      if (!frame) throw new InvalidOpError(`Icon frame "${frameId}" not found`)
      return encodeNode(frame)
    }
    case 'editorDetachIcon': {
      editorOf(run.graph).editor.detachIcon(text(op, 'frameId'))
      return encode(undefined)
    }
    case 'editorSetIconColor': {
      const frameId = text(op, 'frameId')
      const color = { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
      editorOf(run.graph).editor.setIconColor(frameId, color)
      return encode(undefined)
    }
    case 'editorDesignMemory':
      return encode(editorOf(run.graph).editor.designMemory() ?? undefined)
    case 'designMemoryDescribe': {
      const limit = op.limit === undefined ? undefined : num(op, 'limit')
      return encode(describeDesignMemory(run.graph, limit) ?? undefined)
    }
    case 'designMemoryCheck': {
      const memory = cachedDesignMemory(run.graph)
      if (!memory)
        throw new InvalidOpError('This document has no design memory; the person creates one in the Design panel with nothing selected.')
      const rules = currentDesignRules(run.graph, memory)
      return encode(checkDesignValues(rules, op.proposal as Parameters<typeof checkDesignValues>[1]))
    }
    case 'editorCreateStyleFromSelection': {
      const kind = styleKind(op)
      const name = text(op, 'name')
      return encode(editorOf(run.graph).editor.createStyleFromSelection(kind, name)?.id ?? null)
    }
    case 'editorCanCreateStyle': {
      const kind = styleKind(op)
      return encode(editorOf(run.graph).editor.canCreateStyle(kind))
    }
    case 'editorUpdateSharedStyle': {
      const styleId = text(op, 'styleId')
      const kind = styleKind(op)
      const changes = nodeFields(op, 'changes')
      return encode(editorOf(run.graph).editor.updateSharedStyle(styleId, kind, changes))
    }
    case 'editorApplyLintFixes': {
      const requests = lintFixRequests(op)
      return encode(editorOf(run.graph).editor.applyLintFixes(requests))
    }
    case 'editorUnlinkTokenSource': {
      const id = text(op, 'id')
      editorOf(run.graph).editor.unlinkTokenSource(id)
      return encode(undefined)
    }
    default:
      return undefined
  }
}

/** The fields a `set` lint fix may write. */
const SET_FIELDS = [
  'x',
  'y',
  'width',
  'height',
  'itemSpacing',
  'counterAxisSpacing',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'cornerRadius',
  'fontSize'
]
/** The number fields a `bind-variable` lint fix may bind. */
const BIND_FIELDS = [
  'cornerRadius',
  'itemSpacing',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'fontSize'
]

const isPlainObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** `requests` of `editorApplyLintFixes`. */
function lintFixRequests(op: Op): LintFixRequest[] {
  const raw = op.requests
  // A value that is not a list reads as a list of one item that is not a fix.
  const items: unknown[] = Array.isArray(raw) ? raw : [null]
  return items.map(lintFixRequest)
}

/** One item of `requests`: `{nodeId, fix}` with a fix lint can apply. */
function lintFixRequest(item: unknown): LintFixRequest {
  if (!isPlainObject(item)) throw new InvalidOpError('"requests" must be a list of lint fixes')
  const { nodeId, fix } = item
  if (typeof nodeId !== 'string' || !isPlainObject(fix)) throw new InvalidOpError('"requests" must be a list of lint fixes')
  switch (fix.kind) {
    case 'set': {
      const changes = fix.changes
      if (!isPlainObject(changes)) throw new InvalidOpError('"requests" must be a list of lint fixes')
      for (const [key, value] of Object.entries(changes))
        if (!SET_FIELDS.includes(key) || typeof value !== 'number') throw new InvalidOpError('"requests" must be a list of lint fixes')
      return {
        nodeId,
        fix: { kind: 'set', changes: changes as Extract<LintFixRequest['fix'], { kind: 'set' }>['changes'] }
      }
    }
    case 'bind-variable': {
      const { path, variableId } = fix
      if (typeof path !== 'string' || typeof variableId !== 'string') throw new InvalidOpError('"requests" must be a list of lint fixes')
      if (!/^(fills|strokes)\/[0-9]+\/color$/.test(path) && !BIND_FIELDS.includes(path)) throw new InvalidOpError('"requests" must be a list of lint fixes')
      return { nodeId, fix: { kind: 'bind-variable', path, variableId, variableName: '' } }
    }
    case 'convert-to-frame':
      return { nodeId, fix: { kind: 'convert-to-frame' } }
    case 'delete':
      return { nodeId, fix: { kind: 'delete' } }
    default:
      throw new InvalidOpError('"requests" must be a list of lint fixes')
  }
}

const STYLE_KINDS = ['fill', 'stroke', 'text', 'effect', 'grid'] as const

/** `kind` of a style operation. */
function styleKind(op: Op): (typeof STYLE_KINDS)[number] {
  const kind = text(op, 'kind')
  const known = STYLE_KINDS.find((entry) => entry === kind)
  if (known === undefined)
    throw new InvalidOpError('"kind" must be one of fill, stroke, text, effect, grid')
  return known
}

/** `crypto.randomUUID` as a counter: the n-th call returns n as the last twelve digits. */
function withCountedUuids<T>(run: () => T): T {
  const original = Object.getOwnPropertyDescriptor(globalThis.crypto, 'randomUUID')
  let count = 0
  const counted = () => {
    count += 1
    return `00000000-0000-4000-8000-${String(count).padStart(12, '0')}` as `${string}-${string}-${string}-${string}-${string}`
  }
  Object.defineProperty(globalThis.crypto, 'randomUUID', {
    value: counted,
    configurable: true,
    writable: true
  })
  try {
    return run()
  } finally {
    if (original) Object.defineProperty(globalThis.crypto, 'randomUUID', original)
    else Reflect.deleteProperty(globalThis.crypto, 'randomUUID')
  }
}

/** Runs `script` with the E1 and E7 editor operations on a fresh graph. */
export function runEditorE7Script(script: string): string {
  return withCountedUuids(() => runEditorScriptWith(script, e7Ops))
}

/** One async icon-action script: the same op set as `Run`'s, with the icon actions awaited. */
async function runIconScript(script: unknown[]): Promise<string> {
  const queue: Editor[] = []
  const results: string[] = []
  const events: string[] = []
  let counter = 0
  const g = new SceneGraph(() => `0:${++counter}`)
  const flags = (): string =>
    [
      g.isApplyingLayout ? 'L' : '',
      g.isApplyingDerivedLayout ? 'D' : '',
      g.isApplyingImportedState ? 'I' : '',
      g.isApplyingComponentDerived ? 'C' : '',
      g.isPreservingSourceMetadata ? 'S' : ''
    ].join('')
  const deliver = (listener: string, event: string, args: string[]): void => {
    events.push(`[${[encode(listener), encode(event), encode(flags()), ...args].join(',')}]`)
  }
  g.onNodeEvents({
    created: (node) => deliver('main', 'created', [encodeNode(node)]),
    updated: (id, changes) => deliver('main', 'updated', [encode(id), canonicalNodeFields(changes)]),
    previewUpdated: (id, changes) =>
      deliver('main', 'previewUpdated', [encode(id), canonicalNodeFields(changes)]),
    deleted: (id, parentId) => deliver('main', 'deleted', [encode(id), encode(parentId)]),
    reparented: (id, oldParent, newParent) =>
      deliver('main', 'reparented', [encode(id), encode(oldParent), encode(newParent)]),
    reordered: (id, parentId, index, previousParent) =>
      deliver('main', 'reordered', [encode(id), encode(parentId), encode(index), encode(previousParent)])
  })
  g.observeNodeChanges({
    before: (node) => deliver('recorder', 'before', [encodeNode(node)]),
    created: (node) => deliver('recorder', 'created', [encode(node.id)])
  })

  interface EditorRun {
    editor: Editor
    selections: string[]
    historyChanges: number
  }
  let run: EditorRun | null = null

  const providerOf = (table: Record<string, unknown>): IconProvider => ({
    async icons(names, _size, options) {
      const found = new Map<string, IconData>()
      for (const name of names) {
        const icon = table[name]
        if (icon === undefined || typeof icon !== 'object' || icon === null) continue
        const data = icon as IconData
        if (data.options !== undefined && data.options !== null && options !== undefined) {
          found.set(name, { ...data, options: { ...data.options, ...options } })
        } else {
          found.set(name, data)
        }
      }
      return found
    },
    async previews() {
      return new Map<string, string>()
    },
    async search() {
      return { icons: [], total: 0, collections: {} }
    },
    async collections() {
      return []
    },
    async browse() {
      return []
    }
  })

  const nodeTypes: Record<string, true> = {
    CANVAS: true,
    FRAME: true,
    RECTANGLE: true,
    ROUNDED_RECTANGLE: true,
    ELLIPSE: true,
    TEXT: true,
    LINE: true,
    STAR: true,
    POLYGON: true,
    VECTOR: true,
    BOOLEAN_OPERATION: true,
    GROUP: true,
    SECTION: true,
    COMPONENT: true,
    COMPONENT_SET: true,
    INSTANCE: true,
    CONNECTOR: true,
    SHAPE_WITH_TEXT: true,
    STICKY: true,
    SLICE: true,
    SCRIPT: true
  }

  const optionalColor = (op: Op): { r: number; g: number; b: number; a: number } | undefined => {
    if (op.r === undefined) {
      for (const key of ['g', 'b', 'a']) {
        if (op[key] !== undefined) throw new InvalidOpError(`"${key}" given without "r"`)
      }
      return undefined
    }
    return { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
  }
  const editorOfRun = (): EditorRun => {
    if (run === null) throw new InvalidOpError('no editor')
    return run
  }

  const apply = async (raw: unknown): Promise<string> => {
    if (typeof raw !== 'object' || raw === null || Array.isArray(raw))
      throw new InvalidOpError('an operation must be an object')
    const op = raw as Op
    const name = op.op
    if (typeof name !== 'string') throw new InvalidOpError('unknown operation')
    switch (name) {
      case 'editorCreate': {
        if (run !== null) throw new InvalidOpError('editor already exists')
        if (op.icons !== undefined && (typeof op.icons !== 'object' || op.icons === null || Array.isArray(op.icons)))
          throw new InvalidOpError('"icons" must be an object')
        const table = (op.icons as Record<string, unknown> | undefined) ?? {}
        const problem = iconTableProblem(table)
        if (problem?.startsWith('InvalidField: ')) {
          const error = new Error(problem.slice('InvalidField: '.length))
          error.name = 'InvalidField'
          throw error
        }
        if (problem !== null) throw new InvalidOpError(problem)
        const editor = createEditor({ graph: g, icons: providerOf(table) })
        const created: EditorRun = { editor, selections: [], historyChanges: 0 }
        editor.onEditorEvent('selection:changed', (selected, previous) => {
          created.selections.push(encode([selected, previous]))
        })
        editor.onEditorEvent('history:changed', () => {
          created.historyChanges++
        })
        run = created
        queue.push(editor)
        return encode(undefined)
      }
      case 'createNode': {
        const type = text(op, 'type')
        if (nodeTypes[type] !== true) throw new InvalidOpError('unsupported node type')
        return encode(
          g.createNode(type as NodeType, text(op, 'parent'), nodeFields(op, 'overrides')).id
        )
      }
      case 'getNode': {
        const node = g.getNode(text(op, 'id'))
        return node ? encodeNode(node) : encode(undefined)
      }
      case 'updateNode':
        g.updateNode(text(op, 'id'), nodeFields(op, 'changes'))
        return encode(undefined)
      case 'getChildren':
        return encode(g.getChildren(text(op, 'id')).map((node) => node.id))
      case 'select':
        editorOfRun().editor.select(textList(op, 'ids'), optionalBool(op, 'additive') ?? false)
        return encode(undefined)
      case 'clearSelection':
        editorOfRun().editor.clearSelection()
        return encode(undefined)
      case 'enterContainer':
        editorOfRun().editor.enterContainer(text(op, 'id'))
        return encode(undefined)
      case 'exitContainer':
        editorOfRun().editor.exitContainer()
        return encode(undefined)
      case 'setViewport': {
        const e = editorOfRun().editor
        e.state.panX = num(op, 'panX')
        e.state.panY = num(op, 'panY')
        e.state.zoom = num(op, 'zoom')
        return encode(undefined)
      }
      case 'undoAction':
        editorOfRun().editor.undoAction()
        return encode(undefined)
      case 'redoAction':
        editorOfRun().editor.redoAction()
        return encode(undefined)
      case 'editorState': {
        const e = editorOfRun().editor
        const current = editorOfRun()
        return `{"canRedo":${encode(e.undo.canRedo)},"canUndo":${encode(e.undo.canUndo)},"currentPageId":${encode(e.state.currentPageId)},"enteredContainerId":${encode(e.state.enteredContainerId)},"historyChanges":${current.historyChanges},"redoLabel":${encode(e.undo.redoLabel)},"selectedIds":${encode([...e.state.selectedIds])},"undoLabel":${encode(e.undo.undoLabel)}}`
      }
      case 'editorEvents': {
        const drained = editorOfRun().selections.splice(0)
        return `[${drained.join(',')}]`
      }
      case 'editorInsertIcon': {
        const e = editorOfRun().editor
        const name = text(op, 'name')
        const color = optionalColor(op)
        return encode(await e.insertIcon(name, color))
      }
      case 'editorSwapIconGlyph': {
        const e = editorOfRun().editor
        await e.swapIconGlyph(text(op, 'frameId'), text(op, 'name'))
        return encode(undefined)
      }
      case 'editorResetIcon': {
        const e = editorOfRun().editor
        await e.resetIcon(text(op, 'frameId'))
        return encode(undefined)
      }
      case 'editorSetIconOptions': {
        const e = editorOfRun().editor
        const frameId = text(op, 'frameId')
        const rawOptions = op.options
        if (typeof rawOptions !== 'object' || rawOptions === null || Array.isArray(rawOptions))
          throw new InvalidOpError('"options" must be an object')
        await e.setIconOptions(frameId, rawOptions as IconOptions)
        return encode(undefined)
      }
      default:
        throw new InvalidOpError('unknown operation')
    }
  }

  for (const op of script) {
    try {
      results.push(`{"ok":${await apply(op)}}`)
    } catch (error) {
      const message =
        error instanceof Error ? `${error.name}: ${error.message}` : String(error)
      results.push(`{"error":${JSON.stringify(message)}}`)
    }
  }
  for (const editor of queue.splice(0)) editor.dispose()
  const state = encode({
    positionPreviewVersion: g.positionPreviewVersion,
    instanceIndex: g.instanceIndex,
    connectorIds: g.connectorIds
  })
  const nodes = [...g.nodes.values()].map(encodeNode)
  return `{"results":[${results.join(',')}],"events":[${events.join(',')}],"rootId":${encode(g.rootId)},"state":${state},"nodes":[${nodes.join(',')}]}`
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

/**
 * Runs an icon-action script (`editorInsertIcon`, `editorSwapIconGlyph`, `editorResetIcon`,
 * `editorSetIconOptions`, and E1 ops) on a fresh graph, awaiting the real `createIconActions`.
 */
export async function runEditorIconScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  return runIconScript(parsed.output)
}
