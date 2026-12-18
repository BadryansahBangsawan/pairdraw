/**
 * Parity driver root for slice E8 of the Rust Core engine (`MAP.md` row 2.1): Figma's plugin API
 * (`packages/core/src/figma-api/`) over the script's graph, chained after every E1 operation
 * (`editor/ops.ts`). The Rust counterpart is `rust/core-editor-e8-rs` on
 * `rust/shared/core-editor` (`src/e8/`).
 *
 * The API is driven as data: an operation names a property or a method of `figma` or of a layer
 * proxy, with plain arguments, and returns the plain result. A layer proxy is written and read as
 * `{"$node": id}`, the mixed symbol as `{"$mixed": true}` and a function as `{"$function": true}`;
 * objects are written with their keys sorted by UTF-16 code units, as the scene-graph codec writes
 * typed objects. Only the synchronous members listed in `API_PROPS`, `API_METHODS`, `NODE_PROPS`
 * and `NODE_METHODS` are reachable; any other name fails with `InvalidOp`.
 *
 * E8 operations:
 * - `figmaCreate` (optional `pageId`, `selection`: ids, `viewport`: `{center, zoom}`): `new
 *   FigmaAPI(graph, options)` with host callbacks that log page, selection and viewport changes.
 *   It needs the script's editor (`editorCreate` first), as the API runs beside it.
 * - `figmaGet` (optional `node`: an id, `prop`): reads `figma[prop]`, or the proxy's property.
 * - `figmaSet` (optional `node`, `prop`, `value`): assigns it.
 * - `figmaCall` (optional `node`, `method`, optional `args`: a list): calls it. Methods that
 *   return a promise (`loadFontAsync`, `setRangeTextStyleIdAsync`, `setRangeFillStyleIdAsync`)
 *   are awaited, as a script awaits them.
 * - `figmaEvents`: the host callbacks' log since the last call, as `[kind, ...args]` lists.
 *
 * Each operation reads the API (`InvalidOp: no figma api`) before its arguments, as the TS
 * evaluates them. A proxy is `figma`'s own `wrapNode(id)`, so its cache is the API's. Font state
 * is reset per script so each case starts with no loaded face, as a fresh Rust editor does; the
 * font manager stays offline, reading only the bundled faces.
 */
import * as v from 'valibot'

import { FigmaAPI, FigmaNodeProxy } from '../../../packages/core/src/figma-api/index.ts'
import { MIXED } from '../../../packages/core/src/figma-api/proxy.ts'
import { fontManager } from '../../../packages/core/src/text/font/manager.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import { checkNodeFields } from '../scene-graph/types/check.ts'
import { InvalidOpError, optionalText, text, textList, type Op } from '../scene-graph/core.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

/** `figma`'s synchronous properties a script may read or assign. */
const API_PROPS = new Set(['root', 'currentPage', 'currentPageId', 'mixed', 'viewport', 'theme'])

/** `figma`'s synchronous methods a script may call. */
const API_METHODS = new Set([
  'getNodeById',
  'createFrame',
  'createSlice',
  'createRectangle',
  'createEllipse',
  'createText',
  'createLine',
  'createPolygon',
  'createStar',
  'createShapeWithText',
  'createVector',
  'createNodeFromSvg',
  'createConnector',
  'createComponent',
  'createSection',
  'createPage',
  'group',
  'ungroup',
  'createComponentFromNode',
  'combineAsVariants',
  'union',
  'subtract',
  'intersect',
  'exclude',
  'flatten',
  'base64Encode',
  'base64Decode',
  'showUI',
  'closePlugin',
  'commitUndo',
  'triggerUndo',
  'loadFontAsync'
])

/** A layer proxy's properties a script may read or assign. */
const NODE_PROPS = new Set([
  'id',
  'type',
  'name',
  'removed',
  'x',
  'y',
  'width',
  'height',
  'rotation',
  'relativeTransform',
  'absoluteTransform',
  'absoluteBoundingBox',
  'absoluteRenderBounds',
  'annotations',
  'fills',
  'strokes',
  'effects',
  'opacity',
  'visible',
  'locked',
  'devStatus',
  'blendMode',
  'clipsContent',
  'overflowDirection',
  'scrollBehavior',
  'cornerRadius',
  'topLeftRadius',
  'topRightRadius',
  'bottomLeftRadius',
  'bottomRightRadius',
  'cornerSmoothing',
  'layoutMode',
  'layoutGrids',
  'primaryAxisAlignItems',
  'counterAxisAlignItems',
  'itemSpacing',
  'counterAxisSpacing',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'layoutWrap',
  'primaryAxisSizingMode',
  'counterAxisSizingMode',
  'counterAxisAlignContent',
  'itemReverseZIndex',
  'strokesIncludedInLayout',
  'layoutPositioning',
  'layoutGrow',
  'layoutAlign',
  'layoutSizingHorizontal',
  'layoutSizingVertical',
  'constraints',
  'minWidth',
  'maxWidth',
  'minHeight',
  'maxHeight',
  'targetAspectRatio',
  'constrainProportions',
  'pointCount',
  'innerRadius',
  'arcData',
  'vectorPaths',
  'vectorNetwork',
  'handleMirroring',
  'explicitVariableModes',
  'resolvedVariableModes',
  'boundVariables',
  'overrides',
  'reactions',
  'text',
  'authorName',
  'authorVisible',
  'isWideWidth',
  'shapeType',
  'strokeWeight',
  'strokeAlign',
  'dashPattern',
  'strokeCap',
  'strokeJoin',
  'strokeMiterLimit',
  'strokeTopWeight',
  'strokeBottomWeight',
  'strokeLeftWeight',
  'strokeRightWeight',
  'characters',
  'fontSize',
  'fontName',
  'fontWeight',
  'textAlignHorizontal',
  'textAlignVertical',
  'textAutoResize',
  'letterSpacing',
  'lineHeight',
  'textCase',
  'hyperlink',
  'textStyleId',
  'fillStyleId',
  'textDecoration',
  'openTypeFeatures',
  'maxLines',
  'listSpacing',
  'paragraphSpacing',
  'paragraphIndent',
  'hangingList',
  'textTruncation',
  'autoRename',
  'hasMissingFont',
  'isMask',
  'maskType',
  'booleanOperation',
  'expanded',
  'backgrounds',
  'mainComponent',
  'parent',
  'children',
  'selection'
])

/** A layer proxy's synchronous methods a script may call. */
const NODE_METHODS = new Set([
  'resize',
  'resizeWithoutConstraints',
  'rescale',
  'lockAspectRatio',
  'unlockAspectRatio',
  'getPluginData',
  'setPluginData',
  'getPluginDataKeys',
  'getSharedPluginData',
  'setSharedPluginData',
  'getSharedPluginDataKeys',
  'setExplicitVariableModeForCollection',
  'clearExplicitVariableModeForCollection',
  'setBoundVariable',
  'resetOverrides',
  'insertCharacters',
  'deleteCharacters',
  'getStyledTextSegments',
  'getRangeAllFontNames',
  'getRangeFontSize',
  'setRangeFontSize',
  'getRangeFontName',
  'setRangeFontName',
  'getRangeFontWeight',
  'getRangeFills',
  'setRangeFills',
  'getRangeLetterSpacing',
  'setRangeLetterSpacing',
  'getRangeLineHeight',
  'setRangeLineHeight',
  'getRangeTextDecoration',
  'setRangeTextDecoration',
  'getRangeTextDecorationStyle',
  'setRangeTextDecorationStyle',
  'getRangeTextDecorationOffset',
  'setRangeTextDecorationOffset',
  'getRangeTextDecorationThickness',
  'setRangeTextDecorationThickness',
  'getRangeTextDecorationColor',
  'setRangeTextDecorationColor',
  'getRangeTextDecorationSkipInk',
  'setRangeTextDecorationSkipInk',
  'getRangeOpenTypeFeatures',
  'getRangeTextCase',
  'setRangeTextCase',
  'getRangeHyperlink',
  'setRangeHyperlink',
  'getRangeTextStyleId',
  'setRangeTextStyleId',
  'setRangeTextStyleIdAsync',
  'getRangeFillStyleId',
  'setRangeFillStyleId',
  'setRangeFillStyleIdAsync',
  'getRangeBoundVariable',
  'setRangeBoundVariable',
  'getRangeListOptions',
  'setRangeListOptions',
  'getRangeIndentation',
  'setRangeIndentation',
  'getRangeListSpacing',
  'setRangeListSpacing',
  'getRangeParagraphSpacing',
  'setRangeParagraphSpacing',
  'getRangeParagraphIndent',
  'setRangeParagraphIndent',
  'createInstance',
  'detachInstance',
  'swapComponent',
  'appendChild',
  'insertChild',
  'clone',
  'remove',
  'findAll',
  'findChildren',
  'findAllWithCriteria',
  'toJSON',
  'toString'
])

type Kind = 'string' | 'number' | 'node'

/**
 * The value a setter takes where its TS type is narrower than what the setter checks itself, so a
 * script cannot store a value the node types reject (ADR-029); other setters take any value.
 */
const SET_KINDS: Record<string, Kind> = {
  currentPage: 'node'
}

/**
 * Setters that store the value in a node field as it is, by the field each writes (`storedFields`
 * covers setters that map the value first): the value is
 * checked against that field's TS type first (`checkNodeFields`), failing as
 * `InvalidField: <field>: <problem>`.
 */
const FIELD_SETTERS: Record<string, string> = {
  name: 'name',
  visible: 'visible',
  locked: 'locked',
  expanded: 'expanded',
  blendMode: 'blendMode',
  clipsContent: 'clipsContent',
  isMask: 'isMask',
  maskType: 'maskType',
  booleanOperation: 'booleanOperation',
  layoutMode: 'layoutMode',
  layoutWrap: 'layoutWrap',
  itemReverseZIndex: 'itemReverseZIndex',
  strokesIncludedInLayout: 'strokesIncludedInLayout',
  layoutPositioning: 'layoutPositioning',
  strokeCap: 'strokeCap',
  strokeJoin: 'strokeJoin',
  hangingList: 'hangingList',
  autoRename: 'autoRename',
  strokeAlign: 'strokeAlign',
  primaryAxisAlignItems: 'primaryAxisAlign',
  counterAxisAlignItems: 'counterAxisAlign',
  counterAxisAlignContent: 'counterAxisAlignContent',
  paddingTop: 'paddingTop',
  paddingRight: 'paddingRight',
  paddingBottom: 'paddingBottom',
  paddingLeft: 'paddingLeft'
}

/**
 * The fields a setter stores from its value as it is, where the setter maps the value first; the
 * same check as `FIELD_SETTERS` runs on them (ADR-029). A value the mapping fails on (reading a
 * member of null) is left to the setter, so it throws its own error.
 */
function storedFields(prop: string, value: unknown): Record<string, unknown> | null {
  const member = (item: unknown, key: string): unknown => (item as Record<string, unknown>)[key]
  const defined = (fields: Record<string, unknown>) =>
    Object.fromEntries(Object.entries(fields).filter(([, item]) => item !== undefined))
  try {
    switch (prop) {
      case 'constraints':
        return defined({
          horizontalConstraint: member(value, 'horizontal'),
          verticalConstraint: member(value, 'vertical')
        })
      case 'layoutAlign':
        return defined({ layoutAlignSelf: value === 'INHERIT' ? 'AUTO' : value })
      case 'fontWeight':
        return defined({ fontWeight: value })
      case 'annotations':
        if (!Array.isArray(value)) return null
        return {
          annotations: value.map((annotation) => ({
            label: member(annotation, 'label') ?? '',
            labelMarkdown: member(annotation, 'labelMarkdown') ?? member(annotation, 'label') ?? '',
            properties: ((member(annotation, 'properties') ?? []) as unknown[]).map((property) =>
              member(property, 'type')
            ),
            categoryId: member(annotation, 'categoryId') ?? null
          }))
        }
      default:
        return null
    }
  } catch {
    return null
  }
}

class FieldError extends Error {
  override name = 'InvalidField'
}

/** The arguments a method takes, checked the same way; methods not listed take any. */
const CALL_KINDS: Record<string, Kind[]> = {
  getNodeById: ['string'],
  appendChild: ['node'],
  insertChild: ['number', 'node'],
  getPluginData: ['string'],
  setPluginData: ['string', 'string'],
  getSharedPluginData: ['string', 'string'],
  setSharedPluginData: ['string', 'string', 'string'],
  getSharedPluginDataKeys: ['string']
}

function isKind(value: unknown, kind: Kind): boolean {
  return kind === 'node' ? value instanceof FigmaNodeProxy : typeof value === kind
}

interface FigmaRun {
  api: FigmaAPI
  /** The host callbacks' calls since the last `figmaEvents`. */
  log: unknown[][]
}

const apis = new WeakMap<SceneGraph, FigmaRun>()

function figmaOf(graph: SceneGraph): FigmaRun {
  const found = apis.get(graph)
  if (!found) throw new InvalidOpError('no figma api')
  return found
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** A decoded argument with every `{"$node": id}` made the API's proxy of `id`. */
function revive(api: FigmaAPI, value: unknown): unknown {
  if (Array.isArray(value)) return value.map((item) => revive(api, item))
  if (!isRecord(value)) return value
  const keys = Object.keys(value)
  if (keys.length === 1 && keys[0] === '$node' && typeof value.$node === 'string')
    return api.wrapNode(value.$node)
  const out: Record<string, unknown> = {}
  for (const key of keys)
    Object.defineProperty(out, key, {
      value: revive(api, value[key]),
      enumerable: true,
      writable: true,
      configurable: true
    })
  return out
}

function compareUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/** A result as data: proxies as `{"$node": id}`, object keys sorted. */
function encodeResult(value: unknown): string {
  if (value instanceof FigmaNodeProxy) return `{"$node":${JSON.stringify(value.id)}}`
  if (value === MIXED) return '{"$mixed":true}'
  if (typeof value === 'symbol') return '{"$symbol":true}'
  if (typeof value === 'function') return '{"$function":true}'
  if (Array.isArray(value)) return `[${value.map((item) => encodeResult(item)).join(',')}]`
  if (value instanceof Uint8Array || value instanceof Map || value instanceof Set)
    return encode(value)
  if (typeof value === 'object' && value !== null) {
    const keys = Object.keys(value).sort(compareUnits)
    const fields = keys.map(
      (key) => `${JSON.stringify(key)}:${encodeResult(Reflect.get(value, key))}`
    )
    return `{${fields.join(',')}}`
  }
  return encode(value)
}

/** The target an op names: `figma` itself, or the proxy of its `node`. */
function targetOf(api: FigmaAPI, op: Op): { target: object; props: Set<string>; methods: Set<string> } {
  const id = optionalText(op, 'node')
  if (id === undefined) return { target: api, props: API_PROPS, methods: API_METHODS }
  return { target: api.wrapNode(id), props: NODE_PROPS, methods: NODE_METHODS }
}

function argList(api: FigmaAPI, op: Op): unknown[] {
  const args = op.args === undefined ? [] : decode(op.args)
  if (!Array.isArray(args)) throw new InvalidOpError('"args" must be a list')
  return args.map((arg) => revive(api, arg))
}

const e8Ops: SliceOps = (name, op, run) => {
  switch (name) {
    case 'figmaCreate': {
      editorOf(run.graph)
      if (apis.has(run.graph)) throw new InvalidOpError('figma api already exists')
      const pageId = optionalText(op, 'pageId')
      const selection = op.selection === undefined ? undefined : textList(op, 'selection')
      const viewport = op.viewport === undefined ? undefined : decode(op.viewport)
      if (viewport !== undefined && !isViewport(viewport))
        throw new InvalidOpError('"viewport" must be {center: {x, y}, zoom}')
      const log: unknown[][] = []
      const api = new FigmaAPI(run.graph, {
        pageId,
        selection,
        viewport,
        onPageChange: (id) => {
          log.push(['page', id])
        },
        onSelectionChange: (ids, page) => {
          log.push(['selection', [...ids], page])
        },
        onViewportChange: (next) => {
          log.push(['viewport', next])
        }
      })
      apis.set(run.graph, { api, log })
      return encode(undefined)
    }
    case 'figmaGet': {
      const { api } = figmaOf(run.graph)
      const { target, props } = targetOf(api, op)
      const prop = text(op, 'prop')
      if (!props.has(prop)) throw new InvalidOpError(`unknown property "${prop}"`)
      return encodeResult(Reflect.get(target, prop))
    }
    case 'figmaSet': {
      const { api } = figmaOf(run.graph)
      const { target, props } = targetOf(api, op)
      const prop = text(op, 'prop')
      if (!props.has(prop)) throw new InvalidOpError(`unknown property "${prop}"`)
      const value = revive(api, decode(op.value))
      const kind = Object.hasOwn(SET_KINDS, prop) ? SET_KINDS[prop] : undefined
      if (kind && !isKind(value, kind)) throw new InvalidOpError(`"value" must be a ${kind}`)
      if (Object.hasOwn(FIELD_SETTERS, prop)) {
        const problem = checkNodeFields({ [FIELD_SETTERS[prop]]: value })
        if (problem !== null) throw new FieldError(problem.slice('InvalidField: '.length))
      }
      const stored = storedFields(prop, value)
      if (stored !== null) {
        const problem = checkNodeFields(stored)
        if (problem !== null) throw new FieldError(problem.slice('InvalidField: '.length))
      }
      // Plain assignment: a getter-only property throws a TypeError in strict mode.
      ;(target as Record<string, unknown>)[prop] = value
      return encode(undefined)
    }
    case 'figmaCall': {
      const { api } = figmaOf(run.graph)
      const { target, methods } = targetOf(api, op)
      const method = text(op, 'method')
      if (!methods.has(method)) throw new InvalidOpError(`unknown method "${method}"`)
      const args = argList(api, op)
      for (const [index, kind] of (Object.hasOwn(CALL_KINDS, method) ? CALL_KINDS[method] : []).entries()) {
        if (!isKind(args[index], kind))
          throw new InvalidOpError(`argument ${index} of ${method} must be a ${kind}`)
      }
      const fn: unknown = Reflect.get(target, method)
      if (typeof fn !== 'function') throw new InvalidOpError(`"${method}" is not a function`)
      return encodeResult(Reflect.apply(fn, target, args))
    }
    case 'figmaEvents': {
      const run8 = figmaOf(run.graph)
      const events = run8.log.splice(0)
      return encodeResult(events)
    }
    default:
      return undefined
  }
}

function isViewport(value: unknown): value is { center: { x: number; y: number }; zoom: number } {
  if (!isRecord(value) || typeof value.zoom !== 'number') return false
  const center = value.center
  return isRecord(center) && typeof center.x === 'number' && typeof center.y === 'number'
}

/**
 * `crypto.getRandomValues` as a counter, as the E4 driver stubs it: the n-th call fills its bytes
 * with n, big endian, so the component property ids `combineAsVariants` mints
 * (`createComponentPropertyId`) are `prop:0000000000000001`, ... on both sides.
 */
async function withCountedRandomValues<T>(run: () => Promise<T>): Promise<T> {
  const original = Object.getOwnPropertyDescriptor(globalThis.crypto, 'getRandomValues')
  let count = 0
  const counted = <A extends ArrayBufferView>(array: A): A => {
    count += 1
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    bytes.fill(0)
    for (let i = 0, rest = count; i < bytes.length && rest > 0; i++, rest = Math.floor(rest / 256))
      bytes[bytes.length - 1 - i] = rest % 256
    return array
  }
  Object.defineProperty(globalThis.crypto, 'getRandomValues', {
    value: counted,
    configurable: true,
    writable: true
  })
  try {
    return await run()
  } finally {
    if (original) Object.defineProperty(globalThis.crypto, 'getRandomValues', original)
    else Reflect.deleteProperty(globalThis.crypto, 'getRandomValues')
  }
}

/** The TS proxy methods that return a promise, awaited by the driver's script runner. */
const ASYNC_METHODS = new Set([
  'loadFontAsync',
  'setRangeTextStyleIdAsync',
  'setRangeFillStyleIdAsync'
])

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

/**
 * The font manager's loaded state is module-wide in TS; each E8 script starts with no face
 * loaded so it matches a fresh Rust editor, and the providers stay off (bundled faces only).
 */
function resetFonts(): void {
  fontManager.setOnlineFontProviders({})
  fontManager.setWebFontFetch(null)
  const manager = fontManager as unknown as Record<string, unknown>
  for (const name of [
    'loadedFamilies',
    'loadedFamilyNames',
    'loadedFamilySources',
    'unavailableFaces',
    'supplementalFamilyData',
    'fileFamilies',
    'replacedFamilies',
    'replacedFileData',
    'remoteCoverage',
    'blockedNodeIds'
  ]) {
    const value = manager[name]
    if (value instanceof Map || value instanceof Set) value.clear()
  }
}

/** An awaited `figmaCall` for a promise-returning method, checked as `figmaCall` checks it. */
async function asyncCall(run: GrabbedRun, op: Op): Promise<string> {
  const { api } = figmaOf(run.graph)
  const { target, methods } = targetOf(api, op)
  const method = text(op, 'method')
  if (!methods.has(method)) throw new InvalidOpError(`unknown method "${method}"`)
  const args = argList(api, op)
  for (const [index, kind] of (Object.hasOwn(CALL_KINDS, method) ? CALL_KINDS[method] : []).entries()) {
    if (!isKind(args[index], kind))
      throw new InvalidOpError(`argument ${index} of ${method} must be a ${kind}`)
  }
  const fn: unknown = Reflect.get(target, method)
  if (typeof fn !== 'function') throw new InvalidOpError(`"${method}" is not a function`)
  return encodeResult(await Reflect.apply(fn, target, args))
}

async function runScript(script: string): Promise<string> {
  resetFonts()
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  let grabbed: GrabbedRun | null = null
  runEditorScriptWith('[{"op":"__grab"}]', (name, op, run) => {
    if (name === '__grab') {
      grabbed = run as unknown as GrabbedRun
      return 'null'
    }
    return e8Ops(name, op, run)
  })
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  // The grab op's own result is not the script's.
  run.results.splice(0)
  try {
    for (const item of parsed.output) {
      if (
        isRecord(item) &&
        item.op === 'figmaCall' &&
        typeof item.method === 'string' &&
        ASYNC_METHODS.has(item.method)
      ) {
        try {
          run.results.push(`{"ok":${await asyncCall(run, item as unknown as Op)}}`)
        } catch (error) {
          run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
        }
      } else run.runOne(item, false)
    }
    return run.output()
  } finally {
    // Disposes the editors the script made.
    runEditorScriptWith('[]')
  }
}

/** Runs `script` with the E1 editor operations and Figma's plugin API on a fresh graph. */
export function runEditorE8Script(script: string): Promise<string> {
  return withCountedRandomValues(() => runScript(script))
}
