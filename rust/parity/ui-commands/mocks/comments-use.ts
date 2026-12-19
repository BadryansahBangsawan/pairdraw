import { log } from './runtime.ts'

export function useComments() {
  return {
    toggleOnCanvas: () => {
      log('stub:comments.toggleOnCanvas')
    },
    cancelStrokeIfDrawing: () => false,
    closeCard: () => false
  }
}
