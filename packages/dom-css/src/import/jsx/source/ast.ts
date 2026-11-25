import { parse } from 'acorn'
import type {
  ArrowFunctionExpression,
  ArrayExpression,
  AssignmentPattern,
  AssignmentProperty,
  BinaryExpression,
  BlockStatement,
  CallExpression,
  ConditionalExpression,
  ExportDefaultDeclaration,
  ExportNamedDeclaration,
  ExpressionStatement,
  FunctionDeclaration,
  FunctionExpression,
  Identifier,
  IfStatement,
  LogicalExpression,
  MemberExpression,
  ModuleDeclaration,
  Node,
  ObjectExpression,
  ObjectPattern,
  Program,
  Property,
  RestElement,
  ReturnStatement,
  SpreadElement,
  Statement,
  TemplateLiteral,
  UnaryExpression,
  VariableDeclaration,
  VariableDeclarator
} from 'acorn'
import { compact } from 'es-toolkit/array'
import { transform } from 'sucrase'

import { CodeSourceError } from './report'

/** A value the reader could work out without running anything. */
export type LiteralValue =
  | string
  | number
  | boolean
  | LiteralFunction
  | LiteralValue[]
  | LiteralObject

export interface LiteralObject {
  [key: string]: LiteralValue
}

/** Whether a value is a function the paste defines, rather than an object it describes. */
export function isLiteralFunction(value: unknown): value is LiteralFunction {
  return typeof value === 'object' && value !== null && !Array.isArray(value) && 'kind' in value
}

export interface LiteralFunction {
  kind: 'function'
  node: FunctionDeclaration | FunctionExpression | ArrowFunctionExpression
  env: Env
  name?: string
}

/**
 * A name a paste cannot know, such as a prop the caller passes or a hook's result. It shadows a
 * module binding of the same name, the way a parameter shadows one in JavaScript.
 */
export const UNKNOWN = Symbol('unknown')

export type Env = Map<string, LiteralValue | typeof UNKNOWN>

const TRANSFORM_OPTIONS = {
  transforms: ['typescript', 'jsx'] as Array<'typescript' | 'jsx'>,
  jsxPragma: '__h',
  jsxFragmentPragma: '__fragment',
  production: true
}

/** The program a pasted source stands for, after TypeScript and JSX turn into plain JavaScript. */
export function parseSource(source: string): Program {
  const trimmed = source.trim()
  if (!trimmed) throw new CodeSourceError('Nothing to paste')
  let code: string
  try {
    code = transform(trimmed, TRANSFORM_OPTIONS).code
  } catch (error) {
    throw new CodeSourceError(`Not readable as JSX or HTML: ${errorMessage(error)}`)
  }
  try {
    return parse(code, {
      ecmaVersion: 'latest',
      sourceType: 'module',
      allowReturnOutsideFunction: true
    }) as Program
  } catch (error) {
    throw new CodeSourceError(`Not readable as JSX or HTML: ${errorMessage(error)}`)
  }
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** Whether a call builds an element, which is what makes a function a component here. */
export function isElementCall(node: Node | null | undefined): boolean {
  return node?.type === 'CallExpression' && calleeName(node as CallExpression) === '__h'
}

export function calleeName(node: CallExpression): string | undefined {
  return node.callee.type === 'Identifier' ? (node.callee as Identifier).name : undefined
}

export function memberName(node: MemberExpression): string | undefined {
  if (node.object.type !== 'Identifier') return undefined
  const object = (node.object as Identifier).name
  if (!node.computed && node.property.type === 'Identifier') {
    return `${object}.${(node.property as Identifier).name}`
  }
  return object
}

export function propertyKey(property: Property | AssignmentProperty): string | null {
  if (property.computed) return null
  if (property.key.type === 'Identifier') return (property.key as Identifier).name
  return typeof (property.key as { value?: unknown }).value === 'string'
    ? String((property.key as { value?: unknown }).value)
    : null
}

export function functionNode(
  node: Node
): FunctionDeclaration | FunctionExpression | ArrowFunctionExpression | null {
  if (
    node.type === 'FunctionDeclaration' ||
    node.type === 'FunctionExpression' ||
    node.type === 'ArrowFunctionExpression'
  ) {
    return node as FunctionDeclaration | FunctionExpression | ArrowFunctionExpression
  }
  return null
}

export function declarationOf(node: Statement | ModuleDeclaration): Node | null {
  if (node.type === 'ExportNamedDeclaration' || node.type === 'ExportDefaultDeclaration') {
    return (node as ExportNamedDeclaration | ExportDefaultDeclaration).declaration ?? null
  }
  return node
}

/** `h1` reads as `H1` and `my-widget` as `MyWidget`, so a layer is named after its tag. */
export function pascalCase(value: string): string {
  return compact(
    value.split(/[^a-zA-Z0-9]+/).map((part) => (part ? part[0].toUpperCase() + part.slice(1) : ''))
  ).join('')
}

/** Whether a function's body builds an element anywhere in its own statements. */
export function drawsElements(node: Node): boolean {
  if (isElementCall(node)) return true
  return childNodes(node).some((child) => drawsElements(child))
}

/** Children of each node kind, read through the fields acorn's own interfaces declare. */
const CHILD_READERS: Record<string, (node: Node) => Node[]> = {
  Program: (node) => (node as Program).body as Node[],
  BlockStatement: (node) => (node as BlockStatement).body as Node[],
  ExportNamedDeclaration: (node) => nodesIn((node as ExportNamedDeclaration).declaration),
  ExportDefaultDeclaration: (node) => nodesIn((node as ExportDefaultDeclaration).declaration),
  ExpressionStatement: (node) => [(node as ExpressionStatement).expression],
  ReturnStatement: (node) => nodesIn((node as ReturnStatement).argument),
  IfStatement: (node) => {
    const statement = node as IfStatement
    return [statement.test, statement.consequent, ...nodesIn(statement.alternate)]
  },
  VariableDeclaration: (node) => (node as VariableDeclaration).declarations as Node[],
  VariableDeclarator: (node) => nodesIn((node as VariableDeclarator).init),
  FunctionDeclaration: (node) => functionChildren(node as FunctionDeclaration),
  FunctionExpression: (node) => functionChildren(node as FunctionExpression),
  ArrowFunctionExpression: (node) => functionChildren(node as ArrowFunctionExpression),
  CallExpression: (node) => {
    const call = node as CallExpression
    return [call.callee, ...call.arguments]
  },
  MemberExpression: (node) => {
    const member = node as MemberExpression
    return [member.object, member.property]
  },
  ObjectExpression: (node) => (node as ObjectExpression).properties as Node[],
  Property: (node) => {
    const property = node as Property
    return [property.key, property.value]
  },
  ArrayExpression: (node) => nodesIn((node as ArrayExpression).elements),
  SpreadElement: (node) => nodesIn((node as SpreadElement).argument),
  TemplateLiteral: (node) => (node as TemplateLiteral).expressions as Node[],
  UnaryExpression: (node) => [(node as UnaryExpression).argument],
  BinaryExpression: (node) => {
    const operation = node as BinaryExpression
    return [operation.left, operation.right]
  },
  LogicalExpression: (node) => {
    const operation = node as LogicalExpression
    return [operation.left, operation.right]
  },
  ConditionalExpression: (node) => {
    const conditional = node as ConditionalExpression
    return [conditional.test, conditional.consequent, conditional.alternate]
  },
  AssignmentPattern: (node) => {
    const pattern = node as AssignmentPattern
    return [pattern.left, pattern.right]
  },
  ObjectPattern: (node) => (node as ObjectPattern).properties as Node[],
  RestElement: (node) => nodesIn((node as RestElement).argument)
}

function functionChildren(
  node: FunctionDeclaration | FunctionExpression | ArrowFunctionExpression
): Node[] {
  return [...node.params, node.body]
}

/** The nodes a node holds, so a walk reads children rather than every property of a node. */
export function childNodes(node: Node): Node[] {
  const read = CHILD_READERS[node.type]
  return read ? read(node) : []
}

function nodesIn(value: unknown): Node[] {
  if (Array.isArray(value)) return value.filter(isNode)
  return isNode(value) ? [value] : []
}

function isNode(value: unknown): value is Node {
  return typeof value === 'object' && value !== null && 'type' in value && 'start' in value
}

/** The source an expression names, for the text a placeholder shows. */
export function expressionText(node: Node): string {
  switch (node.type) {
    case 'Identifier':
      return (node as Identifier).name
    case 'Literal': {
      const value = (node as { value?: unknown }).value
      return typeof value === 'string' ? JSON.stringify(value) : String(value)
    }
    case 'MemberExpression': {
      const member = node as MemberExpression
      const object = expressionText(member.object)
      if (!member.computed && member.property.type === 'Identifier') {
        return `${object}.${(member.property as Identifier).name}`
      }
      return `${object}[${expressionText(member.property)}]`
    }
    case 'CallExpression': {
      const call = node as CallExpression
      const argumentsText = call.arguments.map((argument) => expressionText(argument)).join(', ')
      return `${expressionText(call.callee)}(${argumentsText})`
    }
    case 'ConditionalExpression':
      return `${expressionText((node as ConditionalExpression).test)} ? …`
    case 'TemplateLiteral':
      return '`…`'
    default:
      return '…'
  }
}
