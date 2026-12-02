/** Home's places as a segmented track over its documents, with the other places at its end. */
export default {
  slots: {
    root: 'mt-8 mb-3 flex flex-wrap items-center gap-2',
    tabs: 'flex h-8 items-center gap-0.5 rounded-field bg-well p-0.5 ring-1 ring-border ring-inset',
    tab: 'flex h-7 items-center rounded-chip px-2.5 text-[11.5px] text-muted transition-colors hover:text-surface focus-visible:ring-2 focus-visible:ring-accent/50 focus-visible:outline-none data-[active=true]:bg-raised data-[active=true]:font-medium data-[active=true]:text-surface',
    start: 'flex items-center',
    more: 'ms-auto flex items-center gap-1'
  }
} as const
