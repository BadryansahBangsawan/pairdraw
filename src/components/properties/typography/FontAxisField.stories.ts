import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { fn } from 'storybook/test'

import { MIXED } from '@pairdraw/vue/controls/node-props'
import type { TypographyAxis } from '@pairdraw/vue/controls/typography'

import FontAxisField from './FontAxisField.vue'

type AxisStoryArgs = {
  axis: TypographyAxis
  opticalSizeAuto: boolean
  onPreview: (value: number) => void
  onCommit: (value: number) => void
  onCancel: () => void
}

const WEIGHT: TypographyAxis = {
  tag: 'wght',
  name: 'Weight',
  min: 100,
  max: 900,
  default: 400,
  value: 400
}

const meta = {
  title: 'Design System/Inputs/Font Axis',
  component: FontAxisField,
  args: {
    axis: WEIGHT,
    opticalSizeAuto: true,
    onPreview: fn(),
    onCommit: fn(),
    onCancel: fn()
  },
  render: (args) => ({
    components: { FontAxisField },
    setup: () => ({ args }),
    template: '<div class="w-56"><FontAxisField v-bind="args" /></div>'
  })
} satisfies Meta<AxisStoryArgs>

export default meta
type Story = StoryObj<typeof meta>

export const Weight: Story = {}

/** Several layers on different values: the field reads Mixed, and the slider waits. */
export const Mixed: Story = {
  args: { axis: { ...WEIGHT, value: MIXED } }
}
