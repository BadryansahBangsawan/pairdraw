/**
 * Parity driver for the remaining exported functions of `packages/pen/src` as named `fn` ops on
 * the Rust SceneGraph. Chained with `instanceOps` and `variableOps` (S1, S3, S4, S6) so scripts
 * can construct any graph state and invoke each pen export directly.
 *
 * Exports that take callbacks use a fixed set of named callbacks (`icons: "rect" | "none"`,
 * `inAncestorThemes` callback `"resolveColor" | "resolveString" | "resolveNumber"`,
 * `createLibraryRoots` callback `"createSceneNode" | "stub"`).
 */
import { toUint8Array } from 'js-base64'

import { writeDesignMemory } from '../../../packages/scene-graph/src/design-memory/index.ts'
import type { FontFamilyStyle } from '../../../packages/scene-graph/src/font-style.ts'
import type { SceneGraph, SceneNode } from '../../../packages/scene-graph/src/graph.ts'
import { writeStatusWorkflow } from '../../../packages/scene-graph/src/statuses/index.ts'
import {
  rekeyTokenSources,
  tokenSourcesPluginData
} from '../../../packages/scene-graph/src/token-sources/index.ts'
import { applyAnnotation, createAnnotation } from '../../../packages/pen/src/annotations.ts'
import { penAssets } from '../../../packages/pen/src/assets.ts'
import {
  readPenImports,
  readSourceLibraryPublication,
  writeLibraryLinks
} from '../../../packages/pen/src/document-libraries.ts'
import { convertEffects } from '../../../packages/pen/src/effects.ts'
import { ellipseArc, lineNetwork, pathNetwork } from '../../../packages/pen/src/geometry.ts'
import {
  drawIcon,
  insideComponent,
  removeUnusedIconComponents,
  useIconComponent
} from '../../../packages/pen/src/icons.ts'
import { createImageStore, imagePaint, type PenImage } from '../../../packages/pen/src/images.ts'
import {
  importedDocument,
  type PenImport,
  type PenImports,
  withImports
} from '../../../packages/pen/src/imports.ts'
import { inAncestorThemes, populateInstances } from '../../../packages/pen/src/instances.ts'
import { applyCornerRadius, applyPadding, parseSize } from '../../../packages/pen/src/layout.ts'
import {
  createLibraryRoots,
  importedComponentIds,
  type LibraryRoot,
  markLibraryRoots,
  withUsedImports
} from '../../../packages/pen/src/library.ts'
import {
  applyPenProperties,
  type Build,
  createSceneNode,
  fieldsSetBy,
  type PenIconSource,
  redrawIconAtLaidOutSize
} from '../../../packages/pen/src/nodes.ts'
import { applyStroke, convertPaints, type PenStrokeFields } from '../../../packages/pen/src/paints.ts'
import { applyPlaceholderLook } from '../../../packages/pen/src/placeholders.ts'
import { placeLayers, type PenPlacement } from '../../../packages/pen/src/placement.ts'
import {
  applyPenPluginData,
  type PenIconOrigin,
  readIconOrigin,
  writeIconOrigin
} from '../../../packages/pen/src/plugin-data.ts'
import { parsePenDocument } from '../../../packages/pen/src/read.ts'
import type { PenDocument, PenImagePaint, PenNode, PenOverride } from '../../../packages/pen/src/schema.ts'
import { claimSlot, createPenSlot } from '../../../packages/pen/src/slots.ts'
import { applyTextProps } from '../../../packages/pen/src/text.ts'
import {
  bindIfVar,
  buildVarContext,
  possibleValues,
  resolveBoolean,
  resolveColor,
  resolveNumber,
  resolveOptionalNumber,
  resolveString
} from '../../../packages/pen/src/variables.ts'
import {
  penDocumentFromGraph,
  type PenWriteWarning,
  stringifyPenDocument
} from '../../../packages/pen/src/write.ts'
import { writtenNodeIds } from '../../../packages/pen/src/written-nodes.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  runGraphScriptWith,
  text
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

const PEN_ID_SESSION = 2

function requireNode(graph: SceneGraph, id: string): SceneNode {
  const node = graph.getNode(id)
  if (!node) throw new InvalidOpError(`unknown node "${id}"`)
  return node
}

function optionalRecord(op: Op, key: string): Record<string, unknown> {
  const value = op[key]
  if (value === undefined) return {}
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be an object`)
  return value
}

/**
 * A `PenNode` and the layer tree it holds. `type`, `name` and `id` are strings and `width`/
 * `height` a string or number in the reader's types; a null there makes a node the scene graph
 * cannot hold (its name is `null`, which the graph's string fields and recording do not carry).
 */
function checkPenTree(pen: Record<string, unknown>, label: string): void {
  for (const key of ['type', 'name', 'id']) {
    if (pen[key] !== undefined && typeof pen[key] !== 'string')
      throw new InvalidOpError(`"${label}.${key}" must be a string`)
  }
  for (const key of ['width', 'height']) {
    const value = pen[key]
    if (value !== undefined && typeof value !== 'string' && typeof value !== 'number')
      throw new InvalidOpError(`"${label}.${key}" must be a string or number`)
  }
  // `typeof stroke === 'object' && 'thickness' in stroke` reads a null stroke as the object it
  // tests for, then throws from the `in`; no scene paint comes of it.
  if (pen.stroke === null) throw new InvalidOpError(`"${label}.stroke" must be an object`)
  const children = pen.children
  if (children === undefined) return
  if (!Array.isArray(children)) throw new InvalidOpError(`"${label}.children" must be an array`)
  children.forEach((child, index) => {
    if (!isRecord(child))
      throw new InvalidOpError(`"${label}.children[${index}]" must be an object`)
    checkPenTree(child, `${label}.children[${index}]`)
  })
}

/**
 * A `.pen` document the importer reads: every merging path iterates its layers, so a misspelled
 * `children` (an unknown key) would crash the original with a bare TypeError instead.
 */
function documentRecord(op: Op): Record<string, unknown> {
  const doc = optionalRecord(op, 'doc')
  checkDocumentTree(doc, 'doc')
  return doc
}

/** A document's layer list, each layer one a scene node can hold. */
function checkDocumentTree(doc: Record<string, unknown>, label: string): void {
  const children = doc.children
  if (!Array.isArray(children)) throw new InvalidOpError(`"${label}.children" must be an array`)
  children.forEach((child, index) => {
    if (!isRecord(child))
      throw new InvalidOpError(`"${label}.children[${index}]" must be an object`)
    checkPenTree(child, `${label}.children[${index}]`)
  })
}

/** A `PenNode` from the script, its layer tree checked. */
function penRecord(op: Op): Record<string, unknown> {
  const pen = optionalRecord(op, 'pen')
  checkPenTree(pen, 'pen')
  return pen
}

function parseFiles(raw: unknown): Map<string, Uint8Array> {
  const files = new Map<string, Uint8Array>()
  if (raw === undefined) return files
  if (!isRecord(raw)) throw new InvalidOpError('"files" must be an object')
  for (const [url, data] of Object.entries(raw)) {
    if (typeof data !== 'string') throw new InvalidOpError('"files" values must be base64 text')
    files.set(url, toUint8Array(data))
  }
  return files
}

function parseFonts(raw: unknown): Map<string, FontFamilyStyle> {
  const map = new Map<string, FontFamilyStyle>()
  if (raw === undefined) return map
  if (!isRecord(raw)) throw new InvalidOpError('"fonts" must be an object')
  for (const [name, font] of Object.entries(raw)) {
    if (!isRecord(font) || typeof font.family !== 'string' || typeof font.style !== 'string')
      throw new InvalidOpError('"fonts" values must be {family, style} text')
    map.set(name, { family: font.family, style: font.style })
  }
  return map
}

function parseShaders(raw: unknown): Map<string, string> | undefined {
  if (raw === undefined) return undefined
  if (!isRecord(raw)) throw new InvalidOpError('"shaders" must be an object')
  const map = new Map<string, string>()
  for (const [url, src] of Object.entries(raw)) {
    if (typeof src !== 'string') throw new InvalidOpError('"shaders" values must be strings')
    map.set(url, src)
  }
  return map
}

function parseImports(raw: unknown): PenImports {
  const map = new Map<string, PenImport>()
  if (raw === undefined) return map
  if (!isRecord(raw)) throw new InvalidOpError('"imports" must be an object')
  for (const [alias, entry] of Object.entries(raw)) {
    if (!isRecord(entry) || typeof entry.path !== 'string' || !isRecord(entry.doc))
      throw new InvalidOpError('"imports" values must be {path, doc}')
    map.set(alias, { path: entry.path, doc: entry.doc as PenDocument })
  }
  for (const [alias, entry] of map) {
    checkDocumentTree(entry.doc as unknown as Record<string, unknown>, `imports.${alias}.doc`)
  }
  return map
}

function parseReadPenImports(raw: unknown): PenImports {
  const map = new Map<string, PenImport>()
  if (raw === undefined) return map
  if (!isRecord(raw)) throw new InvalidOpError('"imports" must be an object')
  for (const [alias, entry] of Object.entries(raw)) {
    if (!isRecord(entry) || typeof entry.path !== 'string' || typeof entry.text !== 'string')
      throw new InvalidOpError('"imports" values must be {path, text} text')
    map.set(alias, importedDocument(alias, entry.path, parsePenDocument(entry.text), new Map()))
  }
  return map
}

function collectComponents(nodes: PenNode[], components: Map<string, PenNode>): void {
  for (const node of nodes) {
    if (node.reusable) components.set(node.id, node)
    if (node.children) collectComponents(node.children, components)
  }
}

function drawAtFinalSize(build: Build): void {
  for (const [id, pen] of build.effective) {
    const node = build.graph.getNode(id)
    if (!node) continue
    if (pen.type === 'path') {
      const network = pathNetwork(pen, node.width, node.height)
      if (network) node.vectorNetwork = network
    } else if (pen.type === 'line' && node.type === 'VECTOR') {
      node.vectorNetwork = lineNetwork(node.width, node.height)
    }
  }
}

function buildPenOnGraph(
  graph: SceneGraph,
  doc: PenDocument,
  options: {
    images: Map<string, Uint8Array>
    fonts: Map<string, FontFamilyStyle>
    imports: PenImports
    warn: (warning: [string, string]) => void
  }
): void {
  for (const page of graph.getPages(true)) {
    graph.deleteNode(page.id)
  }
  const build: Build = {
    graph,
    ctx: buildVarContext(graph, withImports(doc, options.imports), (name) =>
      options.warn(['unknownVariable', name])
    ),
    images: createImageStore(graph, options.images),
    shaders: undefined,
    icons: undefined,
    fonts: options.fonts,
    components: new Map(),
    effective: new Map(),
    instances: new Map(),
    placements: new Map(),
    groupIds: new Set(),
    iconComponents: new Map(),
    iconPageId: null,
    replaced: new Set(),
    onUnknownNodeType: (type) => options.warn(['unknownNodeType', type])
  }
  collectComponents(doc.children, build.components)
  for (const imported of options.imports.values())
    collectComponents(imported.doc.children, build.components)

  const page = graph.addPage(doc.name ?? doc.children[0]?.name ?? 'Page 1')
  for (const child of doc.children) createSceneNode(child, page.id, build)
  const libraryRoots = createLibraryRoots(doc, options.imports, build, createSceneNode)
  populateInstances(build)

  drawAtFinalSize(build)
  placeLayers(graph, build.placements, [...build.groupIds])
  removeUnusedIconComponents(build)
  markLibraryRoots(graph, libraryRoots)

  if (graph.getPages(true).length === 0) {
    graph.addPage('Page 1')
  }
  if (doc.tokenSources && doc.tokenSources.length > 0) {
    graph.updateNode(graph.rootId, {
      pluginData: tokenSourcesPluginData(graph, rekeyTokenSources(graph, doc.tokenSources))
    })
  }
  if (doc.designMemory) writeDesignMemory(graph, doc.designMemory)
  if (doc.statuses) writeStatusWorkflow(graph, doc.statuses)
  writeLibraryLinks(graph, doc)
}

function namedIconSource(name: unknown): PenIconSource | undefined {
  if (name === undefined || name === 'none') return undefined
  if (name === 'rect') {
    return {
      draw(graph, parentId, iconName, size, color, options) {
        if (iconName.includes('missing')) return false
        const suffix = options ? `:${options.wght}` : ''
        graph.createNode('VECTOR', parentId, {
          name: `${iconName}${suffix}`,
          x: 0,
          y: 0,
          width: size,
          height: size,
          fills: [{ type: 'SOLID', color: { ...color }, opacity: 1, visible: true }],
          pluginData: [{ pluginId: 'pairdraw', key: 'iconTint', value: JSON.stringify(['fill']) }]
        })
        return true
      }
    }
  }
  throw new InvalidOpError(`unknown icon source "${String(name)}"`)
}

function penOpsForRun(): ExtraOps {
  let build: Build | null = null
  const warnings: [string, string][] = []

  const ensureBuild = (graph: SceneGraph): Build => {
    if (build && build.graph === graph) return build
    build = {
      graph,
      ctx: buildVarContext(graph, { children: [] }, (name) =>
        warnings.push(['unknownVariable', name])
      ),
      images: createImageStore(graph),
      shaders: undefined,
      icons: undefined,
      fonts: new Map(),
      components: new Map(),
      effective: new Map(),
      instances: new Map(),
      placements: new Map(),
      groupIds: new Set(),
      iconComponents: new Map(),
      iconPageId: null,
      replaced: new Set(),
      onUnknownNodeType: (type) => warnings.push(['unknownNodeType', type])
    }
    return build
  }

  return (name, op, run) => {
    const graph = run.graph
    switch (name) {
      case 'readPen': {
        const readWarnings: [string, string][] = []
        const options = {
          images: parseFiles(op.images),
          fonts: parseFonts(op.fonts),
          imports: parseReadPenImports(op.imports)
        }
        const doc = parsePenDocument(text(op, 'text'))
        buildPenOnGraph(graph, doc, { ...options, warn: (w) => readWarnings.push(w) })
        return encode(readWarnings)
      }
      case 'readPenImports':
        return encode(readPenImports(graph))
      case 'readSourceLibraryPublication':
        return encode(readSourceLibraryPublication(graph))
      case 'writeLibraryLinks': {
        const doc = optionalRecord(op, 'doc') as Pick<
          PenDocument,
          'imports' | 'enabledLibraries' | 'sourceLibraryPublication'
        >
        writeLibraryLinks(graph, doc)
        return encode(null)
      }
      case 'writtenNodeIds':
        return encode([...writtenNodeIds(graph)])
      case 'penDocumentFromGraph': {
        const w: string[] = []
        const details: PenWriteWarning[] = []
        const doc = penDocumentFromGraph(graph, { warnings: w, warningDetails: details })
        return encode({ doc, warnings: w, details })
      }
      case 'stringifyPenDocument': {
        const doc = optionalRecord(op, 'doc') as PenDocument
        return encode(stringifyPenDocument(doc))
      }
      case 'penAssets': {
        const doc = documentRecord(op) as PenDocument
        return encode(penAssets(doc))
      }
      case 'withImports': {
        const imports = parseImports(op.imports)
        // With nothing imported the original returns the document unchanged, layers unread.
        const doc = (imports.size > 0 ? documentRecord(op) : optionalRecord(op, 'doc')) as PenDocument
        return encode(withImports(doc, imports))
      }
      case 'importedDocument': {
        const alias = text(op, 'alias')
        const path = text(op, 'path')
        const doc = documentRecord(op) as PenDocument
        return encode(importedDocument(alias, path, doc, parseImports(op.imports)))
      }
      case 'withUsedImports': {
        const imports = parseImports(op.imports)
        const doc = (imports.size > 0 ? documentRecord(op) : optionalRecord(op, 'doc')) as PenDocument
        return encode(withUsedImports(doc, imports))
      }
      case 'createLibraryRoots': {
        const b = ensureBuild(graph)
        const doc = documentRecord(op) as PenDocument
        const imp = parseImports(op.imports)
        const cbName = typeof op.createCallback === 'string' ? op.createCallback : 'createSceneNode'
        const cb =
          cbName === 'createSceneNode'
            ? createSceneNode
            : cbName === 'stub'
              ? (pen: PenNode, parentId: string, innerBuild: Build) =>
                  innerBuild.graph.createNode('COMPONENT', parentId, {
                    id: pen.id,
                    name: pen.name ?? pen.id
                  }).id
              : (() => {
                  throw new InvalidOpError(`unknown createCallback "${cbName}"`)
                })()
        return encode(createLibraryRoots(doc, imp, b, cb))
      }
      case 'markLibraryRoots': {
        if (!Array.isArray(op.roots)) throw new InvalidOpError('"roots" must be an array')
        for (const root of op.roots) {
          if (!isRecord(root)) continue
          if (
            typeof root.id !== 'string' ||
            typeof root.alias !== 'string' ||
            typeof root.path !== 'string'
          )
            throw new InvalidOpError('roots need string id, alias and path')
        }
        markLibraryRoots(graph, op.roots as LibraryRoot[])
        return encode(null)
      }
      case 'importedComponentIds': {
        const imp = optionalRecord(op, 'imports') as Record<string, string>
        return encode([...importedComponentIds(graph, imp)])
      }
      case 'buildVarContext': {
        const b = ensureBuild(graph)
        const doc = optionalRecord(op, 'doc') as PenDocument
        const localWarnings: string[] = []
        b.ctx = buildVarContext(graph, doc, (varName) => localWarnings.push(varName))
        return encode({ byName: [...b.ctx.byName.keys()], warnings: localWarnings })
      }
      case 'bindIfVar': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        bindIfVar(node, text(op, 'field'), op.value, b.ctx)
        return encode(node.boundVariables)
      }
      case 'resolveNumber': {
        const b = ensureBuild(graph)
        const fb = typeof op.fallback === 'number' ? op.fallback : undefined
        return encode(resolveNumber(op.value as number | string | undefined, b.ctx, fb))
      }
      case 'resolveOptionalNumber': {
        const b = ensureBuild(graph)
        return encode(resolveOptionalNumber(op.value as number | string | undefined, b.ctx))
      }
      case 'resolveBoolean': {
        const b = ensureBuild(graph)
        const fb = typeof op.fallback === 'boolean' ? op.fallback : undefined
        return encode(resolveBoolean(op.value as boolean | string | undefined, b.ctx, fb))
      }
      case 'resolveString': {
        const b = ensureBuild(graph)
        return encode(resolveString(op.value as string | undefined, b.ctx))
      }
      case 'possibleValues': {
        const doc = optionalRecord(op, 'doc') as PenDocument
        const val = typeof op.value === 'string' ? op.value : undefined
        return encode(possibleValues(val, doc))
      }
      case 'resolveColor': {
        const b = ensureBuild(graph)
        return encode(resolveColor(text(op, 'value'), b.ctx))
      }
      case 'applyCornerRadius': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        applyCornerRadius(node, op.radius as PenNode['cornerRadius'], b.ctx)
        return encode(null)
      }
      case 'applyPadding': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        applyPadding(node, op.padding as PenNode['padding'], b.ctx)
        return encode(null)
      }
      case 'parseSize': {
        const b = ensureBuild(graph)
        const fallback = typeof op.fallback === 'number' ? op.fallback : 0
        const withCtx = op.withCtx !== false
        return encode(
          parseSize(
            op.value as number | string | undefined,
            fallback,
            withCtx ? b.ctx : undefined
          )
        )
      }
      case 'ellipseArc': {
        const b = ensureBuild(graph)
        return encode(ellipseArc(penRecord(op) as PenNode, b.ctx))
      }
      case 'convertEffects': {
        const b = ensureBuild(graph)
        return encode(convertEffects(op.effect as PenNode['effect'], b.ctx, parseShaders(op.shaders)))
      }
      case 'createImageStore': {
        const store = createImageStore(graph, parseFiles(op.files))
        if (!Array.isArray(op.urls)) throw new InvalidOpError('"urls" must be an array')
        return encode(op.urls.map((u) => store.get(String(u))))
      }
      case 'imagePaint': {
        const paint = optionalRecord(op, 'paint') as PenImagePaint
        const image = optionalRecord(op, 'image') as unknown as PenImage
        const box = optionalRecord(op, 'box') as { width: number; height: number }
        const opacity = typeof op.opacity === 'number' ? op.opacity : 1
        return encode(imagePaint(paint, image, box, opacity))
      }
      case 'convertPaints': {
        const b = ensureBuild(graph)
        const field = text(op, 'field') === 'strokes' ? 'strokes' : 'fills'
        const node = typeof op.nodeId === 'string' ? requireNode(graph, op.nodeId) : undefined
        const images = op.files !== undefined ? createImageStore(graph, parseFiles(op.files)) : b.images
        return encode(convertPaints(op.paints as PenNode['fill'], field, b.ctx, node, images))
      }
      case 'applyStroke': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        const fields = optionalRecord(op, 'fields') as unknown as PenStrokeFields
        const images = op.files !== undefined ? createImageStore(graph, parseFiles(op.files)) : b.images
        applyStroke(node, fields, b.ctx, images)
        return encode(null)
      }
      case 'applyPlaceholderLook': {
        const node = requireNode(graph, text(op, 'nodeId'))
        applyPlaceholderLook(node, penRecord(op) as PenNode)
        return encode(null)
      }
      case 'placeLayers': {
        const rawPlacements = optionalRecord(op, 'placements')
        const placements = new Map<string, PenPlacement>()
        for (const [id, p] of Object.entries(rawPlacements)) {
          placements.set(id, p as PenPlacement)
        }
        const groupIds = Array.isArray(op.groupIds) ? op.groupIds.map(String) : []
        placeLayers(graph, placements, groupIds)
        return encode(null)
      }
      case 'writeIconOrigin': {
        const node = requireNode(graph, text(op, 'nodeId'))
        writeIconOrigin(node, optionalRecord(op, 'origin') as unknown as PenIconOrigin)
        return encode(null)
      }
      case 'readIconOrigin': {
        const node = typeof op.nodeId === 'string' ? graph.getNode(op.nodeId) : undefined
        return encode(readIconOrigin(node))
      }
      case 'applyPenPluginData': {
        const node = requireNode(graph, text(op, 'nodeId'))
        applyPenPluginData(node, penRecord(op) as PenNode)
        return encode(null)
      }
      case 'applyTextProps': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        const fonts = op.fonts !== undefined ? parseFonts(op.fonts) : b.fonts
        applyTextProps(node, penRecord(op) as PenNode, b.ctx, fonts)
        return encode(null)
      }
      case 'createAnnotation': {
        const b = ensureBuild(graph)
        const created = createAnnotation(penRecord(op) as PenNode, text(op, 'parentId'), b)
        return encode(created.id)
      }
      case 'applyAnnotation': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        applyAnnotation(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'insideComponent':
        return encode(insideComponent(graph, text(op, 'parentId')))
      case 'drawIcon': {
        const b = ensureBuild(graph)
        if (op.icons !== undefined) b.icons = namedIconSource(op.icons)
        const node = requireNode(graph, text(op, 'nodeId'))
        drawIcon(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'useIconComponent': {
        const b = ensureBuild(graph)
        if (op.icons !== undefined) b.icons = namedIconSource(op.icons)
        const node = requireNode(graph, text(op, 'nodeId'))
        useIconComponent(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'removeUnusedIconComponents': {
        const b = ensureBuild(graph)
        removeUnusedIconComponents(b)
        return encode([...b.iconComponents.entries()])
      }
      case 'createPenSlot': {
        const b = ensureBuild(graph)
        if (isRecord(op.components)) {
          for (const [k, v] of Object.entries(op.components)) {
            if (!isRecord(v)) throw new InvalidOpError(`"components.${k}" must be an object`)
            checkPenTree(v, `components.${k}`)
            b.components.set(k, v as PenNode)
          }
        }
        const node = requireNode(graph, text(op, 'nodeId'))
        createPenSlot(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'claimSlot': {
        const b = ensureBuild(graph)
        const instance = requireNode(graph, text(op, 'instanceId'))
        const target = requireNode(graph, text(op, 'targetId'))
        return encode(claimSlot(b, instance, target))
      }
      case 'fieldsSetBy':
        return encode(fieldsSetBy(penRecord(op) as PenOverride))
      case 'redrawIconAtLaidOutSize': {
        const b = ensureBuild(graph)
        if (op.icons !== undefined) b.icons = namedIconSource(op.icons)
        const node = requireNode(graph, text(op, 'nodeId'))
        redrawIconAtLaidOutSize(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'applyPenProperties': {
        const b = ensureBuild(graph)
        if (op.icons !== undefined) b.icons = namedIconSource(op.icons)
        if (op.fonts !== undefined) b.fonts = parseFonts(op.fonts)
        const node = requireNode(graph, text(op, 'nodeId'))
        applyPenProperties(node, penRecord(op) as PenNode, b)
        return encode(null)
      }
      case 'createSceneNode': {
        const b = ensureBuild(graph)
        if (isRecord(op.components)) {
          for (const [k, v] of Object.entries(op.components)) {
            if (!isRecord(v)) throw new InvalidOpError(`"components.${k}" must be an object`)
            checkPenTree(v, `components.${k}`)
            b.components.set(k, v as PenNode)
          }
        }
        if (op.icons !== undefined) b.icons = namedIconSource(op.icons)
        if (op.fonts !== undefined) b.fonts = parseFonts(op.fonts)
        const pen = penRecord(op)
        // A node the graph cannot name is not scene state the original can hold either: its id
        // is `undefined` there, and the recorded port's keys are strings.
        if (typeof pen.id !== 'string') throw new InvalidOpError('"pen.id" must be a string')
        return encode(createSceneNode(pen as PenNode, text(op, 'parentId'), b))
      }
      case 'inAncestorThemes': {
        const b = ensureBuild(graph)
        const node = requireNode(graph, text(op, 'nodeId'))
        const cb = text(op, 'callback')
        const ref = text(op, 'ref')
        const result = inAncestorThemes(b, node, () => {
          if (cb === 'resolveColor') return resolveColor(ref, b.ctx)
          if (cb === 'resolveString') return resolveString(ref, b.ctx)
          if (cb === 'resolveNumber') return resolveNumber(ref, b.ctx)
          throw new InvalidOpError(`unknown callback "${cb}"`)
        })
        return encode(result)
      }
      case 'populateInstances': {
        const b = ensureBuild(graph)
        populateInstances(b)
        return encode(null)
      }
      default:
        return instanceOps(name, op, run) ?? variableOps(name, op, run)
    }
  }
}

/** Runs `script` with all pen export ops plus S1, S3, S4, S6 ops on a fresh graph. */
export function runPenOpsScript(script: string): string {
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(PEN_ID_SESSION)
  return runGraphScriptWith(script, penOpsForRun())
}
