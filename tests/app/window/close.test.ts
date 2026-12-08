import { beforeEach, describe, expect, test } from 'bun:test'

import { createHomeTab, createTab, getTabsSnapshot, openNewFileTab, replaceTabs } from '@/app/tabs'
import { closeActiveTabOrWindow } from '@/app/window/close'

let windowsClosed = 0
const closeWindow = async () => {
  windowsClosed += 1
}

beforeEach(() => {
  replaceTabs([])
  windowsClosed = 0
})

describe('closeActiveTabOrWindow', () => {
  test('closes the tab in front before the window', async () => {
    openNewFileTab()
    await closeActiveTabOrWindow({ closeWindow, desktop: true })

    expect(windowsClosed).toBe(0)
    expect(getTabsSnapshot().some((tab) => tab.kind === 'new-file')).toBe(false)
  })

  test('closes the window once only Home is left', async () => {
    createHomeTab()
    await closeActiveTabOrWindow({ closeWindow, desktop: true })

    expect(windowsClosed).toBe(1)
  })

  test('keeps the window while Home is active beside another tab', async () => {
    createHomeTab()
    createTab()
    createHomeTab()

    await closeActiveTabOrWindow({ closeWindow, desktop: true })

    expect(windowsClosed).toBe(0)
    expect(getTabsSnapshot()).toHaveLength(2)
  })

  test('leaves the browser window alone', async () => {
    createHomeTab()
    await closeActiveTabOrWindow({ closeWindow, desktop: false })

    expect(windowsClosed).toBe(0)
  })
})
