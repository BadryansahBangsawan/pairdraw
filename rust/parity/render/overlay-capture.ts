/**
 * Screen-pass (overlay, label, chrome) parity capture for slice R10 (ADR-042).
 *
 * For each fixture it builds a headless TS `Editor` (`createEditor` from `packages/core`),
 * configures the fixture's scene and editor state (selection, hover, guides, zoom, rulers, etc.),
 * records `renderFromEditorState(..., 'overlays')` into an SkPicture via `PictureRecorder`, draws
 * for real onto a raster surface, and writes:
 *
 * - `<name>.skp`: serialized SkPicture of the overlay/label/chrome passes;
 * - `<name>.direct.rgba`: premultiplied RGBA sRGB pixels drawn directly by CanvasKit;
 * - `<name>.overlay.json`: every screen-pass input the Rust side needs plus the scene's
 *   `loadSnapshot` script (matching `capture.ts` `sceneJSON`);
 * - `manifest.tsv`: `name`, `class`, `width`, `height`.
 *
 * Run via `overlay-capture.sh` for offline fonts and isolated HOME.
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import type { Canvas, CanvasKit, Surface } from 'canvaskit-wasm'
import { fromUint8Array, toUint8Array } from 'js-base64'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { createConnector } from '@pairdraw/scene-graph/connectors'
import type { Color } from '@pairdraw/scene-graph/primitives'

import { SkiaRenderer } from '../../../packages/core/src/canvas/renderer.ts'
import { initializeRendererPaints } from '../../../packages/core/src/canvas/renderer/paints.ts'
import { renderFromEditorState } from '../../../packages/core/src/canvas/renderer/pipeline.ts'
import { createEditor, type Editor } from '../../../packages/core/src/editor/create.ts'
import type { EditorState } from '../../../packages/core/src/editor/types.ts'
import { resolveEditorProfile } from '../../../packages/core/src/editor/views/profile.ts'
import { initCanvasKit } from '../../../packages/core/src/io/formats/raster/index.ts'
import { TextEditor } from '../../../packages/core/src/text/editor.ts'
import { encodeNode } from '../scene-graph/core.ts'
import { REPO } from './fixtures.ts'

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/overlay'))
/** Only capture fixtures whose name starts with one of these prefixes (all when none given). */
const ONLY = process.argv.slice(3)

export type OverlayFixtureClass =
  | 'selection'
  | 'labels'
  | 'chrome'
  | 'guides'
  | 'layout'
  | 'editing'
  | 'overlays'

export interface OverlayFixtureSpec {
  name: string
  class: OverlayFixtureClass
  viewportWidth?: number
  viewportHeight?: number
  dpr?: number
  showRulers?: boolean
  setup: (ctx: FixtureContext) => void | Promise<void>
}

interface FixtureContext {
  ck: CanvasKit
  renderer: SkiaRenderer
  editor: Editor
  graph: SceneGraph
  pageId: string
  setTextEditor: (te: TextEditor | null) => void
}

const DEFAULT_WIDTH = 480
const DEFAULT_HEIGHT = 360

/** Minimal valid 2x2 opaque blue PNG (base64) for `ov-image-crop`. */
const TINY_PNG_BASE64 =
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGP4z8AARAwQCgAf7gP9i18U1AAAAABJRU5ErkJggg=='

const BLUE: Color = { r: 0.2, g: 0.45, b: 0.95, a: 1 }
const CORAL: Color = { r: 0.92, g: 0.35, b: 0.28, a: 1 }
const GREEN: Color = { r: 0.18, g: 0.68, b: 0.42, a: 1 }
const SLATE: Color = { r: 0.28, g: 0.32, b: 0.4, a: 1 }
const WHITE: Color = { r: 1, g: 1, b: 1, a: 1 }

type BlobCmd =
  | { op: 'M' | 'L'; x: number; y: number }
  | { op: 'Q'; x1: number; y1: number; x: number; y: number }
  | { op: 'C'; x1: number; y1: number; x2: number; y2: number; x: number; y: number }
  | { op: 'Z' }

/** A saved glyph outline blob, the format `derivedTextGlyphs[].commandsBlob` holds. */
function encodeBlob(cmds: readonly BlobCmd[]): Uint8Array {
  let size = 0
  for (const cmd of cmds) {
    if (cmd.op === 'Z') size += 1
    else if (cmd.op === 'M' || cmd.op === 'L') size += 1 + 8
    else if (cmd.op === 'Q') size += 1 + 16
    else size += 1 + 24
  }
  const buf = new ArrayBuffer(size)
  const out = new Uint8Array(buf)
  const dv = new DataView(buf)
  let o = 0
  for (const cmd of cmds) {
    if (cmd.op === 'Z') {
      out[o++] = 0
    } else if (cmd.op === 'M' || cmd.op === 'L') {
      out[o++] = cmd.op === 'M' ? 1 : 2
      dv.setFloat32(o, cmd.x, true)
      dv.setFloat32(o + 4, cmd.y, true)
      o += 8
    } else if (cmd.op === 'Q') {
      out[o++] = 3
      dv.setFloat32(o, cmd.x1, true)
      dv.setFloat32(o + 4, cmd.y1, true)
      dv.setFloat32(o + 8, cmd.x, true)
      dv.setFloat32(o + 12, cmd.y, true)
      o += 16
    } else {
      out[o++] = 4
      dv.setFloat32(o, cmd.x1, true)
      dv.setFloat32(o + 4, cmd.y1, true)
      dv.setFloat32(o + 8, cmd.x2, true)
      dv.setFloat32(o + 12, cmd.y2, true)
      dv.setFloat32(o + 16, cmd.x, true)
      dv.setFloat32(o + 20, cmd.y, true)
      o += 24
    }
  }
  return out
}

function solidFill(color: Color): SceneNode['fills'] {
  return [{ type: 'SOLID', color, opacity: 1, visible: true }]
}

function addRect(
  graph: SceneGraph,
  parentId: string,
  name: string,
  x: number,
  y: number,
  width: number,
  height: number,
  color: Color = BLUE,
  extra: Partial<SceneNode> = {}
): SceneNode {
  return graph.createNode('RECTANGLE', parentId, {
    name,
    x,
    y,
    width,
    height,
    fills: solidFill(color),
    ...extra
  })
}

function addFrame(
  graph: SceneGraph,
  parentId: string,
  name: string,
  x: number,
  y: number,
  width: number,
  height: number,
  extra: Partial<SceneNode> = {}
): SceneNode {
  return graph.createNode('FRAME', parentId, {
    name,
    x,
    y,
    width,
    height,
    fills: solidFill(WHITE),
    ...extra
  })
}

export const OVERLAY_FIXTURES: readonly OverlayFixtureSpec[] = [
  {
    name: 'ov-single-selection',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'Card', 120, 90, 180, 120)
      editor.select([rect.id])
    }
  },
  {
    name: 'ov-multi-selection',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const a = addRect(graph, pageId, 'Left', 70, 80, 120, 90, BLUE)
      const b = addRect(graph, pageId, 'Right', 240, 150, 140, 100, CORAL)
      editor.select([a.id, b.id])
    }
  },
  {
    name: 'ov-hover-outline',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'HoverTarget', 130, 100, 200, 120, GREEN)
      editor.setHoveredNode(rect.id)
    }
  },
  {
    name: 'ov-rotated-selection',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'Rotated', 150, 110, 160, 100, CORAL, {
        rotation: 28
      })
      editor.select([rect.id])
    }
  },
  {
    name: 'ov-auto-layout-spacing',
    class: 'layout',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'Stack', 60, 70, 340, 160, {
        layoutMode: 'HORIZONTAL',
        itemSpacing: 20,
        paddingTop: 16,
        paddingRight: 20,
        paddingBottom: 16,
        paddingLeft: 20
      })
      addRect(graph, frame.id, 'Item 1', 20, 16, 80, 128, BLUE)
      const second = addRect(graph, frame.id, 'Item 2', 120, 16, 80, 128, CORAL)
      addRect(graph, frame.id, 'Item 3', 220, 16, 80, 128, GREEN)
      editor.select([second.id])
      editor.state.layoutSpacingNodeId = frame.id
      editor.state.autoLayoutHover = {
        nodeId: frame.id,
        kind: 'spacing-value',
        axis: 'primary',
        index: 0
      }
    }
  },
  {
    name: 'ov-guides',
    class: 'guides',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'Artboard', 90, 60, 280, 220, {
        guides: [{ id: 'g-frame-1', axis: 'x', position: 140 }]
      })
      const page = graph.getNode(pageId)
      if (page) {
        graph.updateNode(page.id, {
          guides: [
            { id: 'g-page-x', axis: 'x', position: 180 },
            { id: 'g-page-y', axis: 'y', position: 150 }
          ]
        })
      }
      editor.state.guides = {
        preview: { ownerId: frame.id, axis: 'y', position: 110 },
        hovered: { ownerId: pageId, guideId: 'g-page-x' },
        selected: { ownerId: pageId, guideId: 'g-page-y' },
        redline: {
          targetId: frame.id,
          segment: { axis: 'x', from: 90, to: 180, cross: 150, value: 90 }
        }
      }
    }
  },
  {
    name: 'ov-rulers-z1',
    class: 'chrome',
    showRulers: true,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'RulerFrame1x', 80, 70, 200, 140)
      graph.updateNode(pageId, {
        guides: [{ id: 'g-ruler-1', axis: 'x', position: 210 }]
      })
      editor.state.panX = 30
      editor.state.panY = 30
      editor.state.zoom = 1
      editor.select([frame.id])
      editor.state.guides = {
        preview: null,
        hovered: null,
        selected: { ownerId: pageId, guideId: 'g-ruler-1' },
        redline: null
      }
    }
  },
  {
    name: 'ov-rulers-z25',
    class: 'chrome',
    showRulers: true,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'RulerFrame25x', 40, 36, 90, 64)
      editor.state.panX = 24
      editor.state.panY = 24
      editor.state.zoom = 2.5
      editor.select([frame.id])
    }
  },
  {
    name: 'ov-frame-labels',
    class: 'labels',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const section = graph.createNode('SECTION', pageId, {
        name: 'Checkout Flow',
        x: 30,
        y: 50,
        width: 420,
        height: 260,
        fills: solidFill(SLATE)
      })
      const f1 = addFrame(graph, section.id, 'Cart Screen', 24, 56, 170, 180)
      const f2 = addFrame(graph, section.id, 'Payment Screen', 220, 56, 170, 180)
      editor.select([f1.id])
      editor.setHoveredNode(f2.id)
    }
  },
  {
    name: 'ov-component-labels',
    class: 'labels',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const comp = graph.createNode('COMPONENT', pageId, {
        name: 'Primary Button',
        x: 40,
        y: 60,
        width: 150,
        height: 48,
        fills: solidFill(BLUE)
      })
      const set = graph.createNode('COMPONENT_SET', pageId, {
        name: 'Badge Variants',
        x: 230,
        y: 60,
        width: 200,
        height: 120,
        fills: []
      })
      graph.createNode('COMPONENT', set.id, {
        name: 'Tone=Info',
        x: 16,
        y: 20,
        width: 80,
        height: 32,
        fills: solidFill(GREEN)
      })
      const inst = graph.createInstance(comp.id, pageId, {
        name: 'Button Instance',
        x: 40,
        y: 160
      })
      if (inst) editor.select([inst.id])
    }
  },
  {
    name: 'ov-pixel-grid',
    class: 'overlays',
    showRulers: false,
    setup({ editor }) {
      editor.state.panX = 12
      editor.state.panY = 12
      editor.state.zoom = 8
      editor.state.showPixelGrid = true
    }
  },
  {
    name: 'ov-code-focus',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'Hero', 90, 80, 280, 160)
      editor.setCodeFocusNode(frame.id)
    }
  },
  {
    name: 'ov-slot-outlines',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const comp = graph.createNode('COMPONENT', pageId, {
        name: 'Card Shell',
        x: 80,
        y: 70,
        width: 280,
        height: 200,
        fills: solidFill(WHITE),
        componentPropertyDefinitions: [
          { id: 'slot#1:0', name: 'Body', type: 'SLOT', defaultValue: '' }
        ]
      })
      addFrame(graph, comp.id, 'Body Slot', 20, 60, 240, 120, {
        componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot#1:0' }]
      })
      editor.select([comp.id])
    }
  },
  {
    name: 'ov-prototype-connections',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const target = addFrame(graph, pageId, 'Detail', 290, 90, 140, 180)
      const source = addFrame(graph, pageId, 'Home', 40, 90, 140, 180, {
        prototypeReactions: [
          {
            id: 'reaction-1',
            trigger: { type: 'ON_CLICK', delay: 0 },
            actions: [
              {
                type: 'NODE',
                nodeId: target.id,
                navigation: 'NAVIGATE',
                overlayPosition: 'CENTER',
                transition: { type: 'INSTANT', duration: 0 }
              }
            ]
          }
        ]
      })
      editor.select([source.id])
    }
  },
  {
    name: 'ov-issue-highlight',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'ContrastTarget', 110, 100, 220, 120, CORAL)
      editor.state.designIssueHighlight = {
        nodeId: rect.id,
        severity: 'error'
      }
    }
  },
  {
    name: 'ov-annotations',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const a = addRect(graph, pageId, 'Button A', 70, 110, 110, 60, BLUE, {
        annotations: [
          { label: 'Primary CTA', labelMarkdown: 'Primary CTA', categoryId: null, properties: [] }
        ]
      })
      const b = addRect(graph, pageId, 'Button B', 260, 110, 110, 60, GREEN)
      graph.updateNode(pageId, {
        measurements: [
          {
            id: 'm-1',
            fromNodeId: a.id,
            fromNodeSide: 'RIGHT',
            toNodeId: b.id,
            toSameSide: false,
            innerOffsetRelative: 0,
            outerOffsetFixed: 0,
            freeText: ''
          }
        ]
      })
      editor.state.showAnnotations = true
    }
  },
  {
    name: 'ov-drop-target',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'DropZone', 90, 70, 280, 200)
      editor.setDropTarget(frame.id)
    }
  },
  {
    name: 'ov-connector-target',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const box = addRect(graph, pageId, 'FlowNode', 120, 100, 200, 120, BLUE)
      editor.state.connectorTarget = { nodeId: box.id, magnet: 'RIGHT' }
    }
  },
  {
    name: 'ov-text-edit',
    class: 'editing',
    showRulers: false,
    setup({ ck, renderer, editor, graph, pageId, setTextEditor }) {
      const textNode = graph.createNode('TEXT', pageId, {
        name: 'Heading',
        x: 80,
        y: 120,
        width: 280,
        height: 44,
        text: 'Hello Pairdraw',
        fontSize: 28,
        fontFamily: 'Inter',
        fills: solidFill({ r: 0.1, g: 0.1, b: 0.12, a: 1 })
      })
      const te = new TextEditor(ck)
      te.setRenderer(renderer)
      te.start(textNode)
      const st = te.state
      if (st) {
        st.selectionAnchor = 0
        st.cursor = 5
      }
      te.caretVisible = true
      editor.state.editingTextId = textNode.id
      editor.select([textNode.id])
      setTextEditor(te)
    }
  },
  {
    name: 'ov-gradient-handles',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = graph.createNode('RECTANGLE', pageId, {
        name: 'GradientCard',
        x: 90,
        y: 70,
        width: 280,
        height: 200,
        fills: [
          {
            type: 'GRADIENT_LINEAR',
            color: WHITE,
            opacity: 1,
            visible: true,
            gradientStops: [
              { position: 0, color: BLUE },
              { position: 0.5, color: GREEN },
              { position: 1, color: CORAL }
            ],
            gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
          }
        ]
      })
      editor.select([rect.id])
      editor.state.gradientEdit = { nodeId: rect.id, paint: 'fills', index: 0, stop: 1 }
    }
  },
  {
    name: 'ov-image-crop',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const hash = 'tiny-crop-png'
      graph.images.set(hash, toUint8Array(TINY_PNG_BASE64))
      const rect = graph.createNode('RECTANGLE', pageId, {
        name: 'Photo',
        x: 110,
        y: 80,
        width: 240,
        height: 180,
        fills: [
          {
            type: 'IMAGE',
            color: WHITE,
            opacity: 1,
            visible: true,
            imageHash: hash,
            imageScaleMode: 'CROP',
            imageTransform: { m00: 0.7, m01: 0, m02: 0.15, m10: 0, m11: 0.7, m12: 0.15 }
          }
        ]
      })
      editor.select([rect.id])
      editor.state.imageEdit = { nodeId: rect.id, index: 0 }
    }
  },
  {
    name: 'ov-shape-handles',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'RoundedBox', 100, 80, 240, 160, BLUE, {
        cornerRadius: 24
      })
      editor.select([rect.id])
      editor.state.shapeHandleHover = {
        nodeId: rect.id,
        single: false,
        handle: 'cornerTL',
        label: 'Radius',
        pointer: { x: 140, y: 120 }
      }
    }
  },
  {
    name: 'ov-measurements',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const a = addRect(graph, pageId, 'From', 70, 90, 110, 90, BLUE)
      const b = addRect(graph, pageId, 'To', 270, 140, 120, 100, CORAL)
      editor.select([a.id])
      editor.setHoveredNode(b.id)
      editor.setMeasurementMode('deep')
    }
  },
  {
    name: 'ov-snap-guides',
    class: 'guides',
    showRulers: false,
    setup({ editor }) {
      editor.state.snapGuides = [
        { axis: 'x', position: 160, from: 40, to: 300 },
        { axis: 'y', position: 180, from: 120, to: 260, spacing: true },
        { axis: 'x', position: 320, from: 80, to: 260, marks: [120, 220] }
      ]
    }
  },
  {
    name: 'ov-marquee',
    class: 'overlays',
    showRulers: false,
    setup({ editor }) {
      editor.setMarquee({ x: 80, y: 70, width: 260, height: 180 })
    }
  },
  {
    name: 'ov-layout-insert',
    class: 'layout',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const frame = addFrame(graph, pageId, 'List', 90, 70, 260, 200, {
        layoutMode: 'VERTICAL'
      })
      editor.state.layoutInsertIndicator = {
        parentId: frame.id,
        index: 1,
        x: 106,
        y: 165,
        length: 228,
        direction: 'HORIZONTAL'
      }
    }
  },
  {
    name: 'ov-node-edit',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const vertices = [
        { x: 0, y: 120 },
        { x: 110, y: 0 },
        { x: 220, y: 120 }
      ]
      const segments = [
        {
          start: 0,
          end: 1,
          tangentStart: { x: 20, y: -70 },
          tangentEnd: { x: -40, y: 0 }
        },
        {
          start: 1,
          end: 2,
          tangentStart: { x: 40, y: 0 },
          tangentEnd: { x: -20, y: -70 }
        }
      ]
      const vec = graph.createNode('VECTOR', pageId, {
        name: 'Arch',
        x: 110,
        y: 100,
        width: 220,
        height: 120,
        vectorNetwork: { vertices, segments, regions: [] }
      })
      editor.select([vec.id])
      editor.state.nodeEditState = {
        nodeId: vec.id,
        vertices,
        segments,
        regions: [],
        selectedVertexIndices: new Set([1]),
        selectedSegmentIndices: new Set([0])
      }
    }
  },
  {
    name: 'ov-pen-overlay',
    class: 'editing',
    showRulers: false,
    setup({ editor }) {
      editor.state.penState = {
        vertices: [
          { x: 90, y: 220 },
          { x: 210, y: 90 },
          { x: 310, y: 190 }
        ],
        segments: [
          {
            start: 0,
            end: 1,
            tangentStart: { x: 30, y: -60 },
            tangentEnd: { x: -40, y: 0 }
          },
          {
            start: 1,
            end: 2,
            tangentStart: { x: 40, y: 0 },
            tangentEnd: { x: -20, y: -40 }
          }
        ],
        dragTangent: { x: 45, y: 20 },
        oppositeDragTangent: { x: -45, y: -20 },
        closingToFirst: false
      }
      editor.state.penCursorX = 390
      editor.state.penCursorY = 120
    }
  },
  {
    name: 'ov-pencil-overlay',
    class: 'editing',
    showRulers: false,
    setup({ editor }) {
      editor.state.pencilState = {
        points: [
          { x: 70, y: 210 },
          { x: 130, y: 140 },
          { x: 200, y: 170 },
          { x: 280, y: 100 },
          { x: 360, y: 150 }
        ],
        straightFrom: null,
        preview: { color: CORAL, weight: 3 }
      }
    }
  },
  {
    name: 'ov-connector-selection',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const start = addRect(graph, pageId, 'FlowStart', 60, 90, 120, 80, BLUE)
      const end = addRect(graph, pageId, 'FlowEnd', 300, 170, 120, 80, GREEN)
      const connector = createConnector(graph, pageId, {
        start: { nodeId: start.id, magnet: 'RIGHT', position: { x: 0, y: 0 } },
        end: { nodeId: end.id, magnet: 'LEFT', position: { x: 0, y: 0 } },
        lineType: 'ELBOWED'
      })
      editor.select([connector.id])
    }
  },
  {
    name: 'ov-text-path-selection',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const glyphA = encodeBlob([
        { op: 'M', x: 0.05, y: 0 },
        { op: 'L', x: 0.35, y: 0.72 },
        { op: 'L', x: 0.65, y: 0 },
        { op: 'L', x: 0.5, y: 0 },
        { op: 'L', x: 0.35, y: 0.38 },
        { op: 'L', x: 0.2, y: 0 },
        { op: 'Z' }
      ])
      const pathText = graph.createNode('TEXT', pageId, {
        name: 'CurvedLabel',
        x: 40,
        y: 100,
        width: 400,
        height: 130,
        text: 'Pairdraw',
        fontSize: 44,
        fontFamily: 'Inter',
        fills: solidFill({ r: 0.1, g: 0.1, b: 0.12, a: 1 })
      })
      graph.updateNode(pathText.id, {
        textPathBox: { x: 0, y: 0, width: 400, height: 130 },
        textPathData: {
          network: {
            vertices: [
              { x: 20, y: 90 },
              { x: 360, y: 90 }
            ],
            segments: [
              {
                start: 0,
                end: 1,
                tangentStart: { x: 80, y: -50 },
                tangentEnd: { x: -80, y: -50 }
              }
            ],
            regions: []
          },
          normalizedSize: { x: 400, y: 130 },
          tValue: 0,
          forward: true
        },
        derivedTextGlyphs: [
          {
            commandsBlob: glyphA,
            x: 60,
            y: 85,
            fontSize: 44,
            rotation: 0.25,
            firstCharacter: 0,
            advance: 34
          },
          {
            commandsBlob: glyphA,
            x: 180,
            y: 76,
            fontSize: 44,
            rotation: -0.2,
            firstCharacter: 1,
            advance: 34
          }
        ]
      })
      editor.select([pathText.id])
    }
  },
  {
    name: 'ov-polygon-handles',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const polygon = graph.createNode('POLYGON', pageId, {
        name: 'Hexagon',
        x: 110,
        y: 70,
        width: 220,
        height: 200,
        pointCount: 6,
        fills: solidFill(BLUE)
      })
      editor.select([polygon.id])
      editor.state.shapeHandleHover = {
        nodeId: polygon.id,
        single: true,
        handle: 'count',
        label: 'Count',
        pointer: { x: 300, y: 90 }
      }
    }
  },
  {
    name: 'ov-star-handles',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const star = graph.createNode('STAR', pageId, {
        name: 'Spark',
        x: 110,
        y: 70,
        width: 220,
        height: 200,
        pointCount: 5,
        starInnerRadius: 0.45,
        fills: solidFill(CORAL)
      })
      editor.select([star.id])
      editor.state.shapeHandleHover = {
        nodeId: star.id,
        single: true,
        handle: 'ratio',
        label: 'Ratio',
        pointer: { x: 280, y: 90 }
      }
    }
  },
  {
    name: 'ov-arc-handles',
    class: 'selection',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const ellipse = graph.createNode('ELLIPSE', pageId, {
        name: 'Pie',
        x: 120,
        y: 80,
        width: 220,
        height: 180,
        fills: solidFill(GREEN),
        arcData: { startingAngle: 0, endingAngle: Math.PI, innerRadius: 0.3 }
      })
      editor.select([ellipse.id])
      editor.state.shapeHandleHover = {
        nodeId: ellipse.id,
        single: false,
        handle: 'arcEnd',
        label: 'Sweep',
        pointer: { x: 340, y: 170 }
      }
    }
  },
  {
    name: 'ov-presence-cursors',
    class: 'overlays',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const rect = addRect(graph, pageId, 'SharedCard', 90, 90, 180, 120, BLUE)
      editor.state.presenceCursors = [
        {
          id: 'peer-1',
          kind: 'person',
          name: 'Ada',
          color: CORAL,
          x: 240,
          y: 150,
          selection: [rect.id]
        }
      ]
    }
  }
]

function serializeTextEditor(te: TextEditor | null) {
  if (!te?.state) return null
  const st = te.state
  return {
    nodeId: st.nodeId,
    text: st.text,
    cursor: st.cursor,
    selectionAnchor: st.selectionAnchor,
    textDirection: st.textDirection,
    caretVisible: te.caretVisible,
    caretIndex: te.caretIndex ?? null,
    hasSelection: te.hasSelection(),
    caretRect: te.getCaretRect(),
    selectionRects: te.getSelectionRects()
  }
}

/** Builds `<name>.overlay.json` with every screen-pass input plus the `loadSnapshot` scene script. */
function overlayJSON(
  graph: SceneGraph,
  state: EditorState,
  textEditor: TextEditor | null,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number,
  pixelWidth: number,
  pixelHeight: number
): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
  const script = `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(',')}]}]`
  const images: Record<string, string> = {}
  for (const [hash, bytes] of graph.images) images[hash] = fromUint8Array(bytes)

  const { editChrome, edits } = resolveEditorProfile(state)
  const selectedIds = editChrome ? [...state.selectedIds] : []

  const nodeEditState = state.nodeEditState
    ? {
        ...state.nodeEditState,
        selectedVertexIndices: [...state.nodeEditState.selectedVertexIndices],
        selectedSegmentIndices: state.nodeEditState.selectedSegmentIndices
          ? [...state.nodeEditState.selectedSegmentIndices]
          : undefined,
        selectedHandles: state.nodeEditState.selectedHandles
          ? [...state.nodeEditState.selectedHandles]
          : undefined,
        selectedRegions: state.nodeEditState.selectedRegions
          ? [...state.nodeEditState.selectedRegions]
          : undefined,
        pointsTransformable: state.activeTool === 'SELECT'
      }
    : null

  const penState = state.penState
    ? {
        vertices: state.penState.vertices,
        segments: state.penState.segments,
        dragTangent: state.penState.dragTangent,
        oppositeDragTangent: state.penState.oppositeDragTangent,
        closingStartTangent: state.penState.closingStartTangent ?? null,
        closingToFirst: state.penState.closingToFirst,
        pendingClose: state.penState.pendingClose ?? false,
        cursorX: state.penCursorX ?? undefined,
        cursorY: state.penCursorY ?? undefined
      }
    : null

  const presenceCursors = state.presenceCursors.map((cursor) => ({
    ...cursor,
    logo: cursor.logo ? fromUint8Array(cursor.logo) : undefined
  }))

  return `${JSON.stringify(
    {
      pageId: state.currentPageId,
      width: pixelWidth,
      height: pixelHeight,
      viewportWidth,
      viewportHeight,
      dpr,
      panX: state.panX,
      panY: state.panY,
      zoom: state.zoom,
      showRulers,
      pageColor: state.pageColor,
      rulerTheme: state.rulerTheme ?? null,
      selectionTheme: state.selectionTheme ?? null,
      documentColorSpace: graph.documentColorSpace ?? null,
      editChrome,
      editHandles: edits,
      playing: !editChrome,
      sceneVersion: state.canvasVersion,
      selectedIds,
      overlays: {
        hoveredNodeId: editChrome ? state.hoveredNodeId : null,
        showPixelGrid: editChrome && state.showPixelGrid !== false,
        showLayoutGrids: editChrome && state.showLayoutGrids !== false,
        showAnnotations: state.showAnnotations === true,
        gradientEdit: state.gradientEdit ?? null,
        imageEdit: state.imageEdit ?? null,
        transforming: state.transforming,
        measurementMode: state.measurementMode,
        editingTextId: state.editingTextId,
        renamingLabelId: state.renamingLabelId,
        textEditor: serializeTextEditor(textEditor),
        marquee: state.marquee,
        snapGuides: state.snapGuides,
        guides: state.guides,
        rotationPreview: state.rotationPreview,
        dropTargetId: state.dropTargetId,
        layoutInsertIndicator: state.layoutInsertIndicator,
        penState,
        pencilState: state.pencilState,
        nodeEditState,
        presenceCursors,
        designIssueHighlight: state.designIssueHighlight,
        codeFocusNodeId: state.codeFocusNodeId,
        autoLayoutHover: state.autoLayoutHover,
        layoutSpacing: state.layoutSpacingNodeId ? { nodeId: state.layoutSpacingNodeId } : null,
        shapeHandleHover: state.shapeHandleHover,
        connectorTarget: state.connectorTarget
      },
      images,
      script
    },
    null,
    1
  )}\n`
}

interface OverlayGrab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
}

/**
 * Records `renderFromEditorState(..., 'overlays')` into a `PictureRecorder`, then draws for real
 * onto a raster surface and reads the premultiplied RGBA pixels back.
 */
function captureOverlayPass(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  state: EditorState,
  graph: SceneGraph,
  textEditor: TextEditor | null,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number
): OverlayGrab {
  const width = Math.round(viewportWidth * dpr)
  const height = Math.round(viewportHeight * dpr)
  const realSurface = ck.MakeSurface(width, height)
  if (!realSurface) throw new Error(`Failed to allocate ${width}x${height} raster surface`)

  const prevSurface = renderer.surface
  const recorder = new ck.PictureRecorder()
  try {
    const recCanvas: Canvas = recorder.beginRecording(ck.XYWHRect(0, 0, width, height))
    const recordingSurface = {
      getCanvas: () => recCanvas,
      flush: () => {}
    } as unknown as Surface

    renderer.surface = recordingSurface
    renderFromEditorState(
      renderer,
      state,
      graph,
      textEditor,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr,
      'overlays',
      false
    )
    const picture = recorder.finishRecordingAsPicture()
    const pictureBytes = picture.serialize()
    picture.delete()

    renderer.surface = realSurface
    renderFromEditorState(
      renderer,
      state,
      graph,
      textEditor,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr,
      'overlays',
      false
    )
    const direct = realSurface.getCanvas().readPixels(0, 0, {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    })
    if (!pictureBytes || !(direct instanceof Uint8Array)) {
      throw new Error('overlay capture failed: empty picture or pixels')
    }
    return { picture: pictureBytes, direct, width, height }
  } finally {
    renderer.surface = prevSurface
    recorder.delete()
    realSurface.dispose()
  }
}

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true })
  await mkdir(OUT, { recursive: true })

  const ck = await initCanvasKit()
  const baseSurface = ck.MakeSurface(1, 1)
  if (!baseSurface) throw new Error('Failed to create base CanvasKit surface')
  const renderer = new SkiaRenderer(ck, baseSurface)
  await renderer.loadFonts()

  const manifest: string[] = []
  const wanted = (name: string) => ONLY.length === 0 || ONLY.some((p) => name.startsWith(p))

  for (const fixture of OVERLAY_FIXTURES) {
    if (!wanted(fixture.name)) continue
    // The renderer's paints are long-lived; a fixture's picture must not depend on the paint
    // state a previous fixture left behind (the prototype pass sets the aux stroke's round cap).
    initializeRendererPaints(renderer)

    const graph = new SceneGraph()
    const editor = createEditor({ graph })
    const pageId = editor.state.currentPageId
    let textEditor: TextEditor | null = null

    await fixture.setup({
      ck,
      renderer,
      editor,
      graph,
      pageId,
      setTextEditor: (te) => {
        textEditor = te
      }
    })

    const viewportWidth = fixture.viewportWidth ?? DEFAULT_WIDTH
    const viewportHeight = fixture.viewportHeight ?? DEFAULT_HEIGHT
    const dpr = fixture.dpr ?? 1
    const showRulers = fixture.showRulers ?? false

    const grab = captureOverlayPass(
      ck,
      renderer,
      editor.state,
      graph,
      textEditor,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr
    )

    await writeFile(join(OUT, `${fixture.name}.skp`), grab.picture)
    await writeFile(join(OUT, `${fixture.name}.direct.rgba`), grab.direct)
    await writeFile(
      join(OUT, `${fixture.name}.overlay.json`),
      overlayJSON(
        graph,
        editor.state,
        textEditor,
        viewportWidth,
        viewportHeight,
        showRulers,
        dpr,
        grab.width,
        grab.height
      )
    )

    textEditor?.stop()
    manifest.push(`${fixture.name}\t${fixture.class}\t${grab.width}\t${grab.height}\n`)
    console.error(`${fixture.name} ${fixture.class} ${grab.width}x${grab.height}`)
  }

  await writeFile(join(OUT, 'manifest.tsv'), manifest.join(''))
  console.error(`captured ${manifest.length} overlay fixtures into ${OUT}`)
  renderer.destroy()
}

if (import.meta.main) {
  await main()
}
