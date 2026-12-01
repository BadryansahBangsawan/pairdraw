import { expect, test } from 'bun:test'

import { createPanelStatus } from '@/app/code/panel-status'

function setup() {
  let version = 0
  const panel = createPanelStatus(() => version)
  return {
    panel,
    /** A person's edit at a new version. */
    edit() {
      version += 1
      panel.edited()
      return version
    },
    /** Another edit supersedes the current version. */
    supersede() {
      version += 1
      panel.edited()
      return version
    }
  }
}

test('a person edit says updating until its preview lands', () => {
  const { panel, edit } = setup()
  const version = edit()
  expect(panel.status.value).toBe('updating')

  panel.succeeded(version)
  expect(panel.status.value).toBe('updated')
})

test('a failed preview says so', () => {
  const { panel, edit } = setup()
  const version = edit()
  panel.failed(version)
  expect(panel.status.value).toBe('error')
})

test('a superseded preview leaves the newer edit updating until it renders', () => {
  const { panel, edit, supersede } = setup()
  const first = edit()
  const second = supersede()

  // The older preview's outcome cannot speak for the draft the person now holds.
  expect(panel.begin(first, false, 'name="Card"')).toBe(false)
  panel.succeeded(first)
  panel.failed(first)
  expect(panel.status.value).toBe('updating')

  panel.succeeded(second)
  expect(panel.status.value).toBe('updated')
})

test('an empty or whitespace draft settles idle instead of updating', () => {
  const { panel, edit } = setup()

  const empty = edit()
  expect(panel.begin(empty, false, '')).toBe(false)
  expect(panel.status.value).toBe('idle')

  const whitespace = edit()
  expect(panel.begin(whitespace, false, ' \n\t')).toBe(false)
  expect(panel.status.value).toBe('idle')

  const content = edit()
  expect(panel.begin(content, false, '<Frame />')).toBe(true)
  expect(panel.status.value).toBe('updating')
})

test('a reset returns the panel to idle', () => {
  const { panel, edit } = setup()
  const version = edit()
  expect(panel.status.value).toBe('updating')
  panel.succeeded(version)
  expect(panel.status.value).toBe('updated')
  panel.reset()
  expect(panel.status.value).toBe('idle')
})
