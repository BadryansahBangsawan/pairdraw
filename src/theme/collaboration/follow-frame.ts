/** Marks a canvas that follows someone: a border in their color and a bar to stop. */
export default {
  slots: {
    root: 'pointer-events-none absolute inset-0 z-30 border-2',
    bar: 'pointer-events-auto absolute top-0 left-1/2 flex max-w-[calc(100%-1rem)] -translate-x-1/2 items-center gap-1.5 rounded-b-lg py-1 pr-1 pl-2.5 text-[11px] font-medium text-white elevation-floating',
    icon: 'size-3 shrink-0',
    agentDot: 'size-2 shrink-0 rounded-full bg-white/80',
    /** A followed agent's logo sits on a white tile, so its brand colors read on the bar. */
    logoTile: 'flex size-4 shrink-0 items-center justify-center rounded-sm bg-white text-black',
    logo: 'size-3',
    label: 'min-w-0 truncate',
    stop: 'ml-1.5 shrink-0 cursor-pointer rounded-md bg-black/15 px-1.5 py-0.5 text-[11px] font-medium outline-none hover:bg-black/25 focus-visible:ring-1 focus-visible:ring-current'
  }
} as const
