/** Argument readers of the E2 driver (`../e2.ts`) beyond the shared ones in `core.ts`. */
import { InvalidOpError, text, type Op } from '../../scene-graph/core.ts'

/** A string argument that must be one of `allowed`. */
export function oneOf<T extends string>(op: Op, key: string, allowed: readonly T[]): T {
  const value = text(op, key)
  const found = allowed.find((item) => item === value)
  if (found === undefined) throw new InvalidOpError(`"${key}" must be one of ${allowed.join(', ')}`)
  return found
}
