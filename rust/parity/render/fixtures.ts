/**
 * The render fixtures shared by the calibration capture (`calib/capture.ts`, row 3.1) and the
 * renderer parity capture (`capture.ts`, rows 3.2 and 3.3): JSX scenes, their image setup, the
 * documents of `generate.sh`, and the graph each JSX scene builds.
 */
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'

import { measureDocumentText } from '../../../packages/cli/src/headless.ts'
import { renderJSX } from '../../../packages/core/src/design-jsx/index.ts'

export const REPO = resolve(fileURLToPath(new URL('../../..', import.meta.url)))
export type FixtureClass = 'shapes' | 'effects' | 'text' | 'images' | 'documents' | 'scene'

// --- Fixtures -----------------------------------------------------------------------------------

const frame = (body: string, w = 480, h = 320) =>
  `<Frame name="Calib" w={${w}} h={${h}} bg="#ffffff">${body}</Frame>`

export const JSX_FIXTURES: { name: string; class: FixtureClass; jsx: string }[] = [
  // Shapes: geometry, anti-aliased edges, strokes, gradients.
  {
    name: 'shapes-rects',
    class: 'shapes',
    jsx: frame(`
      <Frame x={20} y={20} w={120} h={80} bg="#3b82f6" />
      <Frame x={160} y={20} w={120} h={80} bg="#ef4444" rounded={16} />
      <Frame x={300} y={20} w={120} h={80} bg="#10b981" roundedTL={40} roundedBR={8} />
      <Frame x={20} y={130} w={120} h={80} bg="#f59e0b" rotate={17} />
      <Frame x={180} y={140} w={100.5} h={60.25} bg="#8b5cf6" rounded={12} cornerSmoothing={0.6} />
      <Frame x={310} y={140} w={110} h={70} bg="#ffffff" stroke="#111827" strokeWidth={1} />`)
  },
  {
    name: 'shapes-ellipses',
    class: 'shapes',
    jsx: frame(`
      <Ellipse x={20} y={20} w={120} h={120} bg="#0ea5e9" />
      <Ellipse x={160} y={20} w={160} h={90} bg="#f43f5e" />
      <Ellipse x={340} y={20} w={110} h={110} bg="#22c55e" startAngle={0} endAngle={270} />
      <Ellipse x={20} y={170} w={120} h={120} bg="#a855f7" innerRadius={0.6} />
      <Ellipse x={170} y={170} w={120} h={120} bg="#eab308" startAngle={30} endAngle={300} innerRadius={0.4} />
      <Ellipse x={320} y={180} w={33.3} h={33.3} bg="#111827" />`)
  },
  {
    name: 'shapes-polygons',
    class: 'shapes',
    jsx: frame(`
      <Star x={20} y={20} w={120} h={120} points={5} innerRadius={0.4} bg="#f97316" />
      <Star x={170} y={20} w={120} h={120} points={12} innerRadius={0.8} bg="#14b8a6" />
      <Polygon x={320} y={20} w={120} h={120} points={6} bg="#6366f1" />
      <Polygon x={20} y={170} w={120} h={110} points={3} bg="#ec4899" rotate={11} />
      <Vector x={180} y={170} w={120} h={120} d="M10 10 L110 10 L110 110 L10 110 Z M40 40 L80 40 L80 80 L40 80 Z" fillRule="evenodd" bg="#0f172a" />
      <Vector x={330} y={170} w={120} h={120} d="M10 60 C10 10 110 10 110 60 S10 110 60 110" bg="#84cc16" />`)
  },
  {
    name: 'shapes-strokes',
    class: 'shapes',
    jsx: frame(`
      <Frame x={20} y={20} w={120} h={80} bg="#ffffff" stroke="#2563eb" strokeWidth={6} strokeAlign="inside" />
      <Frame x={170} y={20} w={120} h={80} bg="#ffffff" stroke="#2563eb" strokeWidth={6} strokeAlign="center" rounded={12} />
      <Frame x={320} y={20} w={120} h={80} bg="#ffffff" stroke="#2563eb" strokeWidth={6} strokeAlign="outside" rounded={24} />
      <Vector x={20} y={140} w={180} h={60} d="M0 50 L60 0 L120 50 L180 0" stroke="#dc2626" strokeWidth={8} strokeCap="round" strokeJoin="round" />
      <Vector x={240} y={140} w={200} h={60} d="M0 30 L200 30" stroke="#111827" strokeWidth={4} strokeDash={[12, 6]} />
      <Ellipse x={20} y={220} w={90} h={90} bg="#fde68a" stroke="#92400e" strokeWidth={3} strokeDash={[4, 4]} />
      <Vector x={140} y={220} w={140} h={80} d="M0 80 L70 0 L140 80" stroke="#7c3aed" strokeWidth={10} strokeJoin="miter" strokeCap="square" />
      <Frame x={310} y={230} w={140} h={60} bg="#ffffff" strokes={[{ color: '#0ea5e9', weight: 2, align: 'inside' }, { color: '#f43f5e', weight: 4, align: 'outside' }]} rounded={8} />`)
  },
  {
    name: 'shapes-gradients',
    class: 'shapes',
    jsx: frame(`
      <Frame x={20} y={20} w={200} h={130} fills={[linearGradient([['#3b82f6', 0], ['#8b5cf6', 1]])]} rounded={12} />
      <Frame x={250} y={20} w={200} h={130} fills={[radialGradient([['#fef08a', 0], ['#f97316', 0.6], ['#7c2d12', 1]])]} />
      <Frame x={20} y={170} w={200} h={130} fills={[angularGradient([['#ef4444', 0], ['#22c55e', 0.33], ['#3b82f6', 0.66], ['#ef4444', 1]])]} />
      <Ellipse x={250} y={170} w={200} h={130} fills={[diamondGradient([['#ffffff', 0], ['#0f172a', 1]])]} />`)
  },
  {
    name: 'shapes-opacity-blend',
    class: 'shapes',
    jsx: frame(`
      <Frame x={20} y={20} w={200} h={200} bg="#ef4444" opacity={0.5} />
      <Frame x={120} y={80} w={200} h={200} bg="#3b82f6" opacity={0.7} blendMode="MULTIPLY" />
      <Ellipse x={240} y={40} w={200} h={200} bg="#22c55e" blendMode="SCREEN" />
      <Frame x={40} y={240} w={400} h={60} fills={[linearGradient([['#000000', 0], ['#ffffff', 1]])]} blendMode="OVERLAY" />`)
  },
  // Effects: shadows, blurs.
  {
    name: 'effects-drop-shadows',
    class: 'effects',
    jsx: frame(`
      <Frame x={30} y={30} w={120} h={90} bg="#ffffff" rounded={12} shadow="0 4 8 #0003" />
      <Frame x={180} y={30} w={120} h={90} bg="#ffffff" rounded={12} shadow="0 12 32 #0004" />
      <Frame x={330} y={30} w={120} h={90} bg="#ffffff" rounded={12} shadow="6 6 0 #111827" />
      <Ellipse x={40} y={170} w={100} h={100} bg="#3b82f6" shadow="0 8 24 #3b82f680, 0 2 4 #0003" />
      <Frame x={180} y={170} w={120} h={100} bg="#fef3c7" shadow="-10 -10 40 #f59e0b" />
      <Star x={340} y={170} w={110} h={110} points={5} innerRadius={0.45} bg="#ef4444" shadow="0 6 12 #0006" />`)
  },
  {
    name: 'effects-inner-shadows',
    class: 'effects',
    jsx: frame(`
      <Frame x={30} y={30} w={190} h={120} bg="#e5e7eb" rounded={20} shadow="inset 0 4 12 #0005" />
      <Frame x={250} y={30} w={190} h={120} bg="#1e293b" rounded={20} shadow="inset 0 1 0 #ffffff40, inset 0 -8 16 #00000080" />
      <Ellipse x={30} y={180} w={120} h={120} bg="#a7f3d0" shadow="inset 8 8 20 #065f46" />
      <Frame x={180} y={180} w={260} h={110} bg="#ffffff" rounded={16} shadow="0 10 30 #0003, inset 0 0 0 #0000, inset 0 -3 6 #2563eb80" />`)
  },
  {
    name: 'effects-layer-blur',
    class: 'effects',
    jsx: frame(`
      <Frame x={30} y={30} w={120} h={120} bg="#ef4444" blur={4} />
      <Ellipse x={180} y={30} w={120} h={120} bg="#3b82f6" blur={12} />
      <Star x={330} y={30} w={120} h={120} points={6} innerRadius={0.5} bg="#22c55e" blur={30} />
      <Frame x={30} y={190} w={420} h={100} fills={[linearGradient([['#f97316', 0], ['#a855f7', 1]])]} rounded={30} blur={8} />`)
  },
  {
    name: 'effects-background-blur',
    class: 'effects',
    jsx: frame(`
      <Frame x={0} y={0} w={480} h={320} fills={[linearGradient([['#0ea5e9', 0], ['#f43f5e', 1]])]} />
      <Ellipse x={40} y={40} w={160} h={160} bg="#facc15" />
      <Star x={260} y={60} w={180} h={180} points={5} innerRadius={0.4} bg="#22c55e" />
      <Frame x={60} y={110} w={360} h={140} bg="#ffffff40" rounded={24} effects={[backgroundBlur({ radius: 20 })]} />`)
  },
  // Text: sizes, weights, alignment, decoration, rotation.
  {
    name: 'text-sizes',
    class: 'text',
    jsx: frame(`
      <Text x={20} y={16} size={10} color="#111827">The quick brown fox jumps over the lazy dog 0123456789</Text>
      <Text x={20} y={36} size={13} color="#111827">The quick brown fox jumps over the lazy dog</Text>
      <Text x={20} y={60} size={16} weight={500} color="#1f2937">The quick brown fox jumps over the lazy dog</Text>
      <Text x={20} y={90} size={24} weight={700} color="#0f172a">Headline Bold 24</Text>
      <Text x={20} y={130} size={40} weight={800} color="#2563eb">Display 40</Text>
      <Text x={20} y={190} size={64} weight={300} color="#111827">Ag 64</Text>`)
  },
  {
    name: 'text-paragraph',
    class: 'text',
    jsx: frame(`
      <Text x={20} y={20} w={440} size={14} lineHeight={22} color="#374151">Pairdraw lays text out with the same shaper on every platform. This paragraph wraps across several lines, mixes punctuation (commas, dashes — and quotes “like these”), and ends with numbers 1,234.56 to exercise kerning and line breaking.</Text>
      <Text x={20} y={150} w={440} size={14} textAlign="center" italic color="#4b5563">Centered italic text that also wraps onto a second line to check alignment.</Text>
      <Text x={20} y={210} w={440} size={14} textAlign="right" letterSpacing={2} color="#111827">RIGHT ALIGNED WITH TRACKING</Text>
      <Text x={20} y={250} size={18} textDecoration="underline" color="#2563eb">Underlined link text</Text>
      <Text x={260} y={250} size={18} textDecoration="strikethrough" color="#dc2626">Struck text</Text>`)
  },
  {
    name: 'text-colors-rotation',
    class: 'text',
    jsx: frame(`
      <Frame x={0} y={0} w={480} h={320} bg="#0f172a" />
      <Text x={20} y={20} size={28} weight={700} color="#ffffff">White on dark</Text>
      <Text x={20} y={70} size={20} color="#fbbf24" opacity={0.7}>Translucent amber</Text>
      <Text x={60} y={140} size={22} weight={600} color="#34d399" rotate={-12}>Rotated text label</Text>
      <Text x={280} y={200} size={16} color="#93c5fd" rotate={90}>Vertical</Text>
      <Text x={20} y={250} size={32} weight={900} fills={[linearGradient([['#f472b6', 0], ['#60a5fa', 1]])]}>Gradient text</Text>`)
  },
  {
    name: 'text-small-ui',
    class: 'text',
    jsx: frame(
      `
      <Frame x={16} y={16} w={208} h={40} bg="#2563eb" rounded={8} flex="row" items="center" justify="center"><Text size={14} weight={600} color="#ffffff">Primary button</Text></Frame>
      <Frame x={240} y={16} w={208} h={40} bg="#ffffff" stroke="#d1d5db" rounded={8} flex="row" items="center" justify="center"><Text size={14} weight={500} color="#111827">Secondary</Text></Frame>
      <Text x={16} y={76} size={11} color="#6b7280">LABEL · 11 PX CAPTION TEXT</Text>
      <Text x={16} y={96} size={12} color="#111827">12 px body text for dense tables and lists</Text>
      <Text x={16} y={118} size={9} color="#9ca3af">9 px fine print with tiny glyphs</Text>`,
      480,
      150
    )
  },
  // Images: scale modes, sampling, adjustments.
  { name: 'images-fill', class: 'images', jsx: frame(`<Frame name="Img" x={20} y={20} w={440} h={280} bg="#cccccc" rounded={16} />`) },
  { name: 'images-fit', class: 'images', jsx: frame(`<Frame name="Img" x={20} y={20} w={440} h={280} bg="#cccccc" />`) },
  { name: 'images-tile', class: 'images', jsx: frame(`<Frame name="Img" x={20} y={20} w={440} h={280} bg="#cccccc" />`) },
  { name: 'images-small-upscaled', class: 'images', jsx: frame(`<Ellipse name="Img" x={40} y={20} w={280} h={280} bg="#cccccc" />`) },
  { name: 'images-adjusted', class: 'images', jsx: frame(`<Frame name="Img" x={20} y={20} w={440} h={280} bg="#cccccc" rounded={8} />`) }
]

/**
 * Renderer-only fixtures (rows 3.2 and 3.3, ADR-042): small scenes that isolate one part of the
 * renderer, named after the MAP slice that brings them to an exact match (`r1-` for slice R1).
 * The calibration capture does not draw them.
 */
export const RENDERER_FIXTURES: { name: string; class: FixtureClass; jsx: string }[] = [
  {
    name: 'r1-solid-frames',
    class: 'scene',
    jsx: frame(`
      <Frame x={20} y={20} w={120} h={80} bg="#3b82f6" />
      <Frame x={160} y={20} w={120} h={80} bg="#ef4444">
        <Frame x={10} y={10} w={40} h={30} bg="#fde68a" />
        <Frame x={90} y={50} w={60} h={60} bg="#111827" />
      </Frame>
      <Frame x={300} y={20} w={120} h={80} bg="#10b981" overflow="hidden">
        <Frame x={90} y={50} w={60} h={60} bg="#111827" />
      </Frame>
      <Rectangle x={20} y={130} w={100.5} h={60.25} bg="#8b5cf6" />
      <Rectangle x={140} y={130} w={33.3} h={33.3} bg="#0ea5e9" />
      <Frame x={200} y={130} w={120} h={80} />
      <Rectangle x={340} y={130} w={60} h={60} bg="#f59e0b" visible={false} />`)
  }
]

export const IMAGE_SETUP: Record<string, { file: string; mode: 'FILL' | 'FIT' | 'TILE'; filters?: Record<string, number>; scale?: number }> = {
  'images-fill': { file: 'tests/fixtures/pen-oracles/apjeC.png', mode: 'FILL' },
  'images-fit': { file: 'tests/fixtures/vectorize/pilot_avatar.png', mode: 'FIT' },
  'images-tile': { file: 'tests/fixtures/vectorize/euro_shield.png', mode: 'TILE', scale: 0.25 },
  'images-small-upscaled': { file: 'tests/fixtures/vectorize/sander_test_01.png', mode: 'FILL' },
  'images-adjusted': {
    file: 'tests/fixtures/pen-oracles/VuLq8.png',
    mode: 'FILL',
    filters: { exposure: 0.3, contrast: 0.2, saturation: -0.4 }
  }
}

/** The documents the existing render references export (`rust/parity/render/generate.sh`). */
export const DOCUMENT_FIXTURES: { name: string; file: string; page?: string }[] = [
  { name: 'doc-slots', file: 'slots.fig' },
  { name: 'doc-variable-override-precedence', file: 'variable-override-precedence.fig' },
  { name: 'doc-circle-text', file: 'circle-text.fig' },
  { name: 'doc-gold-preview', file: 'gold-preview.fig' },
  { name: 'doc-pencil-simple', file: 'pencil_simple.pen' },
  { name: 'doc-pencil-button', file: 'pencil_button.pen' },
  { name: 'doc-pen-variables', file: 'pen-variables.pen' },
  { name: 'doc-pen-layout-defaults', file: 'pen-layout-defaults.pen' },
  { name: 'doc-pen-imports', file: 'pen-imports.pen' },
  { name: 'doc-design-system-components', file: 'design-system.fig', page: 'Components' },
  { name: 'doc-design-system-examples', file: 'design-system.fig', page: 'Examples' }
]

/** The graph a JSX fixture builds: the scene, its image fill, and measured text. */
export async function jsxGraph(name: string, jsx: string): Promise<SceneGraph> {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('no page')
  await renderJSX(graph, jsx, { parentId: page.id, x: 0, y: 0 })
  const image = IMAGE_SETUP[name]
  if (image) {
    const bytes = new Uint8Array(await readFile(join(REPO, image.file)))
    const hash = createHash('sha1').update(bytes).digest('hex')
    graph.images.set(hash, bytes)
    const target = [...graph.nodes.values()].find((node: SceneNode) => node.name === 'Img')
    if (!target) throw new Error(`${name}: no Img layer`)
    graph.updateNode(target.id, {
      fills: [
        {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: hash,
          imageScaleMode: image.mode,
          ...(image.scale !== undefined ? { scale: image.scale } : {}),
          ...(image.filters ? { filters: image.filters } : {})
        }
      ]
    })
  }
  await measureDocumentText(graph)
  return graph
}
