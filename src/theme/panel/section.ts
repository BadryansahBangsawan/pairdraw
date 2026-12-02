const panelSectionTheme = {
  slots: {
    /* Sections sit on the panel without rules; their titles and spacing separate them. */
    root: 'px-3 pt-1.5 pb-3 first-of-type:pt-2.5 text-surface data-[disabled]:opacity-60',
    header: 'flex h-7 min-w-0 items-center gap-2',
    title:
      'min-w-0 flex-1 cursor-default truncate border-0 bg-transparent p-0 text-left text-[10.5px] font-medium tracking-[0.01em] text-muted',
    actions:
      'flex h-7 w-[26px] shrink-0 items-center justify-end gap-0.5 [&_[data-slot=icon-button]]:size-6 [&_[data-slot=icon-button]]:rounded-md',
    body: 'min-w-0 data-[state=closed]:hidden'
  }
}

export type PanelSectionTheme = typeof panelSectionTheme
export default panelSectionTheme
