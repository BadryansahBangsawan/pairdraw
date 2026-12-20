export const harness = {
  providerId: '',
  complete: false,
  adapterAvailable: true,
  objects: null
}
export function storagePreferencesComplete() {
  return harness.complete
}
export function createActiveStorageAdapter() {
  if (!harness.adapterAvailable) throw new Error('Storage provider is not available')
  return { libraryObjects: harness.objects }
}
