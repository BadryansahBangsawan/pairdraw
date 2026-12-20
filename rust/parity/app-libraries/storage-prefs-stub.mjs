import { harness } from './storage-stub.mjs'
export const activeStorageProviderID = {
  get value() {
    return harness.providerId
  },
  set value(next) {
    harness.providerId = next
  }
}
