import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, relative } from 'node:path'

/** Catalog order, which is the source table order rather than alphabetical. */
export const SKILL_ORDER = [
  'frontend-design',
  'impeccable',
  'design-taste-frontend',
  'ui-ux-pro-max',
  'design',
  'design-system',
  'ui-styling',
  'brand',
  'banner-design',
  'slides',
  'emil-design-eng',
  'animate',
  'improve-animations',
  'review-animations',
  'remove-animations',
  'find-animation-opportunities',
  'animation-performance',
  'animation-vocabulary',
  'choreograph',
  'gestures',
  'apple-design',
  'break-ui',
  'prototype',
  'learn-taste',
  'mobile-native',
  'ask-emil'
] as const

/**
 * The text files a skill ships, from the spec's list; everything else is left out because
 * Pairdraw cannot serve binary files. A file without an extension is a script and counts.
 */
const TEXT_EXTENSIONS: Readonly<Record<string, true>> = {
  cmd: true,
  cjs: true,
  css: true,
  csv: true,
  html: true,
  js: true,
  json: true,
  md: true,
  mjs: true,
  py: true,
  sh: true,
  svg: true,
  txt: true
}

const BUILTIN = 'src/app/ai/skills/builtin'
const LOADERS = 'src/app/ai/skills/builtin-loaders'
export const GENERATED_PATH = 'src/app/ai/skills/sources/builtin.generated.ts'

function isTextFile(path: string): boolean {
  const name = basename(path)
  const dot = name.lastIndexOf('.')
  return dot === -1 || Object.hasOwn(TEXT_EXTENSIONS, name.slice(dot + 1).toLowerCase())
}

/** The files a skill embeds lazily: its SKILL.md is imported eagerly, so it is left out. */
function filesIn(folder: string): string[] {
  const files: string[] = []
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) files.push(...filesIn(path))
    else if (entry.name !== 'SKILL.md' && isTextFile(path)) files.push(path)
  }
  return files.sort()
}

/** Every skill folder present in the tree, whether or not `SKILL_ORDER` lists it. */
export function skillFolders(builtin: string): string[] {
  return readdirSync(builtin, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(builtin, entry.name, 'SKILL.md')))
    .map((entry) => entry.name)
    .sort()
}

/** The folders `SKILL_ORDER` does not list, which the generator refuses to drop silently. */
export function orderProblems(folders: readonly string[]): string[] {
  const ordered: readonly string[] = SKILL_ORDER
  return folders.filter((folder) => !ordered.includes(folder))
}

function slash(path: string) {
  return path.split('\\').join('/')
}

function importPath(root: string, path: string) {
  return JSON.stringify(`@/${slash(relative(join(root, 'src'), path))}?raw`)
}

/** The generated index that points at every skill and its loader, and the loaders' sources. */
export function render(root: string): {
  generated: string
  loaderOutputs: ReadonlyMap<string, string>
} {
  const builtin = join(root, BUILTIN)
  const loaders = join(root, LOADERS)
  const folders = skillFolders(builtin)
  const unordered = orderProblems(folders)
  if (unordered.length > 0) {
    throw new Error(
      `Built-in skill folders missing from SKILL_ORDER: ${unordered.join(', ')}. Add them to the order or remove the folders.`
    )
  }
  const skillNames = SKILL_ORDER.filter((name) => folders.includes(name))
  const skillImports = skillNames.map(
    (name, index) =>
      `import skill${index} from ${importPath(root, join(builtin, name, 'SKILL.md'))}`
  )
  const entries = skillNames.map((name, index) => {
    const files = filesIn(join(builtin, name)).map((path) =>
      slash(relative(join(builtin, name), path))
    )
    return `  ${JSON.stringify(name)}: {
    skillFile: skill${index},
    files: [${files.map((file) => JSON.stringify(file)).join(', ')}],
    loadFiles: () => import('../builtin-loaders/${name}')
  }`
  })
  const generated = `${skillImports.join('\n')}

// The skill folders embedded at build time. Generated from ${BUILTIN}.
// Do not edit: add or remove a file from a skill folder and rerun \`bun run generate:builtin-skills\`.
export interface BuiltinSkillFolder {
  skillFile: string
  files: readonly string[]
  loadFiles: () => Promise<{ default: Readonly<Record<string, string>> }>
}

export const BUILTIN_SKILL_FOLDERS = {
${entries.join(',\n')}
} as const satisfies Record<string, BuiltinSkillFolder>
`
  const loaderOutputs = new Map<string, string>()
  for (const name of skillNames) {
    const files = filesIn(join(builtin, name))
    const imports = files.map((path, index) => `import f${index} from ${importPath(root, path)}`)
    const body = files
      .map(
        (path, index) =>
          `  ${JSON.stringify(slash(relative(join(builtin, name), path)))}: f${index}`
      )
      .join(',\n')
    loaderOutputs.set(
      join(loaders, name, 'index.ts'),
      `${imports.join('\n')}${imports.length ? '\n\n' : ''}export default {${body ? `\n${body}\n` : ''}} satisfies Record<string, string>\n`
    )
  }
  return { generated, loaderOutputs }
}

function readOrEmpty(path: string): string {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

/** Writes the index and every loader; returns the count and the index's repo path. */
export function writeGenerated(root: string): { loaders: number; index: string } {
  const { generated, loaderOutputs } = render(root)
  const generatedPath = join(root, GENERATED_PATH)
  mkdirSync(dirname(generatedPath), { recursive: true })
  writeFileSync(generatedPath, generated)
  for (const [path, content] of loaderOutputs) {
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, content)
  }
  return { loaders: loaderOutputs.size, index: GENERATED_PATH }
}

/** The generated paths whose committed content `render` would change. */
export function staleGenerated(root: string): string[] {
  const { generated, loaderOutputs } = render(root)
  const generatedPath = join(root, GENERATED_PATH)
  const stale: string[] = []
  if (readOrEmpty(generatedPath) !== generated) stale.push(relative(root, generatedPath))
  for (const [path, content] of loaderOutputs) {
    if (readOrEmpty(path) !== content) stale.push(relative(root, path))
  }
  return stale
}
