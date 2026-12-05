import { expect, test } from 'bun:test'

import { strToU8, zipSync } from 'fflate'

import { skillFromArchive, skillFromUpload } from '@/app/ai/skills/sources/uploaded'

const OVER_ONE_MEGABYTE = `---\nname: grid\ndescription: Lay out pages on a grid.\n---\n${'8'.repeat(1024 * 1024)}`

test('an archive whose SKILL.md is too large is refused as too large, as the bare file is', async () => {
  const bare = await skillFromUpload(new File([OVER_ONE_MEGABYTE], 'SKILL.md'))
  expect(bare).toEqual({ ok: false, reason: 'too-large', limit: 'skill-file' })

  const zipped = skillFromArchive(zipSync({ 'grid/SKILL.md': strToU8(OVER_ONE_MEGABYTE) }), 1)
  expect(zipped).toEqual({ ok: false, reason: 'too-large', limit: 'skill-file' })
})
