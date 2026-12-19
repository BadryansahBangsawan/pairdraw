import { log } from './runtime.ts'

export function isCloudBinding(binding: { providerId?: string } | null): boolean {
  return binding?.providerId === 'pairdraw-cloud'
}

export function openVersionDialog(_store: unknown): void {
  log('stub:openVersionDialog')
}

export function openVersionHistory(_store: unknown): void {
  log('stub:openVersionHistory')
}
