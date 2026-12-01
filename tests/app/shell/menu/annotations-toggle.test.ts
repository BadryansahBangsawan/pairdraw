import { expect, test } from 'bun:test'

import { APP_MENU_SCHEMA, type AppMenuActionItem } from '@/app/shell/menu/schema'

test('View › Annotations is a checkbox without the annotation tool shortcut', () => {
  const view = APP_MENU_SCHEMA.find((menu) => menu.label === 'View')
  const item = view?.items.find(
    (entry): entry is AppMenuActionItem => 'id' in entry && entry.id === 'view-annotations'
  )
  if (!item) throw new Error('view-annotations is missing from the View menu schema')
  expect(item).toMatchObject({ label: 'Annotations', checkbox: true })
  expect('shortcut' in item).toBe(false)
})
