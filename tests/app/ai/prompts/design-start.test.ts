import { afterEach, expect, test } from 'bun:test'

import { effectScope } from 'vue'

import { BUILT_IN_DESIGN_PROMPT, systemPrompt } from '@/app/ai/chat/system-prompt'
import { PROMPT_DEFINITIONS } from '@/app/ai/prompts/definitions'
import { renderPrompt } from '@/app/ai/prompts/engine'
import { useDesignPromptSetting, useTemplatePromptSetting } from '@/app/ai/prompts/settings/use'
import { DEFAULT_APP_PREFERENCES, updatePromptPreferences } from '@/app/settings/preferences/store'

const scope = effectScope()

afterEach(() => {
  updatePromptPreferences(structuredClone(DEFAULT_APP_PREFERENCES.prompts))
})

function occurrences(text: string, part: string): number {
  return text.split(part).length - 1
}

test('Start from Pairdraw’s sends Pairdraw’s Design instructions once, not twice', () => {
  const setting = scope.run(() => useDesignPromptSetting())
  if (!setting) throw new Error('no setting')
  // Settings > Prompts > Design: the mode is the default "Add to Pairdraw’s"; click Start.
  expect(setting.mode.value).toBe('add')
  setting.startFromBuiltIn()
  expect(occurrences(systemPrompt(), BUILT_IN_DESIGN_PROMPT)).toBe(1)
})

test('a chat-title prompt cleared in Settings falls back to Pairdraw’s, not an empty prompt', async () => {
  const setting = scope.run(() => useTemplatePromptSetting('title'))
  if (!setting) throw new Error('no setting')
  // Select all and delete in the Chat titles editor: no error is shown and the text is saved.
  setting.text.value = ''
  const variables = PROMPT_DEFINITIONS.title.variables
  const prompt = await renderPrompt('title', variables)
  expect(prompt).not.toBe('')
})
