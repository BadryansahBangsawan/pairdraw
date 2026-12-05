import { afterEach, describe, expect, test } from 'bun:test'

import { pluginPaletteItems } from '@/app/plugins/palette'
import { answerPluginPermission, pendingPluginPermission } from '@/app/plugins/permission'
import {
  installPastedPlugin,
  installedPlugins,
  installedPluginsSnapshot,
  removeInstalledPlugin,
  replaceInstalledPlugins,
  setInstalledPluginEnabled
} from '@/app/plugins/store'

function manifest(
  id: string,
  command: string,
  capabilities: string[] = ['document:write'],
  source = 'return 1'
): string {
  return JSON.stringify({
    id,
    name: command,
    version: '1.0.0',
    source,
    command,
    capabilities
  })
}

const savedPlugins = installedPluginsSnapshot()

afterEach(() => {
  answerPluginPermission(null)
  replaceInstalledPlugins(savedPlugins)
})

function flush(): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, 10)
  })
}

describe('palette permission prompt against concurrent catalog changes', () => {
  test('answering a prompt after the plugin was removed does not resurrect it or erase new plugins', async () => {
    replaceInstalledPlugins([])
    const first = installPastedPlugin(manifest('guide.marks', 'Mark'))
    expect(first.ok).toBe(true)

    const items = pluginPaletteItems(installedPlugins.value)
    expect(items).toHaveLength(1)
    items[0]?.onSelect?.()

    expect(pendingPluginPermission.value?.plugin.id).toBe('guide.marks')

    // While the permission dialog is open, the user removes `guide.marks` and installs `guide.grid`.
    removeInstalledPlugin('guide.marks')
    const second = installPastedPlugin(manifest('guide.grid', 'Grid', ['document:read']))
    expect(second.ok).toBe(true)
    expect(installedPlugins.value.map((plugin) => plugin.id)).toEqual(['guide.grid'])

    // Answering the stale permission prompt must not bring back `guide.marks` or wipe `guide.grid`.
    answerPluginPermission(['document:write'])
    await flush()

    expect(installedPlugins.value.map((plugin) => plugin.id)).toEqual(['guide.grid'])
  })

  test('answering a prompt after the plugin was disabled does not re-enable it or grant capabilities', async () => {
    replaceInstalledPlugins([])
    const installed = installPastedPlugin(manifest('guide.marks', 'Mark'))
    expect(installed.ok).toBe(true)

    const items = pluginPaletteItems(installedPlugins.value)
    items[0]?.onSelect?.()
    expect(pendingPluginPermission.value?.plugin.id).toBe('guide.marks')

    // User disables the plugin while its permission prompt is waiting.
    setInstalledPluginEnabled('guide.marks', false)
    expect(installedPlugins.value[0]?.enabled).toBe(false)

    answerPluginPermission(['document:write'])
    await flush()

    const marks = installedPlugins.value.find((plugin) => plugin.id === 'guide.marks')
    expect(marks?.enabled).toBe(false)
    expect(marks?.grants).toEqual([])
  })

  test('an answer given for a removed plugin is not granted to a different plugin installed under its id', async () => {
    replaceInstalledPlugins([])
    expect(installPastedPlugin(manifest('guide.marks', 'Mark')).ok).toBe(true)

    pluginPaletteItems(installedPlugins.value)[0]?.onSelect?.()
    expect(pendingPluginPermission.value?.plugin.source).toBe('return 1')

    // While the dialog is open, the plugin is replaced by different code under the same id.
    removeInstalledPlugin('guide.marks')
    expect(
      installPastedPlugin(manifest('guide.marks', 'Mark', ['document:write'], 'return 2')).ok
    ).toBe(true)

    answerPluginPermission(['document:write'])
    await flush()

    const replaced = installedPlugins.value.find((plugin) => plugin.id === 'guide.marks')
    expect(replaced?.source).toBe('return 2')
    expect(replaced?.grants).toEqual([])
    expect(replaced?.asked).toBe(false)
  })
})
