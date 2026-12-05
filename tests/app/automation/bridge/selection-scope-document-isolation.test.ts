import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import { makeFigmaFromStore } from '@/app/automation/bridge/figma-factory'
import { createAutomationCommandHandlers } from '@/app/automation/bridge/handlers'
import { closeTab, createTab, getActiveTabId, getTabsSnapshot, switchTab } from '@/app/tabs'
import { windowDocumentId } from '@/app/window/identity'

import { setupGlobals } from '#tests/helpers/automation/globals'

const { handleRequest } = createAutomationCommandHandlers(makeFigmaFromStore)

function activeStore() {
  const tab = getTabsSnapshot().find((entry) => entry.id === getActiveTabId())
  if (!tab) throw new Error('No active tab')
  return tab.store
}

beforeEach(() => {
  setupGlobals()
})

afterEach(async () => {
  for (const tab of getTabsSnapshot()) {
    await closeTab(tab.id, 'discard')
  }
})

describe('selection-only MCP scope stays on the active document and page', () => {
  test('refuses document_id targeting a background document tab', async () => {
    const privateTab = createTab()
    privateTab.store.state.documentName = 'Confidential Roadmap'
    const privatePage = privateTab.store.state.currentPageId
    const secretCard = privateTab.store.graph.createNode('FRAME', privatePage, {
      name: 'Secret Card',
      width: 240,
      height: 120
    })
    privateTab.store.select([secretCard.id])

    const publicTab = createTab()
    publicTab.store.state.documentName = 'Public Button'
    const publicPage = publicTab.store.state.currentPageId
    const button = publicTab.store.graph.createNode('FRAME', publicPage, {
      name: 'Shared Button',
      width: 120,
      height: 40
    })
    publicTab.store.select([button.id])
    switchTab(publicTab.id)

    await expect(
      handleRequest(activeStore(), 'tool', {
        name: 'get_selection',
        scope: 'selection',
        document_id: windowDocumentId(privateTab.id),
        args: {}
      })
    ).rejects.toThrow(/selection|document/i)

    await expect(
      handleRequest(activeStore(), 'tool', {
        name: 'get_node',
        scope: 'selection',
        document_id: windowDocumentId(privateTab.id),
        args: { id: secretCard.id }
      })
    ).rejects.toThrow(/selection|document/i)
  })

  test('refuses page_id targeting an unshown page in selection scope', async () => {
    const tab = createTab()
    const shownPage = tab.store.state.currentPageId
    const selected = tab.store.graph.createNode('FRAME', shownPage, {
      name: 'Selected Frame',
      width: 100,
      height: 100
    })
    tab.store.select([selected.id])
    const hiddenPage = tab.store.graph.addPage('Internal Notes')

    await expect(
      handleRequest(activeStore(), 'tool', {
        name: 'get_selection',
        scope: 'selection',
        page_id: hiddenPage.id,
        args: {}
      })
    ).rejects.toThrow(/selection|page/i)
  })
})
