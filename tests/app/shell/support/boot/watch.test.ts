import { describe, expect, test } from 'bun:test'

import { bootWithWatch, startBootWatch } from '@/app/shell/support/boot/watch'

function watch(deadline = 10) {
  const calls: string[] = []
  const control = startBootWatch({
    deadline,
    showSlow: () => calls.push('slow'),
    hideSlow: () => calls.push('hide'),
    report: () => {
      calls.push('report')
    }
  })
  return { calls, control }
}

const wait = (ms: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, ms)
  })

describe('a boot that outlives its deadline', () => {
  test('shows the slow notice and clears it when the boot later settles', async () => {
    const { calls, control } = watch(5)
    await wait(20)
    expect(calls).toEqual(['slow'])

    control.settle()
    expect(calls).toEqual(['slow', 'hide'])
    expect(calls).not.toContain('report')
  })

  test('reports a failure once after the slow notice, and hides it first', async () => {
    const { calls, control } = watch(5)
    await wait(20)
    control.reject(new Error('Failed to fetch'))
    control.reject(new Error('late second failure'))
    await wait(0)
    expect(calls).toEqual(['slow', 'hide', 'report'])
    expect(calls.filter((call) => call === 'report')).toHaveLength(1)
  })

  test('covers a load that never settles until its rejection arrives', async () => {
    const { calls, control } = watch(5)
    let rejectLoad: ((error: Error) => void) | undefined
    const load = new Promise<never>((_, reject) => {
      rejectLoad = reject
    })
    const running = bootWithWatch(() => load, control)
    await wait(20)
    expect(calls).toEqual(['slow'])

    rejectLoad?.(new Error('Failed to fetch'))
    await expect(running).rejects.toThrow('Failed to fetch')
    expect(calls).toEqual(['slow', 'hide', 'report'])
  })
})
