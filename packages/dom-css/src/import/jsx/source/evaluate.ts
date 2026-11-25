import type {
  ArrayExpression,
  AssignmentPattern,
  BinaryExpression,
  BlockStatement,
  CallExpression,
  ConditionalExpression,
  Identifier,
  LogicalExpression,
  MemberExpression,
  Node,
  ObjectExpression,
  ObjectPattern,
  Property,
  ReturnStatement,
  SpreadElement,
  Statement,
  TemplateLiteral,
  UnaryExpression
} from 'acorn'

import {
  calleeName,
  functionNode,
  isLiteralFunction,
  propertyKey,
  UNKNOWN,
  type Env,
  type LiteralFunction,
  type LiteralObject,
  type LiteralValue
} from './ast'

/** Class-merging helpers whose literal arguments read as one class list. */
export const CLASS_HELPERS = new Set(['cn', 'clsx', 'classnames', 'twMerge', 'cx'])

export function truthy(value: LiteralValue | null): boolean {
  if (value === null) return false
  if (Array.isArray(value)) return value.length > 0
  if (typeof value === 'object') return 'kind' in value ? true : Object.keys(value).length > 0
  return Boolean(value)
}

/** The value a node has without running anything, or `null` when only running could tell. */
export function evaluate(node: Node, env: Env): LiteralValue | null {
  switch (node.type) {
    case 'Literal':
      return evaluateLiteral(node)
    case 'Identifier':
      return evaluateIdentifier(node as Identifier, env)
    case 'TemplateLiteral':
      return evaluateTemplate(node as TemplateLiteral, env)
    case 'ArrayExpression':
      return evaluateArray(node as ArrayExpression, env)
    case 'ObjectExpression':
      return evaluateObject(node as ObjectExpression, env)
    case 'ArrowFunctionExpression':
    case 'FunctionExpression': {
      const fn = functionNode(node)
      return fn ? { kind: 'function', node: fn, env } : null
    }
    case 'UnaryExpression':
      return evaluateUnary(node as UnaryExpression, env)
    case 'BinaryExpression':
      return evaluateBinary(node as BinaryExpression, env)
    case 'ConditionalExpression':
      return evaluateConditional(node as ConditionalExpression, env)
    case 'LogicalExpression':
      return evaluateLogical(node as LogicalExpression, env)
    case 'MemberExpression':
      return evaluateMember(node as MemberExpression, env)
    case 'CallExpression':
      return evaluateCall(node as CallExpression, env)
    default:
      return null
  }
}

function evaluateLiteral(node: Node): LiteralValue | null {
  const value = (node as { value?: unknown }).value
  if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') {
    return value
  }
  return null
}

function evaluateIdentifier(node: Identifier, env: Env): LiteralValue | null {
  const value = env.get(node.name)
  return value === undefined || value === UNKNOWN ? null : value
}

function evaluateTemplate(node: TemplateLiteral, env: Env): LiteralValue | null {
  const values = node.expressions.map((expression) => evaluate(expression, env))
  if (values.some((value) => value === null)) return null
  let text = ''
  node.quasis.forEach((quasi, index) => {
    text += quasi.value.cooked ?? ''
    if (index < values.length) text += String(values[index])
  })
  return text
}

function evaluateArray(node: ArrayExpression, env: Env): LiteralValue | null {
  const values: LiteralValue[] = []
  for (const element of node.elements) {
    if (!element) continue
    if (element.type === 'SpreadElement') {
      const spread = evaluate((element as SpreadElement).argument, env)
      if (!Array.isArray(spread)) return null
      values.push(...spread)
      continue
    }
    const value = evaluate(element, env)
    if (value === null) return null
    values.push(value)
  }
  return values
}

function evaluateObject(node: ObjectExpression, env: Env): LiteralValue | null {
  const result: LiteralObject = {}
  for (const property of node.properties as Array<Property | SpreadElement>) {
    if (property.type === 'SpreadElement') {
      const spread = evaluate((property as SpreadElement).argument, env)
      if (
        spread === null ||
        typeof spread !== 'object' ||
        Array.isArray(spread) ||
        'kind' in spread
      ) {
        return null
      }
      Object.assign(result, spread)
      continue
    }
    const name = propertyKey(property)
    if (!name) return null
    const value = evaluate(property.value, env)
    if (value === null) return null
    result[name] = value
  }
  return result
}

function evaluateUnary(node: UnaryExpression, env: Env): LiteralValue | null {
  const argument = evaluate(node.argument, env)
  if (argument === null || typeof argument === 'object') return null
  if (node.operator === '-') return typeof argument === 'number' ? -argument : null
  if (node.operator === '!') return !truthy(argument)
  return null
}

function evaluateConditional(node: ConditionalExpression, env: Env): LiteralValue | null {
  const test = evaluate(node.test, env)
  if (test === null) return null
  return evaluate(truthy(test) ? node.consequent : node.alternate, env)
}

function evaluateLogical(node: LogicalExpression, env: Env): LiteralValue | null {
  const left = evaluate(node.left, env)
  if (node.operator === '??') return left ?? evaluate(node.right, env)
  if (left === null) return null
  if (node.operator === '||') return truthy(left) ? left : evaluate(node.right, env)
  return truthy(left) ? evaluate(node.right, env) : left
}

function evaluateMember(node: MemberExpression, env: Env): LiteralValue | null {
  const object = evaluate(node.object, env)
  if (object === null || typeof object !== 'object' || Array.isArray(object) || 'kind' in object) {
    return null
  }
  const property = memberKey(node, env)
  if (!property) return null
  return object[property] ?? null
}

function memberKey(node: MemberExpression, env: Env): string | null {
  if (node.computed) return String(evaluate(node.property, env))
  if (node.property.type !== 'Identifier') return null
  return (node.property as Identifier).name
}

function evaluateCall(node: CallExpression, env: Env): LiteralValue | null {
  if (CLASS_HELPERS.has(calleeName(node) ?? '')) return mergeClasses(node, env)
  if (node.callee.type !== 'Identifier') return null
  const target = env.get((node.callee as Identifier).name)
  if (!isLiteralFunction(target)) return null
  const args = node.arguments.map((argument) =>
    argument.type === 'SpreadElement' ? null : evaluate(argument, env)
  )
  return callFunction(target, args)
}

/** `cn("flex", { "gap-2": active })`: the class names its literal arguments name. */
export function mergeClasses(node: CallExpression, env: Env): string {
  const names = node.arguments
    .flatMap((argument) => {
      if (argument.type === 'SpreadElement') return []
      const value = evaluate(argument, env)
      return Array.isArray(value) ? value : [value]
    })
    .filter((value): value is string => typeof value === 'string' && value.trim().length > 0)
  return names.join(' ')
}

function callFunction(
  component: LiteralFunction,
  args: (LiteralValue | null)[]
): LiteralValue | null {
  const env: Env = new Map(component.env)
  bindParams(component.node, args, env)
  if (component.node.body.type !== 'BlockStatement') {
    return evaluate(component.node.body, env)
  }
  for (const statement of (component.node.body as BlockStatement).body as Statement[]) {
    if (statement.type !== 'ReturnStatement') continue
    const argument = (statement as ReturnStatement).argument
    return argument ? evaluate(argument, env) : null
  }
  return null
}

/** Binds a function's parameters to what a call passes, and to `UNKNOWN` for what it cannot. */
export function bindParams(
  node: LiteralFunction['node'],
  args: (LiteralValue | null)[],
  env: Env
): void {
  node.params.forEach((param, index) => {
    const argument = args[index] ?? null
    if (param.type === 'Identifier') {
      env.set((param as Identifier).name, argument ?? UNKNOWN)
      return
    }
    if (param.type === 'AssignmentPattern') {
      bindDefault(param as AssignmentPattern, argument, env)
      return
    }
    if (param.type === 'ObjectPattern') bindPattern(param as ObjectPattern, argument, env)
  })
}

function bindDefault(pattern: AssignmentPattern, argument: LiteralValue | null, env: Env): void {
  if (pattern.left.type !== 'Identifier') return
  env.set((pattern.left as Identifier).name, argument ?? evaluate(pattern.right, env) ?? UNKNOWN)
}

function bindPattern(pattern: ObjectPattern, argument: LiteralValue | null, env: Env): void {
  const source = literalObject(argument)
  for (const property of pattern.properties) {
    if (property.type !== 'Property') continue
    const key = propertyKey(property)
    if (!key || property.value.type !== 'Identifier') continue
    env.set((property.value as Identifier).name, source?.[key] ?? UNKNOWN)
  }
}

function literalObject(value: LiteralValue | null): LiteralObject | null {
  if (value === null || typeof value !== 'object' || Array.isArray(value) || 'kind' in value) {
    return null
  }
  return value
}

function evaluateBinary(node: BinaryExpression, env: Env): LiteralValue | null {
  const left = evaluate(node.left, env)
  const right = evaluate(node.right, env)
  if (left === null || right === null) return null
  if (typeof left === 'object' || typeof right === 'object') return null
  switch (node.operator) {
    case '+':
      return typeof left === 'string' || typeof right === 'string'
        ? `${left}${right}`
        : Number(left) + Number(right)
    case '-':
      return Number(left) - Number(right)
    case '*':
      return Number(left) * Number(right)
    case '/':
      return Number(left) / Number(right)
    case '%':
      return Number(left) % Number(right)
    case '===':
      return left === right
    case '!==':
      return left !== right
    case '<':
      return left < right
    case '>':
      return left > right
    case '<=':
      return left <= right
    case '>=':
      return left >= right
    default:
      return null
  }
}
