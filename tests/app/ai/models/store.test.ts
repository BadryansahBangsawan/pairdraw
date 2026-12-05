import { describe, expect, test } from 'bun:test'

import {
  aiModelSettings,
  modelSettingsSnapshot,
  parseAIModelSettings,
  replaceAIModelSettings,
  saveModelProfileDraft,
  setModelRoleAssignment,
  type AIModelProfileDraft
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

const profile = {
  id: 'model-a',
  name: 'Design',
  connectionId: 'connection-a',
  modelID: 'custom/model',
  customModelID: '',
  maxOutputTokens: 16_384,
  thinkingLevel: 'default',
  capabilities: ['tools']
}

function settings(overrides: Record<string, unknown> = {}) {
  return {
    version: 1,
    connections: [connection],
    models: [profile],
    assignments: { design: 'model-a', review: 'design', fast: null, vision: null },
    ...overrides
  }
}

describe('parseAIModelSettings', () => {
  test('rejects settings it cannot use', () => {
    for (const stored of [null, 'settings', { ...settings(), version: 2 }]) {
      expect(parseAIModelSettings(stored)).toBeNull()
    }
    expect(parseAIModelSettings(settings({ models: [] }))).toBeNull()
  })

  test('drops connections and models that are malformed or point nowhere', () => {
    const parsed = parseAIModelSettings(
      settings({
        connections: [
          connection,
          { ...connection, id: 'connection-b', providerID: 'unknown-provider' },
          { ...connection, id: '' },
          'connection'
        ],
        models: [
          profile,
          { ...profile, id: 'model-b', connectionId: 'connection-b' },
          { ...profile, id: 'profile-c' },
          null
        ]
      })
    )
    expect(parsed?.connections.map((candidate) => candidate.id)).toEqual(['connection-a'])
    expect(parsed?.models.map((candidate) => candidate.id)).toEqual(['model-a'])
  })

  test('fills and bounds the fields of a stored model', () => {
    const parsed = parseAIModelSettings(
      settings({
        connections: [{ ...connection, customAPIType: 'soap', customBaseURL: 7 }],
        models: [
          {
            id: 'model-a',
            connectionId: 'connection-a',
            maxOutputTokens: 1_000_000,
            harnessPermissionMode: 'everything',
            capabilities: ['vision', 'tools', 'vision', 'audio']
          }
        ]
      })
    )
    expect(parsed?.connections[0]).toEqual({
      ...connection,
      customBaseURL: '',
      customAPIType: 'completions'
    })
    expect(parsed?.models[0]).toEqual({
      id: 'model-a',
      name: 'Model',
      connectionId: 'connection-a',
      modelID: '',
      customModelID: '',
      maxOutputTokens: 128_000,
      thinkingLevel: 'default',
      harnessPermissionMode: undefined,
      capabilities: ['vision', 'tools']
    })
  })

  test('assigns roles only to models that can take them', () => {
    const parsed = parseAIModelSettings(
      settings({
        models: [profile, { ...profile, id: 'model-b', capabilities: ['tools', 'vision'] }],
        assignments: {
          design: 'model-missing',
          review: 'model-b',
          fast: 'model-x',
          vision: 'design'
        }
      })
    )
    expect(parsed?.assignments).toEqual({
      design: 'model-a',
      review: 'model-b',
      fast: null,
      vision: null
    })
  })

  test('leaves the migrated default name to the interface language', () => {
    const parsed = parseAIModelSettings(
      settings({
        models: [{ ...profile, id: 'model-default', name: 'Design model' }],
        assignments: { design: 'model-default', review: null, fast: null, vision: null }
      })
    )
    expect(parsed?.models[0].name).toBe('')
  })

  test('keeps the name of a profile the person named like the default label', () => {
    const parsed = parseAIModelSettings(
      settings({ models: [{ ...profile, name: 'Design model' }] })
    )
    expect(parsed?.models[0].name).toBe('Design model')
  })

  test('keeps a name the person gave a profile', () => {
    const parsed = parseAIModelSettings(settings())
    expect(parsed?.models[0].name).toBe('Design')
  })
})

const placeholderSettings = {
  version: 1,
  connections: [
    {
      id: 'connection-default',
      providerID: 'openai-compatible',
      customBaseURL: '',
      customAPIType: 'completions',
      credentialProfileId: 'default'
    }
  ],
  models: [
    {
      id: 'model-default',
      name: '',
      connectionId: 'connection-default',
      modelID: '',
      customModelID: '',
      maxOutputTokens: 16_384,
      thinkingLevel: 'default',
      capabilities: ['tools']
    }
  ],
  assignments: { design: 'model-default', review: 'design', fast: 'design', vision: null }
}

function draft(overrides: Partial<AIModelProfileDraft> = {}): AIModelProfileDraft {
  return {
    profileId: null,
    sourceConnectionId: null,
    name: 'Custom Gateway',
    providerID: 'openai-compatible',
    modelID: '',
    customModelID: 'custom-model',
    customBaseURL: 'http://127.0.0.1:9000/v1',
    customAPIType: 'completions',
    maxOutputTokens: 16_384,
    thinkingLevel: 'default',
    harnessPermissionMode: 'allow-edits',
    capabilities: ['tools'],
    ...overrides
  }
}

describe('saving a model profile', () => {
  function withSettings(stored: unknown, run: () => void): void {
    const previous = modelSettingsSnapshot()
    const parsed = parseAIModelSettings(stored)
    if (!parsed) throw new Error('The test settings could not be parsed')
    replaceAIModelSettings(parsed)
    try {
      run()
    } finally {
      replaceAIModelSettings(previous)
    }
  }

  test('the first saved model takes the Design role from the empty placeholder', () => {
    withSettings(placeholderSettings, () => {
      const saved = saveModelProfileDraft(draft())
      expect(aiModelSettings.value.assignments.design).toBe(saved.id)
    })
  })

  test('saving another model keeps a configured Design model', () => {
    withSettings(
      {
        ...placeholderSettings,
        connections: [...placeholderSettings.connections, connection],
        models: [...placeholderSettings.models, profile],
        assignments: { ...placeholderSettings.assignments, design: 'model-a' }
      },
      () => {
        saveModelProfileDraft(draft({ customBaseURL: 'http://127.0.0.1:9001/v1' }))
        expect(aiModelSettings.value.assignments.design).toBe('model-a')
      }
    )
  })

  test('a model that cannot do design work does not take the Design role', () => {
    withSettings(placeholderSettings, () => {
      saveModelProfileDraft(draft({ capabilities: ['vision'] }))
      expect(aiModelSettings.value.assignments.design).toBe('model-default')
    })
  })

  test('the replaced placeholder leaves the model list with its connection', () => {
    withSettings(placeholderSettings, () => {
      const saved = saveModelProfileDraft(draft())
      expect(aiModelSettings.value.models.map((model) => model.id)).toEqual([saved.id])
      expect(aiModelSettings.value.connections.map((item) => item.id)).toEqual([saved.connectionId])
    })
  })

  test('a model edited to design later takes the Design role from the placeholder', () => {
    withSettings(placeholderSettings, () => {
      const saved = saveModelProfileDraft(draft({ capabilities: ['vision'] }))
      saveModelProfileDraft(draft({ profileId: saved.id, capabilities: ['tools', 'vision'] }))
      expect(aiModelSettings.value.assignments.design).toBe(saved.id)
    })
  })

  test('a saved model replaces a Design model that cannot design', () => {
    withSettings(settings({ models: [{ ...profile, capabilities: ['vision'] }] }), () => {
      const saved = saveModelProfileDraft(draft())
      expect(aiModelSettings.value.assignments.design).toBe(saved.id)
    })
  })
})

describe('switching the Design model to a coding agent', () => {
  const agentConnection = {
    ...connection,
    id: 'connection-agent',
    providerID: 'acp:claude-code'
  } satisfies AIModelConnection
  const agentProfile = { ...profile, id: 'model-agent', connectionId: 'connection-agent' }
  const stored = settings({
    connections: [connection, agentConnection],
    models: [profile, agentProfile],
    assignments: { design: 'model-a', review: 'design', fast: 'design', vision: null }
  })

  test('leaves Review without a model, as the same settings read after a restart do', async () => {
    const previous = modelSettingsSnapshot()
    const parsed = parseAIModelSettings(stored)
    if (!parsed) throw new Error('The test settings could not be parsed')
    replaceAIModelSettings(parsed)
    try {
      // Settings > Models, the Home model picker, or a coding agent switched on.
      setModelRoleAssignment('design', 'model-agent')
      const reloaded = parseAIModelSettings(modelSettingsSnapshot())
      expect(reloaded?.assignments.review).toBeNull()
      // The running app should agree: no Review model, not one that cannot answer.
      expect(aiModelSettings.value.assignments.review).toBe(reloaded?.assignments.review ?? null)
      expect(await createAIModelRuntime('review')).toBeNull()
    } finally {
      replaceAIModelSettings(previous)
    }
  })
})
