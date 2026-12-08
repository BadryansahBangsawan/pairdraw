import { uniq } from 'es-toolkit'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { connectorsAffectedBy, layoutConnector } from '@pairdraw/scene-graph/connectors'
import {
  collectSceneMutation,
  type SceneMutationImpact
} from '@pairdraw/scene-graph/mutation-impact'

import { computeAllLayouts, computeLayout } from '#core/layout'

export function createLayoutRunner(getGraph: () => SceneGraph) {
  function runLayoutForNode(id: string) {
    const graph = getGraph()
    const node = graph.getNode(id)
    if (!node) return

    computeAllLayouts(graph, id)

    let parent = node.parentId ? graph.getNode(node.parentId) : undefined
    while (parent) {
      if (parent.layoutMode !== 'NONE') {
        computeLayout(graph, parent.id)
      }
      parent = parent.parentId ? graph.getNode(parent.parentId) : undefined
    }
  }

  /**
   * Lays out the parents whose children were added, removed, reordered, shown, or hidden. Only an
   * auto layout places its children, so other parents are skipped: laying out a page reaches every
   * frame on it. Hugging auto layout ancestors still follow, as `runLayoutForNode` walks up.
   */
  function runLayoutForParents(parentIds: Iterable<string>) {
    const graph = getGraph()
    for (const id of uniq([...parentIds])) {
      if (graph.getNode(id)?.layoutMode !== 'NONE') runLayoutForNode(id)
    }
  }

  function compactLayoutScope(impact: SceneMutationImpact): string[] {
    const graph = getGraph()
    const candidates = new Set<string>()
    for (const id of impact.changedNodeIds) {
      const node = graph.getNode(id)
      if (
        !node ||
        ((node.type === 'CANVAS' || node.id === graph.rootId) && node.layoutMode === 'NONE')
      ) {
        continue
      }
      candidates.add(id)
    }
    // Only auto-layout parents place their children; including a page or plain frame would
    // subsume the changed subtree and re-layout every unrelated layer under that parent.
    for (const id of [...impact.previousParentIds, ...impact.currentParentIds]) {
      const node = graph.getNode(id)
      if (node && node.layoutMode !== 'NONE') candidates.add(id)
    }
    return [...candidates].filter((id) => {
      let parentId = graph.getNode(id)?.parentId ?? null
      while (parentId) {
        if (candidates.has(parentId)) return false
        parentId = graph.getNode(parentId)?.parentId ?? null
      }
      return true
    })
  }

  async function runMutationWithLayout<T>(
    operation: () => T | Promise<T>,
    fallbackId?: string,
    beforeLayout?: (result: T, impact: SceneMutationImpact) => Promise<void> | void
  ): Promise<T> {
    const graph = getGraph()
    const { result, impact } = await collectSceneMutation(graph, operation)
    await beforeLayout?.(result, impact)
    const hasImpact =
      impact.changedNodeIds.size > 0 ||
      impact.previousParentIds.size > 0 ||
      impact.currentParentIds.size > 0
    if (!runLayoutForImpact(impact) && !hasImpact && fallbackId) {
      computeAllLayouts(graph, fallbackId)
    }
    return result
  }

  /**
   * Lays out what an edit touched, and routes again the connectors it moved; returns whether
   * there was anything to lay out.
   */
  function runLayoutForImpact(impact: SceneMutationImpact): boolean {
    const scopeIds = compactLayoutScope(impact)
    for (const id of scopeIds) runLayoutForNode(id)
    routeConnectors(impact)
    return scopeIds.length > 0
  }

  /**
   * Routes the connectors an edit moved. One created together with the layers it joins, as a
   * paste makes it, keeps the route it came with; one that joins layers already there routes to
   * them.
   */
  function routeConnectors(impact: SceneMutationImpact) {
    const graph = getGraph()
    const created = impact.createdNodeIds
    const joinsExisting = (connector: SceneNode) =>
      [connector.connectorStart?.nodeId, connector.connectorEnd?.nodeId].some(
        (id) => id && !created.has(id) && graph.getNode(id)
      )
    const connectors = [
      ...connectorsAffectedBy(graph, impact.changedNodeIds),
      ...[...created].flatMap((id) => {
        const node = graph.getNode(id)
        return node?.type === 'CONNECTOR' && joinsExisting(node) ? [node] : []
      })
    ]
    graph.withLayoutMutations(() => {
      for (const connector of uniq(connectors)) layoutConnector(graph, connector)
    })
  }

  return { runLayoutForNode, runLayoutForParents, runLayoutForImpact, runMutationWithLayout }
}
