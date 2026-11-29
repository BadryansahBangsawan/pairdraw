import { describe, expect, test } from 'bun:test'

import {
  clearCommandRefusal,
  commandRefusal,
  reportCommandRefusal
} from '@pairdraw/vue/editor/commands'

import { useCommandRefusalToast } from '@/app/shell/commands/refusal-toast'

describe('a refused command', () => {
  test('shows the localized toast once and clears the record', () => {
    const labels: string[] = []
    const stop = useCommandRefusalToast((label) => labels.push(label))
    reportCommandRefusal(new Error('in flatten: Cannot move node.'))
    expect(labels).toEqual([
      'This layer is inside an instance; put it in a slot or detach the instance first.'
    ])
    expect(commandRefusal.get()).toBeNull()
    clearCommandRefusal()
    stop()
  })
})
