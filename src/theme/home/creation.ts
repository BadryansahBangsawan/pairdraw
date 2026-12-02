/**
 * Home's choice of what to create: a row of compact chips over the prompt that wraps, with the
 * chosen one raised. The import tiles sit under the prompt as three equal fields.
 */
export default {
  slots: {
    kinds: 'mt-3 mb-3 flex flex-wrap items-center justify-center gap-1',
    kind: 'flex h-[26px] items-center gap-1.5 rounded-chip px-2.5 text-[11.5px] whitespace-nowrap text-muted transition-colors hover:bg-hover hover:text-surface focus-visible:ring-2 focus-visible:ring-accent/50 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-50',
    kindActive: 'bg-raised text-surface ring-1 ring-border ring-inset',
    kindIcon: 'size-[13px] shrink-0 text-faint',
    kindIconActive: 'text-accent',
    cards: 'mx-auto mt-3 grid w-full max-w-[672px] grid-cols-1 gap-2 sm:grid-cols-3',
    card: 'flex h-[50px] w-full items-center justify-center gap-2 rounded-field bg-panel-field px-3 text-[11.5px] text-surface ring-1 ring-border ring-inset transition-colors hover:bg-panel-field-hover focus-visible:ring-2 focus-visible:ring-accent/50 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-50',
    cardIcon: 'size-[15px] shrink-0 text-muted'
  }
} as const
