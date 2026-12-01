import { afterEach, expect, test } from 'bun:test'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'

import { orderProblems, render, staleGenerated, writeGenerated } from '#builtin-skills/skills'

const roots: string[] = []

function workspace() {
  const root = mkdtempSync(join(tmpdir(), 'builtin-skills-'))
  roots.push(root)
  return root
}

function file(root: string, path: string, content = '') {
  const full = join(root, path)
  mkdirSync(dirname(full), { recursive: true })
  writeFileSync(full, content)
}

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true })
})

test('embeds the text files and leaves binaries out', () => {
  const root = workspace()
  const folder = 'src/app/ai/skills/builtin/frontend-design'
  file(root, `${folder}/SKILL.md`, '# Frontend design\n')
  file(root, `${folder}/references/notes.md`, 'Notes\n')
  file(root, `${folder}/scripts/check.PY`, 'print(1)\n')
  file(root, `${folder}/scripts/run`, '#!/bin/sh\n')
  file(root, `${folder}/poster.png`, 'not an image')
  const { generated, loaderOutputs } = render(root)
  expect(generated).toContain('"frontend-design": {')
  expect(generated).toContain('files: ["references/notes.md", "scripts/check.PY", "scripts/run"]')
  const loader = [...loaderOutputs.entries()].find(([path]) =>
    path.endsWith('/frontend-design/index.ts')
  )?.[1]
  expect(loader).toContain('"references/notes.md"')
  const loaders = [...loaderOutputs.values()].join('\n')
  expect(loaders).not.toContain('poster.png')
  expect(loaders).not.toContain('SKILL.md')
})

test('refuses a skill folder SKILL_ORDER does not list', () => {
  const root = workspace()
  file(root, 'src/app/ai/skills/builtin/frontend-design/SKILL.md', '# Frontend design\n')
  file(root, 'src/app/ai/skills/builtin/rogue-skill/SKILL.md', '# Rogue\n')
  expect(orderProblems(['frontend-design', 'rogue-skill'])).toEqual(['rogue-skill'])
  expect(() => render(root)).toThrow('rogue-skill')
})

test('check reports a generated file that changed after writing', () => {
  const root = workspace()
  file(root, 'src/app/ai/skills/builtin/frontend-design/SKILL.md', '# Frontend design\n')
  file(root, 'src/app/ai/skills/builtin/frontend-design/notes.md', 'Notes\n')
  expect(writeGenerated(root).loaders).toBe(1)
  expect(staleGenerated(root)).toEqual([])
  file(root, 'src/app/ai/skills/builtin/frontend-design/more.md', 'More\n')
  expect(staleGenerated(root)).toEqual([
    'src/app/ai/skills/sources/builtin.generated.ts',
    'src/app/ai/skills/builtin-loaders/frontend-design/index.ts'
  ])
})
