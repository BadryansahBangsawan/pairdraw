import { expect, test } from '@playwright/test'

test('the switch shows a mixed value instead of looking off', async ({ page }) => {
  await page.goto('/iframe.html?id=design-system-toggles-switch--mixed&viewMode=story')
  const control = page.getByRole('switch', { name: 'Review designs', exact: true })
  await expect(control).toHaveAttribute('aria-checked', 'mixed')
  await expect(control).toHaveAttribute('data-mixed', 'true')
})

test('a mixed axis reads Mixed and its slider waits for a value', async ({ page }) => {
  await page.goto('/iframe.html?id=design-system-inputs-font-axis--mixed&viewMode=story')
  await expect(page.getByText('Mixed', { exact: true })).toBeVisible()
  const slider = page.locator('[data-property="font-axis-slider-wght"]')
  await expect(slider).toHaveAttribute('data-mixed', 'true')
  await expect(slider).toHaveAttribute('data-disabled', '')
  // The field still accepts a value; the disabled slider cannot send one on its own.
  await expect(page.getByRole('spinbutton', { name: 'Weight', exact: true })).toBeVisible()
})

test('an on switch reports its checked state', async ({ page }) => {
  await page.goto('/iframe.html?id=design-system-toggles-switch--on&viewMode=story')
  const control = page.getByRole('switch', { name: 'Review designs', exact: true })
  await expect(control).toHaveAttribute('aria-checked', 'true')
})

test('a disabled switch keeps its checked value', async ({ page }) => {
  await page.goto('/iframe.html?id=design-system-toggles-switch--disabled&viewMode=story')
  const control = page.getByRole('switch', { name: 'Review designs', exact: true })
  await expect(control).toHaveAttribute('aria-checked', 'true')
  await expect(control).toBeDisabled()
})
