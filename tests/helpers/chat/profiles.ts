import type { Page } from '@playwright/test'
/**
 * Adds a second model beside the configured one: another built-in model, or a coding agent,
 * which keeps its conversation in its own session.
 */
export async function addProfile(page: Page, name: string, providerID: string): Promise<void> {
  await page.evaluate(
    async ({ name, providerID }) => {
      const storePath = '/src/app/ai/models/store.ts'
      const store = await import(storePath)
      const settings = store.modelSettingsSnapshot()
      const [profile] = settings.models
      // The configured model's own connection, which holds its key; a fresh install also keeps an
      // unused default connection first.
      const connection = settings.connections.find(
        (entry: { id: string }) => entry.id === profile?.connectionId
      )
      if (!connection || !profile) throw new Error('Expected a configured model')
      const suffix = name.toLowerCase().replaceAll(/\W+/g, '-')
      settings.connections.push({ ...connection, id: `connection-${suffix}`, providerID })
      settings.models.push({
        ...profile,
        id: `model-${suffix}`,
        name,
        connectionId: `connection-${suffix}`
      })
      store.replaceAIModelSettings(settings)
    },
    { name, providerID }
  )
}
/** Makes `name` the Design role, as picking it in Settings or the chat would. */
export async function setDesignProfile(page: Page, name: string): Promise<void> {
  await page.evaluate(async (profileName) => {
    const storePath = '/src/app/ai/models/store.ts'
    const store = await import(storePath)
    const settings = store.modelSettingsSnapshot()
    const profile = settings.models.find((model: { name: string }) => model.name === profileName)
    if (!profile) throw new Error(`Expected the ${profileName} profile`)
    store.setModelRoleAssignment('design', profile.id)
  }, name)
}
