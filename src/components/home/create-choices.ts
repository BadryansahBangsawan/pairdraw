import IconLucidePenTool from '~icons/lucide/pen-tool'
import IconLucideStickyNote from '~icons/lucide/sticky-note'

import type { DocumentKind } from '@pairdraw/scene-graph'

import type { AppButtonColor, AppButtonVariant } from '@/components/ui/button/button'
import { BOARD_INCLUDED } from '@/constants'

/**
 * What Home offers to create beside its files. A new design is the page's main action, so it
 * alone is filled, and it comes last; a build without boards offers Design alone.
 */
const choices = [
  {
    kind: 'board',
    label: 'createBoard',
    icon: IconLucideStickyNote,
    color: 'neutral',
    variant: 'outline'
  },
  {
    kind: 'design',
    label: 'createDesign',
    icon: IconLucidePenTool,
    color: 'primary',
    variant: 'solid'
  }
] as const satisfies ReadonlyArray<{
  kind: DocumentKind
  label: string
  icon: unknown
  color: AppButtonColor
  variant: AppButtonVariant
}>

export const createChoices = choices.filter((choice) => BOARD_INCLUDED || choice.kind !== 'board')
