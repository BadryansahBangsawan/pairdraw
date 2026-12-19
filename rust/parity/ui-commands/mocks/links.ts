import { ui } from './runtime.ts'

export function textLinkTargets(): object[] {
  return Array.from({ length: ui.textLinkTargets }, () => ({}))
}
