import * as v from 'valibot'

import type { FigmaNodeProxy } from '#core/figma-api'
import { PairdrawAPI } from '#core/pairdraw-api'
import { lengthShorthandInput, parseLengthShorthand } from '#core/tools/css/shorthand'
import { toolNumber, nodeIdInputSchema, defineTool, nodeNotFound } from '#core/tools/schema'

type SpacingArgs = { padding?: number | string; gap?: number | string }

/** Parses the shorthand before the frame changes, so bad input leaves it as it was. */
function parseSpacing(
  args: SpacingArgs
): { padding?: number[]; gap?: number[] } | { error: string } {
  const parsed: { padding?: number[]; gap?: number[] } = {}
  if (args.padding !== undefined) {
    const padding = parseLengthShorthand(args.padding, 4, 'padding')
    if ('error' in padding) return padding
    parsed.padding = padding
  }
  if (args.gap !== undefined) {
    const gap = parseLengthShorthand(args.gap, 2, 'gap')
    if ('error' in gap) return gap
    parsed.gap = gap
  }
  return parsed
}

function writeSpacing(node: FigmaNodeProxy, spacing: { padding?: number[]; gap?: number[] }): void {
  if (spacing.padding) {
    const [top, right, bottom, left] = spacing.padding
    node.paddingTop = top
    node.paddingRight = right
    node.paddingBottom = bottom
    node.paddingLeft = left
  }
  if (spacing.gap) {
    node.itemSpacing = spacing.gap[0]
    node.counterAxisSpacing = spacing.gap[1]
  }
}

export const setLayout = defineTool({
  name: 'set_layout',

  description:
    'Set auto-layout (flexbox) on a frame. Direction, alignment, spacing, padding, which also take CSS shorthand: padding="16px 24px", gap="12px 4px".',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: v.pipe(v.string(), v.description('Frame node ID')),
    direction: v.optional(
      v.pipe(
        v.picklist(['HORIZONTAL', 'VERTICAL']),
        v.description('Layout direction (keeps current if omitted)')
      )
    ),
    spacing: v.optional(
      toolNumber(
        v.pipe(
          v.number(),
          v.minValue(0),
          v.description('Gap between items (only changes if provided)')
        )
      )
    ),
    padding: v.optional(
      lengthShorthandInput(
        'Padding: one length for every side, or CSS shorthand "16px 24px" / "8px 16px 4px 24px"'
      )
    ),
    gap: v.optional(
      lengthShorthandInput('Gap: one length, or "12px 4px" for main-axis and cross-axis spacing')
    ),
    padding_horizontal: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(0), v.description('Horizontal padding')))
    ),
    padding_vertical: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(0), v.description('Vertical padding')))
    ),
    align: v.optional(
      v.pipe(
        v.picklist(['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_AROUND']),
        v.description(
          'Primary axis alignment (only changes if provided). SPACE_AROUND gives each child an equal share of the free space, half on each side, on top of the gap'
        )
      )
    ),
    counter_align: v.optional(
      v.pipe(
        v.picklist(['MIN', 'CENTER', 'MAX', 'STRETCH']),
        v.description('Cross axis alignment (only changes if provided)')
      )
    ),
    flow_direction: v.optional(
      v.pipe(
        v.picklist(['AUTO', 'LTR', 'RTL']),
        v.description('Child flow direction for auto-layout. AUTO inherits from parent.')
      )
    ),
    wrap: v.optional(
      v.pipe(
        v.picklist(['NO_WRAP', 'WRAP']),
        v.description('Wrap children onto more than one line')
      )
    ),
    counter_align_content: v.optional(
      v.pipe(
        v.picklist(['AUTO', 'SPACE_BETWEEN']),
        v.description('Cross-axis spacing of wrapped lines')
      )
    ),
    first_on_top: v.optional(
      v.pipe(v.boolean(), v.description('Draw the first child on top of the later ones'))
    )
  }),
  execute: (figma, args) => {
    const spacing = parseSpacing(args)
    if ('error' in spacing) return spacing

    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)

    const raw = figma.graph.getNode(args.id)
    // A page holds layers; it is not a frame, so nothing lays it out.
    if (raw?.type === 'CANVAS')
      return {
        error: `A page cannot hold auto layout. Set it on a frame inside the page (${args.id}).`
      }
    if (!args.direction && raw?.layoutMode === 'NONE') {
      return {
        error: 'Frame has no auto-layout. Pass direction ("HORIZONTAL" or "VERTICAL") to enable it.'
      }
    }

    const wasNone = raw?.layoutMode === 'NONE'
    if (args.direction) node.layoutMode = args.direction
    if (wasNone) {
      node.primaryAxisSizingMode = 'AUTO'
      node.counterAxisSizingMode = 'AUTO'
    }
    if (args.spacing !== undefined) node.itemSpacing = args.spacing
    if (args.align !== undefined) node.primaryAxisAlignItems = args.align
    if (args.counter_align !== undefined) node.counterAxisAlignItems = args.counter_align
    if (args.flow_direction !== undefined)
      new PairdrawAPI(figma).setLayoutDirection(node, args.flow_direction)
    if (args.wrap !== undefined) node.layoutWrap = args.wrap
    if (args.counter_align_content !== undefined)
      node.counterAxisAlignContent = args.counter_align_content
    if (args.first_on_top !== undefined) node.itemReverseZIndex = args.first_on_top

    writeSpacing(node, spacing)
    if (args.padding_horizontal !== undefined) {
      node.paddingLeft = args.padding_horizontal
      node.paddingRight = args.padding_horizontal
    }
    if (args.padding_vertical !== undefined) {
      node.paddingTop = args.padding_vertical
      node.paddingBottom = args.padding_vertical
    }

    return { id: args.id, spacing: node.itemSpacing }
  }
})

export const setConstraints = defineTool({
  name: 'set_constraints',

  description: 'Set resize constraints for a node within its parent.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    horizontal: v.optional(
      v.pipe(
        v.picklist(['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE']),
        v.description('Horizontal constraint')
      )
    ),
    vertical: v.optional(
      v.pipe(
        v.picklist(['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE']),
        v.description('Vertical constraint')
      )
    )
  }),
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    if (args.horizontal || args.vertical) {
      node.constraints = {
        horizontal: args.horizontal ?? node.constraints.horizontal,
        vertical: args.vertical ?? node.constraints.vertical
      }
    }
    return { id: args.id, constraints: node.constraints }
  }
})

export const setLayoutChild = defineTool({
  name: 'set_layout_child',

  description:
    'Configure auto-layout child: sizing (FIXED/HUG/FILL), grow, alignment, absolute positioning.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: v.pipe(v.string(), v.description('Child node ID')),
    sizing_horizontal: v.optional(
      v.pipe(v.picklist(['FIXED', 'HUG', 'FILL']), v.description('Horizontal sizing mode'))
    ),
    sizing_vertical: v.optional(
      v.pipe(v.picklist(['FIXED', 'HUG', 'FILL']), v.description('Vertical sizing mode'))
    ),
    grow: v.optional(
      toolNumber(
        v.pipe(v.number(), v.minValue(0), v.description('Flex grow factor (0 = fixed, 1 = grow)'))
      )
    ),
    align_self: v.optional(
      v.pipe(
        v.picklist(['INHERIT', 'MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']),
        v.description('Self alignment override (cross-axis)')
      )
    ),
    positioning: v.optional(
      v.pipe(
        v.picklist(['AUTO', 'ABSOLUTE']),
        v.description('ABSOLUTE to take node out of auto-layout flow')
      )
    )
  }),
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    const updated: string[] = []
    if (args.sizing_horizontal !== undefined) {
      node.layoutSizingHorizontal = args.sizing_horizontal
      updated.push('layoutSizingHorizontal')
    }
    if (args.sizing_vertical !== undefined) {
      node.layoutSizingVertical = args.sizing_vertical
      updated.push('layoutSizingVertical')
    }
    if (args.grow !== undefined) {
      node.layoutGrow = args.grow
      updated.push('layoutGrow')
    }
    if (args.align_self !== undefined) {
      node.layoutAlign = args.align_self
      updated.push('layoutAlign')
    }
    if (args.positioning !== undefined) {
      node.layoutPositioning = args.positioning
      updated.push('layoutPositioning')
    }
    return { id: args.id, updated }
  }
})
