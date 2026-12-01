import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

/** Catalog order, which is the source table order rather than alphabetical. */
const SKILL_ORDER = [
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

const root = process.cwd()
const builtin = join(root, 'src/app/ai/skills/builtin')
const loaders = join(root, 'src/app/ai/skills/builtin-loaders')
const generatedPath = join(root, 'src/app/ai/skills/sources/builtin.generated.ts')
const check = process.argv.includes('--check')

const textFile = (path: string) => !/\.(png|jpe?g|gif|webp|ttf|otf|woff2?|ico|pdf)$/i.test(path)

function filesIn(folder: string): string[] {
  const entries = readdirSync(folder, { withFileTypes: true })
  const files: string[] = []
  for (const entry of entries) {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) files.push(...filesIn(path))
    else if (entry.name !== 'SKILL.md' && textFile(path)) files.push(path)
  }
  return files.sort()
}

function importPath(path: string) {
  return JSON.stringify(`@/${relative(join(root, 'src'), path).split('\\').join('/')}?raw`)
}

function slash(path: string) {
  return path.split('\\').join('/')
}

function render() {
  const skillNames = SKILL_ORDER.filter((name) => {
    try {
      readFileSync(join(builtin, name, 'SKILL.md'))
      return true
    } catch {
      return false
    }
  })
  const skillImports = skillNames.map(
    (name, index) => `import skill${index} from ${importPath(join(builtin, name, 'SKILL.md'))}`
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

// The skill folders embedded at build time. Generated from src/app/ai/skills/builtin.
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
    const imports = files.map((path, index) => `import f${index} from ${importPath(path)}`)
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

const { generated, loaderOutputs } = render()
const drifts: string[] = []
const readOrEmpty = (path: string) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}
if (readOrEmpty(generatedPath) !== generated) drifts.push(relative(root, generatedPath))
for (const [path, content] of loaderOutputs) {
  if (readOrEmpty(path) !== content) drifts.push(relative(root, path))
}
if (check) {
  if (drifts.length > 0) {
    console.error(
      `Built-in skill files are stale. Run \`bun run generate:builtin-skills\`:\n${drifts.join('\n')}`
    )
    process.exit(1)
  }
  console.log('Built-in skill files are in sync.')
} else {
  writeFileSync(generatedPath, generated)
  for (const [path, content] of loaderOutputs) {
    mkdirSync(join(path, '..'), { recursive: true })
    writeFileSync(path, content)
  }
  console.log(`Wrote ${loaderOutputs.size} loaders and ${relative(root, generatedPath)}.`)
}
