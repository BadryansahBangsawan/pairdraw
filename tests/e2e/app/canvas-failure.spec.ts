import { expect, test } from '#tests/e2e/fixtures'

test('a canvas that cannot start offers Try again with focus, then gives focus back', async ({
  page
}) => {
  test.setTimeout(120_000)
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext
    Reflect.set(window, '__qaGl', false)
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      type: string,
      ...rest: unknown[]
    ) {
      if (type === 'webgl' || type === 'webgl2' || type === 'experimental-webgl') {
        if (!Reflect.get(window, '__qaGl')) return null
      }
      return original.apply(this, [type, ...rest] as never)
    } as typeof HTMLCanvasElement.prototype.getContext
  })
  await page.goto('/?test')
  await expect(page.getByTestId('canvas-failure')).toBeVisible({ timeout: 30_000 })
  await expect(page.getByTestId('canvas-failure-retry')).toBeFocused()

  await page.evaluate(() => Reflect.set(window, '__qaGl', true))
  await page.getByTestId('canvas-failure-retry').click()
  await expect(page.getByTestId('canvas-element')).toBeFocused({ timeout: 30_000 })
})
