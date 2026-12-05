import { expect, test } from 'bun:test'

import { strToU8, zipSync } from 'fflate'

import { skillFromArchive, skillFromUpload } from '@/app/ai/skills/sources/uploaded'
import { useSkillMessages } from '@/components/settings/skills/messages'

const SKILL = '---\nname: grid\ndescription: Lay out pages on a grid.\n---\nSnap to 8.'
const OVER_ONE_MEGABYTE = `${SKILL}\n${'8'.repeat(1024 * 1024)}`

async function messageFor(
  upload: ReturnType<typeof skillFromArchive> | Promise<ReturnType<typeof skillFromArchive>>
) {
  const result = await upload
  if (result.ok) throw new Error('Expected the upload to be refused')
  return useSkillMessages().uploadFailure(result)
}

test('a refused upload names the limit it went over', async () => {
  const bareSkillFile = await messageFor(skillFromUpload(new File([OVER_ONE_MEGABYTE], 'SKILL.md')))
  expect(bareSkillFile).toBe('SKILL.md is larger than 1 MB.')

  const zippedSkillFile = await messageFor(
    skillFromArchive(zipSync({ 'grid/SKILL.md': strToU8(OVER_ONE_MEGABYTE) }), 1)
  )
  expect(zippedSkillFile).toBe('SKILL.md is larger than 1 MB.')

  const archive = await messageFor(
    skillFromUpload(new File([new Uint8Array(10 * 1024 * 1024 + 1)], 'grid.zip'))
  )
  expect(archive).toBe('The file is larger than 10 MB.')

  // Zeros deflate to almost nothing but declare more than an upload may unpack to.
  const zeros = new Uint8Array(1024 * 1024)
  const unpacked = await messageFor(
    skillFromArchive(
      zipSync({
        'grid/SKILL.md': strToU8(SKILL),
        ...Object.fromEntries(Array.from({ length: 30 }, (_, i) => [`grid/zeros-${i}.txt`, zeros]))
      }),
      1
    )
  )
  expect(unpacked).toBe('The archive unpacks to more than 20 MB.')

  const manyFiles = await messageFor(
    skillFromArchive(
      zipSync({
        'grid/SKILL.md': strToU8(SKILL),
        ...Object.fromEntries(
          Array.from({ length: 250 }, (_, i) => [`grid/notes-${i}.md`, strToU8('x')])
        )
      }),
      1
    )
  )
  expect(manyFiles).toBe('The archive holds more than 200 files besides SKILL.md.')
})
