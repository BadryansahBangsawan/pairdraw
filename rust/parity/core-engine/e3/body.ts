/**
 * Parity driver root for slice E3 of the Rust Core engine (`MAP.md` row 2.1): delete and duplicate
 * (`editor/clipboard.ts`), pages and their viewports (`editor/pages.ts`, `page-viewports.ts`),
 * the viewport actions (`editor/viewport.ts`, `bridges/frames.ts`), the document's `.fig`
 * compression (`editor/fig-compression.ts`) and page snapshots (`editor/history/snapshot/page.ts`)
 * on a real headless TS `Editor`, chained after every E1 operation (`editor/ops.ts`). The Rust
 * counterpart is `rust/core-editor-e3-rs` on `rust/shared/core-editor` (`src/e3/`).
 *
 * A page switch (`switchPage`) is async: it prepares the page (reader pages, fonts, layout with a
 * canvas) before it commits. A script runs synchronously, so the ops that switch commit the switch
 * at once with `commitPageSwitch`, which is what a switch ends with on a headless editor whose pages
 * were made in the document (nothing to load, no fonts to wait for, no renderer to lay out for).
 * `addPage` starts such a switch itself; its op commits it the same way.
 *
 * Operations (named after the editor method they call):
 * - `e3Watch` subscribes to `page:leaving`, `page:changed` and the clipboard's
 *   `clipboard:pattern-sources-missing`; `e3Events` drains them as `[name, ...args]`.
 * - Delete and duplicate: `deleteSelected` (the editor has no other delete), `duplicateSelected`, `duplicateNode` (`id`, `parentId`, `x`, `y`; the copy's id or null).
 * - Pages: `addPage` (optional `name`; the page's id), `deletePage` (`pageId`), `movePage`
 *   (`pageId`, `index`), `renamePage` (`pageId`, `name`), `switchPage` (`pageId`),
 *   `switchToNextPage`, `switchToPreviousPage`, `setPageColor` (`r`, `g`, `b`, `a`),
 *   `clearPageViewports`.
 * - Viewport: `pan` (`dx`, `dy`), `setZoomAroundPoint` (`level`, `centerX`, `centerY`),
 *   `applyZoom` (`delta`, `centerX`, `centerY`), `zoomToBounds` and `zoomToArea` (`minX`, `minY`,
 *   `maxX`, `maxY`), `centerOn` (`x`, `y`, optional `zoom`), `zoomToFit`, `zoomTo100`,
 *   `zoomToLevel` (`level`), `zoomToSelection`, `revealNodes` (`ids`, optional `margin`),
 *   `screenToCanvas` (`x`, `y`), `viewportCanvasCenter`, `zoomToNextFrame`, `zoomToPreviousFrame`.
 * - Compression: `figCompression`, `setFigCompression` (`value`: fast, smaller or smallest).
 * - Snapshots: `snapshotPage` (`as`, optional `pageId`) keeps a page snapshot under a name,
 *   `restorePageFromSnapshot` (`name`) restores it.
 * - Copy and paste of Pairdraw snapshots: `captureClipboardSnapshot` (`as`) keeps the snapshot
 *   `prepareCopy` takes of the selection (`clipboard/snapshot.ts`; `prepareCopy` itself also
 *   encodes the Figma clipboard HTML, which is async), `pasteSnapshot` (`name`, optional `x` and
 *   `y` for the cursor, optional `replaceSelection` and `replaceInInstance`) pastes it. The paste is async only to load fonts after its undo step, so
 *   the op starts it and returns; an error it rejects with surfaces after the script, as in an app
 *   that does not await it, so the op reports none.
 * - Canvas input geometry (`transform-zones.ts`, `shared/input/resize/rect.ts`,
 *   `shared/input/drag-threshold.ts`), as the native canvas input ports it: `transformZoneAt` and
 *   `pressesTinyLayer` (`x`, `y`, the layer box `rx`, `ry`, `rw`, `rh`, `zoom`),
 *   `calculateResizeRect` (`handle`, `x`, `y`, `width`, `height`, `dx`, `dy`, optional `aspect`),
 *   `isPastDragThreshold` (`startX`, `startY`, `x`, `y`).
 * - Readout: `e3State` (`pageColor`, `pageSwitchCount`, `figCompression`).
 *
 * `pasteFromHTML` (`html`, optional `x` and `y`, optional `replaceSelection` and
 * `replaceInInstance`) is the whole `clipboard.pasteFromHTML`: a Pairdraw clipboard payload, else a
 * Figma clipboard payload, pasted as one undo step. The Figma parse awaits the decompressor, so
 * the op runs its paste after the script and answers with a placeholder replaced at its end (as
 * E9's `htmlRead` does): put it last in a script. Its result is the pasted roots, or the error its
 * promise rejected with.
 */
import { AsyncLocalStorage } from 'node:async_hooks'

import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import type { PageSnapshot } from '../../../../packages/core/src/editor/history/snapshot/page.ts'
import {
  captureClipboardSnapshot,
  type ClipboardSnapshot
} from '../../../../packages/core/src/editor/clipboard/snapshot.ts'
import { decode, encode, isRecord } from '../../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  num,
  type Op,
  optionalBool,
  optionalNum,
  optionalText,
  text,
  textList
} from '../../scene-graph/core.ts'
import {
  createWheelSteps,
  isWheelZoom,
  PINCH_SCALE_EXPONENT,
  wheelPanDelta,
  type WheelInput,
  type WheelPlatform,
  type WheelZoomOptions
} from '../../../../packages/vue/src/shared/input/wheel.ts'
import {
  pressesTinyLayer,
  transformZoneAt,
  type HandlePosition
} from '../../../../packages/core/src/geometry/transform-zones.ts'
import { calculateResizeRect } from '../../../../packages/vue/src/shared/input/resize/rect.ts'
import { isPastPointerDragThreshold } from '../../../../packages/vue/src/shared/input/drag-threshold.ts'
import { startZoomDrag } from '../../../../packages/vue/src/canvas/zoom/input.ts'
import {
  easeViewport,
  interpolateViewport,
  stopViewportTween
} from '../../../../packages/vue/src/canvas/viewport/tween.ts'
import { startStickyDraw } from '../../../../packages/vue/src/shared/input/sticky/draw.ts'
import type { DragState } from '../../../../packages/vue/src/shared/input/types.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from '../editor/ops.ts'

/** The events `e3Events` reports. */
const WATCHED = [
  'page:leaving',
  'page:changed',
  'clipboard:pattern-sources-missing',
  'clipboard:images-missing'
] as const

const COMPRESSIONS = ['fast', 'smaller', 'smallest'] as const

const WHEEL_PLATFORMS = ['mac', 'windows', 'other'] as const

const HANDLES: readonly HandlePosition[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']

/** The layer box the transform-zone ops test against (`rx`, `ry`, `rw`, `rh`). */
function zoneRect(op: Op) {
  return { x: num(op, 'rx'), y: num(op, 'ry'), width: num(op, 'rw'), height: num(op, 'rh') }
}

/** One pointer event of `canvasPress`/`canvasMove`, read in the Rust driver's order. */
function canvasPointer(op: Op) {
  return {
    cx: num(op, 'cx'),
    cy: num(op, 'cy'),
    sx: num(op, 'sx'),
    sy: num(op, 'sy'),
    button: optionalNum(op, 'button') ?? 0,
    shift: optionalBool(op, 'shift') ?? false,
    alt: optionalBool(op, 'alt') ?? false,
    meta: optionalBool(op, 'meta') ?? false,
    ctrl: optionalBool(op, 'ctrl') ?? false
  }
}

/** One wheel event of `wheelSteps`/`wheelApply` (`WheelInput`), with its pointer for `wheelApply`. */
interface WheelCase {
  event: WheelInput
  centerX: number
  centerY: number
}

function readWheelEvent(value: unknown, path: string, withCenter: boolean): WheelCase {
  if (!isRecord(value)) throw new InvalidOpError(`"${path}" must be an object`)
  const readNum = (key: string, fallback?: number): number => {
    const raw = value[key]
    if (raw === undefined && fallback !== undefined) return fallback
    if (typeof raw !== 'number') throw new InvalidOpError(`"${path}.${key}" must be a number`)
    return raw
  }
  const readOptionalNum = (key: string): number | undefined => {
    const raw = value[key]
    if (raw === undefined) return undefined
    if (typeof raw !== 'number') throw new InvalidOpError(`"${path}.${key}" must be a number`)
    return raw
  }
  const readBool = (key: string): boolean => {
    const raw = value[key]
    if (raw === undefined) return false
    if (typeof raw !== 'boolean') throw new InvalidOpError(`"${path}.${key}" must be a boolean`)
    return raw
  }
  const event: WheelInput = {
    deltaX: readNum('deltaX'),
    deltaY: readNum('deltaY'),
    deltaMode: readNum('deltaMode', 0),
    shiftKey: readBool('shiftKey'),
    ctrlKey: readBool('ctrlKey'),
    metaKey: readBool('metaKey'),
    timeStamp: readNum('timeStamp', 0),
    wheelDeltaX: readOptionalNum('wheelDeltaX'),
    wheelDeltaY: readOptionalNum('wheelDeltaY')
  }
  return {
    event,
    centerX: withCenter ? readNum('centerX') : 0,
    centerY: withCenter ? readNum('centerY') : 0
  }
}

function readWheelPlatform(op: Op): WheelPlatform {
  const platform = text(op, 'platform')
  if (!(WHEEL_PLATFORMS as readonly string[]).includes(platform))
    throw new InvalidOpError(`"platform" must be one of ${WHEEL_PLATFORMS.join(', ')}`)
  return platform as WheelPlatform
}

function readWheelEvents(op: Op, withCenter: boolean): WheelCase[] {
  const raw = op['events']
  if (!Array.isArray(raw)) throw new InvalidOpError('"events" must be a list')
  return raw.map((item, i) => readWheelEvent(decode(item), `events[${i}]`, withCenter))
}

interface SliceRun {
  log: string[]
  snapshots: Map<string, PageSnapshot>
  clipboard: Map<string, ClipboardSnapshot>
  /** The canvas drag in progress (`useCanvasInput`'s `drag`). */
  drag: DragState | null
}

const runs = new WeakMap<SceneGraph, SliceRun>()

function sliceOf(graph: SceneGraph): SliceRun {
  let found = runs.get(graph)
  if (!found) {
    found = { log: [], snapshots: new Map(), clipboard: new Map(), drag: null }
    runs.set(graph, found)
  }
  return found
}

/** The driver's snapshot kept under `name`, or the error for a name none was kept under. */
function named<T>(kept: Map<string, T>, name: string, what: string): T {
  const found = kept.get(name)
  if (!found) throw new InvalidOpError(`no ${what} ${name}`)
  return found
}

/** The `DesignDocument` shape `pasteStyledDocument` takes, with the paths both sides report. */
function expect(condition: unknown, path: string, what: string): asserts condition {
  if (!condition) throw new InvalidOpError(`${path}: expected ${what}`)
}

function validateStyle(value: unknown, path: string): void {
  expect(isRecord(value), path, 'object')
  for (const [key, entry] of Object.entries(value)) expect(typeof entry === 'string', `${path}.${key}`, 'string')
}

function validateDesignNode(value: unknown, path: string): void {
  expect(isRecord(value), path, 'object')
  if (value.type === 'text') {
    expect(typeof value.text === 'string', `${path}.text`, 'string')
    return
  }
  expect(value.type === 'element', `${path}.type`, '"text" or "element"')
  expect(typeof value.tagName === 'string', `${path}.tagName`, 'string')
  expect(isRecord(value.attrs), `${path}.attrs`, 'object')
  validateStyle(value.attrs, `${path}.attrs`)
  expect(Array.isArray(value.children), `${path}.children`, 'array')
  value.children.forEach((child, index) => validateDesignNode(child, `${path}.children[${index}]`))
  for (const key of ['inlineStyle', 'computedStyle'] as const) {
    const style = value[key]
    if (style !== undefined && style !== null) validateStyle(style, `${path}.${key}`)
  }
}

function validateStyledDocument(value: unknown): void {
  expect(isRecord(value), 'styled', 'object')
  expect(Array.isArray(value.children), 'styled.children', 'array')
  value.children.forEach((child, index) => validateDesignNode(child, `styled.children[${index}]`))
}

function color(op: Op) {
  return { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
}

interface PasteState {
  pastes: Array<Promise<string>>
  /** The script's own result writer, so a paste's writes land in the state it reports. */
  listeners: { output?: () => string } | undefined
  /** Editors whose `dispose` waits until a deferred paste settles. */
  deferDispose: Array<{ host: { dispose: () => void }; dispose: () => void }>
}

/**
 * Holds `editor.dispose` back: `runEditorScriptWith` disposes the script's editors as soon as
 * its operations return, before a deferred paste runs. The real dispose runs once the paste has
 * settled, so the paste acts on the live editor its callers see.
 */
function keepEditorAlive(state: PasteState, editor: { dispose: () => void }): void {
  if (state.deferDispose.some((entry) => entry.host === editor)) return
  const dispose = editor.dispose.bind(editor)
  state.deferDispose.push({ host: editor, dispose })
  editor.dispose = () => {}
}

// eslint-disable-next-line complexity -- one case per operation
const e3Ops = (state: PasteState): SliceOps => (name, op, run) => {
  const graph = run.graph
  switch (name) {
    case 'e3Watch': {
      const e = editorOf(graph).editor
      const slice = sliceOf(graph)
      for (const event of WATCHED) {
        e.onEditorEvent(event, (...args: unknown[]) => {
          slice.log.push(encode([event, ...args]))
        })
      }
      return encode(undefined)
    }
    case 'e3Events': {
      editorOf(graph)
      return `[${sliceOf(graph).log.splice(0).join(',')}]`
    }
    case 'deleteSelected':
      editorOf(graph).editor.deleteSelected()
      return encode(undefined)
    case 'duplicateSelected':
      editorOf(graph).editor.duplicateSelected()
      return encode(undefined)
    case 'duplicateNode': {
      const id = text(op, 'id')
      const parentId = text(op, 'parentId')
      const position = { x: num(op, 'x'), y: num(op, 'y') }
      const e = editorOf(graph).editor
      const node = graph.getNode(id)
      if (!node) throw new InvalidOpError(`no node ${id}`)
      return encode(e.duplicateNode(node, parentId, position)?.id ?? null)
    }
    case 'addPage': {
      const pageName = optionalText(op, 'name')
      const e = editorOf(graph).editor
      const id = e.addPage(pageName)
      e.commitPageSwitch({ pageId: id, generation: e.pageSwitchCount() })
      return encode(id)
    }
    case 'deletePage': {
      const pageId = text(op, 'pageId')
      void editorOf(graph).editor.deletePage(pageId)
      return encode(undefined)
    }
    case 'movePage': {
      const pageId = text(op, 'pageId')
      const index = num(op, 'index')
      editorOf(graph).editor.movePage(pageId, index)
      return encode(undefined)
    }
    case 'renamePage': {
      const pageId = text(op, 'pageId')
      const pageName = text(op, 'name')
      editorOf(graph).editor.renamePage(pageId, pageName)
      return encode(undefined)
    }
    case 'switchPage': {
      const pageId = text(op, 'pageId')
      const e = editorOf(graph).editor
      return encode(e.commitPageSwitch({ pageId, generation: e.pageSwitchCount() }))
    }
    case 'switchToNextPage':
    case 'switchToPreviousPage': {
      const e = editorOf(graph).editor
      const pages = graph.getPages()
      const index = pages.findIndex((page) => page.id === e.state.currentPageId)
      const next = index + (name === 'switchToNextPage' ? 1 : -1)
      if (index === -1 || next < 0 || next >= pages.length) return encode(false)
      return encode(e.commitPageSwitch({ pageId: pages[next].id, generation: e.pageSwitchCount() }))
    }
    case 'setPageColor': {
      const c = color(op)
      editorOf(graph).editor.setPageColor(c)
      return encode(undefined)
    }
    case 'clearPageViewports':
      editorOf(graph).editor.clearPageViewports()
      return encode(undefined)
    case 'pan': {
      const dx = num(op, 'dx')
      const dy = num(op, 'dy')
      editorOf(graph).editor.pan(dx, dy)
      return encode(undefined)
    }
    case 'setZoomAroundPoint':
    case 'applyZoom': {
      const amount = num(op, name === 'applyZoom' ? 'delta' : 'level')
      const cx = num(op, 'centerX')
      const cy = num(op, 'centerY')
      const e = editorOf(graph).editor
      if (name === 'applyZoom') e.applyZoom(amount, cx, cy)
      else e.setZoomAroundPoint(amount, cx, cy)
      return encode(undefined)
    }
    case 'zoomToBounds':
    case 'zoomToArea': {
      const box = [num(op, 'minX'), num(op, 'minY'), num(op, 'maxX'), num(op, 'maxY')] as const
      const e = editorOf(graph).editor
      if (name === 'zoomToArea') e.zoomToArea(...box)
      else e.zoomToBounds(...box)
      return encode(undefined)
    }
    case 'centerOn': {
      const x = num(op, 'x')
      const y = num(op, 'y')
      const zoom = optionalNum(op, 'zoom')
      editorOf(graph).editor.centerOn(x, y, zoom)
      return encode(undefined)
    }
    case 'zoomToFit':
    case 'zoomTo100':
    case 'zoomToSelection':
    case 'zoomToNextFrame':
    case 'zoomToPreviousFrame':
      editorOf(graph).editor[name]()
      return encode(undefined)
    case 'zoomToLevel': {
      const level = num(op, 'level')
      editorOf(graph).editor.zoomToLevel(level)
      return encode(undefined)
    }
    case 'revealNodes': {
      const ids = textList(op, 'ids')
      const margin = optionalNum(op, 'margin')
      editorOf(graph).editor.revealNodes(ids, margin)
      return encode(undefined)
    }
    case 'screenToCanvas': {
      const x = num(op, 'x')
      const y = num(op, 'y')
      return encode(editorOf(graph).editor.screenToCanvas(x, y))
    }
    case 'viewportCanvasCenter':
      return encode(editorOf(graph).editor.viewportCanvasCenter())
    case 'wheelPanDelta': {
      const event = {
        deltaX: num(op, 'deltaX'),
        deltaY: num(op, 'deltaY'),
        deltaMode: optionalNum(op, 'deltaMode') ?? 0,
        shiftKey: optionalBool(op, 'shiftKey') ?? false
      }
      return encode(wheelPanDelta(event))
    }
    case 'isWheelZoom':
      return encode(
        isWheelZoom({
          ctrlKey: optionalBool(op, 'ctrlKey') ?? false,
          metaKey: optionalBool(op, 'metaKey') ?? false
        })
      )
    case 'wheelSteps':
    case 'wheelApply': {
      const platform = readWheelPlatform(op)
      const zoomSpeed = optionalNum(op, 'zoomSpeed') ?? 1
      const options: WheelZoomOptions = {
        wheelZooms: optionalBool(op, 'wheelZooms') ?? false,
        invert: optionalBool(op, 'invert') ?? false
      }
      const events = readWheelEvents(op, name === 'wheelApply')
      const step = createWheelSteps(platform, () => zoomSpeed, () => options)
      if (name === 'wheelSteps') return encode(events.map(({ event }) => step(event)))
      const e = editorOf(graph).editor
      for (const { event, centerX, centerY } of events) {
        const next = step(event)
        if (next.kind === 'zoom') e.setZoomAroundPoint(e.state.zoom * next.scale, centerX, centerY)
        else e.pan(-next.dx, -next.dy)
      }
      return encode(undefined)
    }
    case 'gestureZoom': {
      const startZoom = num(op, 'startZoom')
      const scale = num(op, 'scale')
      const zoomSpeed = optionalNum(op, 'zoomSpeed') ?? 1
      const centerX = num(op, 'centerX')
      const centerY = num(op, 'centerY')
      editorOf(graph).editor.setZoomAroundPoint(
        startZoom * scale ** (PINCH_SCALE_EXPONENT * zoomSpeed),
        centerX,
        centerY
      )
      return encode(undefined)
    }
    case 'transformZoneAt':
      return encode(transformZoneAt({ x: num(op, 'x'), y: num(op, 'y') }, zoneRect(op), num(op, 'zoom')))
    case 'pressesTinyLayer':
      return encode(
        pressesTinyLayer({ x: num(op, 'x'), y: num(op, 'y') }, zoneRect(op), num(op, 'zoom'))
      )
    case 'calculateResizeRect': {
      const handle = text(op, 'handle')
      if (!HANDLES.includes(handle as HandlePosition)) {
        throw new InvalidOpError(`"handle" must be one of ${HANDLES.join(', ')}`)
      }
      const orig = { x: num(op, 'x'), y: num(op, 'y'), width: num(op, 'width'), height: num(op, 'height') }
      return encode(
        calculateResizeRect(
          handle as HandlePosition,
          orig,
          num(op, 'dx'),
          num(op, 'dy'),
          optionalNum(op, 'aspect') ?? null
        )
      )
    }
    case 'isPastDragThreshold':
      return encode(
        isPastPointerDragThreshold(num(op, 'startX'), num(op, 'startY'), num(op, 'x'), num(op, 'y'))
      )
    case 'canvasPress': {
      const { cx, cy, sx, sy, button, alt } = canvasPointer(op)
      const e = editorOf(graph).editor
      const slice = sliceOf(graph)
      e.setMeasurementMode('off')
      stopViewportTween(e)
      if (button === 1) throw new InvalidOpError('"button" 1 (middle pan) is not driven')
      const setDrag = (d: DragState) => {
        e.setMeasurementMode('off')
        slice.drag = d
      }
      const tool = e.state.activeTool
      if (tool === 'STICKY') startStickyDraw(cx, cy, e, setDrag)
      else if (tool === 'ZOOM') {
        // The zoom tool's press ignores every button but the left one (`registry.ts`).
        if (button === 0) setDrag(startZoomDrag(cx, cy, sx, sy, alt, e))
      } else throw new InvalidOpError(`"tool" ${tool} is not driven`)
      return encode(slice.drag !== null)
    }
    case 'canvasMove': {
      const { cx, cy, sx, sy, alt } = canvasPointer(op)
      const slice = sliceOf(graph)
      editorOf(graph)
      const d = slice.drag
      if (d?.type === 'sticky-draw') d.move(cx, cy)
      else if (d?.type === 'zoom') d.update(cx, cy, sx, sy, alt)
      else if (d) throw new InvalidOpError(`"drag" ${d.type} is not driven`)
      return encode(undefined)
    }
    case 'canvasRelease': {
      const slice = sliceOf(graph)
      const d = slice.drag
      if (d) {
        if ('commit' in d) d.commit()
        slice.drag = null
      }
      return encode(undefined)
    }
    case 'canvasCancel': {
      const slice = sliceOf(graph)
      const d = slice.drag
      slice.drag = null
      if (d && 'cancel' in d) d.cancel()
      return encode(undefined)
    }
    case 'canvasDrag':
      return encode(sliceOf(graph).drag?.type ?? null)
    case 'canvasTextEditing':
      return encode(editorOf(graph).editor.state.editingTextId)
    case 'easeViewport':
      return encode(easeViewport(num(op, 't')))
    case 'interpolateViewport':
      return encode(
        interpolateViewport(
          { panX: num(op, 'fromPanX'), panY: num(op, 'fromPanY'), zoom: num(op, 'fromZoom') },
          { panX: num(op, 'toPanX'), panY: num(op, 'toPanY'), zoom: num(op, 'toZoom') },
          num(op, 't')
        )
      )
    case 'figCompression':
      return encode(editorOf(graph).editor.figCompression())
    case 'setFigCompression': {
      const value = text(op, 'value')
      if (!(COMPRESSIONS as readonly string[]).includes(value))
        throw new InvalidOpError(`"value" must be one of ${COMPRESSIONS.join(', ')}`)
      editorOf(graph).editor.setFigCompression(value as (typeof COMPRESSIONS)[number])
      return encode(undefined)
    }
    case 'snapshotPage': {
      const as = text(op, 'as')
      const pageId = optionalText(op, 'pageId')
      const e = editorOf(graph).editor
      sliceOf(graph).snapshots.set(as, e.snapshotPage(pageId))
      return encode(undefined)
    }
    case 'restorePageFromSnapshot': {
      const snapshotName = text(op, 'name')
      const e = editorOf(graph).editor
      const snapshot = named(sliceOf(graph).snapshots, snapshotName, 'snapshot')
      e.restorePageFromSnapshot(snapshot)
      return encode(undefined)
    }
    case 'captureClipboardSnapshot': {
      const as = text(op, 'as')
      const foreign = optionalBool(op, 'foreign') ?? false
      const e = editorOf(graph).editor
      const snapshot = captureClipboardSnapshot(graph, e.getSelectedNodes())
      if (foreign) snapshot.sourceRootId = 'foreign-document'
      sliceOf(graph).clipboard.set(as, snapshot)
      return encode(undefined)
    }
    case 'pasteSnapshot': {
      const snapshotName = text(op, 'name')
      const x = optionalNum(op, 'x')
      const y = optionalNum(op, 'y')
      const replaceSelection = optionalBool(op, 'replaceSelection')
      const replaceInInstance = optionalBool(op, 'replaceInInstance')
      const e = editorOf(graph).editor
      const snapshot = named(sliceOf(graph).clipboard, snapshotName, 'clipboard snapshot')
      const cursor = x !== undefined && y !== undefined ? { x, y } : undefined
      e.pasteSnapshot(snapshot, cursor, { replaceSelection, replaceInInstance }).catch(() => undefined)
      return encode(undefined)
    }
    case 'pastePropertiesSnapshot': {
      const snapshotName = text(op, 'name')
      const then = optionalText(op, 'then')
      if (then !== undefined && then !== 'undo' && then !== 'redo')
        throw new InvalidOpError('"then" must be "undo" or "redo"')
      const e = editorOf(graph).editor
      const snapshot = named(sliceOf(graph).clipboard, snapshotName, 'clipboard snapshot')
      keepEditorAlive(state, e)
      state.listeners = run as unknown as { output?: () => string }
      return deferPaste(state, async () => {
        try {
          const count = await e.pastePropertiesFromSnapshot(snapshot)
          if (then === 'undo') e.undoAction()
          else if (then === 'redo') e.redoAction()
          return encode(count)
        } catch (error) {
          return `{"error":${encode(String(error))}}`
        }
      })
    }
    case 'pasteStyledHTML': {
      if (typeof op.styled !== 'object' || op.styled === null)
        throw new InvalidOpError('"styled" must be an object')
      validateStyledDocument(op.styled)
      const name = optionalText(op, 'name')
      const x = optionalNum(op, 'x')
      const y = optionalNum(op, 'y')
      const e = editorOf(graph).editor
      const before = new Set(graph.nodes.keys())
      e.pasteStyledDocument(
        op.styled as unknown as Parameters<typeof e.pasteStyledDocument>[0],
        x !== undefined && y !== undefined ? { x, y } : undefined,
        name === undefined ? {} : { name }
      ).catch(() => undefined)
      // The pasted roots: the new layers whose parent is not new as well.
      const added = [...graph.nodes.keys()].filter((id) => !before.has(id))
      const fresh = new Set(added)
      return encode(
        added.filter((id) => {
          const parent = graph.getNode(id)?.parentId
          return parent === null || parent === undefined || !fresh.has(parent)
        })
      )
    }
    case 'pasteFromHTML': {
      const html = text(op, 'html')
      const x = optionalNum(op, 'x')
      const y = optionalNum(op, 'y')
      const replaceSelection = optionalBool(op, 'replaceSelection')
      const replaceInInstance = optionalBool(op, 'replaceInInstance')
      const then = optionalText(op, 'then')
      if (then !== undefined && then !== 'undo' && then !== 'redo')
        throw new InvalidOpError('"then" must be "undo" or "redo"')
      const e = editorOf(graph).editor
      state.listeners = run as unknown as { output?: () => string }
      const before = new Set(graph.nodes.keys())
      return deferPaste(state, async () => {
        try {
          await e.pasteFromHTML(
            html,
            x !== undefined && y !== undefined ? { x, y } : undefined,
            { replaceSelection, replaceInInstance }
          )
          if (then === 'undo') e.undoAction()
          else if (then === 'redo') e.redoAction()
        } catch (error) {
          return `{"error":${encode(String(error))}}`
        }
        const added = [...graph.nodes.keys()].filter((id) => !before.has(id))
        const fresh = new Set(added)
        const roots = added.filter((id) => {
          const parent = graph.getNode(id)?.parentId
          return parent === null || parent === undefined || !fresh.has(parent)
        })
        const selected = e.getSelectedNodes().map((node) => node.id)
        const children = graph.getNode(e.state.currentPageId)?.childIds ?? []
        // The paste ends with the host's image hydration; the events it reports are drained
        // here, as the op runs last and no later `e3Events` could read them.
        const events = sliceOf(graph).log.splice(0)
        return `{"roots":${encode(roots)},"after":{"selected":${encode(selected)},"children":${encode(children)},"events":[${events.join(',')}]}}`
      })
    }
    case 'pastePropertiesFromHTML': {
      const html = text(op, 'html')
      const then = optionalText(op, 'then')
      if (then !== undefined && then !== 'undo' && then !== 'redo')
        throw new InvalidOpError('"then" must be "undo" or "redo"')
      const e = editorOf(graph).editor
      keepEditorAlive(state, e)
      state.listeners = run as unknown as { output?: () => string }
      return deferPaste(state, async () => {
        try {
          const count = await e.pastePropertiesFromHTML(html)
          if (then === 'undo') e.undoAction()
          else if (then === 'redo') e.redoAction()
          return encode(count)
        } catch (error) {
          return `{"error":${encode(String(error))}}`
        }
      })
    }
    case 'pastePlainText': {
      const content = text(op, 'text')
      const cx = optionalNum(op, 'cx')
      const cy = optionalNum(op, 'cy')
      const e = editorOf(graph).editor
      const before = new Set(graph.nodes.keys())
      e.pastePlainText(content, cx, cy).catch(() => undefined)
      return encode([...graph.nodes.keys()].filter((id) => !before.has(id)))
    }
    case 'e3State': {
      const e = editorOf(graph).editor
      return encode({
        pageColor: e.state.pageColor,
        pageSwitchCount: e.pageSwitchCount(),
        figCompression: e.figCompression()
      })
    }
    default:
      return undefined
  }
}

/**
 * `crypto.randomUUID()` calls of a script, as the transfer plans number their node ids. The
 * counter lives in the run's async context: the harness may drive several scripts at once, and a
 * shared counter would number their ids by interleaving.
 */
const uuids = new AsyncLocalStorage<{ count: number }>()
let uuidDepth = 0
let uuidDescriptor: PropertyDescriptor | undefined
let realRandomUUID: (() => string) | undefined

function installCountedUuid(): void {
  if (uuidDepth++ > 0) return
  uuidDescriptor = Object.getOwnPropertyDescriptor(globalThis.crypto, 'randomUUID')
  realRandomUUID = uuidDescriptor?.value as (() => string) | undefined
  Object.defineProperty(globalThis.crypto, 'randomUUID', {
    value: () => {
      const store = uuids.getStore()
      if (!store) return realRandomUUID?.() ?? '00000000-0000-4000-8000-000000000000'
      store.count += 1
      return `00000000-0000-4000-8000-${String(store.count).padStart(12, '0')}`
    },
    configurable: true,
    writable: true
  })
}

function uninstallCountedUuid(): void {
  if (--uuidDepth > 0) return
  if (uuidDescriptor) Object.defineProperty(globalThis.crypto, 'randomUUID', uuidDescriptor)
  else Reflect.deleteProperty(globalThis.crypto, 'randomUUID')
}

async function withCountedUuidsAsync<T>(run: () => Promise<T>): Promise<T> {
  installCountedUuid()
  try {
    return await uuids.run({ count: 0 }, run)
  } finally {
    uninstallCountedUuid()
  }
}

const pasteMarker = (index: number) => `"@@paste-${index}@@"`

/**
 * Starts the paste now and answers with a placeholder the script's end replaces. The Figma payload
 * only pastes after its decompressor resolves, so the op holds one such paste, last. The state is
 * the run's own: the harness may drive several scripts at once.
 */
function deferPaste(state: PasteState, task: () => Promise<string>): string {
  const index = state.pastes.length
  state.pastes.push(task().catch((error: unknown) => `{"error":${encode(String(error))}}`))
  return pasteMarker(index)
}

async function settlePastes(state: PasteState, out: string): Promise<string> {
  // No deferred paste: the script's own result is the answer, taken when it stopped.
  if (state.pastes.length === 0) return out
  const results = await Promise.all(state.pastes)
  // The script's result was written before the pastes ran; a paste's writes are in the graph's
  // state now, so the result is the script's writer again with the placeholders filled.
  let result = state.listeners?.output?.() ?? out
  results.forEach((value, index) => {
    result = result.replace(pasteMarker(index), () => value)
  })
  return result
}

export async function runEditorE3Script(script: string): Promise<string> {
  // The staged HTML and Figma pastes build their source graphs with the process-wide minter
  // (`ids.ts`); start it again as `runEditorE9Script` does, so both sides mint the same ids.
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(2)
  const state: PasteState = { pastes: [], listeners: undefined, deferDispose: [] }
  return withCountedUuidsAsync(async () => {
    const out = runEditorScriptWith(script, e3Ops(state))
    return await settlePastes(state, out)
  }).finally(() => {
    for (const entry of state.deferDispose) entry.dispose()
  })
}
