/**
 * Writes `table.json`: `SceneNode` and every type it reaches, read from
 * `packages/scene-graph/src/types.ts` with the TypeScript checker. Deterministic: types, members
 * and enum values are sorted by UTF-16 code units, and names come from the TS declarations (or,
 * for anonymous types, from the member that first reaches them in sorted order).
 *
 * Usage, from the worktree root: bun rust/parity/scene-graph/types/gen/table.ts
 */
import { writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

import ts from 'typescript'

import { byUnits, type Member, type NamedType, type Table, TYPES_DIR, type TypeRef } from '../table.ts'

const ROOT = join(TYPES_DIR, '../../../..')
const SOURCE = join(ROOT, 'packages/scene-graph/src/types.ts')

const config = ts.getParsedCommandLineOfConfigFile(
  join(ROOT, 'packages/scene-graph/tsconfig.json'),
  {},
  {
    ...ts.sys,
    onUnRecoverableConfigFileDiagnostic: (diagnostic) => {
      throw new Error(ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'))
    }
  }
)
if (!config) throw new Error('packages/scene-graph/tsconfig.json did not parse')
const program = ts.createProgram([SOURCE], { ...config.options, noEmit: true })
const checker = program.getTypeChecker()
const sourceFile = program.getSourceFile(SOURCE)
if (!sourceFile) throw new Error(`${SOURCE} is not in the program`)
const moduleSymbol = checker.getSymbolAtLocation(sourceFile)
if (!moduleSymbol) throw new Error('types.ts has no module symbol')
const rootSymbol = checker.getExportsOfModule(moduleSymbol).find((s) => s.name === 'SceneNode')
if (!rootSymbol) throw new Error('types.ts does not export SceneNode')
const rootType = checker.getDeclaredTypeOfSymbol(rootSymbol)

const named = new Map<string, NamedType>()
const nameOfType = new Map<ts.Type, string>()

function pascal(text: string): string {
  return text
    .split(/[^A-Za-z0-9]+/)
    .filter((part) => part !== '')
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join('')
}

function fail(message: string, type: ts.Type): never {
  throw new Error(`${message}: ${checker.typeToString(type)}`)
}

/** The declared name of a type, or `hint` for an anonymous one; unique among named types. */
function claimName(type: ts.Type, hint: string): string {
  const existing = nameOfType.get(type)
  if (existing !== undefined) return existing
  const alias = type.aliasSymbol?.name
  const symbol = isAnonymous(type) ? undefined : type.getSymbol()?.name
  const declared = [alias, symbol].find((n) => n !== undefined && !GENERIC_NAMES.has(n))
  let name = declared ?? hint
  if (named.has(name)) {
    let n = 2
    while (named.has(`${name}${n}`)) n++
    name = `${name}${n}`
  }
  nameOfType.set(type, name)
  return name
}

/** Library generics whose instantiations are named after the member that uses them instead. */
const GENERIC_NAMES = new Set(['Partial', 'Record', 'Pick', 'Omit', 'Required', 'Readonly'])

/**
 * The alias a member's declaration spells, such as `FigmaLayoutMetadata` in
 * `layout: FigmaLayoutMetadata | null`, which the checker does not keep on every type.
 */
function spelledAlias(symbol: ts.Symbol): string | undefined {
  const declaration = symbol.valueDeclaration
  if (!declaration || !ts.isPropertySignature(declaration) || !declaration.type) return undefined
  const node = declaration.type
  const parts = ts.isUnionTypeNode(node) ? node.types : [node]
  const names = parts.flatMap((part) =>
    ts.isTypeReferenceNode(part) && ts.isIdentifier(part.typeName) && !GENERIC_NAMES.has(part.typeName.text)
      ? [part.typeName.text]
      : []
  )
  return names.length === 1 ? names[0] : undefined
}

function isAnonymous(type: ts.Type): boolean {
  const symbol = type.getSymbol()
  return symbol === undefined || symbol.name === '__type' || symbol.name === '__object'
}

function isObjectType(type: ts.Type): type is ts.ObjectType {
  return (type.flags & ts.TypeFlags.Object) !== 0
}

function isReference(type: ts.Type): type is ts.TypeReference {
  return isObjectType(type) && (type.objectFlags & ts.ObjectFlags.Reference) !== 0
}

function isMapped(type: ts.Type): boolean {
  return isObjectType(type) && (type.objectFlags & ts.ObjectFlags.Mapped) !== 0
}

function sortedProperties(type: ts.Type): ts.Symbol[] {
  return [...checker.getPropertiesOfType(type)].sort((a, b) => byUnits(a.name, b.name))
}

function members(type: ts.Type, owner: string): Member[] {
  return sortedProperties(type).map((symbol) => {
    const optional = (symbol.flags & ts.SymbolFlags.Optional) !== 0
    const declared = checker.getTypeOfSymbol(symbol)
    const ref = typeRef(declared, spelledAlias(symbol) ?? owner + pascal(symbol.name))
    if (optional) delete ref.undefined
    return { name: symbol.name, optional, type: ref }
  })
}

function stringLiterals(types: ts.Type[]): string[] | null {
  const values: string[] = []
  for (const t of types) {
    if (!t.isStringLiteral()) return null
    values.push(t.value)
  }
  return values.sort(byUnits)
}

/** The string tags of an object member, or null when the member is not a literal tag. */
function tagsOf(type: ts.Type, tag: string): string[] | null {
  const symbol = checker.getPropertyOfType(type, tag)
  if (!symbol || (symbol.flags & ts.SymbolFlags.Optional) !== 0) return null
  const tagType = checker.getTypeOfSymbol(symbol)
  return stringLiterals(tagType.isUnion() ? tagType.types : [tagType])
}

function defineUnion(type: ts.Type, parts: ts.Type[], hint: string): TypeRef {
  const values = stringLiterals(parts)
  if (values) {
    const name = claimName(type, hint)
    if (!named.has(name)) named.set(name, { name, kind: 'enum', values })
    return { k: 'ref', name }
  }
  const name = claimName(type, hint)
  if (named.has(name)) return { k: 'ref', name }
  const objects = parts.every((t) => isObjectType(t) && !checker.isArrayType(t) && !checker.isTupleType(t))
  if (objects) {
    const candidates = [...new Set(parts.flatMap((t) => sortedProperties(t).map((s) => s.name)))].sort(byUnits)
    for (const tag of candidates) {
      const tagSets = parts.map((t) => tagsOf(t, tag))
      const all = tagSets.flat()
      if (tagSets.some((s) => s === null) || new Set(all).size !== all.length) continue
      // Claim the name first so recursive variants refer back to it.
      named.set(name, { name, kind: 'union', tag, variants: [] })
      const variants = parts.map((t, i) => {
        const tags = tagSets[i] ?? []
        const ref = typeRef(t, name + pascal(tags[0] ?? String(i)))
        if (ref.k !== 'ref') fail('union variant is not a named object', t)
        return { tags, type: ref.name }
      })
      variants.sort((a, b) => byUnits(a.tags[0] ?? '', b.tags[0] ?? ''))
      named.set(name, { name, kind: 'union', tag, variants })
      return { k: 'ref', name }
    }
    fail('object union without a string tag', type)
  }
  const placeholder: NamedType = { name, kind: 'oneOf', members: [] }
  named.set(name, placeholder)
  const refs = parts.map((t, i) => typeRef(t, `${name}${i}`))
  const kinds = refs.map(jsKind)
  if (new Set(kinds).size !== kinds.length) fail('union members share a JS kind', type)
  const order = ['boolean', 'number', 'string', 'array', 'object', 'bytes', 'map']
  refs.sort((a, b) => order.indexOf(jsKind(a)) - order.indexOf(jsKind(b)))
  named.set(name, { name, kind: 'oneOf', members: refs })
  return { k: 'ref', name }
}

/** The JS kind a value of the type has, which tells `oneOf` members apart. */
function jsKind(ref: TypeRef): string {
  if (ref.null || ref.undefined) return 'nullish'
  switch (ref.k) {
    case 'number':
    case 'string':
    case 'boolean':
    case 'bytes':
    case 'map':
      return ref.k
    case 'array':
    case 'tuple':
      return 'array'
    case 'record':
      return 'object'
    case 'unknown':
      return 'unknown'
    case 'ref': {
      const target = named.get(ref.name)
      if (target?.kind === 'enum') return 'string'
      return 'object'
    }
  }
}

function typeRef(type: ts.Type, hint: string): TypeRef {
  if (type.flags & ts.TypeFlags.Unknown) return { k: 'unknown' }
  if (type.flags & ts.TypeFlags.Any) fail('any is not allowed', type)
  if (type.flags & ts.TypeFlags.Boolean) return { k: 'boolean' }
  if (type.isUnion()) {
    let parts = type.types
    const hasNull = parts.some((t) => (t.flags & ts.TypeFlags.Null) !== 0)
    const hasUndefined = parts.some((t) => (t.flags & ts.TypeFlags.Undefined) !== 0)
    parts = parts.filter((t) => (t.flags & (ts.TypeFlags.Null | ts.TypeFlags.Undefined)) === 0)
    const booleans = parts.filter((t) => (t.flags & ts.TypeFlags.BooleanLiteral) !== 0)
    if (booleans.length === 2) {
      parts = parts.filter((t) => (t.flags & ts.TypeFlags.BooleanLiteral) === 0)
      parts.push(checker.getBooleanType())
    }
    let ref: TypeRef
    if (parts.length === 1) ref = typeRef(parts[0], hint)
    else if (hasNull || hasUndefined) {
      // A nullable union: name the union without null and undefined.
      ref = defineUnion(checker.getNonNullableType(type), parts, hint)
    } else ref = defineUnion(type, parts, hint)
    if (hasNull) ref.null = true
    if (hasUndefined) ref.undefined = true
    return ref
  }
  if (type.flags & ts.TypeFlags.Number) return { k: 'number' }
  if (type.flags & ts.TypeFlags.String) return { k: 'string' }
  if (type.flags & ts.TypeFlags.Boolean) return { k: 'boolean' }
  if (type.isStringLiteral()) return defineUnion(type, [type], hint)
  if (!isObjectType(type)) fail('unsupported type', type)
  if (checker.isArrayType(type) && isReference(type)) {
    const [element] = checker.getTypeArguments(type)
    return { k: 'array', of: typeRef(element, `${hint}Item`) }
  }
  if (checker.isTupleType(type) && isReference(type)) {
    const items = checker.getTypeArguments(type).map((t, i) => typeRef(t, `${hint}${i}`))
    return { k: 'tuple', items }
  }
  const symbolName = type.getSymbol()?.name
  if (symbolName === 'Uint8Array') return { k: 'bytes' }
  if (symbolName === 'Map' && isReference(type)) {
    const [key, value] = checker.getTypeArguments(type)
    return { k: 'map', key: typeRef(key, `${hint}Key`), value: typeRef(value, `${hint}Value`) }
  }
  const indexes = checker.getIndexInfosOfType(type)
  if (indexes.length > 0) {
    if (indexes.length !== 1 || !(indexes[0].keyType.flags & ts.TypeFlags.String)) fail('unsupported index signature', type)
    if (checker.getPropertiesOfType(type).length > 0) fail('index signature beside named members', type)
    return { k: 'record', of: typeRef(indexes[0].type, `${hint}Value`) }
  }
  const name = claimName(type, hint)
  if (!named.has(name)) {
    const kind = isMapped(type) ? 'keyed' : 'object'
    named.set(name, { name, kind, fields: [] })
    named.set(name, { name, kind, fields: members(type, name) })
  }
  return { k: 'ref', name }
}

const root = typeRef(rootType, 'SceneNode')
if (root.k !== 'ref' || root.name !== 'SceneNode') throw new Error('SceneNode did not resolve to itself')

const table: Table = {
  source: relative(ROOT, SOURCE),
  root: 'SceneNode',
  types: [...named.values()].sort((a, b) => byUnits(a.name, b.name))
}
writeFileSync(join(TYPES_DIR, 'table.json'), `${JSON.stringify(table, null, 1)}\n`)
const node = named.get('SceneNode')
console.log(`table.json: ${table.types.length} types, SceneNode ${node && 'fields' in node ? node.fields.length : 0} fields`)
