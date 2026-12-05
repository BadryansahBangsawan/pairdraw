import type { Page } from '@playwright/test'

import { expect, openChatEditor, test } from '#tests/helpers/chat/fixture'
import { injectToolLoopTransport } from '#tests/helpers/chat/tool-loop'

const cardCount = (page: Page) =>
  page.evaluate(() => {
    const graph = window.pairdraw?.getStore?.().graph
    return graph ? [...graph.nodes.values()].filter((node) => node.name === 'Card').length : -1
  })

test('the built-in chat edits without asking', async ({ configuredChat: chat, page }) => {
  await injectToolLoopTransport(page)
  await chat.submit('Add a card')
  await expect(chat.assistantMessage()).toContainText('Done')
  await expect(page.getByTestId('acp-permission-dialog')).toBeHidden()
  expect(await cardCount(page)).toBe(1)
})

test('Always allow is off until it is turned on in Settings → AI', async ({ page }) => {
  await openChatEditor(page)
  await page.getByTestId('app-settings-trigger').click()
  await page.getByTestId('settings-section-ai').click()
  const toggle = page.getByTestId('settings-ai-always-allow')
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
})
