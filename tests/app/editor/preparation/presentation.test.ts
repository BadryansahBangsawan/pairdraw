import { describe, expect, test } from 'bun:test'

import type { EditorPreparation, EditorPreparationPhase } from '@/app/editor/preparation/types'
import { preparationLabel } from '@/components/preparation/presentation'

/** Stand-ins, so the test checks the lookup rather than the English the app ships. */
const messages = {
  loading: 'loading-key',
  preparationReading: 'reading-key',
  preparationDecoding: 'decoding-key',
  preparationMaterializing: 'materializing-key',
  preparationPopulatingPage: 'populating-page-key',
  preparationResolvingFonts: 'resolving-fonts-key',
  preparationResolvingFallbacks: 'resolving-fallbacks-key',
  preparationLayout: 'layout-key',
  preparationDrawingShaders: 'drawing-shaders-key',
  preparationPreparingRender: 'preparing-render-key'
}

function preparation(phase: EditorPreparationPhase): EditorPreparation {
  return {
    id: 1,
    kind: 'document-open',
    phase,
    subject: null,
    detail: null,
    progress: null,
    startedAt: 0
  }
}

describe('the preparation overlay label', () => {
  test('names the phase through the app messages', () => {
    const phases: [EditorPreparationPhase, string][] = [
      ['reading', messages.preparationReading],
      ['decoding', messages.preparationDecoding],
      ['materializing', messages.preparationMaterializing],
      ['populating-page', messages.preparationPopulatingPage],
      ['resolving-fonts', messages.preparationResolvingFonts],
      ['resolving-fallbacks', messages.preparationResolvingFallbacks],
      ['layout', messages.preparationLayout],
      ['drawing-shaders', messages.preparationDrawingShaders],
      ['preparing-render', messages.preparationPreparingRender]
    ]
    for (const [phase, key] of phases)
      expect(preparationLabel(preparation(phase), messages)).toBe(key)
  })

  test('says loading through the app messages when nothing is preparing', () => {
    expect(preparationLabel(null, messages)).toBe(messages.loading)
  })
})
