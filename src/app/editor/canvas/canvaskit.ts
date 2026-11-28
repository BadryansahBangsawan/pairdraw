import canvasKitWasm from 'canvaskit-wasm/bin/canvaskit.wasm?url'

import { getCanvasKit, setCanvasKitLocator } from '@pairdraw/core/canvaskit'

/**
 * Importing CanvasKit's binary as an asset lets Vite serve it in development and emit a hashed
 * copy with the build, so no host keeps a second copy in `public/`. Kept apart from other
 * modules because `?url` imports only resolve in a Vite build, not in the Bun test runner.
 */
export function installCanvasKitBinary(): void {
  setCanvasKitLocator(() => canvasKitWasm)
}

/**
 * Starts loading CanvasKit as the app starts, so a document the app opens with does not wait for
 * the binary after its own download; the canvas shares this load. The promise lets boot explain a
 * failed download; the canvas retries when it draws.
 */
export function preloadCanvasKit(): Promise<void> {
  return getCanvasKit().then(() => undefined)
}
