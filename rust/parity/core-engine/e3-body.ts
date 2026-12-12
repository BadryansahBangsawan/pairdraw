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

import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { PageSnapshot } from '../../../packages/core/src/editor/history/snapshot/page.ts'
import {
  captureClipboardSnapshot,
  type ClipboardSnapshot
} from '../../../packages/core/src/editor/clipboard/snapshot.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  num,
  type Op,
  optionalBool,
  optionalNum,
  optionalText,
  text,
  textList
} from '../scene-graph/core.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

/** The events `e3Events` reports. */
const WATCHED = [
  'page:leaving',
  'page:changed',
  'clipboard:pattern-sources-missing',
  'clipboard:images-missing'
] as const

const COMPRESSIONS = ['fast', 'smaller', 'smallest'] as const

interface SliceRun {
  log: string[]
  snapshots: Map<string, PageSnapshot>
  clipboard: Map<string, ClipboardSnapshot>
}

const runs = new WeakMap<SceneGraph, SliceRun>()

function sliceOf(graph: SceneGraph): SliceRun {
  let found = runs.get(graph)
  if (!found) {
    found = { log: [], snapshots: new Map(), clipboard: new Map() }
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
      const e = editorOf(graph).editor
      sliceOf(graph).clipboard.set(as, captureClipboardSnapshot(graph, e.getSelectedNodes()))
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
  const state: PasteState = { pastes: [], listeners: undefined }
  return withCountedUuidsAsync(async () => {
    const out = runEditorScriptWith(script, e3Ops(state))
    return settlePastes(state, out)
  })
}
