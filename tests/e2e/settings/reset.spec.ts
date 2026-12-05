import { expect, test } from '@playwright/test'

import { CanvasHelper } from '#tests/helpers/canvas'

test('a changed setting offers Reset to default, which puts the default back', async ({ page }) => {
  await page.goto('/?test')
  await new CanvasHelper(page).waitForInit()
  await page.keyboard.press('ControlOrMeta+,')
  await page.getByTestId('settings-section-editor').click()
  const editor = page.getByTestId('settings-editor-panel')
  // Nothing has been changed, so no row offers a reset; the toolbar's own stays its section's.
  await expect(editor.locator('[data-settings-reset]')).toHaveCount(0)

  const zoomSpeed = page.getByTestId('settings-zoom-speed')
  await zoomSpeed.click()
  await page.getByRole('option', { name: '2×' }).click()
  const reset = editor
    .locator('[data-slot=settings-row]')
    .filter({ hasText: 'Zoom speed' })
    .getByRole('button', { name: 'Reset to default' })
  await expect(reset).toHaveCount(1)
  await expect(editor.locator('[data-settings-reset]')).toHaveCount(1)

  await reset.click()
  await expect(zoomSpeed).toContainText('1×')
  await expect(reset).toHaveCount(0)
})

test('clicking the label of a modified theme row does not reset the setting', async ({ page }) => {
  await page.goto('/?test')
  await new CanvasHelper(page).waitForInit()
  await page.keyboard.press('ControlOrMeta+,')
  const general = page.getByTestId('settings-general-panel')
  const themeRow = general.locator('[data-slot=settings-row]').filter({ hasText: 'Theme' })
  const themeSelect = themeRow.getByRole('combobox')

  await themeSelect.click()
  await page.getByRole('option', { name: 'Light' }).click()
  await expect(themeSelect).toContainText('Light')
  await expect(themeRow.locator('[data-settings-reset]')).toHaveCount(1)

  // Clicking the label text should target the select, not activate the reset button.
  await themeRow.getByText('Theme', { exact: true }).click()
  await expect(themeSelect).toContainText('Light')
})
