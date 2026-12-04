import { expect, test } from '@playwright/test'
test('picking a model changes the Design role', async ({ page }) => {
  await page.goto('/iframe.html?id=app-chat-profile-select--switching-design-model&viewMode=story')
  const trigger = page.getByRole('combobox', { name: 'Model: pick' })
  await trigger.click()
  await page.getByRole('option', { name: /Model B/ }).click()
  await trigger.click()
  await expect(page.getByRole('option', { name: /Model B/ })).toHaveAttribute(
    'aria-selected',
    'true'
  )
})
test('a disabled picker cannot open', async ({ page }) => {
  await page.goto('/iframe.html?id=app-chat-profile-select--disabled&viewMode=story')
  await expect(page.getByRole('combobox', { name: 'Model: pick' })).toBeDisabled()
})
