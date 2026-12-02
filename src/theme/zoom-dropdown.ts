/**
 * The zoom level in the top bar, which opens the zoom and view options. It sits on the backdrop,
 * so it is a bordered panel-coloured pill rather than a field.
 */
export default {
  slots: {
    trigger:
      'flex h-[30px] shrink-0 cursor-pointer items-center gap-1 rounded-card bg-transparent ps-2.5 pe-1.5 text-xs font-medium tabular-nums text-surface transition-colors outline-none hover:bg-hover focus-visible:ring-1 focus-visible:ring-panel-focus data-[state=open]:bg-hover',
    chevron: 'size-3 shrink-0 text-muted',
    input:
      'w-full rounded-field border border-accent bg-panel-field px-2 py-1 text-xs text-surface outline-none',
    inputTrigger:
      'w-full cursor-pointer rounded-field border border-transparent bg-panel-field px-2 py-1 text-left text-xs text-surface ring-1 ring-inset ring-border hover:bg-panel-field-hover'
  }
}
