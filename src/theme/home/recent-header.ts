/**
 * The row over Recent files: the heading and its description on the left, then the search, sort,
 * view, and creation actions grouped on the right. It wraps instead of overflowing as the Home
 * column narrows.
 */
export default {
  slots: {
    root: 'mb-3 flex flex-wrap items-center gap-x-4 gap-y-3',
    heading: 'min-w-0 flex-1 basis-56',
    title: 'truncate text-sm font-semibold text-surface',
    description: 'mt-0.5 text-xs text-pretty text-muted',
    actions: 'flex flex-wrap items-center gap-1.5',
    search: 'min-w-0 shrink-0 @xl/home:w-[246px]'
  }
} as const
