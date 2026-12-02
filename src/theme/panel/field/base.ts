import { panelField } from '@/theme/control'

export const panelFieldBase = [
  panelField.height,
  panelField.radius,
  'min-w-0 border border-transparent ring-1 ring-inset ring-border bg-panel-field text-surface outline-none hover:bg-panel-field-hover focus:border-panel-focus focus:bg-panel-field-hover focus:ring-2 focus:ring-accent/35 focus-visible:border-panel-focus focus-within:border-panel-focus focus-within:bg-panel-field-hover focus-within:ring-2 focus-within:ring-accent/35 disabled:cursor-not-allowed disabled:text-muted disabled:opacity-60'
].join(' ')

export const panelFieldState = {
  idle: '',
  mixed: 'text-muted placeholder:text-muted',
  bound: 'text-surface',
  invalid: 'border-error ring-error focus:border-error focus:ring-error focus-visible:border-error'
} as const
