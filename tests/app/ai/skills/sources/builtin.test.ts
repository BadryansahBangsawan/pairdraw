import { describe, expect, test } from 'bun:test'

import { skillCatalog } from '@/app/ai/skills/catalog'
import { harnessSkills, MAX_SKILLS_BYTES } from '@/app/ai/skills/harness'
import { MAX_SKILL_DESCRIPTION_LENGTH } from '@/app/ai/skills/parse'
import { enabledSkillsFrom, type SkillPreferences } from '@/app/ai/skills/preferences'
import { readBuiltinSkills } from '@/app/ai/skills/sources/builtin'
import { createSkillTools } from '@/app/ai/skills/tools'

import { skillFixture } from '#tests/helpers/chat/skills'

const none: SkillPreferences = { sources: {}, skills: {}, trustedFolders: {}, pickedSources: {} }
const callOptions = { toolCallId: 'call', messages: [], context: {} }

/** The design skills Pairdraw ships verbatim, one keeper per area, in catalog order. */
const EXPECTED = [
  'frontend-design',
  'design-system',
  'brand',
  'emil-design-eng',
  'break-ui',
  'learn-taste',
  'mobile-native'
]

/** Upstream marks these user-only; the rest are offered to the model too. */
const USER_ONLY: Record<string, true> = {
  'learn-taste': true
}

/**
 * Skills the bundle removed, or once routed to and never shipped. A keeper may still describe
 * itself in their terms, but it must not point at one: `/animate` and `../choreograph/SKILL.md`
 * both name a skill the model cannot load.
 */
const GONE = [
  'animate',
  'animation-performance',
  'animation-vocabulary',
  'apple-design',
  'ask-emil',
  'ask-sonner',
  'animate-expo',
  'banner-design',
  'choreograph',
  'design',
  'design-taste-frontend',
  'find-animation-opportunities',
  'gestures',
  'impeccable',
  'improve-animations',
  'pick-ui-library',
  'prototype',
  'remove-animations',
  'review-animations',
  'slides',
  'ui-styling',
  'ui-ux-pro-max',
  'write-swift'
]

/** A backticked name that is also an ordinary word: a tag or a verb, not a skill reference. */
const ORDINARY: Record<string, true> = {
  animate: true,
  design: true,
  gestures: true,
  prototype: true,
  slides: true
}

/**
 * Whether `text` names `name` as a skill: a `/name` or `../name/` link, a `scripts/name` tool, or
 * a backticked bare name. The script path is the one that slipped past `/name`, because the
 * character before the slash is a word character.
 */
function namesSkill(text: string, name: string): boolean {
  const absolute = new RegExp(`(?:^|[^\\w-])\\/${name}(?![\\w-])`)
  const sibling = new RegExp(`\\.\\.\\/${name}(?![\\w-])`)
  const script = new RegExp(`scripts\\/${name}(?![\\w-])`)
  const bare = ORDINARY[name] !== true && new RegExp(`\`${name}\``).test(text)
  return absolute.test(text) || sibling.test(text) || script.test(text) || bare
}

describe('built-in skills', () => {
  const { skills, problems } = readBuiltinSkills()

  test('ship the design skills, every one read cleanly', () => {
    expect(problems).toEqual([])
    expect(skills.map((skill) => skill.name)).toEqual(EXPECTED)
    for (const skill of skills) {
      expect(skill.source).toBe('builtin')
      expect(skill.warnings).toEqual([])
      expect(skill.description.length).toBeGreaterThan(40)
      expect(skill.description.length).toBeLessThanOrEqual(MAX_SKILL_DESCRIPTION_LENGTH)
      expect(skill.instructions.length).toBeGreaterThan(500)
      expect(skill.modelInvocable).toBe(USER_ONLY[skill.name] !== true)
      expect(skill.userInvocable).toBe(true)
    }
  })

  test('never point at a skill that does not ship', async () => {
    const shipped = new Set(skills.map((skill) => skill.name))
    const missing = GONE.filter((name) => !shipped.has(name))
    const pointers: string[] = []
    for (const skill of skills.filter((skill) => EXPECTED.includes(skill.name))) {
      const texts: { path: string; text: string }[] = [
        { path: 'SKILL.md', text: skill.instructions }
      ]
      for (const path of skill.files) {
        if (path.endsWith('.md')) texts.push({ path, text: await skill.readFile(path) })
      }
      for (const { path, text } of texts) {
        for (const name of missing) {
          if (namesSkill(text, name)) pointers.push(`${skill.name}/${path} → ${name}`)
        }
      }
    }
    expect(pointers).toEqual([])
  })

  test('are read once, as the same list every time', () => {
    expect(readBuiltinSkills()).toBe(readBuiltinSkills())
  })

  test('are on until the user turns their source off', () => {
    expect(enabledSkillsFrom(skills, none)).toEqual(skills)
    expect(enabledSkillsFrom(skills, { ...none, sources: { builtin: false } })).toEqual([])
    const off = { ...none, skills: { 'builtin/frontend-design': false } }
    expect(enabledSkillsFrom(skills, off).map((skill) => skill.name)).not.toContain(
      'frontend-design'
    )
  })

  test('give way to a user’s skill of the same name, which comes first', () => {
    const own = skillFixture({
      name: 'frontend-design',
      source: 'pairdraw',
      location: 'frontend-design'
    })
    const offered = enabledSkillsFrom([own, ...skills], none)
    expect(offered.filter((skill) => skill.name === 'frontend-design')).toEqual([own])
    expect(own.source).toBe('pairdraw')
  })

  test('are listed for the model to load', () => {
    const catalog = skillCatalog(skills)
    for (const name of EXPECTED) {
      if (USER_ONLY[name] === true) continue
      expect(catalog).toContain(`<name>${name}</name>`)
    }
  })

  test('load with their reference files, and refuse paths they do not list', async () => {
    const tools = createSkillTools(() => skills)
    expect(await tools.load_skill.execute?.({ name: 'design-system' }, callOptions)).toMatchObject({
      name: 'design-system',
      files: expect.arrayContaining(['references/semantic-tokens.md'])
    })
    const reference = await tools.read_skill_file.execute?.(
      { name: 'design-system', path: 'references/semantic-tokens.md' },
      callOptions
    )
    expect(reference).toMatchObject({ path: 'references/semantic-tokens.md' })
    expect(JSON.stringify(reference)).toContain('Purpose-based aliases')
    expect(
      await tools.read_skill_file.execute?.(
        { name: 'design-system', path: '../../catalog.md' },
        callOptions
      )
    ).toHaveProperty('error')
    const designSystem = skills.find((skill) => skill.name === 'design-system')
    await expect(designSystem?.readFile('SKILL.md')).rejects.toThrow()
  })

  test('fit in a Pi session whole, files included', async () => {
    const sent = await harnessSkills({ refresh: async () => undefined, enabled: () => skills })
    expect(sent.map((skill) => skill.name)).toEqual(
      EXPECTED.filter((name) => USER_ONLY[name] !== true)
    )
    expect(new TextEncoder().encode(JSON.stringify(sent)).byteLength).toBeLessThanOrEqual(
      MAX_SKILLS_BYTES
    )
    expect(sent.some((skill) => (skill.files?.length ?? 0) > 0)).toBe(true)
  })
})
