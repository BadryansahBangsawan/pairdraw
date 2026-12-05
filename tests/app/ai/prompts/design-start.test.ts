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

test('Start from Pairdraw’s warns that Pairdraw’s instructions are off only once the copy is edited', () => {
  const setting = scope.run(() => useDesignPromptSetting())
  if (!setting) throw new Error('no setting')
  setting.startFromBuiltIn()
  // Pairdraw's exact text is still what the chat is sent, so nothing is off yet.
  expect(setting.replaced.value).toBe(false)
  setting.text.value = `${BUILT_IN_DESIGN_PROMPT}\n\nUse the 8px grid.`
  expect(setting.replaced.value).toBe(true)
})

test('a chat-title prompt cleared in Settings falls back to Pairdraw’s, not an empty prompt', async () => {
  const variables = PROMPT_DEFINITIONS.title.variables
  const builtIn = await renderPrompt('title', variables)
  const setting = scope.run(() => useTemplatePromptSetting('title'))
  if (!setting) throw new Error('no setting')
  // Select all and delete in the Chat titles editor: no error is shown and the text is saved.
  setting.text.value = ''
  expect(await renderPrompt('title', variables)).toBe(builtIn)
})

test('a compaction prompt that renders blank falls back to Pairdraw’s', async () => {
  const builtIn = await renderPrompt('summary', {})
  const setting = scope.run(() => useTemplatePromptSetting('summary'))
  if (!setting) throw new Error('no setting')
  setting.text.value = '{% if false %}Summarize.{% endif %}\n'
  expect(await renderPrompt('summary', {})).toBe(builtIn)
})

async function settled(check: () => boolean): Promise<void> {
  for (let tries = 0; tries < 100 && !check(); tries++) await Bun.sleep(10)
}

test('a cleared template says in Settings that Pairdraw’s prompt is used', async () => {
  const setting = scope.run(() => useTemplatePromptSetting('title'))
  if (!setting) throw new Error('no setting')
  await settled(() => setting.preview.value !== '')
  expect(setting.usesBuiltIn.value).toBe(false)
  setting.text.value = ''
  await settled(() => setting.preview.value === '')
  expect(setting.usesBuiltIn.value).toBe(true)
  setting.text.value = 'Name this chat: {{ request }}'
  await settled(() => setting.preview.value !== '')
  expect(setting.usesBuiltIn.value).toBe(false)
})
