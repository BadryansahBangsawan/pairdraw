// Hermetic fonts for the render captures: `fonts-hermetic.ts`, plus the bundled faces the first
// draw consults, loaded before any fixture is captured. Without the pre-warm the renderer's
// fallback provider can be built before `Pairdraw Emoji Metrics` is registered, and
// `r6-text-emoji-complex` draws its emoji run as the text face's notdef in some runs and as the
// empty emoji-metrics glyphs in others (6 of 40 runs measured); with the pre-warm the picture is
// the same in every run (0 of 56 varied). Every other fixture is unchanged by it.
import { hermeticFontManagers } from '../fonts-hermetic.ts'

const PREWARM: ReadonlyArray<readonly [family: string, style: string]> = [
  ['Pairdraw Emoji Metrics', 'Regular'],
  ['Inter', 'Regular']
]

for (const manager of hermeticFontManagers()) {
  for (const [family, style] of PREWARM) await manager.loadFont(family, style).catch(() => null)
}
