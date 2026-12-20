/**
 * Parity driver root for slice E6 of the Rust Core engine (`MAP.md` row 2.1): the text editing
 * actions of a real headless TS `Editor` (`editor/text.ts`, `editor/text/selection-style.ts`,
 * `editor/text/hyperlink.ts`), chained after every E1 operation (`editor/ops.ts`). The Rust
 * counterpart is `rust/core-editor-e6-rs` on `rust/shared/core-editor` (`src/e6/`).
 *
 * A headless editor has no CanvasKit, so it has no `TextEditor` (`ctx.getTextEditor()` is null),
 * no renderer and no text measurer: text is sized by the glyph-width estimate
 * (`layout/text-measurement.ts`), and the paths that need a laid-out paragraph are not reached.
 *
 * E6 operations, each named after the editor method it calls:
 * - `editorUpdateNode` (`id`, `changes`) and `editorUpdateNodeWithUndo` (`id`, `changes`,
 *   optional `label`): the editor's `updateNode` and `updateNodeWithUndo` (`editor/nodes.ts`
 *   through `createTextSelectionStyle`), with text auto-resize and path text changes.
 * - `startTextEditing` (`id`), `commitTextEdit`, `updateTextEditNode` (`id`, `changes`),
 *   `captureInEditSnapshot` (`text`, `cursor`, `selectionAnchor`: the text editor state the
 *   snapshot reads), `undoInEdit`, `redoInEdit` (both return whether they moved),
 *   `clearInEditHistory`, and `editingTextId`, which reads `editor.state.editingTextId`.
 * - `getTextSelectionStyle` (`id`: the node is read from the graph and passed, missing or not),
 *   `isTextStyleMixed` (`id`, `key`), `layerChanges` (`id`, `changes`). Partial nodes are returned
 *   as `canonicalNodeFields` writes them.
 * - `getTextHyperlink` (`id`), `setTextHyperlink` (`id`, `url`: a string or null, optional
 *   `range`: two numbers), `hyperlinkAtPoint` (`x`, `y`). A link target is returned as
 *   `{type, value}` in that order.
 *
 * The text engine's own functions on a text layer of the graph (`id`; a missing layer fails as
 * `InvalidOp: no node`), for the slices that call them (Figma API, IO):
 * - `characterStyles` (`id`, `start`, `end`: whole numbers with `0 <= start <= end <= length`,
 *   else `InvalidOp`), `mixedTextStyleKeys` (`id`, optional `start`, `end`),
 *   `textStyleChanges` (`id`, `changes`), `styleRunsWithPatch` (`id`, `start`, `end`, `patch`),
 *   `styleRunsWithHyperlink` (`id`, `start`, `end`, `link`: a target or null, `underline`).
 *   A style or a patch is a `CharacterStyleOverride`, checked and written as the `style` of a
 *   style run: results that are lists of styles or runs are returned as the `styleRuns` of a
 *   partial node (`{"styleRuns":[{"start":0,"length":0,"style":...}]}` for styles).
 * - `hyperlinkSpans` (`id`), `hyperlinkSpanAt` (`id`, `index`), `hyperlinkInRange` (`id`,
 *   `start`, `end`).
 * - `textListItems` (`id`): `{items, topLevelNumberDigits}` of scene-graph `text/lists.ts` for
 *   the layer's text and paragraphs, with an indent above 100000 read as 100000: the TS counts
 *   levels in an array as long as the indent, which takes seconds from 1e9 on. `formatListNumber` (`ordinal`, `format`: any string) refuses an ordinal above
 *   100000, which would write a roman numeral of that many thousands.
 * - Range styles of `text/style-runs.ts` on the layer's runs (`id`, `start`, `end`: whole numbers
 *   from 0 to the length): `applyStyleToRange` (`patch`), `removeStyleFromRange` (`keys`),
 *   `toggleBoldInRange`, `toggleItalicInRange`, `toggleUnderlineInRange` (the runs they return).
 * - Typing over the layer's runs (`id`; positions are whole numbers from 0 to the length, counts
 *   from 0 to 1000000): `insertedStyleAt` (`start`, `useStyle`: BEFORE or AFTER; the style is
 *   returned as the `style` of one run), `insertRunsWithStyle` (`pos`, `length`, `style`),
 *   `adjustRunsForDelete` (`start`, `length`), `runsAfterTyping` (`start`, `end`, `typedLength`).
 * - `formatText` (`id`, `format`: bold, italic or underline, optional `range`: two whole numbers):
 *   the text editor's ⌘B, ⌘I and ⌘U (`canvas/text-edit/formatting.ts`) with that range selected,
 *   or on the whole layer without one.
 * - `collectNodeFontFaces` (`id`) and `collectGraphFontKeys` (`ids`) of
 *   `text/requirements/collect.ts`: the faces a text draws in, as they load.
 */
import {
  characterStyles,
  mixedTextStyleKeys,
  styleRunsWithPatch,
  textStyleChanges,
  TEXT_STYLE_KEYS
} from '../../../packages/core/src/text/character-style.ts'
import type { TextEditorState } from '../../../packages/core/src/text/editor.ts'
import {
  hyperlinkInRange,
  hyperlinkSpanAt,
  hyperlinkSpans,
  styleRunsWithHyperlink,
  type HyperlinkSpan
} from '../../../packages/core/src/text/hyperlink.ts'
import {
  collectGraphFontKeys,
  collectNodeFontFaces
} from '../../../packages/core/src/text/requirements/collect.ts'
import {
  formatListNumber,
  textListItems,
  topLevelNumberDigits,
  type ListNumberFormat
} from '../../../packages/scene-graph/src/text/lists.ts'
import type {
  CharacterStyleOverride,
  HyperlinkTarget,
  SceneNode,
  StyleRun
} from '../../../packages/scene-graph/src/types.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  nodeFields,
  num,
  type Op,
  optionalText,
  text,
  textList,
  textOrNull
} from '../scene-graph/core.ts'
import {
  adjustRunsForDelete,
  applyStyleToRange,
  insertedStyleAt,
  insertRunsWithStyle,
  removeStyleFromRange,
  runsAfterTyping,
  toggleBoldInRange,
  toggleDecorationInRange,
  toggleItalicInRange
} from '../../../packages/core/src/text/style-runs.ts'
import { createTextFormattingActions } from '../../../packages/vue/src/canvas/text-edit/formatting.ts'
import type { Editor } from '../../../packages/core/src/editor/create.ts'
import { canonicalNodeFields, checkNodeFields } from '../scene-graph/types/check.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

/** `range` of `setTextHyperlink`: missing, or a list of two numbers. */
function linkRange(op: Op): [number, number] | undefined {
  if (op.range === undefined) return undefined
  const value = decode(op.range)
  if (
    !Array.isArray(value) ||
    value.length !== 2 ||
    !value.every((item): item is number => typeof item === 'number')
  )
    throw new InvalidOpError('"range" must be a list of two numbers')
  return [value[0], value[1]]
}

/** A link target as `{type, value}`; null and `'mixed'` as they are. */
function linkOut(link: HyperlinkTarget | null | 'mixed'): unknown {
  return link === null || link === 'mixed' ? link : { type: link.type, value: link.value }
}

function fieldsOut(fields: object | null): string {
  return fields === null ? 'null' : canonicalNodeFields(fields)
}

/** The text layer `id` names, for the text engine's functions. */
function nodeOf(graph: SceneGraph, op: Op): SceneNode {
  const node = graph.getNode(text(op, 'id'))
  if (!node) throw new InvalidOpError('no node')
  return node
}

/** A whole number `op[key]` in `[0, max]`. */
function index(op: Op, key: string, max: number): number {
  const value = num(op, key)
  if (!Number.isInteger(value) || value < 0 || value > max)
    throw new InvalidOpError(`"${key}" must be a whole number from 0 to ${max}`)
  return value
}

/** `op[key]` as the style of a style run, checked against the TS types. */
function stylePatch(op: Op, key: string): CharacterStyleOverride {
  const style = decode(op[key] ?? {})
  const problem = checkNodeFields({ styleRuns: [{ start: 0, length: 0, style }] })
  if (problem !== null) throw new InvalidOpError(`"${key}" ${problem}`)
  return style as CharacterStyleOverride
}

/** `op[key]` as a link target or null. */
function linkArg(op: Op, key: string): HyperlinkTarget | null {
  const link = decode(op[key] ?? null)
  if (link === null) return null
  const problem = checkNodeFields({ styleRuns: [{ start: 0, length: 0, style: { hyperlink: link } }] })
  if (problem !== null) throw new InvalidOpError(`"${key}" ${problem}`)
  return link as HyperlinkTarget
}

function runsOut(styleRuns: StyleRun[]): string {
  return canonicalNodeFields({ styleRuns })
}

function spanOut(span: HyperlinkSpan): unknown {
  return { start: span.start, end: span.end, link: linkOut(span.link) }
}

/** `start` and `end` of a range op: whole numbers from 0 to the text's length. */
function rangeOf(op: Op, length: number): [number, number] {
  return [index(op, 'start', length), index(op, 'end', length)]
}

const FORMATS = ['bold', 'italic', 'underline'] as const

/** The largest inserted or deleted length the typing ops take. */
const COUNT_LIMIT = 1000000

/** `range` of `formatText`: missing, or two whole numbers from 0 to the text's length. */
function formatRange(op: Op, length: number): [number, number] | null {
  if (op.range === undefined) return null
  const value = decode(op.range)
  const whole = (item: unknown): item is number =>
    typeof item === 'number' && Number.isInteger(item) && item >= 0 && item <= length
  if (!Array.isArray(value) || value.length !== 2 || !value.every(whole))
    throw new InvalidOpError(`"range" must be two whole numbers from 0 to ${length}`)
  return [value[0], value[1]]
}

/** Above this, the TS list numbering takes seconds; the driver refuses it. */
const LIST_LIMIT = 100000

const e6Ops: SliceOps = (name, op, run) => {
  switch (name) {
    case 'collectNodeFontFaces':
      return encode(collectNodeFontFaces(nodeOf(run.graph, op)))
    case 'collectGraphFontKeys':
      return encode(collectGraphFontKeys(run.graph, textList(op, 'ids')))
    case 'textListItems': {
      const node = nodeOf(run.graph, op)
      const paragraphs = node.textParagraphs?.map((paragraph) =>
        paragraph.indentation > LIST_LIMIT ? { ...paragraph, indentation: LIST_LIMIT } : paragraph
      )
      const items = textListItems(node.text, paragraphs)
      return encode({ items, topLevelNumberDigits: topLevelNumberDigits(items) })
    }
    case 'formatListNumber': {
      const ordinal = num(op, 'ordinal')
      const format = text(op, 'format')
      if (ordinal > LIST_LIMIT) throw new InvalidOpError(`"ordinal" is above ${LIST_LIMIT}`)
      return encode(formatListNumber(ordinal, format as ListNumberFormat))
    }
    case 'characterStyles': {
      const node = nodeOf(run.graph, op)
      const start = index(op, 'start', node.text.length)
      const end = index(op, 'end', node.text.length)
      if (end < start) throw new InvalidOpError('"end" must not be before "start"')
      const styles = characterStyles(node, start, end)
      return runsOut(styles.map((style) => ({ start: 0, length: 0, style: style as CharacterStyleOverride })))
    }
    case 'mixedTextStyleKeys': {
      const node = nodeOf(run.graph, op)
      const start = op.start === undefined ? undefined : num(op, 'start')
      const end = op.end === undefined ? undefined : num(op, 'end')
      return encode(mixedTextStyleKeys(node, start, end))
    }
    case 'textStyleChanges': {
      const node = nodeOf(run.graph, op)
      const changes = nodeFields(op, 'changes')
      for (const key of Object.keys(changes)) {
        if (![...TEXT_STYLE_KEYS, 'textStyleId', 'fillStyleId'].some((allowed) => allowed === key))
          throw new InvalidOpError(`"changes" may hold text styles only, not ${key}`)
      }
      return fieldsOut(textStyleChanges(node, changes))
    }
    case 'styleRunsWithPatch': {
      const node = nodeOf(run.graph, op)
      const start = num(op, 'start')
      const end = index(op, 'end', node.text.length)
      const patch = stylePatch(op, 'patch')
      if (!Number.isInteger(start) || start < 0 || start > end)
        throw new InvalidOpError('"start" must be a whole number from 0 to "end"')
      return runsOut(styleRunsWithPatch(node, start, end, patch))
    }
    case 'styleRunsWithHyperlink': {
      const node = nodeOf(run.graph, op)
      const start = num(op, 'start')
      const end = num(op, 'end')
      const link = linkArg(op, 'link')
      const underline = op.underline === true
      return runsOut(styleRunsWithHyperlink(node, start, end, link, { underline }))
    }
    case 'hyperlinkSpans':
      return encode(hyperlinkSpans(nodeOf(run.graph, op)).map(spanOut))
    case 'hyperlinkSpanAt': {
      const node = nodeOf(run.graph, op)
      const span = hyperlinkSpanAt(node, num(op, 'index'))
      return encode(span === null ? null : spanOut(span))
    }
    case 'hyperlinkInRange': {
      const node = nodeOf(run.graph, op)
      const start = num(op, 'start')
      const end = num(op, 'end')
      return encode(linkOut(hyperlinkInRange(node, start, end)))
    }
    case 'applyStyleToRange': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      const patch = stylePatch(op, 'patch')
      return runsOut(applyStyleToRange(node.styleRuns, start, end, patch, node.text.length))
    }
    case 'removeStyleFromRange': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      const keys = textList(op, 'keys') as (keyof CharacterStyleOverride)[]
      return runsOut(removeStyleFromRange(node.styleRuns, start, end, keys, node.text.length))
    }
    case 'insertedStyleAt': {
      const node = nodeOf(run.graph, op)
      const start = index(op, 'start', node.text.length)
      const source = text(op, 'useStyle')
      if (source !== 'BEFORE' && source !== 'AFTER')
        throw new InvalidOpError('"useStyle" must be BEFORE or AFTER')
      const style = insertedStyleAt(node.styleRuns, node.text.length, start, source)
      return runsOut([{ start: 0, length: 0, style }])
    }
    case 'insertRunsWithStyle': {
      const node = nodeOf(run.graph, op)
      const pos = index(op, 'pos', node.text.length)
      const length = index(op, 'length', COUNT_LIMIT)
      const style = stylePatch(op, 'style')
      return runsOut(insertRunsWithStyle(node.styleRuns, pos, length, style))
    }
    case 'adjustRunsForDelete': {
      const node = nodeOf(run.graph, op)
      const start = index(op, 'start', node.text.length)
      const length = index(op, 'length', COUNT_LIMIT)
      return runsOut(adjustRunsForDelete(node.styleRuns, start, length))
    }
    case 'runsAfterTyping': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      const typed = index(op, 'typedLength', COUNT_LIMIT)
      return runsOut(runsAfterTyping(node.styleRuns, node.text.length, start, end, typed))
    }
    case 'toggleBoldInRange': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      return runsOut(toggleBoldInRange(node.styleRuns, start, end, node.fontWeight, node.text.length).runs)
    }
    case 'toggleItalicInRange': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      return runsOut(toggleItalicInRange(node.styleRuns, start, end, node.italic, node.text.length).runs)
    }
    case 'toggleUnderlineInRange': {
      const node = nodeOf(run.graph, op)
      const [start, end] = rangeOf(op, node.text.length)
      return runsOut(
        toggleDecorationInRange(
          node.styleRuns,
          start,
          end,
          'UNDERLINE',
          node.textDecoration,
          node.text.length
        ).runs
      )
    }
    case 'formatText': {
      const id = text(op, 'id')
      const format = text(op, 'format')
      if (!FORMATS.some((name) => name === format))
        throw new InvalidOpError(`"format" must be one of ${FORMATS.join(', ')}`)
      const editor = editorOf(run.graph).editor
      const node = run.graph.getNode(id)
      if (!node) throw new InvalidOpError('no node')
      const range = formatRange(op, node.text.length)
      // The text editor the actions read: a selected range, or none for the whole layer.
      const textEditor = range && { getSelectionRange: () => range, rebuildParagraph: () => {} }
      const store = new Proxy(editor, {
        get: (target, key) => (key === 'textEditor' ? textEditor : Reflect.get(target, key))
      }) as Editor
      const actions = createTextFormattingActions(store)
      if (format === 'bold') actions.toggleBold(node)
      else if (format === 'italic') actions.toggleItalic(node)
      else actions.toggleUnderline(node)
      return encode(undefined)
    }
    case 'editorUpdateNode': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      editorOf(run.graph).editor.updateNode(id, changes)
      return encode(undefined)
    }
    case 'editorUpdateNodeWithUndo': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      const label = optionalText(op, 'label')
      const editor = editorOf(run.graph).editor
      if (label === undefined) editor.updateNodeWithUndo(id, changes)
      else editor.updateNodeWithUndo(id, changes, label)
      return encode(undefined)
    }
    case 'startTextEditing': {
      const id = text(op, 'id')
      editorOf(run.graph).editor.startTextEditing(id)
      return encode(undefined)
    }
    case 'commitTextEdit':
      editorOf(run.graph).editor.commitTextEdit()
      return encode(undefined)
    case 'updateTextEditNode': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      editorOf(run.graph).editor.updateTextEditNode(id, changes)
      return encode(undefined)
    }
    case 'captureInEditSnapshot': {
      const state = {
        nodeId: '',
        text: text(op, 'text'),
        cursor: num(op, 'cursor'),
        selectionAnchor: op.selectionAnchor === null ? null : num(op, 'selectionAnchor')
      }
      // Only these members are read (editor/text.ts:119).
      editorOf(run.graph).editor.captureInEditSnapshot(state as unknown as TextEditorState)
      return encode(undefined)
    }
    case 'undoInEdit':
      return encode(editorOf(run.graph).editor.undoInEdit())
    case 'redoInEdit':
      return encode(editorOf(run.graph).editor.redoInEdit())
    case 'clearInEditHistory':
      editorOf(run.graph).editor.clearInEditHistory()
      return encode(undefined)
    case 'editingTextId':
      return encode(editorOf(run.graph).editor.state.editingTextId)
    case 'getTextSelectionStyle': {
      const id = text(op, 'id')
      const editor = editorOf(run.graph).editor
      const node = run.graph.getNode(id)
      // A missing node is passed as the caller would pass it.
      return fieldsOut(editor.getTextSelectionStyle(node as NonNullable<typeof node>))
    }
    case 'isTextStyleMixed': {
      const id = text(op, 'id')
      const key = text(op, 'key')
      return encode(editorOf(run.graph).editor.isTextStyleMixed(id, key))
    }
    case 'layerChanges': {
      const id = text(op, 'id')
      const changes = nodeFields(op, 'changes')
      return fieldsOut(editorOf(run.graph).editor.layerChanges(id, changes))
    }
    case 'getTextHyperlink': {
      const id = text(op, 'id')
      const state = editorOf(run.graph).editor.getTextHyperlink(id)
      return encode(
        state === null
          ? null
          : { nodeId: state.nodeId, start: state.start, end: state.end, link: linkOut(state.link) }
      )
    }
    case 'setTextHyperlink': {
      const id = text(op, 'id')
      const url = textOrNull(op, 'url')
      const range = linkRange(op)
      return encode(editorOf(run.graph).editor.setTextHyperlink(id, url, range))
    }
    case 'hyperlinkAtPoint': {
      const x = num(op, 'x')
      const y = num(op, 'y')
      const hit = editorOf(run.graph).editor.hyperlinkAtPoint(x, y)
      return encode(hit)
    }
    default:
      return undefined
  }
}

/** Runs `script` with the E1 and E6 editor operations on a fresh graph. */
export function runEditorE6Script(script: string): string {
  return runEditorScriptWith(script, e6Ops)
}
