import { h, type FunctionalComponent, type VNode } from 'vue'

import { ROLES, type Role } from './palette'
import { HEART, ICONS, type DemoNode, type Paint } from './scene'

const isRole = (paint: Paint): paint is Role => ROLES.some((role) => role === paint)

const color = (paint: Paint | undefined): string | undefined =>
  paint && isRole(paint) ? `var(--demo-${paint})` : paint

function draw(node: DemoNode): VNode {
  const style: Record<string, string | number | undefined> = {
    position: 'absolute',
    left: `${node.x}px`,
    top: `${node.y}px`,
    width: `${node.width}px`,
    height: `${node.height}px`
  }
  if (node.kind === 'text') {
    return h(
      'span',
      {
        class: 'demo-text',
        style: {
          ...style,
          color: color(node.fill),
          fontSize: `${node.size}px`,
          fontWeight: node.weight,
          textAlign: node.align,
          whiteSpace: node.height > (node.size ?? 0) * 2 ? 'normal' : 'nowrap'
        }
      },
      node.text
    )
  }
  if (node.kind === 'heart' || node.kind === 'icon') {
    const heart = node.kind === 'heart'
    const paths = heart ? [HEART] : ICONS[node.icon ?? 'bag']
    return h(
      'svg',
      {
        style: { ...style, color: color(node.fill) },
        viewBox: heart ? '0 0 100 100' : '0 0 24 24',
        fill: heart ? 'currentColor' : 'none',
        stroke: heart ? 'none' : 'currentColor',
        'stroke-width': 2,
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round'
      },
      paths.map((d) => h('path', { d }))
    )
  }
  return h(
    'span',
    {
      // Where a thrown colour lands: the nearest part around it whose fill has a role.
      'data-role': node.fill && isRole(node.fill) ? node.fill : undefined,
      style: {
        ...style,
        background: color(node.fill),
        borderRadius: node.kind === 'ellipse' ? '50%' : `${node.radius ?? 0}px`,
        overflow: node.clip ? 'hidden' : undefined
      }
    },
    node.children?.map(draw)
  )
}

/** Shows parts of a demo drawing. It is a picture: what it means is said around it. */
export const SceneView: FunctionalComponent<{ nodes: readonly DemoNode[] }> = ({ nodes }) =>
  nodes.map(draw)
SceneView.props = ['nodes']
