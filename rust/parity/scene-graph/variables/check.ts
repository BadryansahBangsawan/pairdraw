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
  Variable,
  VariableCollection,
  VariableCollectionMode,
  VariableType,
  VariableValue
} from '../../../../packages/scene-graph/src/types.ts'
import { encode } from '../core/codec.ts'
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

/** A `VariableValue` a script gives: a literal or an alias. */
export function checkValue(value: unknown, path: string): VariableValue {
  if (typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean')
    return value
  if (isPlainObject(value)) {
    const keys = Object.keys(value)
    const alias = value['aliasId']
    if (keys.length === 1 && keys[0] === 'aliasId' && typeof alias === 'string')
      return { aliasId: alias }
    if (
      keys.length === 4 &&
      ['r', 'g', 'b', 'a'].every((k) => Object.hasOwn(value, k) && typeof value[k] === 'number')
    ) {
      // Checked just above: four own number members r, g, b and a.
      return value as unknown as Color
    }
  }
  return expected(path, 'VariableValue')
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

function isColor(value: object): value is Color {
  return 'r' in value
}

/** A stored or resolved variable value. */
export function encodeVariableValue(value: VariableValue | undefined): string {
  if (value === undefined || typeof value !== 'object') return encodeValue(value)
  if ('aliasId' in value) return `{"aliasId":${encodeValue(value.aliasId)}}`
  if (isColor(value))
    return `{"a":${encode(value.a)},"b":${encode(value.b)},"g":${encode(value.g)},"r":${encode(value.r)}}`
  return encodeValue(value)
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
