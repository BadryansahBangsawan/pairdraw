import { controlHeight } from '@/theme/control'

export default {
  slots: {
    root: 'min-w-0 border border-transparent ring-1 ring-inset ring-border bg-panel-field transition-colors hover:bg-panel-field-hover focus-within:border-panel-focus focus-within:ring-2 focus-within:ring-accent/30',
    attachment: 'm-2 mb-0',
    control: 'min-w-0',
    toolbar: 'flex min-w-0 items-center gap-1 px-1.5 pb-1.5',
    model: 'min-w-0 flex-1',
    actions: 'ml-auto flex shrink-0 items-center gap-1'
  },
  variants: {
    /** A field in a panel, or the card a first prompt sits on. */
    surface: {
      field: { root: 'rounded-field' },
      card: { root: 'rounded-card elevation-card' }
    },
    size: {
      xs: { toolbar: controlHeight.xs },
      sm: { toolbar: controlHeight.sm },
      md: { toolbar: controlHeight.md },
      lg: { toolbar: controlHeight.lg }
    },
    disabled: {
      true: { root: 'opacity-60' }
    }
  },
  defaultVariants: {
    size: 'sm' as const,
    surface: 'field' as const,
    disabled: false
  }
}
