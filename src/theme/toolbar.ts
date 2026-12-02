const toolbarTheme = {
  slots: {
    // The desktop toolbar stands at the left edge of the canvas, a card-like pill read top down.
    dock: 'absolute top-3 left-3 z-10 flex flex-col items-center gap-2',
    // What stands above the tools on the desktop bar, a pill of its own: the layers panel's toggle.
    start: 'flex rounded-card bg-panel p-1 ring-1 ring-border elevation-card',
    bar: 'flex flex-col gap-0.5 rounded-card bg-panel p-1.5 ring-1 ring-border elevation-card',
    // Above the mobile drawer's header, clear of the home indicator.
    mobileDock:
      'fixed bottom-[calc(56px+env(safe-area-inset-bottom)+0.75rem)] left-1/2 z-20 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 items-center gap-1.5',
    mobileBar:
      'relative flex h-11 items-center overflow-hidden rounded-card bg-panel px-2 ring-1 ring-border elevation-card',
    mobileGroup: 'flex gap-0.5',
    button:
      'flex size-[30px] cursor-pointer items-center justify-center rounded-chip border-none bg-transparent text-muted transition-colors outline-none focus-visible:ring-1 focus-visible:ring-panel-focus',
    icon: 'size-4 [stroke-width:1.7]',
    // A tool with more behind it carries its chevron under the icon on the upright desktop bar.
    flyoutGroup: 'flex items-center',
    flyoutTrigger:
      'flex h-8 w-3 cursor-pointer items-center justify-center rounded-chip border-none bg-transparent text-muted transition-colors outline-none data-[state=open]:bg-hover data-[state=open]:text-surface focus-visible:ring-1 focus-visible:ring-panel-focus',
    flyoutTriggerIcon: 'size-2.5',
    flyoutContent: '',
    flyoutItem: '',
    flyoutItemIndicator: 'flex size-3.5 shrink-0 items-center justify-center',
    flyoutItemIcon: 'size-3.5',
    flyoutItemLabel: 'flex-1',
    navigationAction:
      'flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full border border-border bg-panel text-muted elevation-card outline-none select-none focus-visible:ring-1 focus-visible:ring-panel-focus disabled:pointer-events-none',
    navigationIcon: 'size-3.5',
    action:
      'flex size-8 cursor-pointer items-center justify-center rounded-lg border-none bg-transparent text-muted transition-colors outline-none select-none active:bg-hover active:text-surface focus-visible:ring-1 focus-visible:ring-panel-focus',
    actionIcon: 'size-4'
  },
  variants: {
    /** The canvas shows its rulers, which the desktop bar stands clear of. */
    rulers: {
      true: { dock: 'top-8 left-8' }
    },
    active: {
      // The armed tool is ink-filled; other toggles (IconButton active, segments) use the raised pill.
      true: {
        button: 'bg-surface text-panel'
      },
      false: {}
    },
    mobile: {
      true: {
        button: 'select-none',
        flyoutTrigger: 'select-none active:bg-hover active:text-surface'
      },
      false: {
        flyoutGroup: 'flex-col',
        flyoutTrigger: 'h-3 w-8 hover:bg-hover hover:text-surface'
      }
    },
    disabled: {
      true: {
        navigationAction: 'pointer-events-none'
      },
      false: {}
    }
  },
  compoundVariants: [
    {
      active: false,
      mobile: true,
      class: {
        button: 'active:bg-hover'
      }
    },
    {
      active: false,
      mobile: false,
      class: {
        button: 'hover:bg-hover hover:text-surface'
      }
    }
  ],
  defaultVariants: {
    active: false,
    mobile: false,
    disabled: false
  }
}

export type ToolbarTheme = typeof toolbarTheme
export default toolbarTheme
