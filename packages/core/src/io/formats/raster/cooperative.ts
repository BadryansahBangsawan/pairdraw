import type { CanvasKit } from 'canvaskit-wasm'

import { createCooperativeRender } from '@pairdraw/design-jsx'
import type { SceneGraph } from '@pairdraw/scene-graph'

import type { SkiaRenderer } from '#core/canvas'
import { renderSceneToCanvasCooperative } from '#core/canvas/renderer/pipeline'

import { createRenderer } from './headless'
import {
  exportNodes,
  exportRenderScale,
  renderSelection,
  surfaceBytes,
  surfaceCanvas,
  surfaceSteps,
  type RenderOptions,
  type SelectionPlan
} from './render'

/** Pixels drawn (supersampling included) above which an export draws between yields. */
const COOPERATIVE_EXPORT_PIXELS = 2_000_000

/** Yields once a frame's worth of drawing has run, as a cooperative design JSX render does. */
function framePacedPause(): () => Promise<void> {
  const render = createCooperativeRender()
  return () => render.yieldIfDue()
}

function drawnPixels(plan: SelectionPlan): number {
  const scale = exportRenderScale(plan.width, plan.height)
  return plan.width * plan.height * scale * scale
}

/** Draws and encodes `plan`, awaiting `pause` between the layers it draws. */
async function renderPlanCooperatively(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  plan: SelectionPlan,
  options: RenderOptions,
  pause: () => Promise<void>
): Promise<Uint8Array<ArrayBuffer> | null> {
  const { graph, pageId, width, height, quality, setup } = plan
  const trim = options.trimTransparent ?? false
  const steps = surfaceSteps(
    ck,
    renderer,
    graph,
    width,
    height,
    options.format,
    quality,
    setup,
    trim
  )
  try {
    await renderSceneToCanvasCooperative(renderer, surfaceCanvas(steps), graph, pageId, pause)
    return surfaceBytes(steps)
  } finally {
    // Frees the surface when the drawing threw or was abandoned; a no-op once it is encoded.
    steps.return(null)
  }
}

/**
 * `renderNodesToImage`, but a large selection is drawn between yields, so the page keeps answering
 * while it draws. It draws the copy of the selection taken before the first yield, with a renderer
 * of its own whose caches the editor's frames cannot fill, so an edit made meanwhile cannot reach
 * it. A slice, and an export small enough to draw within a frame or two, draw in one task.
 */
export async function renderNodesToImageAsync(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: RenderOptions,
  pause: () => Promise<void> = framePacedPause()
): Promise<Uint8Array<ArrayBuffer> | null> {
  return exportNodes(ck, renderer, graph, pageId, nodeIds, options, async (plan) => {
    if (drawnPixels(plan) <= COOPERATIVE_EXPORT_PIXELS) {
      return renderSelection(ck, renderer, plan, options)
    }
    const exportRenderer = await createRenderer(ck)
    exportRenderer.onNodeDrawFailure = renderer.onNodeDrawFailure
    try {
      return await renderPlanCooperatively(ck, exportRenderer, plan, options, pause)
    } finally {
      exportRenderer.destroy()
    }
  })
}
