import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { expect, within } from 'storybook/test'

import {
  modelSettingsSnapshot,
  replaceAIModelSettings,
  type AIModelSettings
} from '@/app/ai/models'

import ChatProfileSelect from './ChatProfileSelect.vue'

const configuredModels: AIModelSettings = {
  version: 1,
  connections: ['a', 'b'].map((suffix) => ({
    id: `connection-${suffix}`,
    providerID: 'openrouter',
    customBaseURL: '',
    customAPIType: 'completions',
    credentialProfileId: `connection-${suffix}`
  })),
  models: ['a', 'b'].map((suffix) => ({
    id: `model-${suffix}`,
    name: `Model ${suffix.toUpperCase()}`,
    connectionId: `connection-${suffix}`,
    modelID: '',
    customModelID: `test/model-${suffix}`,
    maxOutputTokens: 16_384,
    thinkingLevel: 'default',
    capabilities: ['tools']
  })),
  assignments: { design: 'model-a', review: 'design', fast: 'design', vision: null }
}
/** Saves two OpenRouter models and restores the previous settings afterwards. */
function withConfiguredModels() {
  const previous = modelSettingsSnapshot()
  replaceAIModelSettings(structuredClone(configuredModels))
  return () => replaceAIModelSettings(previous)
}

const meta = {
  title: 'App/Chat/Profile Select',
  component: ChatProfileSelect,
  render: () => ({
    components: { ChatProfileSelect },
    template: '<ChatProfileSelect label="Model: pick">Pick</ChatProfileSelect>'
  })
} satisfies Meta<typeof ChatProfileSelect>
export default meta
type Story = StoryObj<typeof meta>
/** Two OpenRouter models stand in for a configured install. */
export const SwitchingDesignModel: Story = {
  beforeEach: withConfiguredModels
}
/** The trigger cannot open while a prompt is on its way. */
export const Disabled: Story = {
  beforeEach: withConfiguredModels,
  render: () => ({
    components: { ChatProfileSelect },
    template: '<ChatProfileSelect disabled label="Model: pick">Pick</ChatProfileSelect>'
  }),
  play: async ({ canvasElement }) => {
    await expect(
      within(canvasElement).getByRole('combobox', { name: 'Model: pick' })
    ).toBeDisabled()
  }
}
