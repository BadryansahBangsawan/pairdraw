import type { DesignNode, DesignStyleDeclaration } from '#dom-css/types'
import type {
  ArrayExpression,
  CallExpression,
  ConditionalExpression,
  ExportDefaultDeclaration,
  ExportNamedDeclaration,
  ExpressionStatement,
  FunctionDeclaration,
  IfStatement,
  Identifier,
  LogicalExpression,
  MemberExpression,
  ModuleDeclaration,
  Node,
  ObjectExpression,
  Program,
  Property,
  ReturnStatement,
  SpreadElement,
  Statement,
  VariableDeclaration,
  VariableDeclarator
} from 'acorn'

import {
  calleeName,
  declarationOf,
  drawsElements,
  isLiteralFunction,
  expressionText,
  functionNode,
  isElementCall,
  memberName,
  pascalCase,
  propertyKey,
  UNKNOWN,
  type Env,
  type LiteralFunction,
  type LiteralValue
} from './ast'
import { CLASS_HELPERS, bindParams, evaluate, mergeClasses, truthy } from './evaluate'
import { CodeSourceError, type CodeReport } from './report'

/** Attributes a layer has a place for; the rest of an element's props are counted as dropped. */
const KEPT_ATTRIBUTES = new Set([
  'id',
  'href',
  'src',
  'alt',
  'srcset',
  'title',
  'type',
  'value',
  'placeholder',
  'name',
  'role',
  'for',
  'lang',
  'rows',
  'cols'
])

const MAX_EXPANDED_ITEMS = 100
const MAX_COMPONENT_DEPTH = 16
/** The most layers one paste may draw, so a pathological source cannot stall a document. */
const MAX_ELEMENTS = 2_000

export interface RenderState {
  report: CodeReport
  /** Top-level functions of the pasted module, by name. */
  components: Map<string, LiteralFunction>
  depth: number
  /** Elements drawn so far, bounded by `MAX_ELEMENTS`. */
  elements: number
}

/** The trees the paste stands for: its default export, its last exported component, or all of them. */
export function renderRoots(program: Program, env: Env, state: RenderState): DesignNode[] {
  const defaultExport = program.body.find(
    (statement) => statement.type === 'ExportDefaultDeclaration'
  )
  if (defaultExport) {
    const declaration = (defaultExport as ExportDefaultDeclaration).declaration
    return declaration ? renderExported(declaration, env, state) : []
  }
  const exported = program.body.filter(
    (statement) =>
      statement.type === 'ExportNamedDeclaration' &&
      (statement as ExportNamedDeclaration).declaration !== null
  )
  const lastExport = exported.at(-1)
  if (lastExport) {
    const declaration = (lastExport as ExportNamedDeclaration).declaration
    if (declaration) {
      const rendered = renderExported(declaration, env, state)
      if (rendered.length > 0) return rendered
    }
  }
  const expressions = program.body.filter(
    (statement) =>
      statement.type === 'ExpressionStatement' &&
      isElementCall((statement as ExpressionStatement).expression)
  )
  const lastExpression = expressions.at(-1)
  if (lastExpression) {
    return renderExpression((lastExpression as ExpressionStatement).expression, env, state)
  }
  // A pasted component library defines several components and exports none as its default.
  const rendered: DesignNode[] = []
  for (const component of state.components.values()) {
    if (rendered.length >= MAX_EXPANDED_ITEMS) break
    rendered.push(...nameAfterComponent(component.name, renderFunction(component, [], state)))
  }
  return rendered
}

/** Every top-level function that builds an element, so a component the source defines expands. */
export function collectComponents(program: Program, env: Env): Map<string, LiteralFunction> {
  const components = new Map<string, LiteralFunction>()
  for (const statement of program.body) {
    const target = declarationOf(statement)
    if (target?.type === 'FunctionDeclaration') {
      addFunction(components, target as FunctionDeclaration, env)
      continue
    }
    if (target?.type !== 'VariableDeclaration') continue
    for (const declarator of (target as VariableDeclaration).declarations as VariableDeclarator[]) {
      if (declarator.id.type !== 'Identifier') continue
      const init = declarator.init
      if (!init) continue
      const fn = functionNode(init)
      if (!fn) continue
      addNamedFunction(components, (declarator.id as Identifier).name, fn, env)
    }
  }
  return components
}

function addFunction(
  components: Map<string, LiteralFunction>,
  node: FunctionDeclaration,
  env: Env
): void {
  const name = node.id?.name
  if (name) addNamedFunction(components, name, node, env)
}

function addNamedFunction(
  components: Map<string, LiteralFunction>,
  name: string,
  node: LiteralFunction['node'],
  env: Env
): void {
  if (!drawsElements(node)) return
  components.set(name, { kind: 'function', node, env, name })
}

/** Module-scope `const` values, read as literals; anything else stays unknown. */
export function collectBindings(statement: Statement | ModuleDeclaration, env: Env): void {
  if (statement.type !== 'VariableDeclaration') return
  for (const declarator of (statement as VariableDeclaration)
    .declarations as VariableDeclarator[]) {
    if (declarator.id.type !== 'Identifier') continue
    const init = declarator.init
    if (!init) continue
    const name = (declarator.id as Identifier).name
    const callable = functionNode(init)
    if (callable) {
      env.set(name, { kind: 'function', node: callable, env, name })
      continue
    }
    const value = evaluate(init, env)
    if (value !== null) env.set(name, value)
  }
}

function renderExported(declaration: Node, env: Env, state: RenderState): DesignNode[] {
  if (!drawsElements(declaration)) return []
  const component = functionNode(declaration)
  if (component) {
    const name =
      component.type === 'FunctionDeclaration' ? (component as FunctionDeclaration).id?.name : ''
    const known = name ? state.components.get(name) : undefined
    return renderFunction(known ?? { kind: 'function', node: component, env, name }, [], state)
  }
  const value = evaluate(declaration, env)
  if (isLiteralFunction(value)) return renderFunction(value, [], state)
  return renderExpression(declaration, env, state)
}

/** A component's rendered tree, with its parameters bound to the values a call passes. */
export function renderFunction(
  component: LiteralFunction,
  args: (LiteralValue | null)[],
  state: RenderState
): DesignNode[] {
  if (state.depth >= MAX_COMPONENT_DEPTH) {
    state.report.approximations += 1
    return [{ type: 'text', text: `{${component.name ?? 'component'}}` }]
  }
  const env: Env = new Map(component.env)
  bindParams(component.node, args, env)
  const depth = state.depth
  state.depth = depth + 1
  try {
    return renderBody(component.node, env, state)
  } finally {
    state.depth = depth
  }
}

function renderBody(node: LiteralFunction['node'], env: Env, state: RenderState): DesignNode[] {
  if (node.body.type !== 'BlockStatement') return renderExpression(node.body, env, state)
  return runStatements(node.body.body as Statement[], env, state) ?? []
}

/** The tree a block's statements end with, reading only what JavaScript would collect. */
function runStatements(statements: Statement[], env: Env, state: RenderState): DesignNode[] | null {
  for (const statement of statements) {
    if (statement.type === 'VariableDeclaration') {
      collectBindings(statement, env)
      continue
    }
    if (statement.type === 'ReturnStatement') {
      const argument = (statement as ReturnStatement).argument
      return argument ? renderExpression(argument, env, state) : []
    }
    if (statement.type !== 'IfStatement') continue
    const nested = renderBranch(statement as IfStatement, env, state)
    if (nested) return nested
  }
  return null
}

function renderBranch(statement: IfStatement, env: Env, state: RenderState): DesignNode[] | null {
  const test = evaluate(statement.test, env)
  if (test === null) {
    state.report.approximations += 1
    return null
  }
  const branch = truthy(test) ? statement.consequent : statement.alternate
  if (!branch) return null
  return branch.type === 'BlockStatement'
    ? runStatements(branch.body as Statement[], env, state)
    : runStatements([branch as Statement], env, state)
}

/** The nodes an expression draws: elements, an array of them, or text. */
export function renderExpression(node: Node, env: Env, state: RenderState): DesignNode[] {
  if (isElementCall(node)) return renderElement(node as CallExpression, env, state)
  const drawn = renderComposite(node, env, state)
  if (drawn) return drawn
  const value = evaluate(node, env)
  return value === null ? placeholder(node, state) : literalNodes(value)
}

/** Expressions that stand for other expressions rather than for one value. */
function renderComposite(node: Node, env: Env, state: RenderState): DesignNode[] | null {
  if (node.type === 'ArrayExpression') {
    return (node as ArrayExpression).elements.flatMap((element) =>
      element && element.type !== 'SpreadElement' ? renderExpression(element, env, state) : []
    )
  }
  if (node.type === 'ConditionalExpression')
    return renderChoice(node as ConditionalExpression, env, state)
  if (node.type === 'LogicalExpression') return renderLogical(node as LogicalExpression, env, state)
  if (node.type === 'CallExpression') return renderMapped(node as CallExpression, env, state)
  if (node.type !== 'Identifier') return null
  const value = env.get((node as Identifier).name)
  if (value === undefined || value === UNKNOWN) return placeholder(node, state)
  return literalNodes(value)
}

function renderChoice(node: ConditionalExpression, env: Env, state: RenderState): DesignNode[] {
  const test = evaluate(node.test, env)
  if (test === null) state.report.approximations += 1
  const chosen = test === null || truthy(test) ? node.consequent : node.alternate
  return renderExpression(chosen, env, state)
}

function renderLogical(node: LogicalExpression, env: Env, state: RenderState): DesignNode[] {
  const left = evaluate(node.left, env)
  if (node.operator === '&&') {
    if (left === null) state.report.approximations += 1
    return truthy(left) ? renderExpression(node.right, env, state) : []
  }
  return left !== null && truthy(left)
    ? renderExpression(node.left, env, state)
    : renderExpression(node.right, env, state)
}

/** `items.map((item) => <li>{item.label}</li>)` over a literal array, one element per item. */
function renderMapped(node: CallExpression, env: Env, state: RenderState): DesignNode[] | null {
  if (node.callee.type !== 'MemberExpression') return null
  const member = node.callee as MemberExpression
  const isMap =
    !member.computed &&
    member.property.type === 'Identifier' &&
    (member.property as Identifier).name === 'map'
  if (!isMap) return null
  const items = evaluate(member.object, env)
  if (!Array.isArray(items)) return null
  const callback = node.arguments[0]
  if (!callback) return null
  const fn = functionNode(callback)
  if (!fn) return null

  if (items.length > MAX_EXPANDED_ITEMS) state.report.approximations += 1
  const rendered: DesignNode[] = []
  for (const item of items.slice(0, MAX_EXPANDED_ITEMS)) {
    const callbackEnv: Env = new Map(env)
    const first = fn.params[0]
    if (first?.type === 'Identifier') callbackEnv.set((first as Identifier).name, item)
    const nodes =
      fn.body.type === 'BlockStatement'
        ? (runStatements(fn.body.body as Statement[], callbackEnv, state) ?? [])
        : renderExpression(fn.body, callbackEnv, state)
    rendered.push(...nodes)
  }
  return rendered
}

/** One `__h(tag, props, …children)` call as a layer. */
function renderElement(call: CallExpression, env: Env, state: RenderState): DesignNode[] {
  state.elements += 1
  if (state.elements > MAX_ELEMENTS) {
    throw new CodeSourceError(
      `The paste draws more than ${MAX_ELEMENTS} layers; paste a smaller part of it.`
    )
  }
  const tag = call.arguments[0]
  const propsNode = call.arguments[1] ?? null
  const props = propsNode ? readProps(propsNode, env, state) : { attrs: {} }
  const children = call.arguments
    .slice(2)
    .flatMap((child) => (child.type === 'SpreadElement' ? [] : renderExpression(child, env, state)))
  if (!tag || tag.type === 'SpreadElement') return children

  if (tag.type === 'Identifier') {
    const name = (tag as Identifier).name
    if (name === '__fragment') return children
    const component = state.components.get(name) ?? env.get(name)
    if (isLiteralFunction(component)) {
      const passed = propsNode ? evaluate(propsNode, env) : {}
      const first =
        passed !== null && typeof passed === 'object' && !Array.isArray(passed) ? passed : null
      return renderFunction(component, [first], state)
    }
    return [componentFrame(name, componentProps(props, state), children, state)]
  }
  const name = tag.type === 'MemberExpression' ? memberName(tag as MemberExpression) : undefined
  const value = name ? undefined : evaluate(tag, env)
  if (typeof value !== 'string') {
    const frameName = name ?? expressionText(tag)
    return [componentFrame(frameName, componentProps(props, state), children, state)]
  }

  const element = elementNode(value, props, children)
  if (value.toLowerCase() === 'img') state.report.imagesAsPlaceholders += 1
  return [element]
}

/** Props an element keeps, with what it has no place for counted. */
interface ReadProps {
  class?: string
  style?: DesignStyleDeclaration
  attrs: Record<string, string>
}

function readProps(node: Node, env: Env, state: RenderState): ReadProps {
  if (node.type !== 'ObjectExpression') {
    state.report.droppedProps += 1
    return { attrs: {} }
  }
  const props: ReadProps = { attrs: {} }
  for (const property of (node as ObjectExpression).properties as Array<Property | SpreadElement>) {
    if (property.type === 'SpreadElement') {
      // `{...props}` names whatever a caller passes, which a paste does not have.
      state.report.droppedProps += 1
      continue
    }
    const name = propertyKey(property)
    if (!name || name === 'key' || name.startsWith('on')) continue
    readProperty(name, property.value, props, env, state)
  }
  return props
}

function readProperty(
  name: string,
  value: Node,
  props: ReadProps,
  env: Env,
  state: RenderState
): void {
  if (name === 'className' || name === 'class') {
    const classes = readClasses(value, env, state)
    if (classes) props.class = classes
    return
  }
  if (name === 'style') {
    const style = readStyle(value, env)
    if (style) props.style = style
    return
  }
  const kept = attributeValue(value, env)
  if (kept !== null) {
    if (isKeptAttribute(name)) props.attrs[name] = kept
    else state.report.droppedProps += 1
    return
  }
  if (isKeptAttribute(name)) {
    // A value only the paste's own code could know, on an attribute a layer keeps.
    props.attrs[name] = `{${expressionText(value)}}`
    state.report.placeholders += 1
    return
  }
  state.report.droppedProps += 1
}

function isKeptAttribute(name: string): boolean {
  return name.startsWith('data-') || name.startsWith('aria-') || KEPT_ATTRIBUTES.has(name)
}

/** `cn("flex", cond && "gap-2")` read as one class list, leaving out arguments it cannot know. */
function readClasses(node: Node, env: Env, state: RenderState): string | undefined {
  const value = evaluate(node, env)
  const text = classesOf(value)
  if (text !== undefined) return text
  if (
    node.type === 'CallExpression' &&
    CLASS_HELPERS.has(calleeName(node as CallExpression) ?? '')
  ) {
    return mergeClasses(node as CallExpression, env) || undefined
  }
  if (node.type === 'ConditionalExpression')
    return readClassChoice(node as ConditionalExpression, env, state)
  if (node.type === 'LogicalExpression')
    return readClassLogical(node as LogicalExpression, env, state)
  if (value === null) state.report.approximations += 1
  return undefined
}

function classesOf(value: LiteralValue | null): string | undefined {
  if (typeof value === 'string') return value || undefined
  if (!Array.isArray(value)) return undefined
  const names = value.filter((entry): entry is string => typeof entry === 'string')
  return names.length > 0 ? names.join(' ') : undefined
}

function readClassChoice(
  node: ConditionalExpression,
  env: Env,
  state: RenderState
): string | undefined {
  const test = evaluate(node.test, env)
  if (test === null) state.report.approximations += 1
  return readClasses(test === null || truthy(test) ? node.consequent : node.alternate, env, state)
}

function readClassLogical(
  node: LogicalExpression,
  env: Env,
  state: RenderState
): string | undefined {
  const left = evaluate(node.left, env)
  if (node.operator === '&&') {
    if (left === null) state.report.approximations += 1
    return truthy(left) ? readClasses(node.right, env, state) : undefined
  }
  return readClasses(node.right, env, state)
}

function readStyle(node: Node, env: Env): DesignStyleDeclaration | undefined {
  const value = evaluate(node, env)
  if (typeof value === 'string') return styleFromText(value)
  if (value === null || typeof value !== 'object' || Array.isArray(value) || 'kind' in value) {
    return undefined
  }
  const declaration: DesignStyleDeclaration = {}
  for (const [property, entry] of Object.entries(value)) {
    if (typeof entry === 'object') continue
    declaration[cssProperty(property)] = String(entry)
  }
  return Object.keys(declaration).length > 0 ? declaration : undefined
}

function styleFromText(value: string): DesignStyleDeclaration | undefined {
  const declaration: DesignStyleDeclaration = {}
  for (const part of value.split(';')) {
    const colon = part.indexOf(':')
    if (colon === -1) continue
    const property = cssProperty(part.slice(0, colon).trim())
    const entry = part.slice(colon + 1).trim()
    if (property && entry) declaration[property] = entry
  }
  return Object.keys(declaration).length > 0 ? declaration : undefined
}

function cssProperty(name: string): string {
  if (name.startsWith('--')) return name
  return name.replace(/[A-Z]/g, (character) => `-${character.toLowerCase()}`)
}

function attributeValue(node: Node, env: Env): string | null {
  const value = evaluate(node, env)
  if (value === null || typeof value === 'object') return null
  return String(value)
}

function elementNode(tag: string, props: ReadProps, children: DesignNode[]): DesignNode {
  const attrs: Record<string, string> = { 'data-name': pascalCase(tag), ...props.attrs }
  if (props.class) attrs.class = props.class
  return { type: 'element', tagName: tag.toLowerCase(), attrs, inlineStyle: props.style, children }
}

function componentFrame(
  name: string,
  props: ReadProps,
  children: DesignNode[],
  state: RenderState
): DesignNode {
  state.report.componentsAsFrames += 1
  const attrs: Record<string, string> = { 'data-name': name, ...props.attrs }
  if (props.class) attrs.class = props.class
  return { type: 'element', tagName: 'div', attrs, inlineStyle: props.style, children }
}

/** A component's props an element would hold have no place on a frame; only classes carry over. */
function componentProps(props: ReadProps, state: RenderState): ReadProps {
  state.report.droppedProps += Object.keys(props.attrs).length
  return { class: props.class, style: props.style, attrs: {} }
}

/** A component's rendered roots take its name, so the layer tree says which component drew them. */
function nameAfterComponent(name: string | undefined, nodes: DesignNode[]): DesignNode[] {
  if (!name) return nodes
  const [first, ...rest] = nodes
  if (first?.type !== 'element') return nodes
  return [{ ...first, attrs: { ...first.attrs, 'data-name': name } }, ...rest]
}

function placeholder(node: Node, state: RenderState): DesignNode[] {
  state.report.placeholders += 1
  return [{ type: 'text', text: `{${expressionText(node)}}` }]
}

function literalNodes(value: LiteralValue): DesignNode[] {
  if (typeof value === 'string') return value.trim() ? [{ type: 'text', text: value }] : []
  if (typeof value === 'number' || typeof value === 'boolean') {
    return [{ type: 'text', text: String(value) }]
  }
  return []
}
