/**
 * The home tab's location picker in a narrow window, in place of the sidebar; touch-sized only
 * when the pointer is a finger.
 */
export default {
  slots: {
    trigger:
      'flex h-7 w-auto items-center gap-1.5 rounded-chip px-2 text-left text-[11.5px] text-muted outline-none hover:bg-hover hover:text-surface focus-visible:ring-2 focus-visible:ring-accent/50 pointer-coarse:h-10 pointer-coarse:rounded-xl pointer-coarse:px-3 pointer-coarse:text-sm',
    icon: 'size-[13px] shrink-0 text-faint pointer-coarse:size-4',
    label: 'min-w-0 flex-1 truncate',
    chevron: 'size-3 shrink-0 text-faint pointer-coarse:size-4',
    content: 'w-64 min-w-[var(--reka-dropdown-menu-trigger-width)]',
    itemLabel: 'min-w-0 flex-1 truncate',
    count: 'shrink-0 text-[11px] text-muted tabular-nums',
    check: 'size-3.5 shrink-0 text-surface',
    attention: 'size-3.5 shrink-0 text-warning'
  }
} as const
