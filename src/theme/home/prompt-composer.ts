import { motionStyles } from '@/theme/motion/styles'

/** Home's first ask: a visible heading and lede over a wide composer island. */
export default {
  slots: {
    root: 'relative mx-auto flex w-full max-w-[672px] flex-col items-stretch',
    heading:
      'text-center text-[26px] leading-[1.15] font-semibold tracking-[-0.022em] text-surface text-balance',
    lede: 'mx-auto mt-1.5 max-w-[420px] text-center text-[12.5px] leading-relaxed text-pretty text-muted',
    /** The prompt field inside the island; its padding belongs to the island. */
    field: 'min-h-11 px-0 pt-0 text-[13px] leading-relaxed',
    /** The island around the field and its bar. */
    group:
      'rounded-[14px]! border-0 bg-panel p-[13px] pb-2.5 shadow-[var(--elevation-card)]! ring-1 ring-border ring-inset',
    control: '',
    bar: 'px-0 pb-0',
    /**
     * What the prompt waits for while it starts, such as the lookup for a coding agent; it sits
     * in the space below the composer, so nothing moves when it shows.
     */
    status:
      'absolute inset-x-0 top-full mt-2 flex items-center justify-center gap-1.5 text-xs text-muted',
    spinner: `size-3.5 shrink-0 ${motionStyles.spinner}`
  }
} as const
