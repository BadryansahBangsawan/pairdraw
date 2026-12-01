import { partition } from 'es-toolkit'

import { isSkill, skillFromFolder } from '../folder'
import type { Skill, SkillScan } from '../types'
import { BUILTIN_SKILL_FOLDERS, type BuiltinSkillFolder } from './builtin.generated'

export type BuiltinSkillName = keyof typeof BUILTIN_SKILL_FOLDERS

function isBuiltinSkillName(name: string): name is BuiltinSkillName {
  return Object.hasOwn(BUILTIN_SKILL_FOLDERS, name)
}

/** The built-in skill this is; null for a user's skill, even one that took a built-in name. */
export function builtinSkillName(skill: Pick<Skill, 'source' | 'name'>): BuiltinSkillName | null {
  return skill.source === 'builtin' && isBuiltinSkillName(skill.name) ? skill.name : null
}

/**
 * A skill that ships with the app. Its SKILL.md is embedded eagerly, so the catalog can list it
 * at startup; every other file is a lazy chunk loaded the first time the model reads it.
 */
function builtinSkillFolder(name: string, folder: BuiltinSkillFolder) {
  const files: readonly string[] = folder.files
  return skillFromFolder({
    source: 'builtin',
    folder: name,
    location: name,
    skillFile: folder.skillFile,
    files,
    readFile: async (path) => {
      if (!files.includes(path)) throw new Error(`"${path}" is not in the skill.`)
      const { default: contents } = await folder.loadFiles()
      if (!Object.hasOwn(contents, path)) throw new Error(`"${path}" is not in the skill.`)
      return contents[path]
    }
  })
}

let scan: SkillScan | null = null

/** The skills that ship with the app, read once; they cannot change while it runs. */
export function readBuiltinSkills(): SkillScan {
  if (scan) return scan
  const [skills, problems] = partition(
    Object.entries(BUILTIN_SKILL_FOLDERS).map(([name, folder]) => builtinSkillFolder(name, folder)),
    isSkill
  )
  scan = { skills, problems }
  return scan
}
