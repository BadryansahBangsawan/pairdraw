import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { h, nextTick, type Component } from 'vue'
import type * as CompilerSfc from 'vue/compiler-sfc'

import { repoPath } from '#tests/helpers/paths'
import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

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

interface SwitchProbe {
  props: { modelValue?: boolean; label?: string; disabled?: boolean }
  emit: (event: 'update:modelValue', value: boolean) => void
}

const CONSTANTS_STUB = `
export const IS_TAURI = false
`

const I18N_STUB = `
export const useI18n = () => ({
  credentials: {
    settingsTitle: 'Credentials',
    rememberDevice: 'Remember API keys on this device',
    sessionOnly: 'Session only',
    checkFailed: 'Check failed',
    retryCheck: 'Retry check',
    accessPaused: 'Access paused',
    retryAccess: 'Retry access',
    retryFailed: 'Retry failed'
  }
})
`

const TAURI_CORE_STUB = `
export const invoke = async () => false
`

const TAURI_EVENT_STUB = `
export const listen = async () => () => undefined
`

const ACCESS_STATE_STUB = `
import { ref } from 'vue'
export const nativeCredentialAccessRevision = ref(0)
export const invalidateNativeCredentialAccess = () => {
  nativeCredentialAccessRevision.value++
}
`

const ACCESS_CHECK_STUB = `
import { ref } from 'vue'
export function createCredentialAccessCheck() {
  return {
    paused: ref(false),
    checkFailed: ref(false),
    check: async () => undefined,
    invalidate: () => undefined
  }
}
`

const APP_STUB = `
import { ref } from 'vue'
export const browserCredentialsRemembered = ref(false)
`

const MEDIA_STUB = `
export const mediaControl = {
  calls: [] as boolean[],
  handler: async (_remembered: boolean) => undefined
}
export function setRememberCredentials(remembered: boolean): Promise<void> {
  mediaControl.calls.push(remembered)
  return mediaControl.handler(remembered)
}
`

const SLOT_PASSTHROUGH_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  setup(_props, { slots }) {
    return () => h('div', [slots.title?.(), slots.default?.(), slots.actions?.()])
  }
})
`

const BUTTON_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  props: { disabled: Boolean },
  emits: ['click'],
  setup(props, { slots, emit }) {
    return () => h('button', { disabled: props.disabled, onClick: () => emit('click') }, slots.default?.())
  }
})
`

const ALERT_STUB = `
import { defineComponent, h } from 'vue'
export const alertProbe: string[] = []
export default defineComponent({
  props: { tone: String, heading: String },
  setup(props, { slots }) {
    return () => {
      if (props.heading) alertProbe.push(props.heading)
      return h('div', { 'data-tone': props.tone }, [props.heading, slots.actions?.()])
    }
  }
})
`

const SWITCH_STUB = `
import { defineComponent, h } from 'vue'
export const switchProbe: {
  props: { modelValue?: boolean; label?: string; disabled?: boolean }
  emit: (event: 'update:modelValue', value: boolean) => void
} = {
  props: {},
  emit: () => undefined
}
export default defineComponent({
  props: {
    modelValue: Boolean,
    label: String,
    disabled: Boolean
  },
  emits: ['update:modelValue'],
  setup(props, { emit }) {
    switchProbe.props = props
    switchProbe.emit = emit
    return () => h('button', { disabled: props.disabled })
  }
})
`

async function compileSection() {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const dir = mkdtempSync(join(repoPath('.'), '.credential-section-mount-'))

  const useSource = readFileSync(
    repoPath('src/app/settings/credentials/preferences/use.ts'),
    'utf8'
  )
    .replaceAll("'@tauri-apps/api/core'", "'./tauri-core.ts'")
    .replaceAll("'@tauri-apps/api/event'", "'./tauri-event.ts'")
    .replaceAll("'@pairdraw/core/constants'", "'./constants.ts'")
    .replaceAll("'../access-state'", "'./access-state.ts'")
    .replaceAll("'../app'", "'./app.ts'")
    .replaceAll("'../media'", "'./media.ts'")
    .replaceAll("'./access-check'", "'./access-check.ts'")

  const sectionSource = readFileSync(
    repoPath('src/components/settings/credentials/CredentialSettingsSection.vue'),
    'utf8'
  )
  const { descriptor, errors } = sfc.parse(sectionSource, {
    filename: 'CredentialSettingsSection.vue'
  })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, {
    id: 'credential-settings-section',
    inlineTemplate: true
  })
  const rewrittenSection = compiled.content
    .replaceAll("'@pairdraw/core/constants'", "'./constants.ts'")
    .replaceAll("'@pairdraw/vue/i18n'", "'./i18n.ts'")
    .replaceAll("'@/app/settings/credentials/preferences/use'", "'./use.ts'")
    .replaceAll("'@/components/settings/layout/SettingsGroup.vue'", "'./slot-box.ts'")
    .replaceAll("'@/components/settings/layout/SettingsRow.vue'", "'./slot-box.ts'")
    .replaceAll("'@/components/settings/layout/SettingsSection.vue'", "'./slot-box.ts'")
    .replaceAll("'@/components/ui/button/AppButton.vue'", "'./button.ts'")
    .replaceAll("'@/components/ui/feedback/AppAlert.vue'", "'./alert.ts'")
    .replaceAll("'@/components/ui/toggle/AppSwitch.vue'", "'./switch.ts'")

  writeFileSync(join(dir, 'constants.ts'), CONSTANTS_STUB)
  writeFileSync(join(dir, 'i18n.ts'), I18N_STUB)
  writeFileSync(join(dir, 'tauri-core.ts'), TAURI_CORE_STUB)
  writeFileSync(join(dir, 'tauri-event.ts'), TAURI_EVENT_STUB)
  writeFileSync(join(dir, 'access-state.ts'), ACCESS_STATE_STUB)
  writeFileSync(join(dir, 'access-check.ts'), ACCESS_CHECK_STUB)
  writeFileSync(join(dir, 'app.ts'), APP_STUB)
  writeFileSync(join(dir, 'media.ts'), MEDIA_STUB)
  writeFileSync(join(dir, 'slot-box.ts'), SLOT_PASSTHROUGH_STUB)
  writeFileSync(join(dir, 'button.ts'), BUTTON_STUB)
  writeFileSync(join(dir, 'alert.ts'), ALERT_STUB)
  writeFileSync(join(dir, 'switch.ts'), SWITCH_STUB)
  writeFileSync(join(dir, 'use.ts'), useSource)
  const sectionPath = join(dir, 'section.ts')
  writeFileSync(sectionPath, rewrittenSection)

  const cacheBust = `?v=${Date.now()}`
  const sectionModule = (await import(`${pathToFileURL(sectionPath).href}${cacheBust}`)) as {
    default: Component
  }
  const mediaModule = (await import(
    `${pathToFileURL(join(dir, 'media.ts')).href}${cacheBust}`
  )) as {
    mediaControl: { calls: boolean[]; handler: (remembered: boolean) => Promise<void> }
  }
  const appModule = (await import(`${pathToFileURL(join(dir, 'app.ts')).href}${cacheBust}`)) as {
    browserCredentialsRemembered: { value: boolean }
  }
  const switchModule = (await import(
    `${pathToFileURL(join(dir, 'switch.ts')).href}${cacheBust}`
  )) as {
    switchProbe: SwitchProbe
  }
  const alertModule = (await import(
    `${pathToFileURL(join(dir, 'alert.ts')).href}${cacheBust}`
  )) as {
    alertProbe: string[]
  }

  return {
    component: sectionModule.default,
    dir,
    mediaControl: mediaModule.mediaControl,
    browserCredentialsRemembered: appModule.browserCredentialsRemembered,
    switchProbe: switchModule.switchProbe,
    alertProbe: alertModule.alertProbe
  }
}

test('disables the Remember switch while switching, drops overlapping toggles, and clears prior failure on retry', async () => {
  const { component, dir, mediaControl, browserCredentialsRemembered, switchProbe, alertProbe } =
    await compileSection()
  // The toggle's promise chain settles over several microtasks before the switch re-enables.
  const settle = async () => {
    for (let hop = 0; hop < 5; hop++) await Promise.resolve()
    await nextTick()
  }
  try {
    let rejectFirst: ((reason: Error) => void) | undefined
    mediaControl.handler = () =>
      new Promise<void>((_resolve, reject) => {
        rejectFirst = reject
      })

    const renderer = createTestRenderer()
    const app = renderer.createApp({ render: () => h(component) })
    app.mount(hostNode())
    await nextTick()

    expect(switchProbe.props.modelValue).toBe(false)
    expect(switchProbe.props.disabled).toBe(false)

    // Start toggling Remember ON and verify the switch disables while in flight and ignores overlap.
    switchProbe.emit('update:modelValue', true)
    await nextTick()
    expect(switchProbe.props.disabled).toBe(true)

    switchProbe.emit('update:modelValue', false)
    await nextTick()
    expect(mediaControl.calls).toEqual([true])

    // Fail the first attempt: the error alert shows and the switch becomes enabled again.
    rejectFirst?.(new Error('switch failed'))
    await settle()
    expect(switchProbe.props.disabled).toBe(false)
    expect(alertProbe).toContain('Retry failed')

    // Retry toggling ON: the prior failure clears as soon as the retry begins.
    alertProbe.length = 0
    let resolveRetry: (() => void) | undefined
    mediaControl.handler = (remembered) =>
      new Promise<void>((resolve) => {
        resolveRetry = () => {
          browserCredentialsRemembered.value = remembered
          resolve()
        }
      })

    switchProbe.emit('update:modelValue', true)
    await nextTick()
    expect(switchProbe.props.disabled).toBe(true)
    expect(alertProbe).toEqual([])

    resolveRetry?.()
    await settle()
    expect(switchProbe.props.disabled).toBe(false)
    expect(switchProbe.props.modelValue).toBe(true)
    expect(alertProbe).toEqual([])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
