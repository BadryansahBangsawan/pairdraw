/** The Home composer's current AI: the agent or model that will take the prompt. */
export default {
  slots: {
    root: 'flex min-w-0 items-center gap-1',
    chip: 'flex h-6 min-w-0 items-center gap-1.5 rounded-chip px-1.5 text-[10.5px] text-muted',
    agent: 'bg-agent/10 font-medium text-agent-text ring-1 ring-agent/15 ring-inset',
    logo: 'size-3.5 shrink-0',
    label: 'min-w-0 truncate',
    live: 'size-1.5 shrink-0 rounded-full bg-agent'
  }
} as const
