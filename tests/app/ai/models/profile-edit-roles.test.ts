import { describe, expect, test } from 'bun:test'

import {
  aiModelSettings,
  createModelProfileDraft,
  modelSettingsSnapshot,
  parseAIModelSettings,
  replaceAIModelSettings,
  saveModelProfileDraft
} from '@/app/ai/models'
import { createAIModelRuntime } from '@/app/ai/models/runtime'
import type { AIModelConnection } from '@/app/ai/models/types'

const connection = {
  id: 'connection-a',
  providerID: 'openrouter',
  customBaseURL: '',
  customAPIType: 'completions',
  credentialProfileId: 'default'
} satisfies AIModelConnection

const design = {
  id: 'model-a',
  name: 'Design',
  connectionId: 'connection-a',
  modelID: 'custom/model',
  customModelID: '',
  maxOutputTokens: 16_384,
  thinkingLevel: 'default',
  capabilities: ['tools', 'vision']
}

const helper = { ...design, id: 'model-b', name: 'Helper' }

function withSettings(stored: unknown, run: () => Promise<void> | void) {
  return async () => {
    const previous = modelSettingsSnapshot()
    const parsed = parseAIModelSettings(stored)
    if (!parsed) throw new Error('The test settings could not be parsed')
    replaceAIModelSettings(parsed)
    try {
      await run()
    } finally {
      replaceAIModelSettings(previous)
    }
  }
}

describe('editing a model in Settings > Models into a coding agent', () => {
  test(
    'clears Review and Fast that inherit the Design model, as a restart does',
    withSettings(
      {
        version: 1,
        connections: [connection],
        models: [design, helper],
        assignments: { design: 'model-a', review: 'design', fast: 'design', vision: 'design' }
      },
      async () => {
        // Settings > Models > Design > Edit: Provider becomes Claude Code, then Save.
        const draft = createModelProfileDraft('model-a')
        draft.providerID = 'acp:claude-code'
        draft.sourceConnectionId = null
        draft.capabilities = ['tools']
        saveModelProfileDraft(draft)
        const reloaded = parseAIModelSettings(modelSettingsSnapshot())
        expect(reloaded?.assignments.review).toBeNull()
        expect(aiModelSettings.value.assignments.review).toBe(reloaded?.assignments.review ?? null)
        expect(aiModelSettings.value.assignments.fast).toBe(reloaded?.assignments.fast ?? null)
        expect(await createAIModelRuntime('review')).toBeNull()
      }
    )
  )

  test(
    'clears Review when the model assigned to it directly becomes an agent',
    withSettings(
      {
        version: 1,
        connections: [connection],
        models: [design, helper],
        assignments: { design: 'model-a', review: 'model-b', fast: null, vision: null }
      },
      async () => {
        const draft = createModelProfileDraft('model-b')
        draft.providerID = 'acp:claude-code'
        draft.sourceConnectionId = null
        draft.capabilities = ['tools']
        saveModelProfileDraft(draft)
        const reloaded = parseAIModelSettings(modelSettingsSnapshot())
        expect(reloaded?.assignments.review).toBeNull()
        expect(aiModelSettings.value.assignments.review).toBe(reloaded?.assignments.review ?? null)
        expect(await createAIModelRuntime('review')).toBeNull()
      }
    )
  )
})

describe('editing a model in Settings > Models onto another provider', () => {
  test(
    'drops the connection no model uses any more, as removing the model does',
    withSettings(
      {
        version: 1,
        connections: [connection],
        models: [design],
        assignments: { design: 'model-a', review: null, fast: null, vision: null }
      },
      () => {
        // Settings > Models > Design > Edit: Provider OpenRouter becomes Anthropic, then Save.
        const draft = createModelProfileDraft('model-a')
        draft.providerID = 'anthropic'
        draft.sourceConnectionId = null
        draft.modelID = 'claude-sonnet-4-5'
        const saved = saveModelProfileDraft(draft)
        expect(aiModelSettings.value.connections.map(({ id }) => id)).toEqual([saved.connectionId])
      }
    )
  )
})

describe('editing the Design model in Settings > Models to drop Vision', () => {
  test(
    'clears a Vision role that inherits it, as a restart does',
    withSettings(
      {
        version: 1,
        connections: [connection],
        models: [design],
        assignments: { design: 'model-a', review: null, fast: null, vision: 'design' }
      },
      () => {
        // Settings > Models > Design > Edit: untick Vision, then Save.
        const draft = createModelProfileDraft('model-a')
        draft.capabilities = ['tools']
        saveModelProfileDraft(draft)
        const reloaded = parseAIModelSettings(modelSettingsSnapshot())
        expect(reloaded?.assignments.vision).toBeNull()
        expect(aiModelSettings.value.assignments.vision).toBe(reloaded?.assignments.vision ?? null)
      }
    )
  )
})
