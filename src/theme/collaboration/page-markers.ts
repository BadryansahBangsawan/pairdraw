/** Who works on a page: a dot per person, the provider mark per agent, then "+N". */
export default {
  slots: {
    root: 'flex shrink-0 items-center gap-1',
    person: 'size-2 rounded-full',
    agent: 'size-3',
    agentDot: 'size-1.5 rounded-full',
    overflow: 'text-[9px] leading-none text-muted'
  }
} as const
