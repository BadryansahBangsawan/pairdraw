import { expect, test } from 'bun:test'

import { APP_MENU_SCHEMA } from '@/app/shell/menu/schema'

test('View › Annotations is a checkbox without the annotation tool shortcut', () => {
  const view = APP_MENU_SCHEMA.find((menu) => menu.label === 'View')
  const item = view?.items.find((entry) => entry.id === 'view-annotations')
  expect(item).toMatchObject({ label: 'Annotations', checkbox: true })
  expect(item?.shortcut).toBeUndefined()
})
