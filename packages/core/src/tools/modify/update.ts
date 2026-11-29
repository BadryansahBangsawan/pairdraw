import * as v from 'valibot'

import type { SceneNode } from '@pairdraw/scene-graph'
import { OVERFLOW_DIRECTIONS, SCROLL_BEHAVIORS } from '@pairdraw/scene-graph/constants'
import { styleDetachmentChanges } from '@pairdraw/scene-graph/shared-styles'

import { assertNodeEditable } from '#core/editor/capabilities'
import type { FigmaNodeProxy } from '#core/figma-api'
import { toolNumber, nodeIdInputSchema, defineTool, nodeNotFound } from '#core/tools/schema'

/** The size of a layer and how auto layout or its text sizes it, which a resize may change. */
function sizing(node: FigmaNodeProxy) {
  return {
    width: node.width,
    height: node.height,
    layoutSizingHorizontal: node.layoutSizingHorizontal,
    layoutSizingVertical: node.layoutSizingVertical,
    textAutoResize: node.textAutoResize
  }
}

/**
 * Resizes a layer and names what the resize changed: a layer inside an instance keeps its size,
 * as in Figma, while an auto layout frame or a text given its own size stops sizing itself.
 */
function resized(node: FigmaNodeProxy, width = node.width, height = node.height): string[] {
  const before = sizing(node)
  node.resize(width, height)
  const after = sizing(node)
  const changed = after.width !== before.width || after.height !== before.height ? ['size'] : []
  for (const key of ['layoutSizingHorizontal', 'layoutSizingVertical', 'textAutoResize'] as const)
    if (after[key] !== before[key]) changed.push(key)
  return changed
}

const SCROLLING_TYPES: ReadonlySet<string> = new Set(['FRAME', 'COMPONENT', 'INSTANCE'])

/** Why a layer cannot take overflow scrolling, or null when it can, as Figma's frames take it. */
export function scrollRefusal(node: FigmaNodeProxy): string | null {
  if (SCROLLING_TYPES.has(node.type)) return null
  return `Only a frame, component or instance scrolls; ${node.type} "${node.name}" cannot.`
}

/** Overflow scrolling in play, as Figma's `overflowDirection`. */
export function overflowDirectionInput() {
  return v.pipe(
    v.picklist(OVERFLOW_DIRECTIONS),
    v.description(
      'Overflow scrolling in prototype play (FRAME, COMPONENT, INSTANCE). A nested frame scrolls ' +
        'only while it clips its content.'
    )
  )
}

/** How a layer moves while its parent frame scrolls in prototype play. */
export function scrollBehaviorInput() {
  return v.pipe(
    v.picklist(SCROLL_BEHAVIORS),
    v.description(
      'Scroll behavior in prototype play: SCROLLS moves with the content, FIXED stays in the ' +
        "frame, STICKY_SCROLLS scrolls until it reaches the frame's top or left edge."
    )
  )
}

/** Why this edit cannot run, before anything is written. */
function editRefusal(
  node: FigmaNodeProxy,
  args: { overflow_direction?: string; boolean_operation?: string }
): string | null {
  if (args.overflow_direction !== undefined) return scrollRefusal(node)
  if (args.boolean_operation !== undefined && node.type !== 'BOOLEAN_OPERATION')
    return `Only a boolean operation has boolean_operation; ${node.type} "${node.name}" does not.`
  return null
}

export const updateNode = defineTool({
  name: 'update_node',

  description:
    'Update properties of an existing node: position, size, opacity, corner radius, visibility, text, font, overflow scrolling.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    x: v.optional(toolNumber(v.pipe(v.number(), v.description('X position')))),
    y: v.optional(toolNumber(v.pipe(v.number(), v.description('Y position')))),
    width: v.optional(toolNumber(v.pipe(v.number(), v.minValue(1), v.description('Width')))),
    height: v.optional(toolNumber(v.pipe(v.number(), v.minValue(1), v.description('Height')))),
    opacity: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(0), v.maxValue(1), v.description('Opacity (0-1)')))
    ),
    corner_radius: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(0), v.description('Corner radius')))
    ),
    visible: v.optional(v.pipe(v.boolean(), v.description('Visibility'))),
    text: v.optional(v.pipe(v.string(), v.description('Text content (TEXT nodes)'))),
    text_direction: v.optional(
      v.pipe(v.picklist(['AUTO', 'LTR', 'RTL']), v.description('Text direction for TEXT nodes'))
    ),
    flow_direction: v.optional(
      v.pipe(
        v.picklist(['AUTO', 'LTR', 'RTL']),
        v.description('Auto-layout flow direction for FRAME nodes')
      )
    ),
    font_size: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(1), v.description('Font size')))
    ),
    font_weight: v.optional(
      toolNumber(
        v.pipe(v.number(), v.minValue(100), v.maxValue(900), v.description('Font weight (100-900)'))
      )
    ),
    name: v.optional(v.pipe(v.string(), v.description('Layer name'))),
    overflow_direction: v.optional(overflowDirectionInput()),
    scroll_behavior: v.optional(scrollBehaviorInput()),
    boolean_operation: v.optional(
      v.pipe(
        v.picklist(['UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE']),
        v.description('How a BOOLEAN_OPERATION combines its children')
      )
    )
  }),
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    assertNodeEditable(figma.graph, args.id)
    // Refused before anything is written, so the call changes all or nothing.
    const refusal = editRefusal(node, args)
    if (refusal) return { error: refusal }
    // Written to the layer directly, since the plugin setters need a loaded font; an edit to a
    // text style's field leaves the style, as the editor's updates do.
    const editTypography = (changes: Partial<SceneNode>) => {
      const scene = figma.graph.getNode(args.id)
      if (scene) figma.graph.updateNode(args.id, styleDetachmentChanges(scene, changes))
    }
    const updated: string[] = []
    if (args.x !== undefined) {
      node.x = args.x
      updated.push('x')
    }
    if (args.y !== undefined) {
      node.y = args.y
      updated.push('y')
    }
    if (args.width !== undefined || args.height !== undefined)
      updated.push(...resized(node, args.width, args.height))
    if (args.opacity !== undefined) {
      node.opacity = args.opacity
      updated.push('opacity')
    }
    if (args.corner_radius !== undefined) {
      node.cornerRadius = args.corner_radius
      updated.push('cornerRadius')
    }
    if (args.visible !== undefined) {
      node.visible = args.visible
      updated.push('visible')
    }
    if (args.name !== undefined) {
      node.name = args.name
      updated.push('name')
    }
    if (args.text !== undefined) {
      figma.graph.updateNode(node.id, { text: args.text })
      updated.push('text')
    }
    if (args.text_direction !== undefined) {
      figma.graph.updateNode(node.id, {
        textDirection: args.text_direction
      })
      updated.push('textDirection')
    }
    if (args.flow_direction !== undefined) {
      figma.graph.updateNode(node.id, {
        layoutDirection: args.flow_direction
      })
      updated.push('layoutDirection')
    }
    if (args.font_size !== undefined) {
      editTypography({ fontSize: args.font_size })
      updated.push('fontSize')
    }
    if (args.font_weight !== undefined) {
      editTypography({ fontWeight: args.font_weight })
      updated.push('fontWeight')
    }
    if (args.overflow_direction !== undefined) {
      node.overflowDirection = args.overflow_direction
      updated.push('overflowDirection')
    }
    if (args.scroll_behavior !== undefined) {
      node.scrollBehavior = args.scroll_behavior
      updated.push('scrollBehavior')
    }
    if (args.boolean_operation !== undefined) {
      node.booleanOperation = args.boolean_operation
      updated.push('booleanOperation')
    }
    return { id: args.id, updated }
  }
})
