// Captures the toasts `@/app/shell/ui` shows during a parity script.
let calls = []

export const toast = {
  info(message) {
    calls.push({ level: 'info', message })
  },
  warning(message) {
    calls.push({ level: 'warning', message })
  },
  error(message) {
    calls.push({ level: 'error', message })
  },
}

export function resetToasts() {
  calls = []
}

export function takeToasts() {
  const out = calls
  calls = []
  return out
}
