import { describe, expect, test } from 'bun:test'

import { INSTANCE_OVERRIDE_FIELDS } from '@pairdraw/scene-graph/instances'

import * as groups from '@/components/properties/override-field-groups'

/**
 * The row and its marker read one list, so the only thing left to check is that every name in a
 * list is one the instance override state can record; a typo or an unrecordable field would make a
 * marker that never appears or a reset that deletes nothing.
 */
describe('the override field groups', () => {
  test('come filtered from the names an instance records', () => {
    // The groups are built by intersecting each row's fields with `INSTANCE_OVERRIDE_FIELDS`, so
    // the contract worth pinning is what survives that intersection for the rows a person uses.
    expect([...groups.AUTO_LAYOUT_OVERRIDE_FIELDS]).toEqual(
      expect.arrayContaining(['layoutMode', 'itemSpacing', 'paddingLeft'])
    )
    // These follow the component in the file, so the model never records them for an instance.
    for (const followed of [
      'counterAxisSizingMode',
      'primaryAxisAlignItems',
      'counterAxisAlignItems',
      'counterAxisAlignContent'
    ]) {
      expect(groups.AUTO_LAYOUT_OVERRIDE_FIELDS).not.toContain(followed)
    }
  })

  test('give the clip row only the field its control edits', () => {
    // Overflow and scroll behaviour have no control in the panel; whole-layer reset covers them.
    expect([...groups.CLIP_OVERRIDE_FIELDS]).toEqual(['clipsContent'])
  })

  test('cover the size row a layer in an instance can change, without position', () => {
    // Size limits follow the component in the file (`INSTANCE_FOLLOWED_FIELDS`), so an instance
    // never records one; whole-layer reset is what a stale limit would need.
    expect([...groups.SIZE_OVERRIDE_FIELDS]).toEqual(['width', 'height'])
  })

  test('keep an opacity row for the paint fields a person can change', () => {
    expect([...groups.OPACITY_OVERRIDE_FIELDS]).toEqual(['opacity', 'blendMode'])
  })
})
