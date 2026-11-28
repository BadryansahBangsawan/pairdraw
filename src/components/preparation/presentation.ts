import type { EditorPreparation, EditorPreparationProgress } from '@/app/editor/preparation/types'

/** The overlay's words, as the app's `files` messages carry them in every locale. */
export interface PreparationMessages {
  loading: string
  preparationReading: string
  preparationDecoding: string
  preparationMaterializing: string
  preparationPopulatingPage: string
  preparationResolvingFonts: string
  preparationResolvingFallbacks: string
  preparationLayout: string
  preparationDrawingShaders: string
  preparationPreparingRender: string
}

const preparationPhaseLabels = {
  reading: 'preparationReading',
  decoding: 'preparationDecoding',
  materializing: 'preparationMaterializing',
  'populating-page': 'preparationPopulatingPage',
  'resolving-fonts': 'preparationResolvingFonts',
  'resolving-fallbacks': 'preparationResolvingFallbacks',
  layout: 'preparationLayout',
  'drawing-shaders': 'preparationDrawingShaders',
  'preparing-render': 'preparationPreparingRender'
} satisfies Record<EditorPreparation['phase'], keyof PreparationMessages>

export function preparationLabel(
  preparation: EditorPreparation | null,
  messages: PreparationMessages
): string {
  return preparation ? messages[preparationPhaseLabels[preparation.phase]] : messages.loading
}

export function preparationPercent(progress: EditorPreparationProgress | null): number | null {
  if (!progress || progress.total <= 0) return null
  return Math.min(100, Math.max(0, Math.round((progress.completed / progress.total) * 100)))
}
