import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { h, nextTick, type Component } from 'vue'
// The compiler is loaded from the bun store at runtime (its version is discovered there), so the
// module can only be typed statically via vue's re-export.
import type * as CompilerSfc from 'vue/compiler-sfc'

import { repoPath } from '#tests/helpers/paths'
import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

/**
 * Mounts `CloudSettingsSection.vue` the way the app does (the Vue compiler's SFC output), against
 * stub store, connection, disconnect and i18n modules. Disconnect is the place where a server
 * leaves this device, so the section must call it with whatever it knows of the session and must
 * say so when it fails; these cases guard that, not the panel's markup.
 */
const vueVersion = /"version":\s*"([^"]+)"/.exec(
  readFileSync(repoPath('node_modules/vue/package.json'), 'utf8')
)?.[1]
if (!vueVersion) throw new Error('vue has no version')
const entries = readdirSync(repoPath('node_modules/.bun'))
const compilerEntry =
  entries.find((entry) => entry === `@vue+compiler-sfc@${vueVersion}`) ??
  entries.find((entry) => entry.startsWith('@vue+compiler-sfc@'))
if (!compilerEntry) throw new Error('@vue/compiler-sfc is not in the bun store')
const SFC_PATH = join(
  repoPath('node_modules/.bun'),
  compilerEntry,
  'node_modules/@vue/compiler-sfc/dist/compiler-sfc.cjs.js'
)

interface CloudState {
  servers: { id: string; url: string; kind: 'official' | 'self-hosted' }[]
  connection: { state: string; discovery: unknown; account: unknown }
  disconnect: (serverId: string, discovery: unknown) => Promise<boolean>
  calls: { serverId: string; discovery: unknown }[]
  toastErrors: string[]
}

/** Read by the stub modules below; this test writes it right before mounting. */
function state(): CloudState {
  const stored = (globalThis as { cloudState?: CloudState }).cloudState
  if (!stored) throw new Error('the mount test did not set up its state')
  return stored
}

function setState(next: CloudState): void {
  ;(globalThis as { cloudState?: CloudState }).cloudState = next
}

const i18nStub = `
import { computed } from 'vue'
const messages = {
  settingsSignOutFailed: 'Couldn’t sign out',
  settingsDisconnectFailed: 'Couldn’t disconnect',
  settingsDisconnectHeading: ({ host }: { host: string }) => 'Disconnect ' + host + '?',
  settingsDisconnectDescription: 'They leave this device',
  settingsDisconnectUnsavedDescription: ({ count }: { count: number }) => String(count) + ' changes',
  settingsDisconnect: 'Disconnect',
  settingsDisconnectAndDiscard: 'Disconnect and discard'
}
export const useCloudMessages = () => computed(() => messages)
export const useCommonMessages = () => ({ cancel: 'Cancel' })
`

const storeStub = `
import { computed } from 'vue'
const state = () => (globalThis as never as { cloudState: {
  servers: { id: string; url: string; kind: 'official' | 'self-hosted' }[]
} }).cloudState
export const cloudServers = computed(() => state().servers)
export const homeCloudServer = computed(() => null)
export const findCloudServer = (id: string) =>
  state().servers.find((server) => server.id === id) ?? null
export const showCloudServerOnHome = () => undefined
`

const connectionStub = `
const config = () => (globalThis as never as { cloudState: {
  connection: { state: string; discovery: unknown; account: unknown }
} }).cloudState
export const cloudConnection = () => config().connection
`

const disconnectStub = `
const config = () => (globalThis as never as { cloudState: {
  disconnect: (serverId: string, discovery: unknown) => Promise<boolean>
  calls: { serverId: string; discovery: unknown }[]
} }).cloudState
export const disconnectCloudServer = async (serverId: string, discovery: unknown) => {
  const state = config()
  state.calls.push({ serverId, discovery })
  return state.disconnect(serverId, discovery)
}
`

const shellStub = `
const config = () => (globalThis as never as { cloudState: { toastErrors: string[] } }).cloudState
export const toast = {
  error: (message: string) => config().toastErrors.push(message)
}
export const openExternalLink = () => Promise.resolve()
`

const PANEL_STUB = `
import { defineComponent, h, onMounted } from 'vue'
export default defineComponent({
  name: 'CloudSettingsPanel',
  props: ['servers', 'official', 'listed'],
  emits: ['remove', 'connect', 'sign-in', 'manage-account', 'show-on-home', 'sign-out'],
  setup(props, { emit }) {
    onMounted(() => {
      const first = (props.servers as { id: string }[])[0]
      if (first) emit('remove', first.id)
    })
    return () => h('div')
  }
})
`

const DIALOG_STUB = `
import { defineComponent, h, nextTick, watch } from 'vue'
export default defineComponent({
  name: 'AppConfirmationDialog',
  props: ['open'],
  emits: ['confirm', 'update:open'],
  setup(props, { emit }) {
    watch(() => props.open, (open) => {
      if (open) nextTick(() => emit('confirm'))
    })
    return () => h('div')
  }
})
`

const SIMPLE_STUBS: Record<string, string> = {
  'i18n.ts': i18nStub,
  'availability.ts': 'export const cloudOfficialListed = false\n',
  'connect-flow.ts': 'export const openCloudConnect = () => undefined\n',
  'documents-status.ts': 'export const unsentCloudDocumentCount = () => Promise.resolve(0)\n',
  'servers-address.ts': 'export const cloudServerHost = (url: string) => new URL(url).host\n',
  'servers-store.ts': storeStub,
  'connection.ts': connectionStub,
  'disconnect.ts': disconnectStub,
  'sign-out.ts': 'export const signOutOfCloud = () => Promise.resolve()\n',
  'shell-ui.ts': shellStub,
  'held.ts': 'export const useHeldContent = (value: unknown) => value\n',
  'constants.ts': "export const OFFICIAL_CLOUD_URL = 'https://cloud.example.com'\n",
  'panel.ts': PANEL_STUB,
  'dialog.ts': DIALOG_STUB
}

const IMPORT_MAP: Record<string, string> = {
  "'@pairdraw/vue/i18n'": "'./i18n.ts'",
  "'@/app/cloud/availability'": "'./availability.ts'",
  "'@/app/cloud/connect/flow'": "'./connect-flow.ts'",
  "'@/app/cloud/documents/status'": "'./documents-status.ts'",
  "'@/app/cloud/servers/address'": "'./servers-address.ts'",
  "'@/app/cloud/servers/store'": "'./servers-store.ts'",
  "'@/app/cloud/sessions/connection'": "'./connection.ts'",
  "'@/app/cloud/sessions/disconnect'": "'./disconnect.ts'",
  "'@/app/cloud/sessions/sign-out'": "'./sign-out.ts'",
  "'@/app/shell/ui'": "'./shell-ui.ts'",
  "'@/components/ui/dialog/AppConfirmationDialog.vue'": "'./dialog.ts'",
  "'@/components/ui/overlay/held'": "'./held.ts'",
  "'@/constants'": "'./constants.ts'",
  "'./CloudSettingsPanel.vue'": "'./panel.ts'"
}

async function sectionComponent() {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const source = readFileSync(
    repoPath('src/components/settings/cloud/CloudSettingsSection.vue'),
    'utf8'
  )
  const { descriptor, errors } = sfc.parse(source, { filename: 'CloudSettingsSection.vue' })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, { id: 'cloud-settings', inlineTemplate: true })
  let rewritten = compiled.content
  for (const [from, to] of Object.entries(IMPORT_MAP)) rewritten = rewritten.replaceAll(from, to)

  const dir = mkdtempSync(join(repoPath('.'), '.cloud-settings-mount-'))
  for (const [name, body] of Object.entries(SIMPLE_STUBS)) writeFileSync(join(dir, name), body)
  const sectionPath = join(dir, 'section.ts')
  writeFileSync(sectionPath, rewritten)
  const module = (await import(`${pathToFileURL(sectionPath).href}?v=${Date.now()}`)) as {
    default: Component
  }
  return { component: module.default, dir }
}

async function mountAndConfirm(setup: Partial<CloudState>) {
  const { component, dir } = await sectionComponent()
  setState({
    servers: [{ id: 'server-1', url: 'https://cloud.example.com', kind: 'self-hosted' }],
    connection: { state: 'signed-in', discovery: null, account: null },
    disconnect: () => Promise.resolve(true),
    calls: [],
    toastErrors: [],
    ...setup
  })
  const renderer = createTestRenderer()
  const app = renderer.createApp({ render: () => h(component) })
  app.mount(hostNode())
  try {
    // The panel asks to remove the server, the dialog is confirmed, and Disconnect answers.
    for (let tick = 0; tick < 4; tick++) await nextTick()
    // Disconnect is async; let its rejection be handled before reading the toast.
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
    await nextTick()
    return state()
  } finally {
    app.unmount()
    rmSync(dir, { recursive: true, force: true })
  }
}

test('disconnect is asked to end the session with whatever discovery the connection has', async () => {
  const discovery = { apiURL: 'https://cloud.example.com/api' }
  const result = await mountAndConfirm({
    connection: { state: 'pending', discovery, account: { id: 'user-1' } }
  })

  expect(result.calls).toEqual([{ serverId: 'server-1', discovery }])
  expect(result.toastErrors).toEqual([])
})

test('a disconnect that could not be cleared here is reported as a failed disconnect', async () => {
  const result = await mountAndConfirm({
    disconnect: () => Promise.reject(new Error('the device could not be cleared'))
  })

  expect(result.calls.length).toBe(1)
  expect(result.toastErrors).toEqual(['Couldn’t disconnect'])
})

test('a server that could not sign out is still removed and reported', async () => {
  const result = await mountAndConfirm({
    disconnect: () => Promise.resolve(false)
  })

  expect(result.toastErrors).toEqual(['Couldn’t sign out'])
})
