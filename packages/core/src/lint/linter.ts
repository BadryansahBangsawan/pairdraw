import { uniq } from 'es-toolkit'

import { variableNamespace } from '@pairdraw/dom-css/export'
import type { SceneGraph, SceneNode, SharedStyleType, Variable } from '@pairdraw/scene-graph'
import { colorToHex } from '@pairdraw/scene-graph/color'
import { cachedDesignMemory, DESIGN_MEMORY_GROUPS } from '@pairdraw/scene-graph/design-memory'
import { sharedStyleLayers, sharedStyleTypeForKind } from '@pairdraw/scene-graph/shared-styles'

import { currentDesignRules, designViolations, type DesignViolation } from '#core/design-memory'

import { presets } from './presets'
import { allRules } from './rules'
import { DESIGN_MEMORY_RULE_IDS, designMemoryRules } from './rules/design-memory'
import type {
  LintConfig,
  LintDesignMemory,
  LintVariableLookup,
  LintVariables,
  LintMessage,
  LintNode,
  LintResult,
  Rule,
  RuleContext,
  Severity,
  TokenNumberField
} from './types'
import { getNodePath } from './utils'

/** The size and weight of each stretch of a text layer's characters, as the canvas draws them. */
function effectiveTextStyles(node: SceneNode): { fontSize: number; fontWeight: number }[] {
  const base = { fontSize: node.fontSize, fontWeight: node.fontWeight }
  const runs = node.styleRuns.map((run) => ({
    fontSize: run.style.fontSize ?? base.fontSize,
    fontWeight: run.style.fontWeight ?? base.fontWeight
  }))
  const covered = node.styleRuns.reduce((total, run) => total + run.length, 0)
  return covered < node.text.length || runs.length === 0 ? [base, ...runs] : runs
}

type RuleSettings = { severity: Severity; options?: Record<string, unknown> }

/** How mild each reported severity is, so a finding can only soften its rule's. */
const SEVERITY_RANK: Record<Exclude<Severity, 'off'>, number> = { error: 0, warning: 1, info: 2 }

/** A preset's rules, refusing a name no preset has so a typo cannot silently disable linting. */
function presetRules(id: string) {
  if (!Object.hasOwn(presets, id)) {
    const known = Object.keys(presets).sort().join(', ')
    throw new Error(`Unknown lint preset "${id}". Known presets: ${known}`)
  }
  return presets[id].rules
}

export class Linter {
  private rules = new Map<string, Rule>()
  private ruleConfigs = new Map<string, RuleSettings | undefined>()
  private messages: LintMessage[] = []
  private graph: SceneGraph | null = null
  /** The enabled rules with their contexts, made once per run rather than once per layer. */
  private checks: { rule: Rule; context: RuleContext }[] = []
  private nodes = new Map<string, LintNode>()
  private variables: LintVariables = {
    counts: { COLOR: 0, FLOAT: 0, STRING: 0, BOOLEAN: 0 },
    colorsByHex: new Map(),
    numbersByField: new Map()
  }
  private sharedStyleTypes: ReadonlyMap<string, SharedStyleType> = new Map()
  private design: LintDesignMemory | null = null
  /** Rules the configuration names, which a document's design memory does not override. */
  private configured = new Set<string>()
  /** The only rules to run, when the caller named them. */
  private only: ReadonlySet<string> | null = null

  constructor(options: { config?: LintConfig; preset?: string; rules?: string[] } = {}) {
    let baseConfig: Record<
      string,
      Severity | { severity: Severity; options?: Record<string, unknown> }
    > = {}
    if (options.preset) baseConfig = { ...presetRules(options.preset) }
    if (options.config?.extends) {
      const ids = Array.isArray(options.config.extends)
        ? options.config.extends
        : [options.config.extends]
      for (const id of ids) baseConfig = { ...baseConfig, ...presetRules(id) }
    }
    if (options.config?.rules) baseConfig = { ...baseConfig, ...options.config.rules }
    this.configured = new Set(Object.keys(options.config?.rules ?? {}))
    this.only = options.rules ? new Set(options.rules) : null
    const rulesToLoad = options.rules ?? Object.keys(baseConfig)
    for (const ruleId of rulesToLoad) {
      if (!Object.hasOwn(allRules, ruleId)) throw new Error(`Unknown lint rule "${ruleId}"`)
      const rule = allRules[ruleId]
      const config = baseConfig[ruleId]
      if (config === 'off') continue
      this.rules.set(ruleId, rule)
      if (typeof config === 'string') this.ruleConfigs.set(ruleId, { severity: config })
      else this.ruleConfigs.set(ruleId, config)
    }
  }

  lintGraph(graph: SceneGraph, rootIds?: string[]): LintResult {
    this.messages = []
    this.nodes.clear()
    this.graph = graph
    this.variables = describeVariables(graph)
    this.sharedStyleTypes = sharedStyleTypes(graph)
    this.design = this.describeDesign(graph)
    this.checks = this.ruleChecks()
    const roots = rootIds && rootIds.length > 0 ? rootIds : graph.getPages().map((p) => p.id)
    for (const id of outermostRoots(graph, roots)) this.lintNode(id, undefined)
    this.graph = null
    this.checks = []
    this.design = null
    return {
      messages: this.messages,
      errorCount: this.messages.filter((m) => m.severity === 'error').length,
      warningCount: this.messages.filter((m) => m.severity === 'warning').length,
      infoCount: this.messages.filter((m) => m.severity === 'info').length
    }
  }

  /**
   * The rules' view of `id`, made the first time the walk or a rule reaches it. Instance sublayers
   * are never linted, so on a page made of instances most layers are never converted at all.
   */
  private nodeFor(id: string, parent: LintNode | undefined): LintNode | undefined {
    const cached = this.nodes.get(id)
    if (cached) return cached
    const raw = this.graph?.getNode(id)
    if (!this.graph || !raw) return undefined
    const node = this.toLintNode(this.graph, raw)
    node.parent = parent
    this.nodes.set(id, node)
    return node
  }

  private toLintNode(graph: SceneGraph, raw: SceneNode): LintNode {
    // Rules see the color a paint renders with, including a bound variable in this node's mode.
    // Binding stores the variable's alpha as the paint's opacity, so the paint keeps its own alpha
    // here and a translucent variable is not counted twice.
    const paintColor = (
      field: 'fills' | 'strokes',
      index: number,
      color: SceneNode['fills'][number]['color']
    ) => {
      const variableId = raw.boundVariables[`${field}/${index}/color`]
      const resolved = variableId && graph.resolveColorVariableForNode(raw.id, variableId)
      return resolved ? { ...resolved, a: color.a } : color
    }
    return {
      id: raw.id,
      name: raw.name,
      type: raw.type,
      width: raw.width,
      height: raw.height,
      x: raw.x,
      y: raw.y,
      rotation: raw.rotation,
      visible: raw.visible,
      locked: raw.locked,
      opacity: raw.opacity,
      layoutMode: raw.layoutMode,
      layoutPositioning: raw.layoutPositioning,
      layoutGrow: raw.layoutGrow,
      layoutAlignSelf: raw.layoutAlignSelf,
      primaryAxisSizing: raw.primaryAxisSizing,
      counterAxisSizing: raw.counterAxisSizing,
      textAutoResize: raw.textAutoResize,
      itemSpacing: raw.itemSpacing,
      paddingTop: raw.paddingTop,
      paddingRight: raw.paddingRight,
      paddingBottom: raw.paddingBottom,
      paddingLeft: raw.paddingLeft,
      cornerRadius: raw.cornerRadius,
      childIds: raw.childIds.slice(),
      componentId: raw.componentId || undefined,
      text: raw.text,
      fontSize: raw.fontSize,
      textStyles: raw.type === 'TEXT' ? effectiveTextStyles(raw) : undefined,
      styleRunCount: raw.styleRuns.length,
      boundVariables: raw.boundVariables,
      fills: raw.fills.map((f, index) => ({
        type: f.type,
        visible: f.visible,
        opacity: f.opacity,
        color: f.type === 'SOLID' ? paintColor('fills', index, f.color) : undefined
      })),
      strokes: raw.strokes.map((stroke, index) => ({
        type: stroke.type,
        visible: stroke.visible,
        opacity: stroke.opacity,
        color: paintColor('strokes', index, stroke.color)
      })),
      effects: raw.effects.map((effect) => ({
        type: effect.type,
        visible: effect.visible,
        radius: effect.type === 'SHADER' || effect.type === 'NOISE' ? 0 : effect.radius
      })),
      textStyleId: raw.textStyleId,
      effectStyleId: raw.effectStyleId
    }
  }

  /**
   * The document's design memory, which its own rules check layers against. A memory's group
   * replaces the generic scale rule for the same values.
   */
  private describeDesign(graph: SceneGraph): LintDesignMemory | null {
    const memory = cachedDesignMemory(graph)
    if (!memory) return null
    const rules = currentDesignRules(graph, memory)
    const found = new Map<string, readonly DesignViolation[]>()
    return {
      rules,
      violations: (node) => {
        const cached = found.get(node.id)
        if (cached) return cached
        const raw = graph.getNode(node.id)
        const violations = raw ? designViolations(rules, raw) : []
        found.set(node.id, violations)
        return violations
      }
    }
  }

  /** The rules this run checks with their settings: the configured ones and the memory's. */
  private activeRules(): [string, Rule, RuleSettings][] {
    const active: [string, Rule, RuleSettings][] = []
    const rules = this.design?.rules
    const superseded = new Set<string>()
    if (rules && rules.spacing.enforce !== 'off') superseded.add('consistent-spacing')
    if (rules && rules.radius.enforce !== 'off') superseded.add('consistent-radius')
    for (const [ruleId, rule] of this.rules) {
      if (ruleId in designMemoryRules && !rules) continue
      if (superseded.has(ruleId) && !this.configured.has(ruleId)) continue
      const config = this.ruleConfigs.get(ruleId)
      if (config) active.push([ruleId, rule, config])
    }
    if (!rules) return active
    for (const group of DESIGN_MEMORY_GROUPS) {
      const ruleId = DESIGN_MEMORY_RULE_IDS[group]
      if (this.ruleConfigs.get(ruleId) || this.configured.has(ruleId)) continue
      if (this.only && !this.only.has(ruleId)) continue
      const enforce = rules[group].enforce
      if (enforce === 'off') continue
      active.push([
        ruleId,
        designMemoryRules[ruleId],
        { severity: enforce === 'refuse' ? 'error' : 'warning' }
      ])
    }
    return active
  }

  private ruleChecks(): { rule: Rule; context: RuleContext }[] {
    const checks: { rule: Rule; context: RuleContext }[] = []
    for (const [ruleId, rule, config] of this.activeRules()) {
      if (config.severity === 'off') continue
      const severity = config.severity
      checks.push({
        rule,
        context: {
          variables: this.variables,
          isSharedStyle: (kind, id) =>
            id !== null && this.sharedStyleTypes.get(id) === sharedStyleTypeForKind(kind),
          design: this.design,
          report: ({ node, message, suggest, data, fix, suggestions, severity: milder }) => {
            this.messages.push({
              ruleId,
              severity:
                milder && SEVERITY_RANK[milder] > SEVERITY_RANK[severity] ? milder : severity,
              message,
              nodeId: node.id,
              nodeName: node.name,
              nodePath: getNodePath(this.nodes.get(node.id) ?? node),
              suggest,
              data,
              fix,
              suggestions
            })
          },
          getConfig: () => config.options,
          getParent: (node) => this.nodes.get(node.id)?.parent ?? null,
          getChildren: (node) =>
            node.childIds
              .map((childId) => this.nodeFor(childId, this.nodes.get(node.id)))
              .filter((child): child is LintNode => !!child)
        }
      })
    }
    return checks
  }

  private lintNode(id: string, parent: LintNode | undefined) {
    const node = this.nodeFor(id, parent)
    if (!node) return
    for (const { rule, context } of this.checks) {
      if (rule.match && !rule.match.includes(node.type)) continue
      rule.check(node, context)
    }
    // Instance sublayers mirror their main component: issues there are fixed once in the
    // component, so reporting every placed copy only multiplies the same finding.
    if (node.type === 'INSTANCE') return
    for (const childId of node.childIds) this.lintNode(childId, node)
  }
}

/**
 * The roots no other root contains, each once. A layer inside another root is linted with it,
 * so it has its real parents and reports once.
 */
function outermostRoots(graph: SceneGraph, ids: readonly string[]): string[] {
  const requested = new Set(ids)
  return uniq(ids).filter((id) => {
    for (let parentId = graph.getNode(id)?.parentId; parentId;) {
      if (requested.has(parentId)) return false
      parentId = graph.getNode(parentId)?.parentId
    }
    return true
  })
}

/** The type of each shared style in the document, by the source id layers link it by. */
function sharedStyleTypes(graph: SceneGraph): ReadonlyMap<string, SharedStyleType> {
  const types = new Map<string, SharedStyleType>()
  for (const [id, style] of sharedStyleLayers(graph))
    if (style.sharedStyleType) types.set(id, style.sharedStyleType)
  return types
}

/** The layer fields each Tailwind namespace of number tokens sets. */
const NAMESPACE_FIELDS: Readonly<Record<string, readonly TokenNumberField[]>> = {
  radius: ['cornerRadius'],
  spacing: ['itemSpacing', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft'],
  text: ['fontSize']
}

/** Active explicit variable modes inherited by `nodeId`, serialized as a cache key. */
function nodeModeKey(graph: SceneGraph, nodeId: string): string {
  let modes: Map<string, string> | null = null
  for (
    let current = graph.getNode(nodeId);
    current;
    current = current.parentId ? graph.getNode(current.parentId) : undefined
  ) {
    for (const [collectionId, modeId] of Object.entries(current.variableModes)) {
      // An empty mode sets nothing, as in variable resolution: the parent's mode still applies.
      if (!modeId) continue
      modes ??= new Map()
      if (!modes.has(collectionId)) modes.set(collectionId, modeId)
    }
  }
  if (!modes || modes.size === 0) return ''
  return [...modes.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([collectionId, modeId]) => `${collectionId}=${modeId}`)
    .join('\0')
}

function buildVariableLookup(
  graph: SceneGraph,
  live: readonly Variable[],
  nodeId?: string
): LintVariableLookup {
  const colorsByHex = new Map<string, { id: string; name: string }>()
  const numbersByField = new Map<TokenNumberField, Map<number, { id: string; name: string }[]>>()
  for (const variable of live) {
    if (variable.type === 'FLOAT') {
      const namespace = variableNamespace(variable)
      const value = nodeId
        ? graph.resolveNumberVariableForNode(nodeId, variable.id)
        : graph.resolveNumberVariable(variable.id)
      if (!namespace || value === undefined) continue
      for (const field of NAMESPACE_FIELDS[namespace] ?? []) {
        const byValue =
          numbersByField.get(field) ?? new Map<number, { id: string; name: string }[]>()
        byValue.set(value, [
          ...(byValue.get(value) ?? []),
          { id: variable.id, name: variable.name }
        ])
        numbersByField.set(field, byValue)
      }
      continue
    }
    if (variable.type !== 'COLOR') continue
    const color = nodeId
      ? graph.resolveColorVariableForNode(nodeId, variable.id)
      : graph.resolveColorVariable(variable.id)
    if (!color || color.a < 1) continue
    const hex = colorToHex(color)
    if (!colorsByHex.has(hex)) colorsByHex.set(hex, { id: variable.id, name: variable.name })
  }
  return { colorsByHex, numbersByField }
}

function describeVariables(graph: SceneGraph): LintVariables {
  const counts = { COLOR: 0, FLOAT: 0, STRING: 0, BOOLEAN: 0 }
  const live = graph.getLiveVariables()
  for (const variable of live) counts[variable.type]++
  const fallback = buildVariableLookup(graph, live)
  const byMode = new Map<string, LintVariableLookup>([['', fallback]])
  return {
    counts,
    ...fallback,
    forNode(nodeId: string): LintVariableLookup {
      if (live.length === 0) return fallback
      const key = nodeModeKey(graph, nodeId)
      const cached = byMode.get(key)
      if (cached) return cached
      const resolved = buildVariableLookup(graph, live, nodeId)
      byMode.set(key, resolved)
      return resolved
    }
  }
}

export function createLinter(options?: { config?: LintConfig; preset?: string; rules?: string[] }) {
  return new Linter(options)
}
