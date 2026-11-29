import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import ComponentDocumentationFields from './ComponentDocumentationFields.vue'

const meta = {
  title: 'App/Editor/Properties/Component documentation',
  parameters: {
    docs: {
      description: {
        component:
          "A component's description and documentation link, read-only on an instance that follows its main component."
      }
    }
  }
} satisfies Meta
export default meta
type Story = StoryObj<typeof meta>

function story(initial: {
  description: string
  link: string
  readOnly?: boolean
  invalid?: boolean
}) {
  return () => ({
    components: { ComponentDocumentationFields },
    setup() {
      const description = ref(initial.description)
      const link = ref(initial.link)
      return { description, link, readOnly: initial.readOnly, invalid: initial.invalid }
    },
    template: `
      <div class="w-[260px] bg-panel p-4">
        <ComponentDocumentationFields
          v-model:description="description"
          v-model:link="link"
          :read-only="readOnly"
          :invalid="invalid"
        />
      </div>`
  })
}

/** A component without documentation yet. */
export const Empty: Story = { render: story({ description: '', link: '' }) }

/** A component with a description and one documentation URL. */
export const Filled: Story = {
  render: story({
    description: 'The primary action on a page.',
    link: 'https://example.com/button'
  })
}

/** An instance reads its main component's documentation and cannot edit it. */
export const ReadOnly: Story = {
  render: story({
    description: 'The primary action on a page.',
    link: 'https://example.com/button',
    readOnly: true
  })
}

/** A malformed URL shows the inline error before it can be saved. */
export const InvalidLink: Story = {
  render: story({ description: 'The primary action.', link: 'example.com', invalid: true })
}
