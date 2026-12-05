import { pick } from 'es-toolkit'

import type { GridTrack, SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import {
  parseCSSAlignItems,
  parseCSSFlexDirection,
  parseCSSJustifyContent,
  parseCSSNumber,
  splitCSSValue
} from '@pairdraw/scene-graph/css'
import {
  autoLayoutSizingFields,
  fillSizingFields,
  layoutSizing,
  textAutoResizeFor
} from '@pairdraw/scene-graph/layout'

import type { DesignElement, DesignStyleDeclaration } from '../types'
import { pickStyle } from './css-values'

/**
 * How CSS lays an element and its children out, mapped onto auto layout: block flow stacks
 * children vertically and stretches block-level ones across, a flex container is a stack in its
 * direction that stretches items across by default, and inline-level content hugs.
 */
export type FlowKind = 'block' | 'flex' | 'grid' | 'inline'

/** The layout a child is placed in: its parent's flow, or none at the top of the page. */
export type ParentFlow = FlowKind | 'none'

/** Tags browsers lay out in a line by default. */
export const INLINE_TAGS = new Set([
  'a',
  'abbr',
  'b',
  'code',
  'del',
  'em',
  'i',
  'ins',
  'kbd',
  'label',
  'mark',
  's',
  'small',
  'span',
  'strong',
  'sub',
  'sup',
  'u'
])
const INLINE_BLOCK_TAGS = new Set(['button', 'img', 'input', 'select', 'textarea'])
/** Elements browsers center their text in by default. */
const CENTERED_TAGS = new Set(['button'])

/** What a run of text takes from its element: the properties CSS inherits, and decoration. */
const TEXT_PROPERTIES = [
  'color',
  'font-family',
  'font-size',
  'font-style',
  'font-weight',
  'letter-spacing',
  'line-height',
  'text-align',
  'text-decoration-line',
  'text-shadow',
  'text-transform',
  'white-space'
]

/**
 * The style a run of text directly inside an element takes from it. The element's own box,
 * position, and opacity stay on the element, so the text is neither placed nor faded twice.
 */
export function inheritedTextStyle(
  element: DesignElement,
  style: DesignStyleDeclaration
): DesignStyleDeclaration {
  const inherited = pick(style, TEXT_PROPERTIES)
  if (!inherited['text-align'] && CENTERED_TAGS.has(element.tagName.toLowerCase())) {
    inherited['text-align'] = 'center'
  }
  return inherited
}

/** The element's `display`, or the one browsers give its tag by default. */
export function elementDisplay(element: DesignElement, style: DesignStyleDeclaration): string {
  const display = pickStyle(style, 'display')?.trim().toLowerCase()
  if (display) return display
  const tag = element.tagName.toLowerCase()
  if (INLINE_TAGS.has(tag)) return 'inline'
  return INLINE_BLOCK_TAGS.has(tag) ? 'inline-block' : 'block'
}

/**
 * The flow an element lays its own children out in. An `inline-block` sits in a line but holds
 * a block of its own, so only a plain `inline` element lays its children out in a line.
 */
export function flowOf(display: string): FlowKind {
  if (display === 'flex' || display === 'inline-flex') return 'flex'
  if (display === 'grid' || display === 'inline-grid') return 'grid'
  return display === 'inline' ? 'inline' : 'block'
}

/** The most tracks a `repeat()` may expand to, so one value cannot grow a document. */
const MAX_GRID_TRACKS = 24

/** One column or row track of a grid, as CSS sizes it. */
function gridTrack(token: string): GridTrack | null {
  const value = token.trim().toLowerCase()
  if (value === 'auto' || value === 'min-content' || value === 'max-content') {
    return { sizing: 'AUTO', value: 0 }
  }
  if (value.startsWith('fit-content(')) return { sizing: 'AUTO', value: 0 }
  if (value.startsWith('minmax(')) {
    const bounds = value.slice('minmax('.length, -1).split(',')
    // A minimum the track cannot exceed keeps the track's smallest size; the maximum sizes it.
    return gridTrack(bounds.at(1) ?? bounds.at(0) ?? '')
  }
  const fraction = /^([\d.]+)fr$/.exec(value)
  if (fraction) return { sizing: 'FR', value: Number(fraction[1]) }
  const length = /^(-?[\d.]+)(px|rem|em)$/.exec(value)
  if (length) return { sizing: 'FIXED', value: Number(length[1]) }
  if (/^-?[\d.]+$/.test(value)) return { sizing: 'FIXED', value: Number(value) }
  return null
}

/**
 * The tracks a `grid-template-columns` or `grid-template-rows` value names. `undefined` when the
 * value has a track this document cannot place, as `auto-fit` needs a width known at layout time
 * and a percentage track a container size; the caller then keeps the content in block flow.
 */
export function gridTracks(value: string | undefined): GridTrack[] | undefined {
  const trimmed = value?.trim()
  if (!trimmed || trimmed === 'none' || trimmed === 'subgrid') return undefined
  const tracks: GridTrack[] = []
  for (const token of splitCSSValue(trimmed)) {
    const repeat = /^repeat\(\s*([^,]+),\s*(.+)\)$/i.exec(token)
    if (repeat) {
      const count = Number(repeat[1])
      if (!Number.isInteger(count) || count < 1 || count > MAX_GRID_TRACKS) return undefined
      const inner = gridTracks(repeat[2])
      if (!inner || inner.length === 0) return undefined
      for (let index = 0; index < count; index++) tracks.push(...inner)
      continue
    }
    const track = gridTrack(token)
    if (!track) return undefined
    tracks.push(track)
  }
  return tracks.length > 0 && tracks.length <= MAX_GRID_TRACKS ? tracks : undefined
}

/** The lines `grid-column` or `grid-row` names: a start line and a span, or a bare span. */
export function gridLines(value: string | undefined): { start: number; span: number } | null {
  const trimmed = value?.trim().toLowerCase()
  if (!trimmed) return null
  const span = /^span\s+(\d+)$/.exec(trimmed)
  if (span) return { start: 0, span: Number(span[1]) }
  const lines = /^(\d+)\s*\/\s*(?:span\s+)?(\d+)$/.exec(trimmed)
  if (lines) {
    const start = Number(lines[1])
    const end = Number(lines[2])
    return { start, span: Math.max(1, end - start) }
  }
  return null
}

/** Whether the element sits in a line rather than on its own row, so it hugs its content. */
function isInlineLevel(display: string): boolean {
  return display.startsWith('inline')
}

/** Where a grid places a child, from `grid-column` and `grid-row`. */
export function applyGridPlacement(node: SceneNode, style: DesignStyleDeclaration): void {
  const column = gridLines(pickStyle(style, 'grid-column') ?? gridColumnShorthand(style))
  const row = gridLines(pickStyle(style, 'grid-row') ?? gridRowShorthand(style))
  if (!column && !row) return
  node.gridPosition = {
    column: column?.start ?? 0,
    row: row?.start ?? 0,
    columnSpan: Math.max(1, column?.span ?? 1),
    rowSpan: Math.max(1, row?.span ?? 1)
  }
}

/** `grid-area: 2 / 1 / 4 / 3`, as a start line and a span on each axis. */
function gridColumnShorthand(style: DesignStyleDeclaration): string | undefined {
  const heading = gridAreaLines(style)
  if (!heading) return undefined
  return `${heading.startColumn} / ${heading.endColumn}`
}

function gridRowShorthand(style: DesignStyleDeclaration): string | undefined {
  const heading = gridAreaLines(style)
  if (!heading) return undefined
  return `${heading.startRow} / ${heading.endRow}`
}

function gridAreaLines(style: DesignStyleDeclaration) {
  const parts = pickStyle(style, 'grid-area')
    ?.trim()
    .split(/\s*\/\s*/)
  if (!parts || parts.length < 2) return null
  const startRow = parts.at(0) ?? ''
  const startColumn = parts.at(1) ?? ''
  return {
    startRow,
    startColumn,
    endRow: parts.at(2) ?? startRow,
    endColumn: parts.at(3) ?? startColumn
  }
}

function textAlignAxis(element: DesignElement, style: DesignStyleDeclaration) {
  const align = pickStyle(style, 'text-align')?.trim().toLowerCase()
  if (align === 'center') return 'CENTER'
  if (align === 'right' || align === 'end') return 'MAX'
  if (align) return 'MIN'
  return CENTERED_TAGS.has(element.tagName.toLowerCase()) ? 'CENTER' : 'MIN'
}

function alignContentKeyword(value: string | undefined): string | undefined {
  const trimmed = value?.trim().toLowerCase()
  if (!trimmed) return undefined
  const words = trimmed.split(/\s+/)
  if (words[0] === 'safe' || words[0] === 'unsafe') words.shift()
  return words.length === 1 ? words[0] : undefined
}

const ALIGN_CONTENT_MAP = new Map<string, SceneNode['counterAxisAlign']>([
  ['start', 'MIN'],
  ['flex-start', 'MIN'],
  ['center', 'CENTER'],
  ['end', 'MAX'],
  ['flex-end', 'MAX']
])

/** The gap between a flex container's wrapped lines. */
function crossGap(node: SceneNode, style: DesignStyleDeclaration): number {
  const property = node.layoutMode === 'VERTICAL' ? 'column-gap' : 'row-gap'
  return parseCSSNumber(pickStyle(style, property)) ?? parseCSSNumber(pickStyle(style, 'gap')) ?? 0
}

/**
 * How a wrapped flex container with a fixed cross size aligns its lines by `align-content`:
 * a `counterAxisAlign`, `SPACE_BETWEEN`, or `undefined` where the lines keep the alignment
 * `align-items` gives them. Hugging containers stay untouched to preserve `align-items` and gaps.
 */
function wrappedLinesAlign(
  node: SceneNode,
  style: DesignStyleDeclaration
): SceneNode['counterAxisAlign'] | 'SPACE_BETWEEN' | undefined {
  if (node.layoutWrap !== 'WRAP') return undefined
  const crossProperty = node.layoutMode === 'VERTICAL' ? 'width' : 'height'
  if (parseCSSNumber(pickStyle(style, crossProperty)) === null) return undefined
  const keyword = alignContentKeyword(pickStyle(style, 'align-content'))
  // In a flex container `stretch` behaves as `normal`: lines share the free space and items keep
  // `align-items`, which is what auto layout does with its own alignment.
  if (!keyword || keyword === 'normal' || keyword === 'stretch') return undefined
  if (keyword === 'space-between') {
    // Space between lines takes the place of the gap between them in auto layout, which loses the
    // gap a browser keeps once the lines and gaps overflow; with a gap the lines stay as they were.
    return crossGap(node, style) === 0 ? 'SPACE_BETWEEN' : undefined
  }
  return ALIGN_CONTENT_MAP.get(keyword)
}

/**
 * Aligns a wrapped flex container's lines by `align-content`, once its items are built with the
 * alignment `align-items` gives them. Auto layout aligns the items within each line by
 * `counterAxisAlign` too, so where `align-content` takes that over, each in-flow item without an
 * `align-self` of its own keeps the container's `align-items`.
 *
 * Layout places a single line with a stretching item at the container's start whatever the
 * content alignment says, so a container with a stretching item keeps its lines as they were
 * unless they start at the top anyway.
 */
export function applyWrappedAlignContent(
  graph: SceneGraph,
  node: SceneNode,
  style: DesignStyleDeclaration
): void {
  const lines = wrappedLinesAlign(node, style)
  const itemAlign = node.counterAxisAlign
  if (!lines || lines === itemAlign) return
  const items = graph.getChildren(node.id).filter((child) => child.layoutPositioning !== 'ABSOLUTE')
  const stretches = items.some(
    (item) =>
      item.layoutAlignSelf === 'STRETCH' ||
      (item.layoutAlignSelf === 'AUTO' && itemAlign === 'STRETCH')
  )
  // A stretching item would fill its line and the space after it under SPACE_BETWEEN.
  if (lines === 'SPACE_BETWEEN') {
    if (!stretches) node.counterAxisAlignContent = 'SPACE_BETWEEN'
    return
  }
  if (lines !== 'MIN' && stretches) return
  for (const item of items) {
    if (item.layoutAlignSelf === 'AUTO') item.layoutAlignSelf = itemAlign
  }
  node.counterAxisAlign = lines
}

/** The auto layout an element's own flow gives its children. */
export function applyContainerLayout(
  node: SceneNode,
  element: DesignElement,
  style: DesignStyleDeclaration,
  flow: FlowKind
): void {
  if (flow === 'flex') {
    node.layoutMode = parseCSSFlexDirection(pickStyle(style, 'flex-direction')) ?? 'HORIZONTAL'
    node.primaryAxisAlign = parseCSSJustifyContent(pickStyle(style, 'justify-content')) ?? 'MIN'
    // Flex items stretch across the container unless `align-items` says otherwise.
    node.counterAxisAlign = parseCSSAlignItems(pickStyle(style, 'align-items')) ?? 'STRETCH'
    node.layoutWrap = pickStyle(style, 'flex-wrap') === 'wrap' ? 'WRAP' : 'NO_WRAP'
    return
  }
  if (flow === 'grid') {
    const columns = gridTracks(pickStyle(style, 'grid-template-columns'))
    // Tracks the document cannot place, such as `auto-fit`, keep the content in block flow.
    if (columns) {
      node.layoutMode = 'GRID'
      node.gridTemplateColumns = columns
      const rows = gridTracks(pickStyle(style, 'grid-template-rows'))
      if (rows) node.gridTemplateRows = rows
      return
    }
  }
  if (flow === 'grid' || flow === 'block') {
    node.layoutMode = 'VERTICAL'
    // Browsers center a button's content both ways.
    if (CENTERED_TAGS.has(element.tagName.toLowerCase())) {
      node.primaryAxisAlign = 'CENTER'
      node.counterAxisAlign = 'CENTER'
    }
    return
  }
  // Inline content runs in a line, aligned by `text-align`.
  node.layoutMode = 'HORIZONTAL'
  node.primaryAxisAlign = textAlignAxis(element, style)
  node.counterAxisAlign = 'CENTER'
}

function grows(style: DesignStyleDeclaration): boolean {
  const grow = parseCSSNumber(pickStyle(style, 'flex-grow'))
  if (grow !== null) return grow > 0
  const flex = pickStyle(style, 'flex')?.trim().split(/\s+/)[0]
  if (flex === 'auto') return true
  const shorthand = parseCSSNumber(flex)
  return shorthand !== null && shorthand > 0
}

function isFullSize(style: DesignStyleDeclaration, property: 'width' | 'height'): boolean {
  return pickStyle(style, property)?.trim() === '100%'
}

interface BoxSize {
  fixedWidth: boolean
  fixedHeight: boolean
}

/** Fill from the parent's flow: block children across, growing items along, `100%` either way. */
function applyParentFill(
  graph: SceneGraph,
  node: SceneNode,
  style: DesignStyleDeclaration,
  display: string,
  parentFlow: ParentFlow,
  { fixedWidth, fixedHeight }: BoxSize
): void {
  const parent = node.parentId ? graph.getNode(node.parentId) : undefined
  const parentLayout = parent?.layoutMode ?? 'NONE'
  if (!parent || parentLayout === 'NONE' || node.layoutPositioning === 'ABSOLUTE') return
  const fill = (axis: 'HORIZONTAL' | 'VERTICAL') =>
    Object.assign(node, fillSizingFields(parentLayout, axis))
  const mainAxis = parentLayout === 'VERTICAL' ? 'VERTICAL' : 'HORIZONTAL'
  // A box sized to its content, as an inline-block, a flex item, or an absolute box is, has no
  // width of its own for block children to fill; they size it instead.
  const block = parentFlow === 'block' && !isInlineLevel(display) && !fixedWidth
  if (block && hasDefiniteWidth(graph, parent)) fill('HORIZONTAL')
  // A grid item sits in its cell at its own size; only an explicit 100% fills it.
  if (parentFlow === 'flex' && grows(style)) fill(mainAxis)
  if (isFullSize(style, 'width')) fill('HORIZONTAL')
  if (isFullSize(style, 'height')) fill('VERTICAL')
  if (parentFlow === 'flex') keepFixedCrossSize(node, parent, mainAxis, { fixedWidth, fixedHeight })
}

/** An item with its own cross size keeps it in a stretching flex container, as in CSS. */
function keepFixedCrossSize(
  node: SceneNode,
  parent: SceneNode,
  mainAxis: 'HORIZONTAL' | 'VERTICAL',
  { fixedWidth, fixedHeight }: BoxSize
): void {
  const crossFixed = mainAxis === 'VERTICAL' ? fixedWidth : fixedHeight
  const inheritsStretch = node.layoutAlignSelf === 'AUTO' && parent.counterAxisAlign === 'STRETCH'
  if (crossFixed && inheritsStretch) node.layoutAlignSelf = 'MIN'
}

function hasDefiniteWidth(graph: SceneGraph, node: SceneNode): boolean {
  return layoutSizing(graph, node, 'HORIZONTAL') !== 'HUG'
}

/**
 * Whether CSS keeps the text on its lines however narrow its box, and the text starts at the
 * box's start edge, so its own width places it as the box does. A box narrower than the text
 * clips it rather than breaking it, which wrapping text measured in other fonts would do.
 */
function staysOnItsLines(style: DesignStyleDeclaration): boolean {
  const whiteSpace = pickStyle(style, 'white-space')?.trim()
  const align = pickStyle(style, 'text-align')?.trim() ?? 'start'
  return (whiteSpace === 'nowrap' || whiteSpace === 'pre') && ['start', 'left'].includes(align)
}

/**
 * Text wraps where its width is fixed or fills a parent with a width of its own, and hugs its
 * content otherwise. It is measured when the document is laid out.
 */
function applyTextSizing(graph: SceneGraph, node: SceneNode, size: BoxSize): void {
  const parent = node.parentId ? graph.getNode(node.parentId) : undefined
  const fillsWidth =
    parent !== undefined &&
    hasDefiniteWidth(graph, parent) &&
    layoutSizing(graph, node, 'HORIZONTAL') === 'FILL'
  const wraps = size.fixedWidth || fillsWidth
  node.textAutoResize = wraps ? textAutoResizeFor(false, !size.fixedHeight) : 'WIDTH_AND_HEIGHT'
  // Wrapping text starts at its content's width.
  if (!size.fixedWidth) node.width = 0
  if (!size.fixedHeight) node.height = 0
}

/**
 * How a child sizes in its parent's flow, as CSS sizes it: an explicit size is fixed, block-level
 * children of block flow and items of a stretching flex container fill across, a growing flex
 * item fills along, `100%` fills, and everything else hugs. Text that fills its width wraps.
 */
export function applyFlowSizing(
  graph: SceneGraph,
  node: SceneNode,
  style: DesignStyleDeclaration,
  display: string,
  parentFlow: ParentFlow
): void {
  const size: BoxSize = {
    fixedWidth: parseCSSNumber(pickStyle(style, 'width')) !== null,
    fixedHeight: parseCSSNumber(pickStyle(style, 'height')) !== null
  }
  if (node.layoutMode !== 'NONE') {
    const own = (fixed: boolean) => (fixed ? 'FIXED' : 'HUG')
    // A grid frame sizes itself like a row: its primary axis is the width its columns add up to.
    const direction = node.layoutMode === 'GRID' ? 'HORIZONTAL' : node.layoutMode
    Object.assign(
      node,
      autoLayoutSizingFields(direction, own(size.fixedWidth), own(size.fixedHeight))
    )
  }
  if (node.type === 'TEXT' && staysOnItsLines(style)) {
    applyTextSizing(graph, node, { fixedWidth: false, fixedHeight: size.fixedHeight })
    return
  }
  applyParentFill(graph, node, style, display, parentFlow, size)
  if (node.type === 'TEXT') applyTextSizing(graph, node, size)
}
