import type { HarnessSkill } from '@pairdraw/harness'

import { appSkillLibrary, type SkillLibrary } from './library'
import type { Skill } from './types'

/**
 * Bytes a session may carry in skills, counted as the exact JSON the harness protocol sends,
 * well inside its 1 MB line, which also holds the instructions and MCP settings. Files past it
 * are left out; the instructions stay.
 */
export const MAX_SKILLS_BYTES = 384 * 1024

const encoder = new TextEncoder()
/** The bytes `value` takes in the harness session JSON, including keys and array framing. */
const jsonBytes = (value: unknown) => encoder.encode(JSON.stringify(value)).byteLength

/** The least a file entry can add, so once less room is left no file in any skill fits. */
const SMALLEST_FILE_ENTRY_BYTES = jsonBytes({ path: '', content: '' })

interface ListedSkill {
  skill: Skill
  entry: HarnessSkill
}

/**
 * The enabled skills the model may load, as Pi's harness writes them into its own skills
 * folder; Pi lists them and loads them itself.
 *
 * Every listed skill's name, description, and instructions are reserved before any file is
 * added, and the budget is checked against the exact JSON the protocol sends, so a later skill
 * cannot be crowded out by an earlier reference folder. Files past the budget are left out and
 * no further lazy chunk is loaded once the budget is spent.
 */
export async function harnessSkills(
  library: SkillLibrary = appSkillLibrary
): Promise<HarnessSkill[]> {
  await library.refresh()
  const listed: ListedSkill[] = []
  for (const skill of library.enabled()) {
    if (!skill.modelInvocable) continue
    const entry: HarnessSkill = {
      name: skill.name,
      description: skill.description,
      content: skill.instructions,
      files: []
    }
    if (jsonBytes([...listed.map(({ entry }) => entry), entry]) > MAX_SKILLS_BYTES) continue
    listed.push({ skill, entry })
  }
  const result = listed.map(({ entry }) => entry)
  const currentBytes = () => jsonBytes(result)
  const room = () => MAX_SKILLS_BYTES - currentBytes()
  for (let index = 0; index < listed.length; index++) {
    // Once not even an empty path and content fit, no file in any later skill can fit either;
    // stop before reading a file, which is what loads the skill's lazy chunk.
    if (room() < SMALLEST_FILE_ENTRY_BYTES) break
    const { skill } = listed[index]
    const files: NonNullable<HarnessSkill['files']> = []
    for (const path of skill.files) {
      if (room() < SMALLEST_FILE_ENTRY_BYTES) break
      const content = await skill.readFile(path).catch(() => null)
      if (content === null) continue
      const candidate: HarnessSkill = { ...result[index], files: [...files, { path, content }] }
      const next = result.map((entry, at) => (at === index ? candidate : entry))
      if (jsonBytes(next) > MAX_SKILLS_BYTES) continue
      result[index] = candidate
      files.push({ path, content })
    }
  }
  return result
}
