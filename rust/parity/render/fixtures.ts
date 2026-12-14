/**
 * The render fixtures shared by the calibration capture (`calib/capture.ts`, row 3.1) and the
 * renderer parity capture (`capture.ts`, rows 3.2 and 3.3): JSX scenes, their image setup, the
 * documents of `generate.sh`, and the graph each JSX scene builds.
 */
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import type {
  Fill,
  GradientTransform,
  ImageFilters,
  SceneGraph as SceneGraphType,
  SceneNode
} from '@pairdraw/scene-graph'
import { SceneGraph } from '@pairdraw/scene-graph'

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
  },
  // Slice R2: strokes (align, caps/joins, dashes, independent sides, arrow caps, stroke geometry).
  {
    name: 'r2-stroke-align',
    class: 'scene',
    jsx: frame(`
      <Rectangle x={16} y={16} w={88} h={56} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={8} strokeAlign="inside" />
      <Rectangle x={120} y={16} w={88} h={56} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={8} strokeAlign="center" rounded={14} />
      <Rectangle x={224} y={16} w={88} h={56} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={8} strokeAlign="outside" rounded={16} cornerSmoothing={0.6} />
      <Ellipse x={336} y={14} w={64} h={60} bg="#fef3c7" stroke="#b45309" strokeWidth={8} strokeAlign="inside" />
      <Ellipse x={410} y={14} w={56} h={60} bg="#fef3c7" stroke="#b45309" strokeWidth={8} strokeAlign="outside" />
      <Polygon x={16} y={100} w={80} h={80} points={5} bg="#dcfce7" stroke="#15803d" strokeWidth={6} strokeAlign="outside" />
      <Polygon x={116} y={100} w={80} h={80} points={6} bg="#dcfce7" stroke="#15803d" strokeWidth={6} strokeAlign="inside" />
      <Vector name="VecInside" x={220} y={100} w={74} h={74} bg="#fce7f3" stroke="#be185d" strokeWidth={6} strokeAlign="inside" d="M8 8 L66 8 L66 66 L8 66 Z" />
      <Vector name="VecOutside" x={316} y={100} w={74} h={74} bg="#fce7f3" stroke="#be185d" strokeWidth={6} strokeAlign="outside" d="M8 8 L66 8 L66 66 L8 66 Z" />
      <Vector name="VecMixed" x={408} y={100} w={60} h={74} bg="#ede9fe" stroke="#6d28d9" strokeWidth={5} strokeAlign="inside" d="M4 4 L56 4 L56 42 L4 42 Z" />
      <Frame name="MultiStroke" x={20} y={205} w={200} h={90} bg="#ffffff" rounded={12} strokes={[{ color: '#0ea5e9', weight: 6, align: 'inside' }, { color: '#ef4444', weight: 4, align: 'center', opacity: 0.7 }, { color: '#111827', weight: 4, align: 'outside' }]} />
      <Frame name="GradStroke" x={250} y={205} w={200} h={90} bg="#f8fafc" rounded={10} />`)
  },
  {
    name: 'r2-stroke-caps-joins',
    class: 'scene',
    jsx: frame(`
      <Line x={20} y={30} w={130} h={0} stroke="#111827" strokeWidth={12} strokeCap="none" />
      <Line x={175} y={30} w={130} h={0} stroke="#2563eb" strokeWidth={12} strokeCap="round" />
      <Line x={330} y={30} w={130} h={0} stroke="#dc2626" strokeWidth={12} strokeCap="square" />
      <Line x={20} y={70} w={200} h={0} stroke="#0f766e" strokeWidth={6} strokeDash={[16, 8]} strokeCap="round" />
      <Line x={250} y={70} w={200} h={0} stroke="#7c3aed" strokeWidth={6} strokeDash={[10, 6]} strokeCap="none" />
      <Vector x={20} y={110} w={130} h={80} d="M10 70 L65 10 L120 70" stroke="#111827" strokeWidth={12} strokeJoin="miter" strokeCap="none" />
      <Vector x={175} y={110} w={130} h={80} d="M10 70 L65 10 L120 70" stroke="#2563eb" strokeWidth={12} strokeJoin="round" strokeCap="round" />
      <Vector x={330} y={110} w={130} h={80} d="M10 70 L65 10 L120 70" stroke="#dc2626" strokeWidth={12} strokeJoin="bevel" strokeCap="square" />
      <Rectangle x={20} y={215} w={130} h={80} bg="#ffffff" stroke="#0f172a" strokeWidth={10} strokeJoin="miter" />
      <Rectangle x={175} y={215} w={130} h={80} bg="#ffffff" stroke="#0284c7" strokeWidth={10} strokeJoin="round" />
      <Rectangle x={330} y={215} w={130} h={80} bg="#ffffff" stroke="#b91c1c" strokeWidth={10} strokeJoin="bevel" />`)
  },
  {
    name: 'r2-stroke-dashes',
    class: 'scene',
    jsx: frame(`
      <Rectangle x={16} y={16} w={100} h={72} bg="#ffffff" stroke="#1d4ed8" strokeWidth={5} strokeAlign="inside" strokeDash={[12, 6]} />
      <Rectangle x={132} y={16} w={100} h={72} bg="#ffffff" stroke="#1d4ed8" strokeWidth={5} strokeAlign="center" rounded={16} strokeDash={[10, 6]} />
      <Rectangle x={248} y={16} w={100} h={72} bg="#ffffff" stroke="#1d4ed8" strokeWidth={5} strokeAlign="outside" rounded={16} strokeDash={[10, 6]} />
      <Rectangle x={364} y={16} w={100} h={72} bg="#ffffff" stroke="#b91c1c" strokeWidth={10} strokeAlign="inside" rounded={6} strokeDash={[8, 6]} />
      <Rectangle x={16} y={114} w={100} h={72} bg="#ffffff" stroke="#0f766e" strokeWidth={6} strokeAlign="inside" rounded={14} strokeCap="round" strokeDash={[12, 10]} />
      <Rectangle x={132} y={114} w={100} h={72} bg="#ffffff" stroke="#0f766e" strokeWidth={6} strokeAlign="outside" rounded={14} cornerSmoothing={0.6} strokeCap="square" strokeDash={[12, 10]} />
      <Rectangle x={248} y={114} w={100} h={72} bg="#ffffff" stroke="#7c3aed" strokeWidth={6} strokeAlign="center" strokeJoin="bevel" strokeDash={[12, 8]} />
      <Ellipse x={364} y={114} w={100} h={72} bg="#fef9c3" stroke="#a16207" strokeWidth={4} strokeDash={[10, 4, 2]} />
      <Vector x={20} y={214} w={200} h={84} d="M0 70 Q100 0 200 70" stroke="#111827" strokeWidth={6} strokeCap="round" strokeDash={[14, 8]} />
      <Vector x={250} y={214} w={210} h={84} d="M0 40 L70 10 L140 70 L210 30" stroke="#be123c" strokeWidth={5} strokeDash={[8, 4, 3]} />`)
  },
  {
    name: 'r2-stroke-sides',
    class: 'scene',
    jsx: frame(`
      <Frame name="SidesInside" x={20} y={20} w={120} h={80} bg="#f1f5f9" rounded={12} stroke="#1d4ed8" strokeAlign="inside" strokeWeights={{ top: 2, right: 6, bottom: 10, left: 4 }} />
      <Frame name="SidesCenter" x={180} y={20} w={120} h={80} bg="#f1f5f9" rounded={12} stroke="#0f766e" strokeAlign="center" strokeWeights={{ top: 8, right: 0, bottom: 4, left: 12 }} />
      <Frame name="SidesOutside" x={340} y={20} w={120} h={80} bg="#f1f5f9" rounded={14} stroke="#be123c" strokeAlign="outside" strokeWeights={{ top: 4, right: 8, bottom: 12, left: 6 }} />
      <Frame name="SidesCollapsed" x={20} y={135} w={40} h={40} bg="#fef3c7" rounded={6} stroke="#92400e" strokeAlign="inside" strokeWeights={{ top: 24, right: 24, bottom: 24, left: 24 }} />
      <Frame name="SidesDashFlat" x={95} y={135} w={160} h={80} bg="#ffffff" rounded={14} stroke="#4338ca" strokeAlign="center" strokeDash={[10, 6]} strokeWeights={{ top: 3, right: 7, bottom: 5, left: 9 }} />
      <Frame name="SidesDashRound" x={290} y={135} w={160} h={80} bg="#ffffff" stroke="#0369a1" strokeAlign="inside" strokeCap="round" strokeDash={[10, 8]} strokeWeights={{ top: 4, right: 8, bottom: 6, left: 2 }} />
      <Frame name="SidesDashOut" x={95} y={240} w={160} h={56} bg="#ffffff" stroke="#b45309" strokeAlign="outside" strokeCap="square" strokeDash={[8, 8]} strokeWeights={{ top: 6, right: 4, bottom: 8, left: 4 }} />`)
  },
  {
    name: 'r2-stroke-arrows-geometry',
    class: 'scene',
    jsx: frame(`
      <Vector name="ArrowLines" x={20} y={24} w={180} h={24} d="M0 12 L180 12" stroke="#111827" strokeWidth={4} />
      <Vector name="ArrowCircle" x={20} y={64} w={180} h={24} d="M0 12 L180 12" stroke="#2563eb" strokeWidth={4} />
      <Vector name="ArrowEquil" x={20} y={104} w={180} h={24} d="M0 12 L180 12" stroke="#dc2626" strokeWidth={4} />
      <Vector name="ArrowTri" x={20} y={144} w={180} h={24} d="M0 12 L180 12" stroke="#059669" strokeWidth={4} />
      <Vector name="ArrowDiamond" x={20} y={184} w={180} h={24} d="M0 12 L180 12" stroke="#7c3aed" strokeWidth={4} />
      <Line name="LineArrow" x={20} y={240} w={180} h={30} stroke="#b45309" strokeWidth={5} />
      <Vector name="StrokeGeomCenter" x={240} y={20} w={100} h={80} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={6} strokeAlign="center" d="M10 10 L90 10 L90 70 L10 70 Z" />
      <Vector name="StrokeGeomInside" x={360} y={20} w={100} h={80} bg="#dcfce7" stroke="#15803d" strokeWidth={6} strokeAlign="inside" d="M10 10 L90 10 L90 70 L10 70 Z" />
      <Vector name="StrokeGeomOutside" x={240} y={120} w={100} h={80} bg="#fce7f3" stroke="#be185d" strokeWidth={6} strokeAlign="outside" d="M10 10 L90 10 L90 70 L10 70 Z" />
      <Text name="TextStrokeGeom" x={240} y={230} size={32} weight={700} color="#0f172a">SG</Text>`)
  },
  // Slice R3: geometry (polygons, stars, arcs, vector networks, fill geometry blobs, smooth corners).
  {
    name: 'r3-polygons-stars',
    class: 'scene',
    jsx: frame(`
      <Polygon x={16} y={16} w={96} h={96} points={3} bg="#ef4444" rounded={8} />
      <Polygon x={128} y={16} w={96} h={96} points={5} bg="#3b82f6" rounded={12} cornerSmoothing={0.6} />
      <Polygon x={240} y={16} w={96} h={96} points={8} bg="#10b981" />
      <Star x={352} y={16} w={110} h={110} points={5} innerRadius={0.38} bg="#f59e0b" rounded={6} />
      <Star x={16} y={136} w={110} h={110} points={12} innerRadius={0.75} bg="#8b5cf6" />
      <Star x={140} y={136} w={96} h={96} points={4} innerRadius={0.25} bg="#ec4899" />
      <Shape kind="database" x={260} y={140} w={90} h={110} bg="#dbeafe" stroke="#1d4ed8" strokeWidth={3}>DB</Shape>
      <Shape kind="diamond" x={366} y={140} w={98} h={110} bg="#fef3c7" stroke="#b45309" strokeWidth={3}>Yes</Shape>`)
  },
  {
    name: 'r3-arcs-ellipses',
    class: 'scene',
    jsx: frame(`
      <Ellipse x={20} y={20} w={100} h={100} bg="#0ea5e9" />
      <Ellipse x={140} y={20} w={140} h={90} bg="#f43f5e" startAngle={-30} endAngle={210} />
      <Ellipse x={300} y={20} w={110} h={110} bg="#22c55e" innerRadius={0.55} />
      <Ellipse x={20} y={160} w={120} h={120} bg="#a855f7" startAngle={20} endAngle={290} innerRadius={0.45} />
      <Ellipse x={165} y={160} w={120} h={120} bg="#eab308" startAngle={90} endAngle={360} innerRadius={0.7} stroke="#713f12" strokeWidth={4} />
      <Ellipse name="EllipseBlob" x={320} y={160} w={130} h={130} bg="#0f172a" />`)
  },
  {
    name: 'r3-vectors-blobs',
    class: 'scene',
    jsx: frame(`
      <Vector x={16} y={16} w={110} h={110} d="M10 10 L100 10 L100 100 L10 100 Z M32 32 L78 32 L78 78 L32 78 Z" fillRule="evenodd" bg="#1e293b" />
      <Vector x={140} y={16} w={110} h={110} d="M10 10 L100 10 L100 100 L10 100 Z M32 32 L78 32 L78 78 L32 78 Z" fillRule="nonzero" bg="#2563eb" />
      <Vector x={264} y={16} w={100} h={100} d="M10 90 L50 10 L90 90 Z" rounded={14} bg="#16a34a" />
      <Vector name="MultiStyleBlob" x={376} y={16} w={90} h={110} bg="#9333ea" />
      <Rectangle x={16} y={155} w={130} h={130} bg="#f97316" rounded={32} cornerSmoothing={0.8} />
      <Rectangle x={166} y={155} w={130} h={130} bg="#06b6d4" roundedTL={44} roundedTR={12} roundedBR={36} roundedBL={0} cornerSmoothing={0.6} />
      <Vector name="MultiRegionNet" x={320} y={155} w={140} h={130} bg="#be123c" stroke="#111827" strokeWidth={3} />`)
  },
  // Slice R4: paints (gradients, diamond SkSL, mesh, image modes/filters, patterns, noise, texture).
  {
    name: 'r4-gradients',
    class: 'scene',
    jsx: frame(`
      <Frame x={16} y={16} w={140} h={130} rounded={10} fills={[linearGradient([['#3b82f6', 0], ['#ec4899', 0.5], ['#f59e0b', 1]], { transform: [[0.7, 0.7, 0], [-0.7, 0.7, 0.5]] })]} />
      <Frame x={170} y={16} w={140} h={130} rounded={10} fills={[radialGradient([['#fef08a', 0], ['#f97316', 0.5], ['#7c2d12', 1]], { transform: [[1.2, 0, -0.1], [0, 0.8, 0.1]] })]} />
      <Frame x={324} y={16} w={140} h={130} rounded={10} fills={[angularGradient([['#ef4444', 0], ['#eab308', 0.25], ['#22c55e', 0.5], ['#3b82f6', 0.75], ['#ef4444', 1]])]} />
      <Frame x={16} y={166} w={140} h={130} rounded={10} fills={[diamondGradient([['#ffffff', 0], ['#0ea5e9', 0.5], ['#0f172a', 1]], { transform: [[0.8, 0.2, 0.1], [-0.2, 0.8, 0.1]] })]} />
      <Frame name="MeshFill" x={170} y={166} w={140} h={130} rounded={10} bg="#cccccc" />
      <Frame name="MeshStroke" x={324} y={166} w={140} h={130} rounded={10} bg="#f8fafc" />`)
  },
  {
    name: 'r4-images-modes',
    class: 'scene',
    jsx: frame(`
      <Frame name="ImgFill" x={16} y={16} w={140} h={130} rounded={10} bg="#e2e8f0" />
      <Frame name="ImgFit" x={170} y={16} w={140} h={130} bg="#e2e8f0" />
      <Frame name="ImgTile" x={324} y={16} w={140} h={130} bg="#e2e8f0" />
      <Frame name="ImgCrop" x={16} y={166} w={140} h={130} rounded={8} bg="#e2e8f0" />
      <Frame name="ImgExact" x={170} y={166} w={128} h={128} bg="#e2e8f0" />
      <Frame name="ImgStroke" x={324} y={166} w={140} h={130} rounded={12} bg="#ffffff" />`)
  },
  {
    name: 'r4-images-filters',
    class: 'scene',
    jsx: frame(`
      <Frame name="FiltWarm" x={16} y={16} w={216} h={136} rounded={8} bg="#cccccc" />
      <Frame name="FiltCool" x={248} y={16} w={216} h={136} rounded={8} bg="#cccccc" />
      <Frame name="FiltContrastPos" x={16} y={168} w={216} h={136} rounded={8} bg="#cccccc" />
      <Frame name="FiltContrastNeg" x={248} y={168} w={216} h={136} rounded={8} bg="#cccccc" />`)
  },
  {
    name: 'r4-patterns-noise-texture',
    class: 'scene',
    jsx: frame(`
      <Frame name="PatSrc" x={12} y={12} w={24} h={24} bg="#3b82f6" rounded={6}>
        <Ellipse x={6} y={6} w={12} h={12} bg="#facc15" />
      </Frame>
      <Frame name="PatRect" x={48} y={12} w={128} h={92} rounded={8} bg="#e2e8f0" />
      <Frame name="PatHexH" x={190} y={12} w={128} h={92} rounded={8} bg="#e2e8f0" />
      <Frame name="PatHexV" x={332} y={12} w={132} h={92} rounded={8} bg="#e2e8f0" />
      <Frame name="NoiseFillMono" x={16} y={118} w={104} h={84} rounded={8} bg="#f1f5f9" />
      <Frame name="NoiseFillDuo" x={132} y={118} w={104} h={84} rounded={8} bg="#f1f5f9" />
      <Frame name="NoiseFillMulti" x={248} y={118} w={104} h={84} rounded={8} bg="#f1f5f9" />
      <Frame name="NoiseEffDuo" x={364} y={118} w={100} h={84} rounded={8} bg="#2563eb" />
      <Frame name="TexClip" x={16} y={216} w={140} h={88} rounded={12} bg="#10b981" />
      <Frame name="TexNoClip" x={176} y={216} w={140} h={88} rounded={12} bg="#f59e0b" />
      <Frame name="NoiseEffMulti" x={336} y={216} w={128} h={88} rounded={12} bg="#0f172a" />`)
  },
  // Slice R5: effects (shadows with spread/knockout/ring/container, blurs, shaders, all blend modes, masks).
  {
    name: 'r5-shadows-spread',
    class: 'scene',
    jsx: frame(`
      <Frame x={20} y={20} w={92} h={64} bg="#ffffff" rounded={10} effects={[dropShadow({ x: 4, y: 6, radius: 10, spread: 6, color: '#1d4ed880' })]} />
      <Frame x={134} y={20} w={92} h={64} bg="#ffffff" rounded={10} effects={[dropShadow({ x: 0, y: 8, radius: 12, spread: -4, color: '#00000090' })]} />
      <Frame x={248} y={20} w={92} h={64} bg="#e0f2fe80" rounded={10} effects={[dropShadow({ x: 8, y: 8, radius: 0, spread: 4, color: '#ef4444', showShadowBehindNode: false })]} />
      <Frame x={362} y={20} w={92} h={64} rounded={10} stroke="#0f766e" strokeWidth={6} strokeAlign="outside" effects={[dropShadow({ x: 4, y: 6, radius: 8, spread: 2, color: '#0f172a80' })]} />
      <Frame x={20} y={118} w={92} h={64} bg="#f8fafc" rounded={10} stroke="#7c3aed" strokeWidth={6} strokeAlign="outside" effects={[dropShadow({ x: 4, y: 6, radius: 8, spread: 2, color: '#7c3aed90' })]} />
      <Frame x={134} y={118} w={92} h={64} bg="#fef3c7" rounded={12} effects={[innerShadow({ x: 4, y: 4, radius: 8, spread: 5, color: '#92400e90' })]} />
      <Frame x={248} y={118} w={92} h={64} bg="#dcfce7" rounded={12} effects={[innerShadow({ x: -4, y: -4, radius: 10, spread: -2, color: '#14532d90', blendMode: 'MULTIPLY' })]} />
      <Text x={362} y={128} size={28} weight={800} color="#1e293b" effects={[dropShadow({ x: 2, y: 3, radius: 4, color: '#00000060' }), innerShadow({ x: 1, y: 2, radius: 3, color: '#ffffff90' })]}>Hi</Text>
      <Group x={24} y={214} w={190} h={84} effects={[dropShadow({ x: 5, y: 5, radius: 10, color: '#00000060' })]}>
        <Rectangle x={0} y={8} w={70} h={56} bg="#3b82f6" rounded={8} />
        <Ellipse x={100} y={8} w={64} h={64} bg="#f43f5e" />
      </Group>
      <Frame x={250} y={214} w={200} h={84} bg="#e2e8f0" rounded={10} effects={[innerShadow({ x: 0, y: 6, radius: 10, color: '#0f172a70' })]}>
        <Rectangle x={16} y={16} w={60} h={50} bg="#10b981" rounded={6} />
        <Ellipse x={100} y={16} w={56} h={50} bg="#f59e0b" />
      </Frame>`)
  },
  {
    name: 'r5-blurs-shaders',
    class: 'scene',
    jsx: frame(`
      <Frame x={0} y={0} w={480} h={320} fills={[linearGradient([['#0ea5e9', 0], ['#f43f5e', 0.5], ['#facc15', 1]])]} />
      <Rectangle x={20} y={20} w={100} h={90} bg="#1e293b" rounded={12} effects={[layerBlur(6)]} />
      <Ellipse x={140} y={20} w={100} h={90} bg="#ffffff" effects={[foregroundBlur(10)]} />
      <Frame x={260} y={20} w={200} h={90} bg="#ffffff40" rounded={18} effects={[backgroundBlur(16)]} />
      <Frame x={20} y={140} w={200} h={150} rounded={12} fills={[shaderSource('void main() { vec2 uv = gl_FragCoord.xy / vec2(200.0, 150.0); gl_FragColor = vec4(uv.x, uv.y, 0.65, 1.0); }')]} />
      <Frame name="ShaderEffectHost" x={250} y={140} w={200} h={150} rounded={12} bg="#ef4444">
        <Ellipse x={20} y={20} w={80} h={80} bg="#22c55e" />
        <Rectangle x={95} y={55} w={85} h={75} bg="#3b82f6" rounded={10} />
      </Frame>`)
  },
  {
    name: 'r5-blend-modes',
    class: 'scene',
    jsx: frame(`
      <Frame x={0} y={0} w={480} h={320} fills={[linearGradient([['#ef4444', 0], ['#eab308', 0.33], ['#22c55e', 0.66], ['#3b82f6', 1]])]} />
      <Rectangle x={12} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="NORMAL" />
      <Rectangle x={88} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="DARKEN" />
      <Rectangle x={164} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="MULTIPLY" />
      <Rectangle x={240} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="LINEAR_BURN" />
      <Rectangle x={316} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="COLOR_BURN" />
      <Rectangle x={392} y={14} w={68} h={84} bg="#7c3aed" opacity={0.8} blendMode="LIGHTEN" />
      <Rectangle x={12} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="SCREEN" />
      <Rectangle x={88} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="LINEAR_DODGE" />
      <Rectangle x={164} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="COLOR_DODGE" />
      <Rectangle x={240} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="OVERLAY" />
      <Rectangle x={316} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="SOFT_LIGHT" />
      <Rectangle x={392} y={114} w={68} h={84} bg="#f97316" opacity={0.8} blendMode="HARD_LIGHT" />
      <Rectangle x={12} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="DIFFERENCE" />
      <Rectangle x={88} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="EXCLUSION" />
      <Rectangle x={164} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="HUE" />
      <Rectangle x={240} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="SATURATION" />
      <Rectangle x={316} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="COLOR" />
      <Rectangle x={392} y={214} w={68} h={84} bg="#06b6d4" opacity={0.8} blendMode="LUMINOSITY" />`)
  },
  {
    name: 'r5-masks',
    class: 'scene',
    jsx: frame(`
      <Group x={16} y={16} w={136} h={136}>
        <Ellipse name="MaskAlpha" x={0} y={0} w={120} h={120} mask fills={[linearGradient([['#000000', 0], ['#00000000', 1]])]} />
        <Rectangle x={0} y={0} w={136} h={136} bg="#2563eb" />
        <Star x={20} y={20} w={90} h={90} points={5} innerRadius={0.4} bg="#facc15" />
      </Group>
      <Group x={172} y={16} w={136} h={136}>
        <Star name="MaskVector" x={0} y={0} w={128} h={128} points={6} innerRadius={0.45} bg="#00000040" mask />
        <Rectangle x={0} y={0} w={136} h={136} fills={[linearGradient([['#ef4444', 0], ['#22c55e', 1]])]} />
      </Group>
      <Group x={328} y={16} w={136} h={136}>
        <Rectangle name="MaskLuma" x={0} y={0} w={136} h={136} rounded={16} opacity={0.75} mask fills={[linearGradient([['#ffffff', 0], ['#000000', 1]])]} />
        <Rectangle x={0} y={0} w={136} h={136} bg="#9333ea" />
        <Ellipse x={24} y={24} w={88} h={88} bg="#f97316" />
      </Group>
      <Group x={16} y={172} w={200} h={130}>
        <Ellipse name="MaskBlur" x={20} y={10} w={160} h={110} bg="#000000" opacity={0.85} blur={8} mask />
        <Rectangle x={0} y={0} w={200} h={130} fills={[linearGradient([['#06b6d4', 0], ['#ec4899', 1]])]} />
      </Group>
      <Group x={244} y={172} w={220} h={130}>
        <Ellipse name="MaskMultiA" x={10} y={15} w={100} h={100} bg="#000000" mask />
        <Rectangle name="MaskMultiB" x={95} y={15} w={110} h={100} rounded={12} bg="#00000080" mask />
        <Rectangle x={0} y={0} w={220} h={130} bg="#10b981" />
      </Group>`)
  },
  // Slice R6: text (alignments, truncation, leading trim, lists, decorations, emoji/keycaps, saved/path text).
  {
    name: 'r6-text-align-layout',
    class: 'scene',
    jsx: frame(`
      <Text x={16} y={12} w={210} h={52} size={13} textAlign="left" textAlignVertical="top" color="#0f172a">Left top aligned text block with two lines.</Text>
      <Text x={250} y={12} w={210} h={52} size={13} textAlign="center" textAlignVertical="center" color="#1d4ed8">Center middle aligned text block.</Text>
      <Text x={16} y={76} w={210} h={52} size={13} textAlign="right" textAlignVertical="bottom" color="#b91c1c">Right bottom aligned text block.</Text>
      <Text x={250} y={76} w={210} h={52} size={12} textAlign="justified" color="#0f766e">Justified paragraph text spreads across the full box width cleanly on lines.</Text>
      <Text name="TruncText" x={16} y={144} w={210} h={36} size={13} maxLines={2} truncate color="#334155">This long paragraph truncates with an ellipsis after two lines so the truncation branch runs.</Text>
      <Text name="CapTrimText" x={250} y={144} w={210} h={40} size={22} weight={700} color="#7c3aed">CAP HEIGHT</Text>
      <Text x={16} y={196} w={210} size={13} color="#111827">Plain <Span weight={700} color="#dc2626">bold red</Span> and <Span italic size={15} color="#2563eb">italic</Span> runs.</Text>
      <Text x={250} y={196} w={210} size={13} color="#111827" paragraphSpacing={4}>
        <Paragraph list="unordered" level={1}>Bullet item one</Paragraph>
        <Paragraph list="ordered" level={1}>Ordered item two</Paragraph>
      </Text>`)
  },
  {
    name: 'r6-text-decorations',
    class: 'scene',
    jsx: frame(`
      <Text x={20} y={16} size={22} textDecoration="underline" textDecorationStyle="solid" textDecorationSkipInk={true} color="#111827">Skipping gjpqy ink solid</Text>
      <Text x={20} y={56} size={22} textDecoration="underline" textDecorationStyle="solid" textDecorationSkipInk={false} textDecorationColor="#dc2626" textDecorationThickness={3} textUnderlineOffset={4} color="#1e293b">No skip gjpqy thick red</Text>
      <Text x={20} y={102} size={22} textDecoration="underline" textDecorationStyle="dotted" textDecorationColor="#2563eb" color="#0f172a">Dotted gjpqy underline</Text>
      <Text x={20} y={148} size={22} textDecoration="underline" textDecorationStyle="wavy" textDecorationColor="#16a34a" color="#0f172a">Wavy gjpqy underline</Text>
      <Text x={20} y={194} size={22} textDecoration="strikethrough" color="#7c3aed">Strikethrough line text</Text>
      <Text x={20} y={240} size={16} textCase="upper" color="#0f766e">upper case text</Text>
      <Text x={220} y={240} size={16} textCase="title" color="#b45309">title case words</Text>
      <Text x={20} y={272} size={16} textCase="lower" color="#be185d">LOWER CASE TEXT</Text>`)
  },
  {
    name: 'r6-text-emoji-complex',
    class: 'scene',
    jsx: frame(`
      <Text x={20} y={20} size={28} color="#0f172a">Hello 🎨 🚀 ✨</Text>
      <Text x={20} y={76} size={28} color="#1d4ed8">Keycap 1\uFE0F\u20E3 2\uFE0F\u20E3</Text>
      <Text x={20} y={136} size={36} weight={800} fills={[linearGradient([['#ec4899', 0], ['#8b5cf6', 0.5], ['#06b6d4', 1]])]}>Gradient Glyph</Text>
      <Text x={20} y={204} size={36} weight={800} color="#fef08a" stroke="#1e293b" strokeWidth={2}>Stroked Text</Text>`)
  },
  {
    name: 'r6-text-saved-path',
    class: 'scene',
    jsx: frame(`
      <Text name="SavedGlyphs" x={20} y={20} w={200} h={90} size={40} color="#1d4ed8" textDecoration="underline">AB</Text>
      <Text name="PathText" x={240} y={20} w={220} h={130} size={36} color="#be123c">ABC</Text>
      <Text name="ReflowedPathText" x={40} y={165} w={400} h={130} size={44} color="#fef08a" stroke="#0f172a" strokeWidth={4}>XY</Text>`)
  },
  // Slice R7: booleans, sections, component sets, stickies, connectors.
  {
    name: 'r7-booleans',
    class: 'scene',
    jsx: frame(`
      <Frame name="BoolUnionHost" x={20} y={20} w={100} h={100} />
      <Frame name="BoolSubHost" x={135} y={20} w={100} h={100} />
      <Frame name="BoolIntHost" x={250} y={20} w={100} h={100} />
      <Frame name="BoolExclHost" x={365} y={20} w={100} h={100} />
      <Frame name="BoolRoundedHost" x={20} y={160} w={200} h={130} />
      <Frame name="BoolShadowHost" x={250} y={160} w={200} h={130} />`)
  },
  {
    name: 'r7-sections-components',
    class: 'scene',
    jsx: frame(`
      <Section x={16} y={16} w={200} h={130} bg="#f1f5f9" stroke="#64748b" strokeWidth={2} rounded={10}>
        <Rectangle x={16} y={16} w={72} h={48} bg="#3b82f6" rounded={6} />
        <Ellipse x={108} y={32} w={68} h={68} bg="#f97316" />
      </Section>
      <ComponentSet x={236} y={16} w={228} h={130} bg="#faf5ff" stroke="#9333ea" strokeWidth={2} strokeDash={[8, 4]} rounded={10}>
        <Component name="BtnPrimary" x={14} y={20} w={92} h={40} bg="#2563eb" rounded={8} flex="row" items="center" justify="center">
          <Text size={13} weight={600} color="#ffffff">Primary</Text>
        </Component>
        <Component name="BtnGhost" x={120} y={20} w={92} h={40} bg="#ffffff" stroke="#cbd5e1" strokeWidth={1} rounded={8} flex="row" items="center" justify="center">
          <Text size={13} weight={600} color="#0f172a">Ghost</Text>
        </Component>
      </ComponentSet>
      <Instance of="BtnPrimary" x={16} y={180} />
      <Instance of="BtnGhost" x={140} y={180} />`)
  },
  {
    name: 'r7-stickies-connectors',
    class: 'scene',
    jsx: frame(`
      <Sticky name="NoteA" x={16} y={20} color="yellow" author="Alex" scale={0.55}>Review strokes</Sticky>
      <Shape name="BoxA" kind="rounded-rectangle" x={180} y={30} w={110} h={64} bg="#dbeafe" stroke="#1d4ed8" strokeWidth={2}>Start</Shape>
      <Shape name="BoxB" kind="ellipse" x={340} y={190} w={110} h={64} bg="#dcfce7" stroke="#15803d" strokeWidth={2}>Done</Shape>
      <Connector from="BoxA" to="BoxB" line="elbowed" stroke="#0f172a" strokeWidth={3} startCap="circle-filled" endCap="triangle-filled" />`)
  },
  // Slice R10 (capturable subset): layout grids drawn inside renderSceneToCanvas.
  {
    name: 'r10-layout-grids',
    class: 'scene',
    jsx: frame(`
      <Frame name="GridCols" x={16} y={16} w={216} h={136} bg="#f8fafc" stroke="#cbd5e1" strokeWidth={1} />
      <Frame name="GridRows" x={248} y={16} w={216} h={136} bg="#f8fafc" stroke="#cbd5e1" strokeWidth={1} />
      <Frame name="GridSquare" x={16} y={168} w={216} h={136} bg="#f8fafc" stroke="#cbd5e1" strokeWidth={1} />
      <Frame name="GridMixed" x={248} y={168} w={216} h={136} bg="#f8fafc" stroke="#cbd5e1" strokeWidth={1} />`)
  }
]

export const IMAGE_SETUP: Record<
  string,
  {
    file: string
    mode: 'FILL' | 'FIT' | 'TILE' | 'CROP'
    filters?: ImageFilters
    scale?: number
    imageTransform?: GradientTransform
    targetName?: string
  }
> = {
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

interface MultiImageEntry {
  targetName: string
  file: string
  mode: 'FILL' | 'FIT' | 'TILE' | 'CROP'
  filters?: ImageFilters
  scale?: number
  imageTransform?: GradientTransform
  asStroke?: boolean
}

const MULTI_IMAGE_SETUP: Record<string, MultiImageEntry[]> = {
  'r4-images-modes': [
    { targetName: 'ImgFill', file: 'tests/fixtures/pen-oracles/apjeC.png', mode: 'FILL' },
    { targetName: 'ImgFit', file: 'tests/fixtures/vectorize/pilot_avatar.png', mode: 'FIT' },
    { targetName: 'ImgTile', file: 'tests/fixtures/vectorize/euro_shield.png', mode: 'TILE', scale: 0.35 },
    {
      targetName: 'ImgCrop',
      file: 'tests/fixtures/pen-oracles/VuLq8.png',
      mode: 'CROP',
      imageTransform: { m00: 0.6, m01: 0, m02: 0.2, m10: 0, m11: 0.6, m12: 0.2 }
    },
    { targetName: 'ImgExact', file: 'tests/fixtures/vectorize/sander_test_01.png', mode: 'FILL' },
    { targetName: 'ImgStroke', file: 'tests/fixtures/pen-oracles/apjeC.png', mode: 'FILL', asStroke: true }
  ],
  'r4-images-filters': [
    {
      targetName: 'FiltWarm',
      file: 'tests/fixtures/pen-oracles/VuLq8.png',
      mode: 'FILL',
      filters: { exposure: 0.4, temperature: 0.6, tint: 0.3, saturation: 0.5 }
    },
    {
      targetName: 'FiltCool',
      file: 'tests/fixtures/pen-oracles/VuLq8.png',
      mode: 'FILL',
      filters: { exposure: -0.35, temperature: -0.6, tint: -0.4, saturation: -0.5 }
    },
    {
      targetName: 'FiltContrastPos',
      file: 'tests/fixtures/pen-oracles/VuLq8.png',
      mode: 'FILL',
      filters: { contrast: 0.7, highlights: 0.6, shadows: -0.5 }
    },
    {
      targetName: 'FiltContrastNeg',
      file: 'tests/fixtures/pen-oracles/VuLq8.png',
      mode: 'FILL',
      filters: { contrast: -0.6, highlights: -0.5, shadows: 0.6 }
    }
  ]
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
  const multiImages = MULTI_IMAGE_SETUP[name]
  if (multiImages) {
    for (const entry of multiImages) {
      const bytes = new Uint8Array(await readFile(join(REPO, entry.file)))
      const hash = createHash('sha1').update(bytes).digest('hex')
      graph.images.set(hash, bytes)
      const target = findNodeByName(graph, entry.targetName)
      if (entry.asStroke) {
        graph.updateNode(target.id, {
          strokes: [
            {
              type: 'IMAGE',
              color: { r: 0, g: 0, b: 0, a: 1 },
              opacity: 1,
              visible: true,
              weight: 12,
              align: 'INSIDE',
              imageHash: hash,
              imageScaleMode: entry.mode,
              ...(entry.scale !== undefined ? { scale: entry.scale } : {}),
              ...(entry.imageTransform ? { imageTransform: entry.imageTransform } : {}),
              ...(entry.filters ? { filters: entry.filters } : {})
            }
          ]
        })
      } else {
        graph.updateNode(target.id, {
          fills: [
            {
              type: 'IMAGE',
              color: { r: 0, g: 0, b: 0, a: 1 },
              opacity: 1,
              visible: true,
              imageHash: hash,
              imageScaleMode: entry.mode,
              ...(entry.scale !== undefined ? { scale: entry.scale } : {}),
              ...(entry.imageTransform ? { imageTransform: entry.imageTransform } : {}),
              ...(entry.filters ? { filters: entry.filters } : {})
            }
          ]
        })
      }
    }
  }
  const setup = GRAPH_SETUP[name]
  if (setup) setup(graph)
  await measureDocumentText(graph)
  return graph
}

function findNodeByName(graph: SceneGraphType, name: string): SceneNode {
  const found = [...graph.nodes.values()].find((node: SceneNode) => node.name === name)
  if (!found) throw new Error(`fixture node not found: ${name}`)
  return found
}

type BlobCmd =
  | { op: 'M' | 'L'; x: number; y: number }
  | { op: 'Q'; x1: number; y1: number; x: number; y: number }
  | { op: 'C'; x1: number; y1: number; x2: number; y2: number; x: number; y: number }
  | { op: 'Z' }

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

function rectBlob(x: number, y: number, w: number, h: number): Uint8Array {
  return encodeBlob([
    { op: 'M', x, y },
    { op: 'L', x: x + w, y },
    { op: 'L', x: x + w, y: y + h },
    { op: 'L', x, y: y + h },
    { op: 'Z' }
  ])
}

function makeMeshFill(): Fill {
  return {
    type: 'MESH',
    color: { r: 0, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true,
    meshColumns: 2,
    meshRows: 2,
    meshPoints: [
      { position: { x: 0, y: 0 }, color: { r: 0.94, g: 0.27, b: 0.27, a: 1 } },
      { position: { x: 0.5, y: 0 }, color: { r: 0.96, g: 0.62, b: 0.04, a: 1 } },
      { position: { x: 1, y: 0 }, color: { r: 0.13, g: 0.77, b: 0.37, a: 1 } },
      { position: { x: 0, y: 0.5 }, color: { r: 0.55, g: 0.36, b: 0.96, a: 1 } },
      { position: { x: 0.5, y: 0.5 }, color: { r: 1, g: 1, b: 1, a: 1 } },
      { position: { x: 1, y: 0.5 }, color: { r: 0.02, g: 0.71, b: 0.83, a: 1 } },
      { position: { x: 0, y: 1 }, color: { r: 0.12, g: 0.25, b: 0.69, a: 1 } },
      { position: { x: 0.5, y: 1 }, color: { r: 0.93, g: 0.28, b: 0.6, a: 1 } },
      { position: { x: 1, y: 1 }, color: { r: 0.06, g: 0.09, b: 0.16, a: 1 } }
    ]
  }
}

function addBooleanPair(
  graph: SceneGraphType,
  hostName: string,
  op: 'UNION' | 'SUBTRACT' | 'INTERSECT' | 'EXCLUDE',
  opts: {
    fill: { r: number; g: number; b: number; a: number }
    strokeAlign?: 'INSIDE' | 'CENTER' | 'OUTSIDE'
    cornerRadius?: number
    withShadows?: boolean
  }
): void {
  const host = findNodeByName(graph, hostName)
  const boolNode = graph.createNode('BOOLEAN_OPERATION', host.id, {
    name: `Bool_${op}`,
    x: 0,
    y: 0,
    width: host.width,
    height: host.height,
    booleanOperation: op,
    cornerRadius: opts.cornerRadius ?? 0,
    fills: [{ type: 'SOLID', color: opts.fill, opacity: 1, visible: true }],
    strokes: opts.strokeAlign
      ? [
          {
            type: 'SOLID',
            color: { r: 0.06, g: 0.09, b: 0.16, a: 1 },
            opacity: 1,
            visible: true,
            weight: 4,
            align: opts.strokeAlign
          }
        ]
      : [],
    effects: opts.withShadows
      ? [
          {
            type: 'DROP_SHADOW',
            color: { r: 0, g: 0, b: 0, a: 0.35 },
            offset: { x: 4, y: 6 },
            radius: 8,
            spread: 0,
            visible: true
          },
          {
            type: 'INNER_SHADOW',
            color: { r: 1, g: 1, b: 1, a: 0.6 },
            offset: { x: 2, y: 2 },
            radius: 4,
            spread: 0,
            visible: true
          }
        ]
      : []
  })
  const w = Math.round(host.width * 0.62)
  const h = Math.round(host.height * 0.62)
  graph.createNode('RECTANGLE', boolNode.id, {
    x: 6,
    y: 6,
    width: w,
    height: h,
    fills: [{ type: 'SOLID', color: opts.fill, opacity: 1, visible: true }]
  })
  graph.createNode('ELLIPSE', boolNode.id, {
    x: Math.round(host.width * 0.32),
    y: Math.round(host.height * 0.3),
    width: w,
    height: h,
    fills: [{ type: 'SOLID', color: opts.fill, opacity: 1, visible: true }]
  })
}

const GRAPH_SETUP: Record<string, (graph: SceneGraphType) => void> = {
  'r2-stroke-align': (graph) => {
    const mixed = findNodeByName(graph, 'VecMixed')
    graph.updateNode(mixed.id, {
      vectorNetwork: {
        vertices: [
          { x: 4, y: 4 },
          { x: 56, y: 4 },
          { x: 56, y: 42 },
          { x: 4, y: 42 },
          { x: 4, y: 66 },
          { x: 56, y: 66 }
        ],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 4, end: 5, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2, 3]] }]
      }
    })
    const gradStroke = findNodeByName(graph, 'GradStroke')
    graph.updateNode(gradStroke.id, {
      strokes: [
        {
          type: 'GRADIENT_LINEAR',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          weight: 8,
          align: 'INSIDE',
          blendMode: 'MULTIPLY',
          gradientStops: [
            { position: 0, color: { r: 0.94, g: 0.27, b: 0.27, a: 1 } },
            { position: 1, color: { r: 0.15, g: 0.39, b: 0.92, a: 1 } }
          ],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        }
      ]
    })
  },
  'r2-stroke-arrows-geometry': (graph) => {
    const caps: Array<[string, SceneNode['strokeCap']]> = [
      ['ArrowLines', 'ARROW_LINES'],
      ['ArrowCircle', 'CIRCLE_FILLED'],
      ['ArrowEquil', 'ARROW_EQUILATERAL'],
      ['ArrowTri', 'TRIANGLE_FILLED'],
      ['ArrowDiamond', 'DIAMOND_FILLED'],
      ['LineArrow', 'ARROW_EQUILATERAL']
    ]
    for (const [nodeName, cap] of caps) {
      const node = findNodeByName(graph, nodeName)
      graph.updateNode(node.id, {
        strokeCap: cap,
        strokes: node.strokes.map((s) => ({ ...s, cap }))
      })
    }
    const ringBlob = encodeBlob([
      { op: 'M', x: 6, y: 6 },
      { op: 'L', x: 94, y: 6 },
      { op: 'L', x: 94, y: 74 },
      { op: 'L', x: 6, y: 74 },
      { op: 'Z' },
      { op: 'M', x: 14, y: 14 },
      { op: 'L', x: 86, y: 14 },
      { op: 'L', x: 86, y: 66 },
      { op: 'L', x: 14, y: 66 },
      { op: 'Z' }
    ])
    for (const nodeName of ['StrokeGeomCenter', 'StrokeGeomInside', 'StrokeGeomOutside']) {
      const node = findNodeByName(graph, nodeName)
      graph.updateNode(node.id, {
        fillGeometry: [{ commandsBlob: rectBlob(10, 10, 80, 60), windingRule: 'NONZERO' }],
        strokeGeometry: [{ commandsBlob: ringBlob, windingRule: 'EVENODD' }]
      })
    }
    const textSg = findNodeByName(graph, 'TextStrokeGeom')
    graph.updateNode(textSg.id, {
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0.86, g: 0.15, b: 0.15, a: 1 },
          opacity: 1,
          visible: true,
          weight: 2,
          align: 'OUTSIDE'
        }
      ],
      strokeGeometry: [{ commandsBlob: rectBlob(0, 34, 56, 4), windingRule: 'NONZERO' }]
    })
  },
  'r3-arcs-ellipses': (graph) => {
    const ellipseBlob = findNodeByName(graph, 'EllipseBlob')
    graph.updateNode(ellipseBlob.id, {
      fillGeometry: [
        {
          commandsBlob: encodeBlob([
            { op: 'M', x: 65, y: 5 },
            { op: 'C', x1: 115, y1: 5, x2: 125, y2: 65, x: 65, y: 125 },
            { op: 'C', x1: 5, y1: 65, x2: 15, y2: 5, x: 65, y: 5 },
            { op: 'Z' }
          ]),
          windingRule: 'NONZERO'
        }
      ]
    })
  },
  'r3-vectors-blobs': (graph) => {
    const multiStyle = findNodeByName(graph, 'MultiStyleBlob')
    graph.updateNode(multiStyle.id, {
      fillGeometry: [
        {
          commandsBlob: rectBlob(4, 4, 82, 48),
          windingRule: 'NONZERO',
          fills: [{ type: 'SOLID', color: { r: 0.15, g: 0.39, b: 0.92, a: 1 }, opacity: 1, visible: true }]
        },
        {
          commandsBlob: encodeBlob([
            { op: 'M', x: 45, y: 56 },
            { op: 'Q', x1: 86, y1: 56, x: 86, y: 104 },
            { op: 'L', x: 4, y: 104 },
            { op: 'Z' }
          ]),
          windingRule: 'NONZERO',
          fills: [{ type: 'SOLID', color: { r: 0.96, g: 0.62, b: 0.04, a: 1 }, opacity: 1, visible: true }]
        }
      ]
    })
    const multiRegion = findNodeByName(graph, 'MultiRegionNet')
    graph.updateNode(multiRegion.id, {
      vectorNetwork: {
        vertices: [
          { x: 10, y: 10 },
          { x: 65, y: 10 },
          { x: 65, y: 115 },
          { x: 10, y: 115 },
          { x: 75, y: 20 },
          { x: 130, y: 20 },
          { x: 130, y: 105 },
          { x: 75, y: 105 }
        ],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 10, y: -15 }, tangentEnd: { x: -10, y: -15 } },
          { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 4, end: 5, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 5, end: 6, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 6, end: 7, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 7, end: 4, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: [
          { windingRule: 'NONZERO', loops: [[0, 1, 2, 3]] },
          { windingRule: 'EVENODD', loops: [[4, 5, 6, 7]] }
        ]
      }
    })
  },
  'r4-gradients': (graph) => {
    const meshFill = findNodeByName(graph, 'MeshFill')
    graph.updateNode(meshFill.id, { fills: [makeMeshFill()] })
    const meshStroke = findNodeByName(graph, 'MeshStroke')
    const mesh = makeMeshFill()
    graph.updateNode(meshStroke.id, {
      strokes: [
        {
          ...mesh,
          weight: 10,
          align: 'INSIDE'
        }
      ]
    })
  },
  'r4-patterns-noise-texture': (graph) => {
    const patSrc = findNodeByName(graph, 'PatSrc')
    const patRect = findNodeByName(graph, 'PatRect')
    graph.updateNode(patRect.id, {
      fills: [
        {
          type: 'PATTERN',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          sourceNodeId: patSrc.id,
          scale: 0.75,
          patternTileType: 'RECTANGULAR',
          horizontalAlignment: 'START',
          verticalAlignment: 'START',
          patternSpacing: { x: 0.2, y: 0.2 }
        }
      ]
    })
    const patHexH = findNodeByName(graph, 'PatHexH')
    graph.updateNode(patHexH.id, {
      fills: [
        {
          type: 'PATTERN',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          sourceNodeId: patSrc.id,
          scale: 0.75,
          patternTileType: 'HORIZONTAL_HEXAGONAL',
          horizontalAlignment: 'CENTER',
          verticalAlignment: 'CENTER',
          patternSpacing: { x: 0.25, y: 0.25 }
        }
      ]
    })
    const patHexV = findNodeByName(graph, 'PatHexV')
    graph.updateNode(patHexV.id, {
      fills: [
        {
          type: 'PATTERN',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          sourceNodeId: patSrc.id,
          scale: 0.75,
          patternTileType: 'VERTICAL_HEXAGONAL',
          horizontalAlignment: 'END',
          verticalAlignment: 'END',
          patternSpacing: { x: 0.25, y: 0.25 }
        }
      ]
    })
    const mono = findNodeByName(graph, 'NoiseFillMono')
    graph.updateNode(mono.id, {
      fills: [
        { type: 'SOLID', color: { r: 0.94, g: 0.96, b: 0.99, a: 1 }, opacity: 1, visible: true },
        {
          type: 'NOISE',
          color: { r: 0.12, g: 0.25, b: 0.69, a: 0.8 },
          opacity: 0.9,
          visible: true,
          noiseType: 'MONOTONE',
          noiseSize: { x: 2, y: 2 },
          density: 0.55
        }
      ]
    })
    const duo = findNodeByName(graph, 'NoiseFillDuo')
    graph.updateNode(duo.id, {
      fills: [
        { type: 'SOLID', color: { r: 0.95, g: 0.9, b: 0.98, a: 1 }, opacity: 1, visible: true },
        {
          type: 'NOISE',
          color: { r: 0.55, g: 0.12, b: 0.65, a: 0.85 },
          opacity: 0.85,
          visible: true,
          noiseType: 'DUOTONE',
          noiseSize: { x: 1.5, y: 1.5 },
          density: 0.5
        }
      ]
    })
    const multi = findNodeByName(graph, 'NoiseFillMulti')
    graph.updateNode(multi.id, {
      fills: [
        { type: 'SOLID', color: { r: 0.08, g: 0.1, b: 0.16, a: 1 }, opacity: 1, visible: true },
        {
          type: 'NOISE',
          color: { r: 1, g: 1, b: 1, a: 1 },
          opacity: 0.8,
          visible: true,
          noiseType: 'MULTITONE',
          noiseSize: { x: 2, y: 2 },
          density: 0.6
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'NoiseEffDuo').id, {
      effects: [
        {
          type: 'NOISE',
          color: { r: 1, g: 1, b: 1, a: 0.5 },
          visible: true,
          noise: {
            noiseType: 'DUOTONE',
            secondaryColor: { r: 0, g: 0, b: 0, a: 0.5 },
            noiseSize: { x: 2, y: 2 },
            density: 0.6,
            seed: 7
          }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'TexClip').id, {
      effects: [
        {
          type: 'TEXTURE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          radius: 6,
          visible: true,
          texture: { noiseSize: { x: 14, y: 14 }, clipToShape: true, seed: 3 }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'TexNoClip').id, {
      effects: [
        {
          type: 'TEXTURE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          radius: 8,
          visible: true,
          texture: { noiseSize: { x: 10, y: 10 }, clipToShape: false, seed: 5 }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'NoiseEffMulti').id, {
      effects: [
        {
          type: 'NOISE',
          color: { r: 1, g: 1, b: 1, a: 1 },
          visible: true,
          noise: {
            noiseType: 'MULTITONE',
            opacity: 0.7,
            noiseSize: { x: 1.5, y: 1.5 },
            density: 0.5,
            seed: 11
          }
        }
      ]
    })
  },
  'r5-blurs-shaders': (graph) => {
    const host = findNodeByName(graph, 'ShaderEffectHost')
    graph.updateNode(host.id, {
      effects: [
        {
          type: 'SHADER',
          visible: true,
          source:
            'uniform sampler2D u_obj; // @object\nvoid main() { vec2 uv = gl_FragCoord.xy / vec2(200.0, 150.0); vec4 c = texture2D(u_obj, vec2(uv.x, 1.0 - uv.y)); gl_FragColor = vec4(c.bgr, c.a); }',
          uniforms: {}
        }
      ]
    })
  },
  'r5-masks': (graph) => {
    graph.updateNode(findNodeByName(graph, 'MaskAlpha').id, { maskType: 'ALPHA' })
    graph.updateNode(findNodeByName(graph, 'MaskVector').id, { maskType: 'VECTOR' })
    graph.updateNode(findNodeByName(graph, 'MaskLuma').id, { maskType: 'LUMINANCE' })
    graph.updateNode(findNodeByName(graph, 'MaskBlur').id, { maskType: 'ALPHA' })
    graph.updateNode(findNodeByName(graph, 'MaskMultiA').id, { maskType: 'VECTOR' })
    graph.updateNode(findNodeByName(graph, 'MaskMultiB').id, { maskType: 'ALPHA' })
  },
  'r6-text-align-layout': (graph) => {
    const capTrim = findNodeByName(graph, 'CapTrimText')
    graph.updateNode(capTrim.id, { leadingTrim: 'CAP_HEIGHT' })
  },
  'r6-text-saved-path': (graph) => {
    // Simple geometric glyph outline in em space (y-up, 0..0.7).
    const glyphA = encodeBlob([
      { op: 'M', x: 0.05, y: 0 },
      { op: 'L', x: 0.35, y: 0.72 },
      { op: 'L', x: 0.65, y: 0 },
      { op: 'L', x: 0.5, y: 0 },
      { op: 'L', x: 0.35, y: 0.38 },
      { op: 'L', x: 0.2, y: 0 },
      { op: 'Z' }
    ])
    const glyphBox = encodeBlob([
      { op: 'M', x: 0.08, y: 0 },
      { op: 'L', x: 0.58, y: 0 },
      { op: 'L', x: 0.58, y: 0.7 },
      { op: 'L', x: 0.08, y: 0.7 },
      { op: 'Z' }
    ])
    const saved = findNodeByName(graph, 'SavedGlyphs')
    graph.updateNode(saved.id, {
      derivedTextGlyphs: [
        { commandsBlob: glyphA, x: 8, y: 52, fontSize: 40, firstCharacter: 0, advance: 30 },
        { commandsBlob: glyphBox, x: 44, y: 52, fontSize: 40, firstCharacter: 1, advance: 28 }
      ]
    })
    const pathText = findNodeByName(graph, 'PathText')
    graph.updateNode(pathText.id, {
      textPathData: {
        network: {
          vertices: [
            { x: 10, y: 90 },
            { x: 200, y: 90 }
          ],
          segments: [
            { start: 0, end: 1, tangentStart: { x: 40, y: -70 }, tangentEnd: { x: -40, y: -70 } }
          ],
          regions: []
        },
        normalizedSize: { x: 220, y: 130 },
        tValue: 0,
        forward: true
      },
      derivedTextGlyphs: [
        { commandsBlob: glyphA, x: 24, y: 80, fontSize: 36, rotation: 0.45, firstCharacter: 0, advance: 26 },
        { commandsBlob: glyphBox, x: 86, y: 54, fontSize: 36, rotation: 0, scaleX: 1.1, scaleY: 0.95, firstCharacter: 1, advance: 26 },
        { commandsBlob: glyphA, x: 148, y: 78, fontSize: 36, rotation: -0.45, firstCharacter: 2, advance: 26 }
      ]
    })
    const reflowed = findNodeByName(graph, 'ReflowedPathText')
    graph.updateNode(reflowed.id, {
      textPathBox: { x: 0, y: 0, width: 400, height: 130 },
      textPathData: {
        network: {
          vertices: [
            { x: 20, y: 90 },
            { x: 360, y: 90 }
          ],
          segments: [
            { start: 0, end: 1, tangentStart: { x: 80, y: -50 }, tangentEnd: { x: -80, y: -50 } }
          ],
          regions: []
        },
        normalizedSize: { x: 400, y: 130 },
        tValue: 0,
        forward: true
      },
      strokeGeometry: [],
      derivedTextGlyphs: [
        { commandsBlob: glyphA, x: 60, y: 85, fontSize: 44, rotation: 0.25, firstCharacter: 0, advance: 34 },
        { commandsBlob: glyphBox, x: 180, y: 76, fontSize: 44, rotation: -0.2, firstCharacter: 1, advance: 34 }
      ]
    })
  },
  'r7-booleans': (graph) => {
    addBooleanPair(graph, 'BoolUnionHost', 'UNION', {
      fill: { r: 0.23, g: 0.51, b: 0.96, a: 1 },
      strokeAlign: 'CENTER'
    })
    addBooleanPair(graph, 'BoolSubHost', 'SUBTRACT', {
      fill: { r: 0.94, g: 0.27, b: 0.27, a: 1 },
      strokeAlign: 'INSIDE'
    })
    addBooleanPair(graph, 'BoolIntHost', 'INTERSECT', {
      fill: { r: 0.06, g: 0.73, b: 0.51, a: 1 },
      strokeAlign: 'OUTSIDE'
    })
    addBooleanPair(graph, 'BoolExclHost', 'EXCLUDE', {
      fill: { r: 0.55, g: 0.36, b: 0.96, a: 1 }
    })
    addBooleanPair(graph, 'BoolRoundedHost', 'UNION', {
      fill: { r: 0.96, g: 0.62, b: 0.04, a: 1 },
      cornerRadius: 10
    })
    addBooleanPair(graph, 'BoolShadowHost', 'SUBTRACT', {
      fill: { r: 0.02, g: 0.71, b: 0.83, a: 1 },
      withShadows: true
    })
  },
  'r10-layout-grids': (graph) => {
    graph.updateNode(findNodeByName(graph, 'GridCols').id, {
      layoutGrids: [
        {
          pattern: 'COLUMNS',
          alignment: 'STRETCH',
          count: 4,
          offset: 12,
          gutterSize: 8,
          sectionSize: 0,
          visible: true,
          color: { r: 0.94, g: 0.27, b: 0.27, a: 0.25 }
        },
        {
          pattern: 'COLUMNS',
          alignment: 'CENTER',
          count: 2,
          offset: 0,
          gutterSize: 16,
          sectionSize: 32,
          visible: true,
          color: { r: 0.15, g: 0.39, b: 0.92, a: 0.2 }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'GridRows').id, {
      layoutGrids: [
        {
          pattern: 'ROWS',
          alignment: 'MIN',
          count: 3,
          offset: 10,
          gutterSize: 8,
          sectionSize: 22,
          visible: true,
          color: { r: 0.06, g: 0.73, b: 0.51, a: 0.25 }
        },
        {
          pattern: 'ROWS',
          alignment: 'MAX',
          count: 2,
          offset: 8,
          gutterSize: 6,
          sectionSize: 16,
          visible: true,
          color: { r: 0.55, g: 0.36, b: 0.96, a: 0.25 }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'GridSquare').id, {
      layoutGrids: [
        {
          pattern: 'GRID',
          alignment: 'MIN',
          count: 1,
          offset: 8,
          gutterSize: 0,
          sectionSize: 16,
          visible: true,
          color: { r: 0.96, g: 0.62, b: 0.04, a: 0.3 }
        }
      ]
    })
    graph.updateNode(findNodeByName(graph, 'GridMixed').id, {
      layoutGrids: [
        {
          pattern: 'COLUMNS',
          alignment: 'STRETCH',
          count: 3,
          offset: 8,
          gutterSize: 10,
          sectionSize: 0,
          visible: true,
          color: { r: 0.93, g: 0.28, b: 0.6, a: 0.2 }
        },
        {
          pattern: 'GRID',
          alignment: 'MIN',
          count: 1,
          offset: 0,
          gutterSize: 0,
          sectionSize: 24,
          visible: true,
          color: { r: 0.06, g: 0.09, b: 0.16, a: 0.15 }
        }
      ]
    })
  }
}
