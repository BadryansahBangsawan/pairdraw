/**
 * Captures globals a test temporarily replaces or removes, and restores each exactly as it was.
 * A bare `delete globalThis.x` leaves a later file without the runtime's own global; callers that
 * only touch a global for one file use this so the next file sees what this one did.
 */
export function saveGlobals(...names: readonly string[]): () => void {
  const saved = names.map(
    (name) => [name, Object.getOwnPropertyDescriptor(globalThis, name)] as const
  )
  return () => {
    for (const [name, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor)
      else Reflect.deleteProperty(globalThis, name)
    }
  }
}
