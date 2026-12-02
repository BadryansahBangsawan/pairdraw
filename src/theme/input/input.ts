import { panelField } from '@/theme/control'

import { panelFieldBase, panelFieldState } from '../panel/field/base'

const defaultInputBase =
  'min-w-0 rounded-field border border-transparent ring-1 ring-inset ring-border bg-panel-field text-surface outline-none hover:bg-panel-field-hover focus:border-panel-focus focus:bg-panel-field-hover focus:ring-2 focus:ring-accent/25 disabled:cursor-not-allowed disabled:opacity-60'

export const inputAdornment = {
  root: 'relative flex min-w-0 shrink-0 items-center',
  leading: 'pointer-events-none absolute inset-y-0 left-3 flex items-center text-muted',
  trailing: 'absolute inset-y-0 right-2 flex items-center gap-1 text-muted'
}

export default {
  base: 'w-full tabular-nums',
  variants: {
    tone: {
      default: defaultInputBase,
      panel: panelFieldBase
    },
    size: {
      // `xs`, the theme default, is the property field, as tall as an `xs` select beside it.
      xs: [panelField.height, 'px-2', panelField.text],
      sm: 'h-7 px-2.5 text-xs',
      md: 'h-8 px-3 text-xs',
      lg: 'h-9 px-3 text-sm'
    },
    density: {
      compact: '',
      comfortable: 'h-12 px-3.5 text-base'
    },
    state: panelFieldState
  },
  defaultVariants: {
    tone: 'default' as const,
    size: 'xs' as const,
    density: 'compact' as const,
    state: 'idle' as const
  }
}
