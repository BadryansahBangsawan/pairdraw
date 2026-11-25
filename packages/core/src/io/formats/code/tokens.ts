import type { SceneGraph, SceneNode, Variable, VariableValue } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { variableValueInMode } from '@pairdraw/scene-graph/variables'

/** Tailwind namespace a document variable belongs to, which decides what it may bind. */
type TokenNamespace = 'color' | 'radius' | 'spacing' | 'text' | 'leading' | 'tracking'

/** The namespaces a layer property can take, in the vocabulary its tokens are named in. */
const PROPERTY_NAMESPACES: Partial<Record<string, TokenNamespace>> = {
  cornerRadius: 'radius',
  topLeftRadius: 'radius',
  topRightRadius: 'radius',
  bottomLeftRadius: 'radius',
  bottomRightRadius: 'radius',
  fontSize: 'text',
  lineHeight: 'leading',
  letterSpacing: 'tracking',
  itemSpacing: 'spacing',
  counterAxisSpacing: 'spacing',
  gridColumnGap: 'spacing',
  gridRowGap: 'spacing',
  paddingLeft: 'spacing',
  paddingRight: 'spacing',
  paddingTop: 'spacing',
  paddingBottom: 'spacing'
}

/** The numeric properties a pasted layer binds to a matching variable. */
const BOUND_NUMERIC_FIELDS = Object.keys(PROPERTY_NAMESPACES)

export interface TokenBindingReport {
  tokensBound: number
  tokensAmbiguous: number
}

/**
 * Binds a pasted layer's colours and numbers to the target document's variables, one property at
 * a time, only when exactly one variable of the matching namespace holds that exact value. A value
 * two variables share binds nothing: guessing would change the design. The layers are the inserted
 * ones, so a binding names a variable the document already has.
 */
export function bindCodeTokens(
  nodes: Iterable<SceneNode>,
  target: SceneGraph,
  report: TokenBindingReport
): void {
  const index = variableIndex(target)
  if (index.size === 0) return
  for (const node of nodes) bindNode(node, index, report)
}

/** Every layer a paste created, from its roots down, as a transfer inserted them. */
export function codeLayerNodes(graph: SceneGraph, rootIds: readonly string[]): SceneNode[] {
  const nodes: SceneNode[] = []
  const visit = (id: string): void => {
    const node = graph.getNode(id)
    if (!node) return
    nodes.push(node)
    for (const child of node.childIds) visit(child)
  }
  for (const id of rootIds) visit(id)
  return nodes
}

type ValueIndex = Map<string, Variable[]>

function variableIndex(target: SceneGraph): ValueIndex {
  const index: ValueIndex = new Map()
  for (const variable of target.variables.values()) {
    if (variable.deleted) continue
    const namespace = namespaceOf(variable)
    if (!namespace) continue
    const value = variableValueInMode(target, variable, defaultModeOf(target, variable))
    const key = indexKey(namespace, value)
    if (!key) continue
    const found = index.get(key)
    if (found) found.push(variable)
    else index.set(key, [variable])
  }
  return index
}

function defaultModeOf(target: SceneGraph, variable: Variable): string {
  return target.variableCollections.get(variable.collectionId)?.defaultModeId ?? ''
}

/** The namespace a variable's scopes name, or none when it names something a layer cannot take. */
function namespaceOf(variable: Variable): TokenNamespace | null {
  if (variable.type === 'COLOR') return 'color'
  if (variable.type !== 'FLOAT') return null
  for (const scope of variable.scopes ?? []) {
    if (scope === 'CORNER_RADIUS') return 'radius'
    if (scope === 'GAP' || scope === 'WIDTH_HEIGHT') return 'spacing'
    if (scope === 'FONT_SIZE') return 'text'
    if (scope === 'LINE_HEIGHT') return 'leading'
    if (scope === 'LETTER_SPACING') return 'tracking'
  }
  return null
}

function indexKey(namespace: TokenNamespace, value: VariableValue | undefined): string | null {
  if (typeof value === 'number') return `${namespace}:${value.toFixed(3)}`
  if (!isColor(value)) return null
  return `${namespace}:${colorKey(value)}`
}

function isColor(value: unknown): value is Color {
  return typeof value === 'object' && value !== null && 'r' in value && 'g' in value && 'b' in value
}

function colorKey(color: Color): string {
  return [color.r, color.g, color.b, color.a].map((channel) => channel.toFixed(4)).join(',')
}

function bindNode(node: SceneNode, index: ValueIndex, report: TokenBindingReport): void {
  bindPaints(node, 'fills', index, report)
  bindPaints(node, 'strokes', index, report)
  for (const field of BOUND_NUMERIC_FIELDS) {
    const value = node[field as keyof SceneNode]
    if (typeof value !== 'number' || value === 0) continue
    const namespace = PROPERTY_NAMESPACES[field]
    if (!namespace) continue
    bindField(node, field, indexKey(namespace, value), index, report)
  }
}

function bindPaints(
  node: SceneNode,
  list: 'fills' | 'strokes',
  index: ValueIndex,
  report: TokenBindingReport
): void {
  const paints = node[list]
  paints.forEach((paint, paintIndex) => {
    if (paint.type !== 'SOLID') return
    const { r, g, b, a } = paint.color
    bindField(node, `${list}/${paintIndex}/color`, indexKey('color', { r, g, b, a }), index, report)
  })
}

function bindField(
  node: SceneNode,
  field: string,
  key: string | null,
  index: ValueIndex,
  report: TokenBindingReport
): void {
  if (!key || node.boundVariables[field]) return
  const candidates = index.get(key)
  if (!candidates || candidates.length === 0) return
  if (candidates.length > 1) {
    report.tokensAmbiguous += 1
    return
  }
  const variable = candidates.at(0)
  if (!variable) return
  node.boundVariables = { ...node.boundVariables, [field]: variable.id }
  report.tokensBound += 1
}
