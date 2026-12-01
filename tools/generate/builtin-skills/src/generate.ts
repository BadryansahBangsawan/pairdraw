import { writeGenerated } from '#builtin-skills/skills'

import { resolveWorkspaceRoot } from '@pairdraw/package-artifacts-tools'

const written = writeGenerated(await resolveWorkspaceRoot(process.cwd()))
console.log(`Wrote ${written.loaders} loaders and ${written.index}.`)
