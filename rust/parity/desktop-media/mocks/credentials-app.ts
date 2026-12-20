import {
  credentialKey,
  validateCredentialValue
} from '../../../../src/app/settings/credentials/reference.ts'

type Ref = { integrationId: string; profileId: string; field: string }
type DMState = { credentials: Map<string, string> }

function state(): DMState {
  const holder = globalThis as unknown as { __desktopMedia?: DMState }
  if (!holder.__desktopMedia) holder.__desktopMedia = { credentials: new Map() }
  return holder.__desktopMedia
}

function account(ref: Ref): string {
  return credentialKey(ref)
}

export const appCredentialServices = {
  manager: {
    backend: null,
    availability: async () => 'available',
    status: async (ref: Ref) =>
      state().credentials.get(account(ref)) ? 'configured' : 'missing',
    set: async (ref: Ref, value: string) => {
      validateCredentialValue(value)
      state().credentials.set(account(ref), value)
    },
    clear: async (ref: Ref) => {
      state().credentials.delete(account(ref))
    }
  },
  resolver: {
    resolve: async (ref: Ref) => state().credentials.get(account(ref)) ?? null
  }
}
