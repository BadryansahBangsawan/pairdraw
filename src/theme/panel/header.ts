const panelHeaderTheme = {
  slots: {
    // The frame heading's own seam, inset from the card edges; the sections below draw none.
    root: 'relative grid min-w-0 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-2 px-3 py-2 min-h-9 text-surface after:pointer-events-none after:absolute after:inset-x-3 after:bottom-0 after:h-px after:bg-divider',
    icon: 'flex min-h-3.5 min-w-3.5 items-center justify-center text-muted',
    title: 'min-w-0 truncate text-xs font-semibold text-surface',
    actions:
      'flex min-w-0 items-center justify-end gap-0.5 [&_[data-slot=icon-button]]:size-6 [&_[data-slot=icon-button]]:rounded-md'
  },
  variants: {
    component: {
      true: {
        icon: 'text-component',
        title: 'text-component'
      },
      false: {}
    }
  },
  defaultVariants: {
    component: false
  }
}

export type PanelHeaderTheme = typeof panelHeaderTheme
export default panelHeaderTheme
