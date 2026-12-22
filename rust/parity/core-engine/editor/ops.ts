/**
 * The operations of the slice E1 parity drivers of the Rust Core engine (`MAP.md` row 2.1,
 * roots `../editor.ts` and `../e1b.ts`): a real headless TS `Editor` (`createEditor({ graph })`,
 * as `packages/core` tests make one) on the script's graph, driven by the editor operations below.
 * Every S1 operation (`scene-graph/core.ts`) and the S4, S6 and S3 operations (`instanceOps`, then
 * `variableOps`) stay available, so a script builds its document with them. The Rust counterpart
 * is `rust/shared/core-editor` (`driver.rs`), bridged by `rust/core-editor-e1-rs` and
 * `rust/core-editor-e1b-rs`.
 *
 * E1a operations:
 * - `editorCreate` makes the editor (once per script); every other editor op needs it. Optional
 *   `theme` (`light` or `dark`) is the app's `state.theme`.
 * - Selection: `select` (`ids`, `additive`), `clearSelection`, `selectAll`, `selectInverse`,
 *   `enterContainer` (`id`).
 * - Structure: `groupSelected`, `frameSelection`, `ungroupSelected`, `reparentNodes` (`ids`,
 *   `parentId`), `setChildOrder` (`parentId`, `order`, `label`), `bringForward`, `sendBackward`,
 *   `bringToFront`, `sendToBack`, `toggleNodeLock` (`id`), `toggleLock`, `renameNode` (`id`, `name`).
 * - History: `undoAction`, `redoAction`.
 * - Readouts: `editorState` (current page, selection, entered container, undo labels and the
 *   number of `history:changed` events); `editorEvents` drains the `selection:changed` events as
 *   `[selected, previous]` pairs.
 *
 * E1b operations (each named after the editor method it calls):
 * - Selection: `selectChildren`, `selectParent`, `selectNextSibling`, `selectPreviousSibling`,
 *   `selectAtPoint` (`x`, `y`), `hitTestAtPoint` (`x`, `y`, `deep`), `enterContainerOf` (`id`),
 *   `exitContainer`, `exitContainers`, `validateEnteredContainer`, `getSelectedNodes`,
 *   `getSelectedNode` (ids); the editor's graph reads `editorGetNode` (`id`), `editorGetChildren`
 *   (`id`), `editorGetPages` (`includeInternal`), named apart from the S1 graph reads.
 * - Overlays: `setMarquee` (`x`, `y`, `width`, `height`, or none for null), `setHoveredNode`,
 *   `setCodeFocusNode`, `setRenamingLabel`, `setDropTarget`, `setLayoutSpacingPreview` (`id`, a
 *   string or null), `setTransforming` (`transforming`), `setMeasurementMode` (`mode`),
 *   `setLayoutInsertIndicator` (`parentId`, `index`, `x`, `y`, `length`, `direction`, or none),
 *   `setAutoLayoutHover` (`nodeId`, `kind`, `axis`, `index`, `side`, or none).
 * - Render requests: `requestRender`, `requestRefresh`, `requestRepaint`, `textSelectionChanged`,
 *   `setNavigationPhase` (`phase`, `inputAt`).
 * - Tools, read-only and document settings: `setTool` (`tool`), `setReadOnly` (`readOnly`,
 *   `comments`), `setDocumentKind` (`kind`), `refreshDocumentSettings`, `setDocumentColorSpace`
 *   (`colorSpace`, `mode`), `updateEnabledLibraries` (`set`: bindings, `delete`: library ids).
 * - Views: `startPlay`, `stopPlay`, `togglePlay`, `resetPlay`, `leaveCanvasView`; presentation
 *   `getSlides`, `getPresentation`, `startPresentation` (`slideId`), `stopPresentation`,
 *   `togglePresentation`, `presentSlide` (`slideId`), `presentNextSlide`, `presentPreviousSlide`,
 *   `setPresentationScale` (`scale`), `fitPresentation`, `scrollPresentation` (`dx`, `dy`); Shader
 *   Mode `getShaderMode`, `canStartShaderMode`, `startShaderMode` (`nodeId`, `image`),
 *   `stopShaderMode`, `toggleShaderMode`. `setViewport` (`panX`, `panY`, `zoom`) writes the
 *   editor state's pan and zoom directly, as a viewport action of slice E3 would leave them.
 * - Structure: `maskSelected`, `setNodeVisibility` (`id`, `visible`), `toggleNodeVisibility`
 *   (`id`), `toggleVisibility`, `moveToPage` (`pageId`); the interaction commits that need no
 *   layout, `commitMove` (`originals`: `{id, x, y}` list) and `commitRotation` (`id`, `rotation`).
 * - Readouts: `editorView` (tool, profile, views, overlays, versions, navigation, document
 *   settings); `editorEventLog` drains the editor's own events other than selection, history and
 *   render requests, as `[name, ...args]`.
 *
 * Slice drivers chain these: `runEditorScriptWith(script, sliceOps)` runs `sliceOps` after the
 * E1 operations and before the S4/S6 and S3 ones; a slice op reads the editor with `editorOf`.
 *
 * Not here (later E slices): layout (an auto-layout parent reached by a command runs Yoga), path
 * operations, text, components and slots editing, clipboard, pages, the viewport actions.
 */
import { createEditor, type Editor } from '../../../../packages/core/src/editor/create.ts'
import { layerTypeOptions } from '../../../../packages/core/src/editor/structure/layer-type.ts'
import type { IconData, IconProvider } from '../../../../packages/core/src/icons/types.ts'
import { resolveEditorProfile } from '../../../../packages/core/src/editor/views/profile.ts'
import { createDefaultEditorState } from '../../../../packages/core/src/editor/state/index.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { encode, isRecord } from '../../scene-graph/core/codec.ts'
import { checkNodeFields } from '../../scene-graph/types/check.ts'
import {
  encodeNode,
  type ExtraOps,
  InvalidOpError,
  num,
  type Op,
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  type ScriptRun,
  text,
  textList,
  textOrNull
} from '../../scene-graph/core.ts'
import { instanceOps } from '../../scene-graph/instances.ts'
import { variableOps } from '../../scene-graph/variables.ts'

export interface EditorRun {
  editor: Editor
  selections: string[]
  historyChanges: number
  /** The editor's own events, encoded as `[name, ...args]`, not drained yet. */
  log: string[]
  /** `editorCreate`'s `icons`: the icon data the driver's scripts draw by name. */
  icons: Record<string, unknown>
}

/** A slice driver's operations, chained after E1's: as `ExtraOps`. */
export type SliceOps = ExtraOps

const editors = new WeakMap<SceneGraph, EditorRun>()

/** Editors made during the current script, disposed when it ends. */
const live: Editor[] = []

/** The script's editor; a slice op that needs one calls this first. */
export function editorOf(graph: SceneGraph): EditorRun {
  const found = editors.get(graph)
  if (!found) throw new InvalidOpError('no editor')
  return found
}

const TOOLS = [
  'SELECT',
  'FRAME',
  'SECTION',
  'SLICE',
  'RECTANGLE',
  'ELLIPSE',
  'LINE',
  'POLYGON',
  'STAR',
  'TEXT',
  'STICKY',
  'SHAPE_WITH_TEXT',
  'CONNECTOR',
  'PEN',
  'PENCIL',
  'HAND',
  'COMMENT',
  'ZOOM',
  'SCALE',
  'EYEDROPPER'
] as const

/** `editorCreate`'s `theme` values (`InterfaceTheme`). */
const THEMES = ['light', 'dark'] as const

/** The editor events `editorEventLog` reports. */
const LOGGED_EVENTS = [
  'tool:changed',
  'navigation:changed',
  'viewport:changed',
  'document:color-space-changed',
  'document:libraries-changed',
  'document:read-only-changed',
  'document:kind-changed'
] as const

function choice<T extends string>(op: Op, key: string, options: readonly T[]): T {
  const value = text(op, key)
  if (!(options as readonly string[]).includes(value))
    throw new InvalidOpError(`"${key}" must be one of ${options.join(', ')}`)
  return value as T
}

function optionalChoice<T extends string>(op: Op, key: string, options: readonly T[]): T | undefined {
  return op[key] === undefined ? undefined : choice(op, key, options)
}

function flag(op: Op, key: string): boolean {
  const value = optionalBool(op, key)
  if (value === undefined) throw new InvalidOpError(`"${key}" must be a boolean`)
  return value
}

/** `{libraryId, revisionId, enabled}` bindings from `set`. */
function bindings(op: Op): { libraryId: string; revisionId: string; enabled: boolean }[] {
  const value = op.set ?? []
  const bad = () => new InvalidOpError('"set" must be a list of library bindings')
  if (!Array.isArray(value)) throw bad()
  return value.map((item: unknown) => {
    if (typeof item !== 'object' || item === null || Array.isArray(item)) throw bad()
    const binding = item as Op
    if (typeof binding.libraryId !== 'string' || typeof binding.revisionId !== 'string') throw bad()
    if (typeof binding.enabled !== 'boolean') throw bad()
    return { libraryId: binding.libraryId, revisionId: binding.revisionId, enabled: binding.enabled }
  })
}

/** `{id, x, y}` entries from `originals`, as a map by id. */
function positions(op: Op): Map<string, { x: number; y: number }> {
  const value = op.originals ?? []
  const bad = () => new InvalidOpError('"originals" must be a list of {id, x, y}')
  if (!Array.isArray(value)) throw bad()
  const map = new Map<string, { x: number; y: number }>()
  for (const item of value as unknown[]) {
    if (typeof item !== 'object' || item === null || Array.isArray(item)) throw bad()
    const entry = item as Op
    if (typeof entry.id !== 'string' || typeof entry.x !== 'number' || typeof entry.y !== 'number')
      throw bad()
    map.set(entry.id, { x: entry.x, y: entry.y })
  }
  return map
}

const E1A_OPS = new Set([
  'select',
  'clearSelection',
  'selectAll',
  'selectInverse',
  'enterContainer',
  'groupSelected',
  'frameSelection',
  'ungroupSelected',
  'reparentNodes',
  'setChildOrder',
  'bringForward',
  'sendBackward',
  'bringToFront',
  'sendToBack',
  'toggleNodeLock',
  'toggleLock',
  'renameNode',
  'previewRenameSelected',
  'renameSelected',
  'undoAction',
  'redoAction',
  'editorState',
  'editorEvents',
  'layerTypeOptions',
  'convertLayerType'
])

// eslint-disable-next-line complexity -- one case per operation
function editorOps(name: string, op: Record<string, unknown>, graph: SceneGraph): string {
  const run = editorOf(graph)
  const e = run.editor
  switch (name) {
    case 'select':
      e.select(textList(op, 'ids'), optionalBool(op, 'additive') ?? false)
      return encode(undefined)
    case 'clearSelection':
      e.clearSelection()
      return encode(undefined)
    case 'selectAll':
      e.selectAll()
      return encode(undefined)
    case 'selectInverse':
      e.selectInverse()
      return encode(undefined)
    case 'enterContainer':
      e.enterContainer(text(op, 'id'))
      return encode(undefined)
    case 'groupSelected':
      return encode(e.groupSelected())
    case 'frameSelection':
      return encode(e.frameSelection())
    case 'ungroupSelected':
      e.ungroupSelected()
      return encode(undefined)
    case 'reparentNodes':
      return encode(e.reparentNodes(textList(op, 'ids'), text(op, 'parentId')))
    case 'setChildOrder': {
      const label = optionalText(op, 'label')
      e.setChildOrder(text(op, 'parentId'), textList(op, 'order'), label)
      return encode(undefined)
    }
    case 'bringForward':
      e.bringForward()
      return encode(undefined)
    case 'sendBackward':
      e.sendBackward()
      return encode(undefined)
    case 'bringToFront':
      e.bringToFront()
      return encode(undefined)
    case 'sendToBack':
      e.sendToBack()
      return encode(undefined)
    case 'toggleNodeLock':
      e.toggleNodeLock(text(op, 'id'))
      return encode(undefined)
    case 'toggleLock':
      e.toggleLock()
      return encode(undefined)
    case 'renameNode':
      e.renameNode(text(op, 'id'), text(op, 'name'))
      return encode(undefined)
    case 'previewRenameSelected': {
      const preview = e.previewRenameSelected({
        match: text(op, 'match'),
        replacement: text(op, 'replacement'),
        startNumber: num(op, 'startNumber')
      })
      return encode({ names: [...preview.names], error: preview.error })
    }
    case 'renameSelected':
      e.renameSelected({
        match: text(op, 'match'),
        replacement: text(op, 'replacement'),
        startNumber: num(op, 'startNumber')
      })
      return encode(undefined)
    case 'layerTypeOptions': {
      const node = graph.getNode(text(op, 'id'))
      return encode(node ? layerTypeOptions(graph, node) : undefined)
    }
    case 'convertLayerType': {
      const id = text(op, 'id')
      const type = choice(op, 'type', ['FRAME', 'GROUP', 'SECTION'] as const)
      e.convertLayerType(id, type)
      return encode(undefined)
    }
    case 'undoAction':
      e.undoAction()
      return encode(undefined)
    case 'redoAction':
      e.redoAction()
      return encode(undefined)
    case 'editorState':
      return `{"canRedo":${encode(e.undo.canRedo)},"canUndo":${encode(e.undo.canUndo)},"currentPageId":${encode(e.state.currentPageId)},"enteredContainerId":${encode(e.state.enteredContainerId)},"historyChanges":${run.historyChanges},"redoLabel":${encode(e.undo.redoLabel)},"selectedIds":${encode([...e.state.selectedIds])},"undoLabel":${encode(e.undo.undoLabel)}}`
    case 'editorEvents': {
      const drained = run.selections.splice(0)
      return `[${drained.join(',')}]`
    }
    default:
      throw new InvalidOpError('unknown operation')
  }
}

/** The E1b operations; `undefined` for a name that is not one. */
// eslint-disable-next-line complexity -- one case per operation
function e1bOps(name: string, op: Op, graph: SceneGraph): string | undefined {
  switch (name) {
    // Selection, containers and reads
    case 'selectChildren':
      editorOf(graph).editor.selectChildren()
      return encode(undefined)
    case 'selectParent':
      editorOf(graph).editor.selectParent()
      return encode(undefined)
    case 'selectNextSibling':
      editorOf(graph).editor.selectNextSibling()
      return encode(undefined)
    case 'selectPreviousSibling':
      editorOf(graph).editor.selectPreviousSibling()
      return encode(undefined)
    case 'selectAtPoint': {
      const e = editorOf(graph).editor
      e.selectAtPoint(num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    }
    case 'hitTestAtPoint': {
      const e = editorOf(graph).editor
      const hit = e.hitTestAtPoint(num(op, 'x'), num(op, 'y'), optionalBool(op, 'deep') ?? false)
      return encode(hit?.id ?? null)
    }
    case 'enterContainerOf':
      editorOf(graph).editor.enterContainerOf(text(op, 'id'))
      return encode(undefined)
    case 'exitContainer':
      editorOf(graph).editor.exitContainer()
      return encode(undefined)
    case 'exitContainers':
      editorOf(graph).editor.exitContainers()
      return encode(undefined)
    case 'validateEnteredContainer':
      editorOf(graph).editor.validateEnteredContainer()
      return encode(undefined)
    case 'getSelectedNodes':
      return encode(editorOf(graph).editor.getSelectedNodes().map((node) => node.id))
    case 'getSelectedNode':
      return encode(editorOf(graph).editor.getSelectedNode()?.id)
    case 'editorGetNode': {
      const found = editorOf(graph).editor.getNode(text(op, 'id'))
      return found ? encodeNode(found) : encode(undefined)
    }
    case 'editorGetChildren': {
      const e = editorOf(graph).editor
      return encode(e.getChildren(text(op, 'id')).map((node) => node.id))
    }
    case 'editorGetPages': {
      const e = editorOf(graph).editor
      return encode(e.getPages(optionalBool(op, 'includeInternal')).map((node) => node.id))
    }
    // Overlays
    case 'setMarquee': {
      const e = editorOf(graph).editor
      const rect =
        op.x === undefined
          ? null
          : { x: num(op, 'x'), y: num(op, 'y'), width: num(op, 'width'), height: num(op, 'height') }
      e.setMarquee(rect)
      return encode(undefined)
    }
    case 'setHoveredNode':
    case 'setCodeFocusNode':
    case 'setRenamingLabel':
    case 'setDropTarget':
    case 'setLayoutSpacingPreview': {
      const e = editorOf(graph).editor
      e[name](textOrNull(op, 'id'))
      return encode(undefined)
    }
    case 'setTransforming': {
      const e = editorOf(graph).editor
      e.setTransforming(flag(op, 'transforming'))
      return encode(undefined)
    }
    case 'setMeasurementMode': {
      const e = editorOf(graph).editor
      e.setMeasurementMode(choice(op, 'mode', ['off', 'shallow', 'deep']))
      return encode(undefined)
    }
    case 'setLayoutInsertIndicator': {
      const e = editorOf(graph).editor
      const indicator =
        op.parentId === undefined
          ? null
          : {
              parentId: text(op, 'parentId'),
              index: num(op, 'index'),
              x: num(op, 'x'),
              y: num(op, 'y'),
              length: num(op, 'length'),
              direction: choice(op, 'direction', ['HORIZONTAL', 'VERTICAL'])
            }
      e.setLayoutInsertIndicator(indicator)
      return encode(undefined)
    }
    case 'setAutoLayoutHover': {
      const e = editorOf(graph).editor
      if (op.nodeId === undefined) {
        e.setAutoLayoutHover(null)
        return encode(undefined)
      }
      const nodeId = text(op, 'nodeId')
      const kind = choice(op, 'kind', [
        'frame',
        'children',
        'spacing',
        'spacing-value',
        'padding',
        'padding-value'
      ])
      const axis = optionalChoice(op, 'axis', ['primary', 'counter'])
      const index = optionalNum(op, 'index')
      const side = optionalChoice(op, 'side', ['top', 'right', 'bottom', 'left'])
      e.setAutoLayoutHover({
        nodeId,
        kind,
        ...(axis === undefined ? {} : { axis }),
        ...(index === undefined ? {} : { index }),
        ...(side === undefined ? {} : { side })
      })
      return encode(undefined)
    }
    // Render requests
    case 'requestRender':
    case 'requestRefresh':
    case 'requestRepaint':
    case 'textSelectionChanged':
      editorOf(graph).editor[name]()
      return encode(undefined)
    case 'setNavigationPhase': {
      const e = editorOf(graph).editor
      const phase = choice(op, 'phase', ['idle', 'pan', 'zoom', 'momentum', 'settling'])
      e.setNavigationPhase(phase, optionalNum(op, 'inputAt'))
      return encode(undefined)
    }
    // Tools, read-only, document settings
    case 'setTool': {
      const e = editorOf(graph).editor
      e.setTool(choice(op, 'tool', TOOLS))
      return encode(undefined)
    }
    case 'setReadOnly': {
      const e = editorOf(graph).editor
      e.setReadOnly(flag(op, 'readOnly'), { comments: optionalBool(op, 'comments') })
      return encode(undefined)
    }
    case 'setDocumentKind': {
      const e = editorOf(graph).editor
      e.setDocumentKind(choice(op, 'kind', ['design', 'board']))
      return encode(undefined)
    }
    case 'refreshDocumentSettings':
      editorOf(graph).editor.refreshDocumentSettings()
      return encode(undefined)
    case 'setDocumentColorSpace': {
      const e = editorOf(graph).editor
      const colorSpace = choice(op, 'colorSpace', ['srgb', 'display-p3'])
      e.setDocumentColorSpace(colorSpace, optionalChoice(op, 'mode', ['assign', 'convert']))
      return encode(undefined)
    }
    case 'updateEnabledLibraries': {
      const e = editorOf(graph).editor
      const set = bindings(op)
      const removed = textList(op, 'delete')
      e.updateEnabledLibraries((map) => {
        for (const id of removed) map.delete(id)
        for (const binding of set) map.set(binding.libraryId, binding)
      })
      return encode(undefined)
    }
    // Views
    case 'startPlay':
    case 'stopPlay':
    case 'togglePlay':
    case 'resetPlay':
    case 'stopPresentation':
    case 'togglePresentation':
    case 'fitPresentation':
    case 'stopShaderMode':
    case 'toggleShaderMode':
      editorOf(graph).editor[name]()
      return encode(undefined)
    case 'leaveCanvasView':
    case 'presentNextSlide':
    case 'presentPreviousSlide':
    case 'canStartShaderMode':
      return encode(editorOf(graph).editor[name]())
    case 'setViewport': {
      const e = editorOf(graph).editor
      const place = { panX: num(op, 'panX'), panY: num(op, 'panY'), zoom: num(op, 'zoom') }
      e.state.panX = place.panX
      e.state.panY = place.panY
      e.state.zoom = place.zoom
      return encode(undefined)
    }
    case 'getSlides':
      return encode(editorOf(graph).editor.getSlides().map((node) => node.id))
    case 'getPresentation':
      return encode(editorOf(graph).editor.getPresentation())
    case 'startPresentation': {
      const e = editorOf(graph).editor
      return encode(e.startPresentation(optionalText(op, 'slideId')))
    }
    case 'presentSlide': {
      const e = editorOf(graph).editor
      return encode(e.presentSlide(text(op, 'slideId')))
    }
    case 'setPresentationScale': {
      const e = editorOf(graph).editor
      e.setPresentationScale(choice(op, 'scale', ['fit', 'actual']))
      return encode(undefined)
    }
    case 'scrollPresentation': {
      const e = editorOf(graph).editor
      return encode(e.scrollPresentation(num(op, 'dx'), num(op, 'dy')))
    }
    case 'getShaderMode':
      return encode(editorOf(graph).editor.getShaderMode())
    case 'startShaderMode': {
      const e = editorOf(graph).editor
      const nodeId = optionalText(op, 'nodeId')
      const image = optionalText(op, 'image')
      return encode(
        e.startShaderMode({
          ...(nodeId === undefined ? {} : { nodeId }),
          ...(image === undefined ? {} : { image })
        })
      )
    }
    // Structure
    case 'maskSelected':
      return encode(editorOf(graph).editor.maskSelected())
    case 'setNodeVisibility': {
      const e = editorOf(graph).editor
      e.setNodeVisibility(text(op, 'id'), flag(op, 'visible'))
      return encode(undefined)
    }
    case 'toggleNodeVisibility':
      editorOf(graph).editor.toggleNodeVisibility(text(op, 'id'))
      return encode(undefined)
    case 'toggleVisibility':
      editorOf(graph).editor.toggleVisibility()
      return encode(undefined)
    case 'moveToPage':
      editorOf(graph).editor.moveToPage(text(op, 'pageId'))
      return encode(undefined)
    // Interaction commits that need no layout
    case 'commitMove': {
      const e = editorOf(graph).editor
      e.commitMove(positions(op))
      return encode(undefined)
    }
    case 'commitRotation': {
      const e = editorOf(graph).editor
      e.commitRotation(text(op, 'id'), num(op, 'rotation'))
      return encode(undefined)
    }
    // Readouts
    case 'editorView': {
      const e = editorOf(graph).editor
      const s = e.state
      return `{"activeTool":${encode(s.activeTool)},"autoLayoutHover":${encode(s.autoLayoutHover)},"canvasVersion":${encode(s.canvasVersion)},"canvasView":${encode(s.canvasView)},"codeFocusNodeId":${encode(s.codeFocusNodeId)},"documentColorSpace":${encode(graph.documentColorSpace)},"documentKind":${encode(s.documentKind)},"dropTargetId":${encode(s.dropTargetId)},"enabledLibraries":${encode([...graph.enabledLibraries.values()])},"hostRestrictions":${encode(s.hostRestrictions)},"hoveredNodeId":${encode(s.hoveredNodeId)},"layoutInsertIndicator":${encode(s.layoutInsertIndicator)},"layoutSpacingNodeId":${encode(s.layoutSpacingNodeId)},"marquee":${encode(s.marquee)},"measurementMode":${encode(s.measurementMode)},"navigation":${encode(s.navigation)},"panX":${encode(s.panX)},"panY":${encode(s.panY)},"profile":${encode(resolveProfile(e))},"renamingLabelId":${encode(s.renamingLabelId)},"renderVersion":${encode(s.renderVersion)},"sceneVersion":${encode(s.sceneVersion)},"textSelectionVersion":${encode(s.textSelectionVersion)},"transforming":${encode(s.transforming)},"zoom":${encode(s.zoom)}}`
    }
    case 'editorEventLog': {
      const drained = editorOf(graph).log.splice(0)
      return `[${drained.join(',')}]`
    }
    default:
      return undefined
  }
}

/** Why the driver's icon table does not match the typed model, as the Rust port reads it. */
export function iconTableProblem(icons: Record<string, unknown>): string | null {
  for (const value of Object.values(icons)) {
    if (!isRecord(value)) return 'an icon must be an object'
    for (const key of ['prefix', 'name'])
      if (typeof value[key] !== 'string') return `an icon's "${key}" is invalid`
    if (typeof value.width !== 'number') return `an icon's "width" is invalid`
    if (typeof value.height !== 'number') return `an icon's "height" is invalid`
    const paths = value.paths
    if (!Array.isArray(paths)) return `an icon's "paths" is invalid`
    for (const path of paths) {
      if (!isRecord(path)) return `an icon's "paths" is invalid`
      if (path.vectorNetwork === undefined) return `an icon's "vectorNetwork" is invalid`
      const problem = checkNodeFields({ vectorNetwork: path.vectorNetwork })
      if (problem !== null) return problem
      for (const key of ['fill', 'stroke']) {
        const paint = path[key]
        if (paint !== null && paint !== undefined && typeof paint !== 'string')
          return `an icon's "${key}" is invalid`
      }
      if (path.fillOpacity !== undefined && typeof path.fillOpacity !== 'number')
        return `an icon's "fillOpacity" is invalid`
      if (typeof path.strokeWidth !== 'number') return `an icon's "strokeWidth" is invalid`
      for (const key of ['strokeCap', 'strokeJoin'])
        if (typeof path[key] !== 'string') return `an icon's "${key}" is invalid`
    }
  }
  return null
}

/** `editorCreate`'s `icons` as a host `IconProvider`: it answers the names its table holds. */
function driverIcons(table: Record<string, unknown>): IconProvider {
  return {
    async icons(names) {
      const found = new Map<string, IconData>()
      for (const name of names) {
        const icon = table[name]
        if (icon !== undefined && typeof icon === 'object' && icon !== null) {
          found.set(name, icon as IconData)
        }
      }
      return found
    },
    async previews() {
      return new Map<string, string>()
    },
    async search() {
      return { icons: [], total: 0, collections: {} }
    },
    async collections() {
      return []
    },
    async browse() {
      return []
    }
  }
}

/** The editor's profile as `resolveEditorProfile` gives it. */
function resolveProfile(e: Editor) {
  return resolveEditorProfile(e.state)
}

/** `coreEngineOps` with a slice's own operations chained after E1's. */
function coreEngineOpsWith(sliceOps: SliceOps | undefined): ExtraOps {
  return (name, op, run: ScriptRun) => {
    const g = run.graph
    if (name === 'editorCreate') {
      if (editors.has(g)) throw new InvalidOpError('editor already exists')
      if (op.icons !== undefined && !isRecord(op.icons))
        throw new InvalidOpError('"icons" must be an object')
      if (op.icons !== undefined && isRecord(op.icons)) {
        const problem = iconTableProblem(op.icons)
        if (problem?.startsWith('InvalidField: ')) {
          const error = new Error(problem.slice('InvalidField: '.length))
          error.name = 'InvalidField'
          throw error
        }
        if (problem !== null) throw new InvalidOpError(problem)
      }
      const iconTable = (op.icons as Record<string, unknown> | undefined) ?? {}
      // `theme` is the app's interface theme (`state.theme`), as the app session passes it.
      const theme = optionalChoice(op, 'theme', THEMES)
      const editor = createEditor({
        graph: g,
        icons: driverIcons(iconTable),
        ...(theme === undefined
          ? {}
          : { state: { ...createDefaultEditorState(g.getPages()[0].id), theme } })
      })
      const created: EditorRun = {
        editor,
        selections: [],
        historyChanges: 0,
        log: [],
        icons: iconTable
      }
      editor.onEditorEvent('selection:changed', (selected, previous) => {
        created.selections.push(encode([selected, previous]))
      })
      editor.onEditorEvent('history:changed', () => {
        created.historyChanges++
      })
      for (const event of LOGGED_EVENTS) {
        editor.onEditorEvent(event, (...args: unknown[]) => {
          created.log.push(encode([event, ...args]))
        })
      }
      editors.set(g, created)
      live.push(editor)
      return encode(undefined)
    }
    if (E1A_OPS.has(name)) return editorOps(name, op, g)
    const e1b = e1bOps(name, op, g)
    if (e1b !== undefined) return e1b
    return sliceOps?.(name, op, run) ?? instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with the E1 editor operations, then `sliceOps`, on a fresh graph. */
export function runEditorScriptWith(script: string, sliceOps?: SliceOps): string {
  try {
    return runGraphScriptWith(script, coreEngineOpsWith(sliceOps))
  } finally {
    for (const editor of live.splice(0)) editor.dispose()
  }
}

