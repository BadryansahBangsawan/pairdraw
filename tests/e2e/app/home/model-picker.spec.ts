import type { Page, Route } from '@playwright/test'
import { expect, test } from '@playwright/test'

import { CanvasHelper } from '#tests/helpers/canvas'
import { CATALOG_ONLY_MODEL, routeModelCatalog } from '#tests/helpers/chat/catalog'
import { ChatHarness } from '#tests/helpers/chat/harness'
const CORS_HEADERS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': '*',
  'access-control-allow-methods': 'POST, OPTIONS'
}
/** Answers every OpenRouter completion with a streamed reply, keeping each request's body. */
async function answerOpenRouter(route: Route, sent: object[]): Promise<void> {
  if (route.request().method() === 'OPTIONS') {
    await route.fulfill({ status: 204, headers: CORS_HEADERS })
    return
  }
  sent.push(route.request().postDataJSON() as object)
  const chunk = (delta: object, finish: string | null) =>
    `data: ${JSON.stringify({
      id: 'model-picker-test',
      object: 'chat.completion.chunk',
      created: 0,
      model: 'test/model',
      choices: [{ index: 0, delta, finish_reason: finish }]
    })}\n\n`
  await route.fulfill({
    headers: CORS_HEADERS,
    contentType: 'text/event-stream',
    body:
      chunk({ role: 'assistant', content: 'Done' }, null) + chunk({}, 'stop') + 'data: [DONE]\n\n'
  })
}
/** A fresh editor with the catalog mocked, and a first OpenRouter model saved through Settings. */
async function configureEditor(page: Page): Promise<ChatHarness> {
  await routeModelCatalog(page)
  const chat = new ChatHarness(page)
  await chat.open()
  await new CanvasHelper(page).waitForInit()
  await chat.configureOpenRouter('sk-or-test-key-12345')
  await chat.closeChat()
  return chat
}
/** Adds a second OpenRouter model beside the configured one, with its own model ID. */
async function addBackupModel(page: Page, modelID: string): Promise<void> {
  await page.getByTestId('app-settings-trigger').click()
  await page.getByTestId('settings-section-ai').click()
  await page.getByTestId('settings-add-model').click()
  const editor = page.getByTestId('settings-model-editor')
  await editor.locator('[data-provider="openrouter"]').click()
  await page.getByLabel('Model ID').click()
  await expect(page.getByRole('option', { name: CATALOG_ONLY_MODEL })).toBeVisible()
  await page.getByRole('option', { name: 'Custom model…' }).click()
  await page.getByTestId('provider-settings-custom-model').fill(modelID)
  await page.getByLabel('Name').fill('Backup Model')
  await page.getByTestId('provider-settings-api-key').fill('sk-or-test-key-12345')
  await page.getByRole('button', { name: 'Save model' }).click()
  await page.getByTestId('app-settings-done').click()
}
/** Opens Home's own picker, not the chat column's, and chooses `name`. */
async function chooseHomeModel(page: Page, name: RegExp): Promise<void> {
  const home = page.getByTestId('recent-files-home')
  await home.getByTestId('home-model-selector').click()
  await page.getByRole('option', { name }).click()
}
test('Home switches the design model and sends the next prompt to it', async ({ page }) => {
  const sent: object[] = []
  await page.route('https://openrouter.ai/api/v1/chat/completions', (route) =>
    answerOpenRouter(route, sent)
  )
  const chat = await configureEditor(page)
  const backupModelID = 'meta-llama/llama-3.3-70b-instruct'
  await addBackupModel(page, backupModelID)
  await page.getByTestId('tabbar-new').click()
  const home = page.getByTestId('recent-files-home')
  const identity = home.getByTestId('home-model-selector')
  await expect(identity).toHaveAccessibleName(/^Model: .+/)
  // Enter opens the shared picker and Escape closes it without changing the choice.
  await identity.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('option', { name: /Backup Model/ })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(identity).toBeFocused()
  await identity.click()
  await page.getByRole('option', { name: /Backup Model/ }).click()
  await expect(identity).toHaveAccessibleName('Model: Backup Model')
  // Escape closes without changing the choice and the trigger keeps focus.
  await identity.click()
  await page.keyboard.press('Escape')
  await expect(identity).toHaveAccessibleName('Model: Backup Model')
  await expect(identity).toBeFocused()
  const prompt = home.getByRole('textbox', { name: 'Describe a design' })
  await prompt.fill('A pricing page with three plans')
  await prompt.press('Enter')
  await expect(home).toBeHidden()
  await expect(chat.userMessage()).toContainText('A pricing page with three plans')
  await expect.poll(() => sent.length, { timeout: 15_000 }).toBeGreaterThan(0)
  expect(sent[0]).toMatchObject({ model: backupModelID })
})
test('Home does not warn about losing a document chat context', async ({ page }) => {
  const chat = await configureEditor(page)
  await addBackupModel(page, 'meta-llama/llama-3.3-70b-instruct')
  // Leave a message in the document's chat, which still sits mounted while Home shows.
  await page.route('https://openrouter.ai/api/v1/chat/completions', (route) =>
    answerOpenRouter(route, [])
  )
  await chat.openChat()
  await chat.submit('Draw a card')
  await expect(chat.assistantMessage()).toContainText('Done', { timeout: 15_000 })
  await page.getByTestId('tabbar-new').click()
  const home = page.getByTestId('recent-files-home')
  await chooseHomeModel(page, /Backup Model/)
  await expect(page.getByRole('alertdialog')).toHaveCount(0)
  await expect(home.getByTestId('home-model-selector')).toHaveAccessibleName('Model: Backup Model')
})
