import { join } from 'node:path'

import { readPackageJSON } from 'pkg-types'

import { readPackageManifest } from '../manifest/read'
import type { PackageManifest, WorkspacePackage } from '../manifest/types'
import { parseWorkspace } from './schema'

const DEPENDENCY_FIELDS = [
  'dependencies',
  'peerDependencies',
  'optionalDependencies',
  // A package bundles these, so they are built before it.
  'devDependencies'
] as const satisfies ReadonlyArray<keyof PackageManifest>

async function readWorkspaces(root: string) {
  const rootManifest = await readPackageJSON(join(root, 'package.json'))
  const { workspaces } = parseWorkspace(rootManifest, root)
  return Promise.all(
    workspaces.map(async (directory) => ({
      directory,
      raw: await readPackageJSON(join(root, directory, 'package.json'))
    }))
  )
}

function readPackages(root: string, directories: string[]): Promise<WorkspacePackage[]> {
  return Promise.all(
    directories.map(async (directory) => ({
      directory,
      manifest: await readPackageManifest(join(root, directory, 'package.json'))
    }))
  )
}

export async function discoverPublicPackages(root: string): Promise<WorkspacePackage[]> {
  const workspaces = await readWorkspaces(root)
  return readPackages(
    root,
    workspaces.filter(({ raw }) => raw.private !== true).map(({ directory }) => directory)
  )
}

/**
 * The public packages and the private ones they are built from, such as a server that only
 * ships inside them.
 */
export async function discoverBuildPackages(root: string): Promise<WorkspacePackage[]> {
  const workspaces = await readWorkspaces(root)
  const published = workspaces.filter(({ raw }) => raw.private !== true)
  const bundled = new Set(published.flatMap(({ raw }) => Object.keys(raw.devDependencies ?? {})))
  return readPackages(
    root,
    workspaces
      .filter(({ raw }) => raw.private !== true || bundled.has(raw.name ?? ''))
      .map(({ directory }) => directory)
  )
}

export function orderPackagesByDependencies(packages: WorkspacePackage[]): WorkspacePackage[] {
  const packageByName = new Map(packages.map((pkg) => [pkg.manifest.name, pkg]))
  const permanent = new Set<string>()
  const temporary = new Set<string>()
  const ordered: WorkspacePackage[] = []

  function visit(pkg: WorkspacePackage, path: string[]): void {
    const name = pkg.manifest.name
    if (permanent.has(name)) return
    if (temporary.has(name)) {
      throw new Error(`Workspace dependency cycle: ${[...path, name].join(' -> ')}`)
    }

    temporary.add(name)
    for (const field of DEPENDENCY_FIELDS) {
      const dependencies = pkg.manifest[field]
      if (!dependencies) continue
      for (const dependencyName of Object.keys(dependencies).sort()) {
        const dependency = packageByName.get(dependencyName)
        if (dependency) visit(dependency, [...path, name])
      }
    }
    temporary.delete(name)
    permanent.add(name)
    ordered.push(pkg)
  }

  for (const pkg of packages) visit(pkg, [])
  return ordered
}

/**
 * Packages grouped into levels: each level depends only on earlier ones, so a level's packages
 * can build at the same time.
 */
export function groupPackagesByDependencyLevel(packages: WorkspacePackage[]): WorkspacePackage[][] {
  const levelByName = new Map<string, number>()
  const levels: WorkspacePackage[][] = []
  for (const pkg of orderPackagesByDependencies(packages)) {
    const dependencyLevels = DEPENDENCY_FIELDS.flatMap((field) =>
      Object.keys(pkg.manifest[field] ?? {}).flatMap((name) => levelByName.get(name) ?? [])
    )
    const level = dependencyLevels.length > 0 ? Math.max(...dependencyLevels) + 1 : 0
    levelByName.set(pkg.manifest.name, level)
    ;(levels[level] ??= []).push(pkg)
  }
  return levels
}
