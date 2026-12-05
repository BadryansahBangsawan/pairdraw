import { describe, expect, test } from 'bun:test'

import { BOARD_TOOL_SHORTCUTS, resolveEditorProfile, TOOL_SHORTCUTS } from '@pairdraw/core'
import type { DocumentKind } from '@pairdraw/scene-graph'

import {
  combineToolbarEntry,
  DEFAULT_TOOLBAR_LAYOUT,
  detachToolbarEntry,
  joinToolbarEntry,
  moveToolbarEntry,
  normalizeToolbarLayout,
  placeToolbarEntry,
  setToolbarEntryHidden,
  toolbarDropOperations,
  toolbarItems,
  toolbarLayoutFor,
  toolbarRows,
  type ToolbarEntry,
  type ToolbarLayout
} from '@/app/editor/toolbar/layout'
import { toolShortcutLabels } from '@/app/editor/toolbar/shortcuts'

const SHAPES: ToolbarEntry[] = ['RECTANGLE', 'LINE', 'ELLIPSE', 'POLYGON', 'STAR']
const SHORTCUTS = toolShortcutLabels(TOOL_SHORTCUTS, 'mac')
const LABELS = { ...SHORTCUTS }

function layout(groups: ToolbarEntry[][], hidden: ToolbarEntry[] = []): ToolbarLayout {
  return normalizeToolbarLayout(groups, hidden)
}

describe('normalizeToolbarLayout', () => {
  test('keeps the default layout as it is', () => {
    expect(layout(DEFAULT_TOOLBAR_LAYOUT.groups, DEFAULT_TOOLBAR_LAYOUT.hidden)).toEqual(
      DEFAULT_TOOLBAR_LAYOUT
    )
  })

  test('drops unknown entries, repeats and empty groups', () => {
    const groups = [['SELECT', 'LASSO', 'SELECT'], [], ['FRAME', 'SECTION', 'FRAME']]
    const result = normalizeToolbarLayout(groups, ['HAND', 'HAND', 'GHOST'])
    // Scale, which the stored layout lacks, joins Move's flyout, its default place.
    expect(result.groups.slice(0, 2)).toEqual([
      ['SELECT', 'SCALE'],
      ['FRAME', 'SECTION']
    ])
    // The shape and connector tools are placed hidden, as the default layout keeps them.
    expect(result.hidden).toEqual(['HAND', 'SHAPE_WITH_TEXT', 'CONNECTOR'])
  })

  test('never hides Move', () => {
    expect(layout(DEFAULT_TOOLBAR_LAYOUT.groups, ['SELECT', 'PEN']).hidden).toEqual(['PEN'])
  })

  test('keeps commands out of flyouts', () => {
    const result = layout([['SELECT', 'insert-icon', 'HAND'], ['COMMENT']])
    expect(result.groups.slice(-7)).toEqual([
      ['STICKY'],
      ['SHAPE_WITH_TEXT'],
      ['CONNECTOR'],
      ['insert-icon'],
      ['HAND', 'ZOOM'],
      ['COMMENT'],
      ['place-image']
    ])
  })

  test('puts a tool the stored layout lacks into its default flyout', () => {
    const result = layout([['SELECT'], ['STAR', 'RECTANGLE', 'ELLIPSE'], ['LINE']])
    expect(result.groups[2]).toEqual(['STAR', 'RECTANGLE', 'ELLIPSE', 'POLYGON'])
    expect(result.groups.at(-1)).toEqual(['LINE'])
  })

  test('places a tool whose flyout is gone after the entry before it by default', () => {
    const stored: ToolbarEntry[][] = [['TEXT'], ['SELECT'], SHAPES, ['HAND']]
    expect(layout(stored).groups).toEqual([
      ['TEXT'],
      ['STICKY'],
      ['SHAPE_WITH_TEXT'],
      ['CONNECTOR'],
      ['SELECT', 'SCALE'],
      ['FRAME', 'SECTION'],
      SHAPES,
      ['PEN', 'PENCIL'],
      ['SLICE'],
      ['HAND', 'ZOOM'],
      ['COMMENT'],
      ['place-image'],
      ['insert-icon']
    ])
  })
})

describe('tools hidden by default', () => {
  test('the design toolbar shows the sticky note and hides the shape and connector', () => {
    const shown = toolbarItems(DEFAULT_TOOLBAR_LAYOUT, LABELS, SHORTCUTS).map((item) =>
      item.kind === 'tool' ? item.tool.key : item.action
    )
    expect(shown).toContain('STICKY')
    expect(shown).not.toContain('SHAPE_WITH_TEXT')
    expect(shown).not.toContain('CONNECTOR')
    // The sticky note has no key in a design file: N stays Zoom to Next Frame, as in Figma.
    expect(SHORTCUTS.STICKY).toBe('')
  })

  test('a layout stored before the connector gets it hidden, and a shown one stays shown', () => {
    const before = DEFAULT_TOOLBAR_LAYOUT.groups.map((group) =>
      group.filter((entry) => entry !== 'CONNECTOR')
    )
    expect(layout(before, ['SHAPE_WITH_TEXT']).hidden).toEqual(['SHAPE_WITH_TEXT', 'CONNECTOR'])
    expect(layout(DEFAULT_TOOLBAR_LAYOUT.groups, []).hidden).toEqual([])
  })

  test('a layout stored before Place image shows its button, with the other commands', () => {
    const before = DEFAULT_TOOLBAR_LAYOUT.groups.filter(([entry]) => entry !== 'place-image')
    const placed = layout(before, DEFAULT_TOOLBAR_LAYOUT.hidden)
    expect(placed.groups.slice(-2)).toEqual([['place-image'], ['insert-icon']])
    expect(placed.hidden).not.toContain('place-image')
  })
})

describe('toolbarItems', () => {
  test('makes a button of a single shown tool and a flyout keyed by the first shown member', () => {
    const items = toolbarItems(
      layout(DEFAULT_TOOLBAR_LAYOUT.groups, ['SECTION', 'RECTANGLE']),
      LABELS,
      SHORTCUTS
    )
    expect(items[1]).toEqual({
      kind: 'tool',
      tool: { key: 'FRAME', label: 'F', shortcut: 'F' }
    })
    expect(items[2]).toEqual({
      kind: 'tool',
      tool: {
        key: 'LINE',
        label: 'L',
        shortcut: 'L',
        flyout: ['LINE', 'ELLIPSE', 'POLYGON', 'STAR']
      }
    })
    expect(items.at(-1)).toEqual({ kind: 'action', action: 'insert-icon' })
  })

  test('leaves out a flyout whose members are all hidden', () => {
    const items = toolbarItems(
      layout(DEFAULT_TOOLBAR_LAYOUT.groups, ['FRAME', 'SECTION']),
      LABELS,
      SHORTCUTS
    )
    expect(items.map((item) => (item.kind === 'tool' ? item.tool.key : item.action))).not.toContain(
      'FRAME'
    )
  })
})

describe('editing', () => {
  const base = layout(DEFAULT_TOOLBAR_LAYOUT.groups)

  test('hiding and showing keeps the entry in place', () => {
    const hidden = setToolbarEntryHidden(base, 'PEN', true)
    expect(hidden.hidden).toEqual(['PEN'])
    expect(hidden.groups).toEqual(base.groups)
    expect(setToolbarEntryHidden(hidden, 'PEN', false).hidden).toEqual([])
    expect(setToolbarEntryHidden(base, 'SELECT', true)).toBe(base)
  })

  test('a button swaps with the button or flyout next to it', () => {
    const moved = moveToolbarEntry(base, 'SLICE', -1)
    expect(moved.groups.slice(3, 5)).toEqual([['SLICE'], ['PEN', 'PENCIL']])
    expect(moveToolbarEntry(base, 'insert-icon', 1)).toBe(base)
  })

  test('a flyout member moves inside the flyout and past its end becomes a button', () => {
    const inside = moveToolbarEntry(base, 'SECTION', -1)
    expect(inside.groups[1]).toEqual(['SECTION', 'FRAME'])
    const out = moveToolbarEntry(inside, 'SECTION', -1)
    expect(out.groups.slice(0, 3)).toEqual([['SELECT', 'SCALE'], ['SECTION'], ['FRAME']])
    const below = moveToolbarEntry(base, 'SECTION', 1)
    expect(below.groups.slice(1, 3)).toEqual([['FRAME'], ['SECTION']])
  })

  test('joining merges a group into the one above', () => {
    const joined = joinToolbarEntry(base, 'SLICE')
    expect(joined.groups[3]).toEqual(['PEN', 'PENCIL', 'SLICE'])
    expect(joinToolbarEntry(base, 'insert-icon')).toBe(base)
    expect(joinToolbarEntry(base, 'SELECT')).toBe(base)
    expect(joinToolbarEntry(base, 'LINE')).toBe(base)
  })

  test('removing a tool from its flyout leaves only it a button, after the flyout', () => {
    expect(detachToolbarEntry(base, 'ELLIPSE').groups.slice(2, 4)).toEqual([
      ['RECTANGLE', 'LINE', 'POLYGON', 'STAR'],
      ['ELLIPSE']
    ])
    expect(detachToolbarEntry(base, 'TEXT')).toBe(base)
  })

  test('rows say how each entry relates to the one above', () => {
    const rows = toolbarRows(base)
    const row = (entry: ToolbarEntry) => rows.find((candidate) => candidate.entry === entry)
    expect(row('SELECT')).toMatchObject({
      joined: false,
      canJoin: false,
      inFlyout: true
    })
    expect(row('SCALE')).toMatchObject({ joined: true, canJoin: false, above: 'SELECT' })
    expect(row('SECTION')).toMatchObject({
      joined: true,
      canJoin: false,
      canMoveUp: true
    })
    expect(row('PEN')).toMatchObject({ joined: false, canJoin: true })
    expect(row('insert-icon')).toMatchObject({
      canJoin: false,
      canMoveDown: false
    })
  })
})

describe('dragging', () => {
  const base = layout(DEFAULT_TOOLBAR_LAYOUT.groups)
  /** Where an entry sits in the list the dragged Pen is lifted out of. */
  const indexOf = (entry: ToolbarEntry) => {
    const flat: ToolbarEntry[] = base.groups.flat().filter((other) => other !== 'PEN')
    return flat.indexOf(entry)
  }

  test('a tool dropped between two flyout members joins the flyout', () => {
    const dropped = placeToolbarEntry(base, 'PEN', indexOf('LINE'))
    expect(dropped.groups[2]).toEqual(['RECTANGLE', 'PEN', 'LINE', 'ELLIPSE', 'POLYGON', 'STAR'])
  })

  test('a tool dropped between groups becomes a button there', () => {
    const dropped = placeToolbarEntry(base, 'PEN', indexOf('RECTANGLE'))
    expect(dropped.groups.slice(1, 4)).toEqual([['FRAME', 'SECTION'], ['PEN'], SHAPES])
  })

  test('a flyout member dragged to the gap leaves its flyout', () => {
    const flat = base.groups.flat().filter((entry) => entry !== 'SECTION')
    const dropped = placeToolbarEntry(base, 'SECTION', flat.indexOf('PEN'))
    expect(dropped.groups.slice(1, 5)).toEqual([['FRAME'], SHAPES, ['SECTION'], ['PEN', 'PENCIL']])
  })

  test('a command never lands inside a flyout', () => {
    const flat = base.groups.flat().filter((entry) => entry !== 'insert-icon')
    const dropped = placeToolbarEntry(base, 'insert-icon', flat.indexOf('LINE'))
    expect(dropped.groups.slice(2, 4)).toEqual([SHAPES, ['insert-icon']])
    expect(toolbarDropOperations(base, 'insert-icon', 'LINE')).toEqual({
      'reorder-before': false,
      'reorder-after': false,
      combine: false
    })
    expect(toolbarDropOperations(base, 'insert-icon', 'RECTANGLE')['reorder-before']).toBe(true)
  })

  test('a tool dropped onto another shares its flyout, right after it', () => {
    expect(combineToolbarEntry(base, 'COMMENT', 'TEXT').groups).toContainEqual(['TEXT', 'COMMENT'])
    expect(combineToolbarEntry(base, 'PEN', 'LINE').groups[2]).toEqual([
      'RECTANGLE',
      'LINE',
      'PEN',
      'ELLIPSE',
      'POLYGON',
      'STAR'
    ])
    expect(combineToolbarEntry(base, 'LINE', 'STAR')).toBe(base)
    expect(combineToolbarEntry(base, 'PEN', 'insert-icon')).toBe(base)
  })

  test('allows dropping the first or last flyout tool into its adjacent between-group gap, not onto its no-op inside joint', () => {
    // FRAME is first in [FRAME, SECTION] (flat index 2); SCALE is last in [SELECT, SCALE] (index 1).
    expect(toolbarDropOperations(base, 'FRAME', 'SCALE')['reorder-after']).toBe(true)
    expect(placeToolbarEntry(base, 'FRAME', 2).groups.slice(0, 3)).toEqual([
      ['SELECT', 'SCALE'],
      ['FRAME'],
      ['SECTION']
    ])
    // SECTION is last in [FRAME, SECTION] (flat index 3); RECTANGLE is first in SHAPES (index 4).
    expect(toolbarDropOperations(base, 'SECTION', 'RECTANGLE')['reorder-before']).toBe(true)
    expect(placeToolbarEntry(base, 'SECTION', 3).groups.slice(1, 4)).toEqual([
      ['FRAME'],
      ['SECTION'],
      SHAPES
    ])
    // Hovering the adjacent edge inside the same flyout or around a standalone button is a no-op.
    expect(toolbarDropOperations(base, 'FRAME', 'SECTION')['reorder-before']).toBe(false)
    expect(toolbarDropOperations(base, 'SECTION', 'FRAME')['reorder-after']).toBe(false)
    expect(toolbarDropOperations(base, 'TEXT', 'SLICE')['reorder-after']).toBe(false)
    expect(toolbarDropOperations(base, 'TEXT', 'STICKY')['reorder-before']).toBe(false)
  })
})

describe('toolbarLayoutFor', () => {
  const profileTools = (readOnly: boolean, documentKind: DocumentKind = 'design') =>
    resolveEditorProfile({
      documentKind,
      canvasView: { id: 'edit' },
      hostRestrictions: { readOnly }
    }).tools

  test('keeps the whole layout when the profile offers every tool', () => {
    const base = layout([['SELECT', 'HAND'], ['FRAME'], ['insert-icon']])
    expect(toolbarLayoutFor(base, profileTools(false))).toBe(base)
  })

  test('keeps Move, Hand, and Zoom in a read-only document, as Figma does while a version is viewed', () => {
    const keys = (groups: ToolbarEntry[][]) =>
      toolbarItems(toolbarLayoutFor(layout(groups), profileTools(true)), LABELS, SHORTCUTS).map(
        (item) =>
          item.kind === 'tool' ? [item.tool.key, ...(item.tool.flyout ?? [])] : item.action
      )
    expect(keys([['SELECT', 'HAND'], ['FRAME'], ['insert-icon']])).toEqual([
      ['SELECT', 'SELECT', 'HAND', 'ZOOM']
    ])
    expect(keys(DEFAULT_TOOLBAR_LAYOUT.groups)).toEqual([['SELECT'], ['HAND', 'HAND', 'ZOOM']])
  })

  test('shows every tool a board offers, even those the layout hides', () => {
    const board = toolbarLayoutFor(DEFAULT_TOOLBAR_LAYOUT, profileTools(false, 'board'))
    expect(
      toolbarItems(board, LABELS, SHORTCUTS).map((item) => item.kind === 'tool' && item.tool.key)
    ).toEqual([
      'SELECT',
      'SECTION',
      'TEXT',
      'STICKY',
      'SHAPE_WITH_TEXT',
      'CONNECTOR',
      'HAND',
      'COMMENT'
    ])
  })
})

describe('toolShortcutLabels', () => {
  test('names each tool by the first key that picks it in the profile', () => {
    const design = toolShortcutLabels(TOOL_SHORTCUTS, 'mac')
    const board = toolShortcutLabels(BOARD_TOOL_SHORTCUTS, 'mac')
    expect([
      design.RECTANGLE,
      design.STICKY,
      board.RECTANGLE,
      board.STICKY,
      board.SHAPE_WITH_TEXT
    ]).toEqual(['R', '', '', 'S', 'R'])
  })
})
