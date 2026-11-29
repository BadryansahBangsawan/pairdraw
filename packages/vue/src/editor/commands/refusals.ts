import { atom } from 'nanostores'

/**
 * The last command the editor refused to run, as the guard explained it. The command runner
 * catches instead of throwing so a menu click never ends in a console error; the app turns this
 * into a short localized toast.
 */
export interface CommandRefusal {
  /** The guard's message, useful for logs and tests; the UI shows a localized sentence instead. */
  reason: string
}

export const commandRefusal = atom<CommandRefusal | null>(null)

/** Records a command that the guard refused; the runner never rethrows it. */
export function reportCommandRefusal(error: unknown): void {
  const reason = error instanceof Error ? error.message : String(error)
  commandRefusal.set({ reason })
}

/** Clears the record once the app has shown it, so the same refusal cannot toast twice. */
export function clearCommandRefusal(): void {
  commandRefusal.set(null)
}
