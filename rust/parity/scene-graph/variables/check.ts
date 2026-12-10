/**
 * The S3 driver's checker and canonical text for variables and collections (ADR-029), mirrored by
 * `rust/shared/scene-graph/src/scene/variables/model.rs`.
 *
 * Errors: `InvalidVariable: <path>: expected <type>`, `... unknown field` or `... missing`, for the
 * first problem in JS key order, then missing required members in declaration order. Paths read
 * `(variable).valuesByMode["m"]`, `(collection).modes[0].name`; an unknown key is always quoted.
 *
 * A value is a literal (`Color | number | string | boolean`) or an alias; the expression forms
 * need the formula evaluator, which S3 does not port, so the checker refuses them. Optional
 * members the graph never reads (`scopes`, `codeSyntax`, ...) are admitted by name, any value.
 *
 * Canonical text: typed objects with their keys sorted by UTF-16 code units, `valuesByMode` in JS
 * key order, a color as `{"a","b","g","r"}`, the admitted extras as `encodeValue` writes them.
 */
import type { Color } from '../../../../packages/scene-graph/src/primitives/index.ts'
import type {
  VariableAlias,
  VariableFormulaNode,
  VariableFormulaOperator,
  Variable,
  VariableCollection,
  VariableCollectionMode,
  VariableType,
  VariableValue
} from '../../../../packages/scene-graph/src/types.ts'
import { encode } from '../core/codec.ts'
import {
  formulaArity,
  isFormulaOperator
} from '../../../../packages/scene-graph/src/variables/formula/signatures.ts'
import { MAX_FORMULA_DEPTH } from '../../../../packages/scene-graph/src/variables/formula/tree.ts'
import { encodeValue } from '../types/check.ts'
import { byUnits } from '../types/table.ts'

export class InvalidVariableError extends Error {
  override name = 'InvalidVariable'
}

const VARIABLE_TYPES: readonly string[] = ['COLOR', 'FLOAT', 'STRING', 'BOOLEAN']
const VARIABLE_REST = ['scopes', 'codeSyntax', 'unit', 'expressions', 'pluginData', 'key', 'version']
const COLLECTION_REST = ['modeAttribute', 'pluginData', 'key', 'version']

export function isVariableType(value: unknown): value is VariableType {
  return typeof value === 'string' && VARIABLE_TYPES.includes(value)
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null) return false
  const proto: unknown = Object.getPrototypeOf(value)
  return proto === Object.prototype || proto === null
}

const member = (path: string, name: string) => `${path}.${name}`
const entry = (path: string, key: string) => `${path}[${JSON.stringify(key)}]`
const fail = (path: string, problem: string): never => {
  throw new InvalidVariableError(`${path}: ${problem}`)
}
const expected = (path: string, desc: string): never => fail(path, `expected ${desc}`)

function string(value: unknown, path: string): string {
  return typeof value === 'string' ? value : expected(path, 'string')
}

function optionalString(value: unknown, path: string): void {
  if (value !== undefined) string(value, path)
}

function deleted(value: unknown, path: string): void {
  if (value !== undefined && value !== true) expected(path, 'true')
}

/** The plain object's members by name, when its keys are exactly `names`. */
function exactly(value: Record<string, unknown>, names: readonly string[]): unknown[] | undefined {
  const keys = Object.keys(value)
  if (keys.length !== names.length || !names.every((name) => Object.hasOwn(value, name)))
    return undefined
  return names.map((name) => value[name])
}

const PROTOTYPE_NAMES = [
  'constructor',
  'hasOwnProperty',
  'isPrototypeOf',
  'propertyIsEnumerable',
  'toString',
  'valueOf',
  'toLocaleString'
]

/**
 * Operators passed on to the evaluator: the table's, and any other ASCII word that is not a
 * member of `Object.prototype` (reading those from the operator table would find a function).
 */
function isOperatorName(name: string): boolean {
  return /^[A-Za-z]+$/.test(name) && !PROTOTYPE_NAMES.includes(name)
}

function aliasOf(value: unknown): VariableAlias | undefined {
  if (!isPlainObject(value)) return undefined
  const [id] = exactly(value, ['aliasId']) ?? []
  return typeof id === 'string' ? { aliasId: id } : undefined
}

function colorOf(value: unknown, finite: boolean): Color | undefined {
  if (!isPlainObject(value)) return undefined
  const channels = exactly(value, ['r', 'g', 'b', 'a'])
  if (!channels) return undefined
  const [r, g, b, a] = channels
  if (typeof r !== 'number' || typeof g !== 'number' || typeof b !== 'number' || typeof a !== 'number')
    return undefined
  if (finite && ![r, g, b, a].every(Number.isFinite)) return undefined
  return { r, g, b, a }
}

/** A formula node; a tree deeper than `MAX_FORMULA_DEPTH` is refused, as the fold refuses it. */
function nodeOf(value: unknown, depth: number): VariableFormulaNode | undefined {
  if (depth > MAX_FORMULA_DEPTH) return undefined
  if (typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean')
    return value
  if (!isPlainObject(value)) return undefined
  const alias = aliasOf(value)
  if (alias) return alias
  const operation = exactly(value, ['operator', 'operands'])
  if (operation) {
    const [operator, items] = operation
    if (typeof operator !== 'string' || !Array.isArray(items) || !isOperatorName(operator))
      return undefined
    if (isFormulaOperator(operator) && formulaArity(operator) !== items.length) return undefined
    const operands: VariableFormulaNode[] = []
    for (const item of items) {
      const operand = nodeOf(item, depth + 1)
      if (operand === undefined) return undefined
      operands.push(operand)
    }
    // An unknown operator is kept as the data spells it, for the evaluator's message.
    return { operator: operator as VariableFormulaOperator, operands }
  }
  return colorOf(value, false)
}

function stringList(value: unknown): string[] | undefined {
  return Array.isArray(value) && value.every((item) => typeof item === 'string') ? value : undefined
}

/** An expression value: `FORMULA`, `COMPOSE_COLOR` or `UNSUPPORTED`, each with exactly its keys. */
function expressionOf(value: Record<string, unknown>): VariableValue | undefined {
  switch (value['expression']) {
    case 'FORMULA': {
      const [, type, tree] = exactly(value, ['expression', 'type', 'value']) ?? []
      const node = nodeOf(tree, 0)
      return isVariableType(type) && node !== undefined
        ? { expression: 'FORMULA', type, value: node }
        : undefined
    }
    case 'COMPOSE_COLOR': {
      const members = exactly(value, ['expression', 'color', 'opacity'])
      if (!members) return undefined
      const [, color, opacity] = members
      const colorOperand = aliasOf(color) ?? colorOf(color, true)
      const opacityOperand =
        aliasOf(opacity) ??
        (typeof opacity === 'number' && Number.isFinite(opacity) ? opacity : undefined)
      return colorOperand && opacityOperand !== undefined
        ? { expression: 'COMPOSE_COLOR', color: colorOperand, opacity: opacityOperand }
        : undefined
    }
    case 'UNSUPPORTED': {
      const members = exactly(value, ['expression', 'function', 'value', 'references', 'modes'])
      if (!members) return undefined
      const [, fn, payload, references, modes] = members
      const refs =
        Array.isArray(references) &&
        references.every((item) => typeof item === 'string' || item === null)
          ? references.map((item): string | null => (typeof item === 'string' ? item : null))
          : undefined
      const modeList = stringList(modes)
      return typeof fn === 'string' && isPlainObject(payload) && refs && modeList
        ? { expression: 'UNSUPPORTED', function: fn, value: payload, references: refs, modes: modeList }
        : undefined
    }
    default:
      return undefined
  }
}

/** A `VariableValue` a script gives: a literal, an alias, or an expression. */
export function checkValue(value: unknown, path: string): VariableValue {
  if (typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean')
    return value
  if (isPlainObject(value)) {
    const found = aliasOf(value) ?? colorOf(value, false) ?? expressionOf(value)
    if (found !== undefined) return found
  }
  return expected(path, 'VariableValue')
}

/** A formula node a script gives, as `checkValue` reads one inside a `FORMULA`. */
export function checkNode(value: unknown, path: string): VariableFormulaNode {
  return nodeOf(value, 0) ?? expected(path, 'VariableFormulaNode')
}

function need(value: Record<string, unknown>, path: string, names: readonly string[]): void {
  for (const name of names) if (!Object.hasOwn(value, name)) fail(member(path, name), 'missing')
}

/** A whole `Variable` a script gives (`addVariable`). */
export function checkVariable(value: unknown): Variable {
  const path = '(variable)'
  if (!isPlainObject(value)) return expected(path, 'Variable')
  for (const key of Object.keys(value)) {
    const at = member(path, key)
    const item = value[key]
    switch (key) {
      case 'id':
      case 'name':
      case 'collectionId':
      case 'description':
        string(item, at)
        break
      case 'type':
        if (!isVariableType(item)) expected(at, 'VariableType')
        break
      case 'valuesByMode':
        if (!isPlainObject(item)) expected(at, 'Record<string, VariableValue>')
        else for (const mode of Object.keys(item)) checkValue(item[mode], entry(at, mode))
        break
      case 'hiddenFromPublishing':
        if (typeof item !== 'boolean') expected(at, 'boolean')
        break
      case 'deleted':
        deleted(item, at)
        break
      default:
        if (!VARIABLE_REST.includes(key)) fail(entry(path, key), 'unknown field')
    }
  }
  need(value, path, [
    'id',
    'name',
    'type',
    'collectionId',
    'valuesByMode',
    'description',
    'hiddenFromPublishing'
  ])
  // Every member is checked above against `Variable`'s TS types.
  return value as unknown as Variable
}

function checkMode(value: unknown, path: string): void {
  if (!isPlainObject(value)) return expected(path, 'VariableCollectionMode')
  for (const key of Object.keys(value)) {
    switch (key) {
      case 'modeId':
      case 'name':
        string(value[key], member(path, key))
        break
      case 'condition':
      case 'sortPosition':
        optionalString(value[key], member(path, key))
        break
      default:
        fail(entry(path, key), 'unknown field')
    }
  }
  need(value, path, ['modeId', 'name'])
}

/** A whole `VariableCollection` a script gives (`addCollection`). */
export function checkCollection(value: unknown): VariableCollection {
  const path = '(collection)'
  if (!isPlainObject(value)) return expected(path, 'VariableCollection')
  for (const key of Object.keys(value)) {
    const at = member(path, key)
    const item = value[key]
    switch (key) {
      case 'id':
      case 'name':
      case 'defaultModeId':
        string(item, at)
        break
      case 'modes':
        if (!Array.isArray(item)) expected(at, 'VariableCollectionMode[]')
        else item.forEach((mode, i) => checkMode(mode, `${at}[${i}]`))
        break
      case 'variableIds':
        if (!Array.isArray(item)) expected(at, 'string[]')
        else item.forEach((id, i) => string(id, `${at}[${i}]`))
        break
      case 'deleted':
        deleted(item, at)
        break
      default:
        if (!COLLECTION_REST.includes(key)) fail(entry(path, key), 'unknown field')
    }
  }
  need(value, path, ['id', 'name', 'modes', 'defaultModeId', 'variableIds'])
  // Every member is checked above against `VariableCollection`'s TS types.
  return value as unknown as VariableCollection
}

// --- Canonical text ---------------------------------------------------------------------------

/** A formula node with sorted keys: `{"operands":[...],"operator":...}` for an operation. */
export function encodeNode(node: VariableFormulaNode): string {
  if (typeof node !== 'object') return encodeValue(node)
  if ('aliasId' in node) return `{"aliasId":${encodeValue(node.aliasId)}}`
  if ('operator' in node)
    return `{"operands":[${node.operands.map(encodeNode).join(',')}],"operator":${encodeValue(node.operator)}}`
  return encodeColor(node)
}

function encodeColor(value: Color): string {
  return `{"a":${encode(value.a)},"b":${encode(value.b)},"g":${encode(value.g)},"r":${encode(value.r)}}`
}

function encodeOperand(value: Color | VariableAlias | number): string {
  if (typeof value === 'number') return encodeValue(value)
  return 'aliasId' in value ? `{"aliasId":${encodeValue(value.aliasId)}}` : encodeColor(value)
}

/** A stored or resolved variable value; expression objects with sorted keys. */
export function encodeVariableValue(value: VariableValue | undefined): string {
  if (value === undefined || typeof value !== 'object') return encodeValue(value)
  if ('aliasId' in value) return `{"aliasId":${encodeValue(value.aliasId)}}`
  if (!('expression' in value)) return encodeColor(value)
  switch (value.expression) {
    case 'FORMULA':
      return `{"expression":"FORMULA","type":${encodeValue(value.type)},"value":${encodeNode(value.value)}}`
    case 'COMPOSE_COLOR':
      return `{"color":${encodeOperand(value.color)},"expression":"COMPOSE_COLOR","opacity":${encodeOperand(value.opacity)}}`
    case 'UNSUPPORTED':
      return `{"expression":"UNSUPPORTED","function":${encodeValue(value.function)},"modes":${encodeValue(value.modes)},"references":${encodeValue(value.references)},"value":${encodeValue(value.value)}}`
  }
}

/** Typed members: known ones written by `known`, the rest as `encodeValue` writes them. */
function members(value: object, known: Record<string, (item: unknown) => string>): string {
  const keys = Object.keys(value).sort(byUnits)
  const parts = keys.map((key) => {
    const item: unknown = Reflect.get(value, key)
    const write = known[key]
    return `${JSON.stringify(key)}:${item === undefined ? '{"$undefined":true}' : write ? write(item) : encodeValue(item)}`
  })
  return `{${parts.join(',')}}`
}

const plain = (item: unknown) => encodeValue(item)

function encodeValues(item: unknown): string {
  if (typeof item !== 'object' || item === null) return encode(item)
  const values = Object.entries(item).map(
    ([mode, value]: [string, VariableValue | undefined]) =>
      `${JSON.stringify(mode)}:${encodeVariableValue(value)}`
  )
  return `{${values.join(',')}}`
}

export function encodeVariable(variable: Variable): string {
  return members(variable, {
    id: plain,
    name: plain,
    type: plain,
    collectionId: plain,
    valuesByMode: encodeValues,
    description: plain,
    hiddenFromPublishing: plain,
    deleted: plain
  })
}

export function encodeMode(mode: VariableCollectionMode): string {
  return members(mode, { modeId: plain, name: plain, condition: plain, sortPosition: plain })
}

export function encodeModes(modes: readonly VariableCollectionMode[]): string {
  return `[${modes.map(encodeMode).join(',')}]`
}

export function encodeCollection(collection: VariableCollection): string {
  return members(collection, {
    id: plain,
    name: plain,
    modes: (item) => (Array.isArray(item) ? encodeModes(item) : encode(item)),
    defaultModeId: plain,
    variableIds: plain,
    deleted: plain
  })
}
