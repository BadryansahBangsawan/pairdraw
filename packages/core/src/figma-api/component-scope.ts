import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'

/**
 * Refuse making a component from a layer that already belongs to one. Figma's
 * `createComponentFromNode` refuses a component, component set, or instance, and any layer inside them,
 * with `Cannot create component from node`. The editor keeps its own rule for component children
 * (`instancesOnly`) because Figma does not document the canvas command there.
 */
export function assertComponentSourceScope(
  graph: SceneGraph,
  nodeId: string,
  method: string,
  options: { instancesOnly?: boolean } = {}
): void {
  const node = graph.getNode(nodeId)
  if (!node) return
  const fail = (detail: string): never => {
    throw new Error(`in ${method}: Cannot create component from node. ${detail}`)
  }
  if (!options.instancesOnly) {
    if (node.type === 'INSTANCE')
      fail(`Instance "${node.name}" is already an instance; detach it first.`)
    if (node.type === 'COMPONENT' || node.type === 'COMPONENT_SET')
      fail(`"${node.name}" is already a component.`)
  }
  let parent: SceneNode | undefined = node.parentId ? graph.getNode(node.parentId) : undefined
  while (parent) {
    if (parent.type === 'INSTANCE')
      fail(
        `Instance "${parent.name}" keeps its own layers; detach it or create the component outside it.`
      )
    if (!options.instancesOnly && (parent.type === 'COMPONENT' || parent.type === 'COMPONENT_SET'))
      fail(`"${parent.name}" holds this layer; create the component outside it.`)
    parent = parent.parentId ? graph.getNode(parent.parentId) : undefined
  }
}
