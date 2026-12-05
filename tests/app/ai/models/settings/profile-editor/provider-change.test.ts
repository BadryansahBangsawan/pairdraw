import { afterEach, beforeEach, expect, spyOn, test } from 'bun:test'

import { effectScope, ref } from 'vue'

import { modelConnectionCredentialRef, setModelConnectionAPIKey } from '@/app/ai/models/runtime'
import { useModelProfileEditor } from '@/app/ai/models/settings/profile-editor/use'
import {
  aiModelSettings,
  modelSettingsSnapshot,
  replaceAIModelSettings
} from '@/app/ai/models/store'
import type { AIModelConnection, AIModelSettings } from '@/app/ai/models/types'
import { appCredentialServices } from '@/app/settings/credentials/app'

const openRouter = {
  id: 'connection-openrouter',
  providerID: 'openrouter',
  customBaseURL: '',
  customAPIType: 'completions',
  credentialProfileId: 'connection-openrouter'
} satisfies AIModelConnection

const labels = ref({
  recommendedModels: 'Recommended',
  latestModels: 'Latest',
  allModels: 'All',
  latest: 'Latest',
  customModelGroup: 'Custom',
  customModel: 'Custom model'
})

let original: AIModelSettings
const scope = effectScope()

beforeEach(async () => {
  original = modelSettingsSnapshot()
  replaceAIModelSettings({
    version: 1,
    connections: [{ ...openRouter }],
    models: [
      {
        id: 'model-design',
        name: 'Design',
        connectionId: openRouter.id,
        modelID: 'custom/model',
        customModelID: '',
        maxOutputTokens: 16_384,
        thinkingLevel: 'default',
        capabilities: ['tools']
      }
    ],
    assignments: { design: 'model-design', review: null, fast: null, vision: null }
  })
  await setModelConnectionAPIKey(openRouter.id, 'sk-or-test')
})

afterEach(async () => {
  await appCredentialServices.manager.clear(modelConnectionCredentialRef(openRouter))
  replaceAIModelSettings(original)
})

function openEditor(profileId: string) {
  const editor = scope.run(() => useModelProfileEditor({ profileId, keyInput: ref(''), labels }))
  if (!editor) throw new Error('no editor')
  return editor
}

test('moving the only model off a provider in Settings > Models clears that provider’s saved key', async () => {
  const reference = modelConnectionCredentialRef(openRouter)
  expect(await appCredentialServices.manager.status(reference)).not.toBe('missing')
  const editor = scope.run(() =>
    useModelProfileEditor({ profileId: 'model-design', keyInput: ref(''), labels })
  )
  if (!editor) throw new Error('no editor')
  // Edit: Provider OpenRouter becomes Anthropic, then Save.
  editor.updateProvider('anthropic')
  expect(await editor.save()).toBe('saved')
  expect(await appCredentialServices.manager.status(reference)).toBe('missing')
})

test('a failed key clear is retried by the next Save, so the old key is not left behind', async () => {
  const reference = modelConnectionCredentialRef(openRouter)
  const clear = spyOn(appCredentialServices.manager, 'clear').mockImplementationOnce(() =>
    Promise.reject(new Error('The credential store is locked'))
  )
  try {
    const editor = openEditor('model-design')
    editor.updateProvider('anthropic')
    expect(await editor.save()).toBe('partial')
    expect(await appCredentialServices.manager.status(reference)).not.toBe('missing')
    // Save again once the credential store answers.
    expect(await editor.save()).toBe('saved')
    expect(await appCredentialServices.manager.status(reference)).toBe('missing')
  } finally {
    clear.mockRestore()
  }
})

test('moving one of two models off a provider keeps that provider’s connection and key', async () => {
  const reference = modelConnectionCredentialRef(openRouter)
  const [design] = aiModelSettings.value.models
  aiModelSettings.value.models.push({ ...design, id: 'model-helper', name: 'Helper' })
  const editor = openEditor('model-helper')
  editor.updateProvider('anthropic')
  expect(await editor.save()).toBe('saved')
  expect(aiModelSettings.value.connections.map(({ id }) => id)).toContain(openRouter.id)
  expect(await appCredentialServices.manager.status(reference)).not.toBe('missing')
})
