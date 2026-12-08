import { describe, expect, test } from 'bun:test'

import type { Tab } from '@/app/tabs'
import { sessionOfTabs } from '@/app/tabs/session'

import { asDouble } from '#tests/helpers/doubles'

function tab(id: string, path: string | null, pageId = 'page-1'): Tab {
  return asDouble<Tab>({
    id,
    kind: 'document',
    store: {
      getDocumentFilePath: () => path,
      state: { currentPageId: pageId }
    }
  })
}

describe('the session a tab list describes', () => {
  test('keeps each file path and the page it showed, in tab order', () => {
    const session = sessionOfTabs(
      [
        asDouble<Tab>({ id: 'home', kind: 'home', store: {} }),
        tab('one', '/Users/someone/Designs/landing.fig', 'page-landing'),
        tab('untitled', null),
        tab('two', '/Users/someone/Designs/dashboard.pen', 'page-dashboard')
      ],
      'two'
    ).session

    expect(session).toEqual({
      tabs: [
        { path: '/Users/someone/Designs/landing.fig', pageId: 'page-landing' },
        { path: '/Users/someone/Designs/dashboard.pen', pageId: 'page-dashboard' }
      ],
      activeIndex: 1
    })
  })

  test('falls back to the first file when the tab in front has no path', () => {
    const session = sessionOfTabs([tab('one', '/tmp/one.fig'), tab('untitled', null)], 'untitled')

    expect(session.session.activeIndex).toBe(0)
    expect(session.opened).toBe(1)
  })
})
