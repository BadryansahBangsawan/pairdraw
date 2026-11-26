import { expect, test } from '@playwright/test'

import { CanvasHelper } from '#tests/helpers/canvas'

// NOT RUN: written for the post-v0.21.0 gate; the release window allows single-file engine tests
// only. Run this file with E2E.LOCK held once the tag is out.

test('combines two components as variants and undoes as one step', async ({ page }) => {
  const canvas = new CanvasHelper(page)
  await page.goto('/?test')
  await canvas.waitForInit()

  const ids = await page.evaluate(() => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const pageId = store.state.currentPageId
    const a = store.graph.createNode('COMPONENT', pageId, {
      name: 'Button',
      x: 100,
      y: 100,
      width: 80,
      height: 40
    })
    const b = store.graph.createNode('COMPONENT', pageId, {
      name: 'Card',
      x: 240,
      y: 160,
      width: 80,
      height: 40
    })
    store.select([a.id, b.id])
    return { a: a.id, b: b.id }
  })

  await page.locator('[data-test-id="combine-as-variants"]').click()
  await expect(page.locator('[data-test-id="add-variant"]')).toBeVisible()

  const combined = await page.evaluate(({ a, b }) => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const nodeA = store.graph.getNode(a)
    const nodeB = store.graph.getNode(b)
    const set = store.graph.getNode(nodeA?.parentId ?? '')
    return {
      setType: set?.type,
      setName: set?.name,
      children: set?.childIds.length,
      definitions: set?.componentPropertyDefinitions?.map((item) => ({
        name: item.name,
        options: item.variantOptions
      })),
      names: [nodeA?.name, nodeB?.name]
    }
  }, ids)
  expect(combined.setType).toBe('COMPONENT_SET')
  expect(combined.children).toBe(2)
  expect(combined.definitions).toEqual([{ name: 'Property 1', options: ['Button', 'Card'] }])
  expect(combined.names).toEqual(['Button', 'Card'])

  await page.keyboard.press('Control+z')
  const restored = await page.evaluate(({ a, b }) => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const pageId = store.state.currentPageId
    const nodeA = store.graph.getNode(a)
    const nodeB = store.graph.getNode(b)
    return {
      parents: [nodeA?.parentId, nodeB?.parentId],
      positions: [nodeA?.x, nodeA?.y, nodeB?.x, nodeB?.y],
      pageId
    }
  }, ids)
  expect(restored.parents).toEqual([restored.pageId, restored.pageId])
  expect(restored.positions).toEqual([100, 100, 240, 160])
})
