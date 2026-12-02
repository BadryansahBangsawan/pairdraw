export default {
  slots: {
    root: 'relative flex min-h-0 flex-1 flex-col',
    base: 'isolate flex min-h-0 flex-1 flex-col',
    detail: 'absolute inset-0 z-10 flex min-h-0 flex-col bg-panel',
    header:
      'relative flex min-h-9 shrink-0 items-center gap-1 px-2 py-1 after:pointer-events-none after:absolute after:inset-x-2 after:bottom-0 after:h-px after:bg-divider',
    body: 'flex min-h-0 flex-1 flex-col'
  }
} as const
