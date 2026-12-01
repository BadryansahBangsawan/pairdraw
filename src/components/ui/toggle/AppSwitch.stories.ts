import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { fn, expect, within } from 'storybook/test'
import { ref } from 'vue'

import AppSwitch from './AppSwitch.vue'

type SwitchStoryArgs = {
  label: string
  size?: 'sm' | 'md'
  state?: 'idle' | 'mixed'
  modelValue: boolean
  disabled?: boolean
  onUpdateModelValue: (value: boolean) => void
}

const meta = {
  title: 'Design System/Toggles/Switch',
  component: AppSwitch,
  args: { label: 'Review designs', size: 'md', modelValue: true, onUpdateModelValue: fn() },
  render: (args) => ({
    components: { AppSwitch },
    setup() {
      const on = ref(args.state === 'mixed' ? false : args.modelValue)
      return { args, on }
    },
    template: '<AppSwitch v-bind="args" v-model="on" />'
  })
} satisfies Meta<SwitchStoryArgs>

export default meta
type Story = StoryObj<typeof meta>

export const On: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('switch')).toHaveAttribute('aria-checked', 'true')
  }
}

/** Several layers on different values: the switch shows the mixed state, not off. */
export const Mixed: Story = {
  args: { state: 'mixed' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('switch')).toHaveAttribute('aria-checked', 'mixed')
  }
}

/** A disabled switch keeps its checked value and its role. */
export const Disabled: Story = {
  args: { modelValue: true, disabled: true },
  play: async ({ canvasElement }) => {
    const control = within(canvasElement).getByRole('switch')
    await expect(control).toHaveAttribute('aria-checked', 'true')
    await expect(control).toBeDisabled()
  }
}
