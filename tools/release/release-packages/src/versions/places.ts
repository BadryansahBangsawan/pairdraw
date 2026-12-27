import { readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import { plainVersion, releaseVersionSchema } from '#release/version'
import { escapeRegExp } from 'es-toolkit'
import * as v from 'valibot'

/** One place the release version stands in. */
interface VersionPlace {
  file: string
  label: string
  /** Matches once; its group `version` is what a version is written to. */
  pattern: RegExp
  /** What stands there for a version, when that is not the version itself. */
  text?: (version: string) => string
}

export interface VersionProblem {
  file: string
  label: string
  found: string | null
  wanted: string
}

const rootManifestSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({ version: v.string(), workspaces: v.array(v.string()) })
)
const manifestSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({ version: v.optional(v.string()) })
)

/** The site is never released; its manifest keeps a version of its own. */
const UNRELEASED_WORKSPACES = new Set(['packages/docs'])

const MANIFEST_VERSION = /^ {2}"version": "(?<version>[^"]*)"/m
const CARGO_VERSION = /^\[(?:workspace\.)?package\]\n(?:[^[\n].*\n)*?version = "(?<version>[^"]*)"/m

/** Built by scripts of their own, so the root names neither as a workspace. */
const EXTENSIONS = ['extensions/chrome/package.json', 'extensions/vscode/package.json']

/** What a person installs that Cargo builds, with the crates that take their version from it. */
const CARGO_MANIFESTS: { file: string; crates: string[]; lock?: string }[] = [
  // The command line in `rust/app` is a crate of the same name.
  { file: 'desktop/Cargo.toml', crates: ['pairdraw'], lock: 'desktop/Cargo.lock' },
  { file: 'rust/desktop/Cargo.toml', crates: ['pairdraw-desktop'] },
  // Its server tells clients this version, and the command that installs `@pairdraw/mcp` at it.
  {
    file: 'rust/mcp/Cargo.toml',
    crates: ['host', 'install', 'manifest', 'npm-install', 'npm-runner', 'server', 'stdio'].map(
      (member) => `pairdraw-mcp-${member}`
    )
  }
]

/** Chrome takes only numbers as the version, and shows `version_name` instead when there is one. */
const CHROME_MANIFEST: VersionPlace = {
  file: 'extensions/chrome/manifest.json',
  label: 'version',
  pattern: /^ {2}(?<version>"version": "[^"]*"(?:,\n {2}"version_name": "[^"]*")?)/m,
  text(version) {
    const plain = plainVersion(version)
    const name = plain === version ? '' : `,\n  "version_name": "${version}"`
    return `"version": "${plain}"${name}`
  }
}

/**
 * Every place that has to name the release version. Not here, on purpose: links to the guides of
 * the web-based app's last release (`GUIDES_RELEASE`), and `rust/app`, whose version is that of the
 * command line its recordings were made with.
 */
export async function versionPlaces(
  root: string,
  lockfiles: readonly string[]
): Promise<VersionPlace[]> {
  const { workspaces } = await readRootManifest(root)
  const places: VersionPlace[] = [
    { file: 'package.json', label: 'version', pattern: MANIFEST_VERSION }
  ]

  for (const workspace of workspaces) {
    if (UNRELEASED_WORKSPACES.has(workspace)) continue
    const file = `${workspace}/package.json`
    const { version } = v.parse(manifestSchema, await readFile(join(root, file), 'utf8'))
    if (version === undefined) continue
    places.push(
      { file, label: 'version', pattern: MANIFEST_VERSION },
      {
        file: 'bun.lock',
        label: workspace,
        pattern: new RegExp(
          `^ {4}"${escapeRegExp(workspace)}": \\{\\n {6}"name": "[^"]+",\\n {6}"version": "(?<version>[^"]*)"`,
          'm'
        )
      }
    )
  }

  places.push(
    CHROME_MANIFEST,
    ...[...EXTENSIONS, 'desktop/tauri.conf.json'].map((file) => ({
      file,
      label: 'version',
      pattern: MANIFEST_VERSION
    })),
    ...CARGO_MANIFESTS.map(({ file }) => ({ file, label: 'version', pattern: CARGO_VERSION }))
  )

  // `cargo build --locked` stops at a lockfile that names another version of a crate it holds.
  for (const file of lockfiles) {
    const content = await readFile(join(root, file), 'utf8')
    const crates = CARGO_MANIFESTS.filter(({ lock }) => !lock || lock === file)
    for (const crate of crates.flatMap((manifest) => manifest.crates)) {
      const pattern = new RegExp(
        `^name = "${crate}"\\nversion = "(?<version>[^"]*)"\\n(?!source)`,
        'm'
      )
      if (pattern.test(content)) places.push({ file, label: crate, pattern })
    }
  }
  return places
}

export async function readRootManifest(root: string) {
  return v.parse(rootManifestSchema, await readFile(join(root, 'package.json'), 'utf8'))
}

/** The places that do not name `version`. */
export async function findVersionProblems(
  root: string,
  places: readonly VersionPlace[],
  version: string
): Promise<VersionProblem[]> {
  v.parse(releaseVersionSchema, version)
  const problems: VersionProblem[] = []
  for (const { file, label, pattern, text } of places) {
    const found = pattern.exec(await readFile(join(root, file), 'utf8'))?.groups?.version ?? null
    const wanted = text?.(version) ?? version
    if (found !== wanted) problems.push({ file, label, found, wanted })
  }
  return problems
}

/** Writes `version` in every place; the files keep every other byte. */
export async function writeVersion(
  root: string,
  places: readonly VersionPlace[],
  version: string
): Promise<string[]> {
  v.parse(releaseVersionSchema, version)
  const changed = new Set<string>()
  for (const { file, label, pattern, text } of places) {
    const path = join(root, file)
    const content = await readFile(path, 'utf8')
    const [start, end] =
      new RegExp(pattern, `${pattern.flags}d`).exec(content)?.indices?.groups?.version ?? []
    if (start === undefined || end === undefined) throw new Error(`No ${label} in ${file}`)
    const next = content.slice(0, start) + (text?.(version) ?? version) + content.slice(end)
    if (next === content) continue
    await writeFile(path, next)
    changed.add(file)
  }
  return [...changed]
}
