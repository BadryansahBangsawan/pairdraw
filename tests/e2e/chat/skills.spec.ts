import { expect, test } from '#tests/helpers/chat/fixture'

test('/ offers the built-in skills, and running one sends its instructions', async ({
  configuredChat: chat
}) => {
  const { page } = chat
  await chat.input.click()
  await page.keyboard.type('/skill:front')
  const option = page.getByRole('option', { name: /skill:frontend-design/ })
  // The list shows the vendored SKILL.md description, not a translated app summary.
  await expect(option).toContainText('Guidance for distinctive, intentional visual design')
  await option.click()
  await page.keyboard.type('design a landing page')
  await expect(chat.input).toHaveText('/skill:frontend-design design a landing page')
  await page.keyboard.press('Enter')

  await expect(chat.userMessage()).toContainText('/skill:frontend-design design a landing page')
  const request = await page.evaluate(() => document.documentElement.dataset.lastChatRequest)
  expect(request).toContain('<skill name="frontend-design">')
  expect(request).toContain('# Frontend Design')
})

test('Pick a skill starts the message with the skill, replacing one picked before', async ({
  configuredChat: chat
}) => {
  const { page } = chat
  const picker = page.getByTestId('chat-skill-picker')

  await chat.input.click()
  await page.keyboard.type('tidy the hero')
  await picker.click()
  const menu = page.getByRole('menu', { name: 'Pick a skill' })
  await expect(menu.getByRole('group', { name: 'Built-in' })).toBeVisible()
  await menu.getByRole('menuitem', { name: /^frontend-design/ }).click()
  await expect(menu).toBeHidden()
  await expect(chat.input).toHaveText('/skill:frontend-design tidy the hero')
  await expect(chat.input).toBeFocused()

  await picker.click()
  await page.getByRole('menuitem', { name: /^design-system/ }).click()
  await expect(chat.input).toHaveText('/skill:design-system tidy the hero')
})

test('Pick a skill leads to the skills in Settings', async ({ configuredChat: chat }) => {
  const { page } = chat
  await page.getByTestId('chat-skill-picker').click()
  await page.getByRole('menuitem', { name: 'Manage skills…' }).click()
  const panel = page.getByTestId('settings-skills-panel')
  await expect(panel.locator('[data-group="builtin"]')).toBeVisible()

  // With the built-in skills off and none of the user's own, the menu says so.
  await panel
    .locator('[data-group="builtin"]')
    .getByRole('switch', { name: 'Built-in', exact: true })
    .click()
  await page.getByTestId('app-settings-done').click()
  await page.getByTestId('chat-skill-picker').click()
  const menu = page.getByRole('menu', { name: 'Pick a skill' })
  await expect(menu).toContainText('No skills are turned on.')
  await expect(menu).toHaveAccessibleDescription('No skills are turned on.')
})
