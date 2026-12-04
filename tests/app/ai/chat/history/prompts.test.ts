import { describe, expect, test } from 'bun:test'

import type { UIMessage } from 'ai'
import { computed, nextTick, ref } from 'vue'

import { appendFileContext, appendSkillContext } from '@/app/ai/chat/context'
import { createPromptHistory, createPromptRecall, sentPrompts } from '@/app/ai/chat/history/prompts'
import { setVisibleMessageText } from '@/app/ai/chat/presentation'

function user(id: string, text: string): UIMessage {
  return { id, role: 'user', parts: [{ type: 'text', text }] }
}

function assistant(id: string, text: string): UIMessage {
  return { id, role: 'assistant', parts: [{ type: 'text', text }] }
}

describe('sent prompts', () => {
  test('lists what the person sent, oldest first, without replies or notes for the model', () => {
    const withFile = appendFileContext('Use these tokens', [
      { name: 'tokens.css', mediaType: 'text/css', text: ':root { --brand: red; }' }
    ])
    const withSkill = appendSkillContext('/audit the page', {
      name: 'audit',
      instructions: 'Check contrast.'
    })
    const messages = [
      user('first', 'Draw a card'),
      assistant('reply', 'Done.'),
      user('second', withFile),
      user('third', withSkill)
    ]
    expect(sentPrompts(messages)).toEqual(['Draw a card', 'Use these tokens', '/audit the page'])
  })

  test('shows a prompt as the transcript does, and lists a repeated prompt once', () => {
    const id = crypto.randomUUID()
    setVisibleMessageText(id, 'Make it blue')
    const messages = [
      user(crypto.randomUUID(), 'Make it blue'),
      user(id, 'Make it blue\n\n[Referenced nodes — identifiers and labels only]'),
      user(crypto.randomUUID(), '   ')
    ]
    expect(sentPrompts(messages)).toEqual(['Make it blue'])
  })
})

describe('prompt recall', () => {
  const prompts = ['First', 'Second', 'Third']

  test('Up from an empty field walks back from the latest prompt, and stops at the oldest', () => {
    const recall = createPromptRecall(() => prompts)
    expect(recall.older('')).toBe('Third')
    expect(recall.older('Third')).toBe('Second')
    expect(recall.older('Second')).toBe('First')
    expect(recall.older('First')).toBeNull()
  })

  test('Down walks forward again and past the latest empties the field', () => {
    const recall = createPromptRecall(() => prompts)
    recall.older('')
    recall.older('Third')
    expect(recall.newer('Second')).toBe('Third')
    expect(recall.newer('Third')).toBe('')
    expect(recall.newer('')).toBeNull()
  })

  test('leaves the arrows to the caret over a draft or an edited recalled prompt', () => {
    const recall = createPromptRecall(() => prompts)
    expect(recall.older('A draft')).toBeNull()
    expect(recall.newer('A draft')).toBeNull()
    expect(recall.older('')).toBe('Third')
    expect(recall.older('Third, but bolder')).toBeNull()
    expect(recall.newer('Third, but bolder')).toBeNull()
  })

  test('has nothing to recall before the first prompt', () => {
    const recall = createPromptRecall(() => [])
    expect(recall.older('')).toBeNull()
  })

  test('starts over from the latest prompt once a new one is sent', () => {
    const sent = ['First']
    const recall = createPromptRecall(() => sent)
    expect(recall.older('')).toBe('First')
    sent.push('Second')
    expect(recall.older('')).toBe('Second')
  })
})

describe('prompt history for the composer', () => {
  test('keeps the same array while only a reply streams', async () => {
    const messages = ref<UIMessage[]>([user('u1', 'Draw a card')])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [...messages.value, assistant('a1', 'Working')]
    await nextTick()
    expect(prompts.value).toBe(first)
    messages.value = [...messages.value.slice(0, -1), assistant('a1', 'Done')]
    await nextTick()
    expect(prompts.value).toBe(first)
  })

  test('hands over a new array after a new prompt is sent', async () => {
    const messages = ref<UIMessage[]>([user('u1', 'Draw a card')])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [...messages.value, user('u2', 'Make it blue'), assistant('a1', 'Done')]
    await nextTick()
    expect(prompts.value).not.toBe(first)
    expect(prompts.value).toEqual(['Draw a card', 'Make it blue'])
  })

  test('hands over a new array after a prompt is edited', async () => {
    const messages = ref<UIMessage[]>([user('u1', 'Draw a card'), assistant('a1', 'Done')])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [user('u1', 'Draw a blue card'), assistant('a1', 'Done')]
    await nextTick()
    expect(prompts.value).not.toBe(first)
    expect(prompts.value).toEqual(['Draw a blue card'])
  })

  test('hands over a new array after a prompt is deleted', async () => {
    const messages = ref<UIMessage[]>([
      user('u1', 'Draw a card'),
      assistant('a1', 'Done'),
      user('u2', 'Make it blue')
    ])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [user('u1', 'Draw a card'), assistant('a1', 'Done')]
    await nextTick()
    expect(prompts.value).not.toBe(first)
    expect(prompts.value).toEqual(['Draw a card'])
  })

  test('hands over the prompts of a conversation switched to', async () => {
    const messages = ref<UIMessage[]>([user('u1', 'Draw a card')])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [user('u2', 'Make it blue')]
    await nextTick()
    expect(prompts.value).not.toBe(first)
    expect(prompts.value).toEqual(['Make it blue'])
  })

  test('keeps the array when a conversation switch shows the same prompts', async () => {
    const messages = ref<UIMessage[]>([user('u1', 'Draw a card'), assistant('a1', 'Done')])
    const prompts = computed(createPromptHistory(() => messages.value))
    const first = prompts.value
    messages.value = [user('u2', 'Draw a card')]
    await nextTick()
    expect(prompts.value).toBe(first)
  })
})
