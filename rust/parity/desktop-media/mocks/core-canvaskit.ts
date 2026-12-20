// Scripted CanvasKit fallback for `requestVectorSVG` when the store has no renderer.
type State = { canvasKit: unknown }

export async function getCanvasKit(): Promise<unknown> {
  const state = (globalThis as unknown as { __desktopMediaCanvas?: State }).__desktopMediaCanvas
  if (state && state.canvasKit) return state.canvasKit
  throw new Error('CanvasKit is not available')
}
