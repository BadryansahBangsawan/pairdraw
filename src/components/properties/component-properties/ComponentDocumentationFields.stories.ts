import type { Meta, StoryObj } from '@storybook/vue3-vite'

import ComponentDocumentationFields from './ComponentDocumentationFields.vue'

const meta = {
  title: 'App/Editor/Properties/Component documentation',
  component: ComponentDocumentationFields,
  args: { description: '', link: '', readOnly: false, invalid: false },
  render: (args) => ({
    components: { ComponentDocumentationFields },
    setup: () => ({ args }),
    template: `
      <div class="w-[260px] bg-panel p-4">
        <ComponentDocumentationFields v-bind="args" />
      </div>`
  })
} satisfies Meta<typeof ComponentDocumentationFields>

export default meta
type Story = StoryObj<typeof meta>

/** A component without documentation yet. */
export const Empty: Story = {}

/** A component with a description and one documentation URL. */
export const Filled: Story = {
  args: { description: 'The primary action on a page.', link: 'https://example.com/button' }
}

/** An instance reads its main component's documentation and cannot edit it. */
export const ReadOnly: Story = {
  args: {
    description: 'The primary action on a page.',
    link: 'https://example.com/button',
    readOnly: true
  }
}

/** A malformed URL shows the inline error before it can be saved. */
export const InvalidLink: Story = {
  args: { description: 'The primary action.', link: 'example.com', invalid: true }
}
