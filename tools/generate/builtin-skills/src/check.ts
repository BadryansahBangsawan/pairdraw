import { staleGenerated } from '#builtin-skills/skills'

import { resolveWorkspaceRoot } from '@pairdraw/package-artifacts-tools'

const stale = staleGenerated(await resolveWorkspaceRoot(process.cwd()))
if (stale.length > 0) {
  console.error(
    `Built-in skill files are stale. Run \`bun run generate:builtin-skills\`:\n${stale.join('\n')}`
  )
  process.exitCode = 1
} else {
  console.log('Built-in skill files are in sync.')
}
