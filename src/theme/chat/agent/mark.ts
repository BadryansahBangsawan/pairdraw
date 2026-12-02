/**
 * The chat's AI mark: the provider's real logo, with the violet live dot beside it while it
 * works. The ring under the dot matches the surface the mark sits on.
 */
export default {
  slots: {
    root: 'relative inline-flex shrink-0 items-center justify-center',
    logo: 'size-4',
    fallback: 'size-4 text-muted',
    live: 'pointer-events-none absolute -top-0.5 -right-1 size-1.5 rounded-full bg-agent ring-2'
  },
  variants: {
    surface: {
      panel: { live: 'ring-panel' },
      canvas: { live: 'ring-canvas' },
      raised: { live: 'ring-raised' },
      field: { live: 'ring-panel-field' }
    }
  },
  defaultVariants: { surface: 'panel' as const }
} as const
