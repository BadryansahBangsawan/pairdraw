import { setVariableColorResolver } from '../../../packages/fig/src/node-change/paint.ts'
import type { GUID } from '../../../packages/kiwi/src/fig/types.ts'
import { guidToString } from '../../../packages/kiwi/src/fig/guid.ts'

export interface DriverColor {
  r: number
  g: number
  b: number
  a: number
}

export type VariableColorTable = Readonly<Record<string, DriverColor | null>> | null

interface VariableAliasRef {
  guid?: GUID
  assetRef?: { key: string; version?: string }
}

function lookupVariableColor(
  colors: Readonly<Record<string, DriverColor | null>>,
  alias: VariableAliasRef
): DriverColor | null {
  if (alias.guid) {
    const key = guidToString(alias.guid)
    return Object.hasOwn(colors, key) ? (colors[key] ?? null) : null
  }
  const asset = alias.assetRef
  if (asset?.key) {
    if (asset.version) {
      const versioned = `${asset.key}@${asset.version}`
      if (Object.hasOwn(colors, versioned)) return colors[versioned] ?? null
    }
    if (Object.hasOwn(colors, asset.key)) return colors[asset.key] ?? null
  }
  return null
}

/** Runs `run` with `variableColorResolver` backed by `colors`, then resets it to `null`. */
export function withVariableColors<T>(colors: VariableColorTable | undefined, run: () => T): T {
  const table = colors && typeof colors === 'object' && !Array.isArray(colors) ? colors : null
  setVariableColorResolver(table ? (alias) => lookupVariableColor(table, alias) : null)
  try {
    return run()
  } finally {
    setVariableColorResolver(null)
  }
}
