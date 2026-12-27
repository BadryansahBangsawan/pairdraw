import { releaseCommands } from '#release/native/commands'

import { resolveWorkspaceRoot } from '@pairdraw/package-artifacts-tools'

import { findVersionProblems, readRootManifest, versionPlaces, writeVersion } from './places.ts'

const USAGE = `Usage: versions check [x.y.z[-beta.N]]   every place names it (default: the root package.json's)
       versions set x.y.z[-beta.N]       writes it in every place`

const [command, wanted] = process.argv.slice(2)
if ((command !== 'check' && command !== 'set') || (command === 'set' && !wanted)) {
  console.error(USAGE)
  process.exit(2)
}

const root = await resolveWorkspaceRoot(process.cwd())
const lockfiles = (await releaseCommands(root).git('ls-files', '--', '*Cargo.lock')).split('\n')
const places = await versionPlaces(root, lockfiles)

if (command === 'set' && wanted) {
  const changed = await writeVersion(root, places, wanted)
  console.log(`${wanted} now stands in ${places.length} places; changed ${changed.length} files`)
} else {
  const version = wanted ?? (await readRootManifest(root)).version
  const problems = await findVersionProblems(root, places, version)
  for (const { file, label, found, wanted: right } of problems) {
    console.error(`${file} (${label}): ${found ?? 'no version'}, not ${right}`)
  }
  if (problems.length > 0) {
    console.error(`Run: bun run version:set ${version}`)
    process.exit(1)
  }
  console.log(`${version} stands in all ${places.length} places`)
}
