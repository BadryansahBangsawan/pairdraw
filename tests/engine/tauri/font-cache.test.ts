import { afterEach, describe, expect, test } from 'bun:test'

import {
  clearDownloadedFontCache,
  createTauriDownloadedFontCache,
  downloadedFontCacheSummary
} from '@/app/editor/fonts/cache'

import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

const encoder = new TextEncoder()

afterEach(async () => {
  await clearTauriMocks()
})

describe('Tauri downloaded font cache helpers', () => {
  test('summarizes manifest entries through mocked plugin-fs IPC', async () => {
    await mockTauriIPC((cmd, args) => {
      expect(cmd).toBe('plugin:fs|read_file')
      expect(args).toMatchObject({ path: 'cache/v1/font-cache/v1/manifest' })
      return [
        ...encoder.encode(
          JSON.stringify({
            updatedAt: 300,
            value: {
              version: 1,
              entries: {
                one: {
                  family: 'Noto Sans SC',
                  style: 'Regular',
                  file: 'one.ttf',
                  byteLength: 10,
                  sha256: 'a',
                  updatedAt: 100
                },
                two: {
                  family: 'Noto Naskh Arabic',
                  style: 'Regular',
                  file: 'two.ttf',
                  byteLength: 25,
                  sha256: 'b',
                  updatedAt: 250
                }
              }
            }
          })
        )
      ]
    })

    await expect(downloadedFontCacheSummary()).resolves.toEqual({
      count: 2,
      byteLength: 35,
      updatedAt: 250
    })
  })

  test('returns an empty summary when manifest is missing', async () => {
    await mockTauriIPC((cmd) => {
      expect(cmd).toBe('plugin:fs|read_file')
      throw new Error('missing')
    })

    await expect(downloadedFontCacheSummary()).resolves.toEqual({
      count: 0,
      byteLength: 0,
      updatedAt: null
    })
  })

  test('clears the cache directory through mocked plugin-fs IPC', async () => {
    const calls: Array<{ cmd: string; args: unknown }> = []
    await mockTauriIPC((cmd, args) => {
      calls.push({ cmd, args })
      return null
    })

    await clearDownloadedFontCache()

    const { BaseDirectory } = await import('@tauri-apps/plugin-fs')
    expect(calls).toEqual([
      {
        cmd: 'plugin:fs|remove',
        args: {
          path: 'cache/v1/font-cache/v1',
          options: { baseDir: BaseDirectory.AppLocalData, recursive: true }
        }
      }
    ])
  })

  test('returns an empty summary after writing into a fresh cache and clearing it', async () => {
    const files = new Map<string, number[]>()
    await mockTauriIPC((cmd, args, options) => {
      if (cmd === 'plugin:fs|read_file') {
        const path = (args as { path?: string }).path
        const stored = path ? files.get(path) : undefined
        if (!stored) throw new Error('missing')
        return stored
      }
      if (cmd === 'plugin:fs|write_file') {
        const headers = (options as { headers?: { path?: string } } | undefined)?.headers
        const path = decodeURIComponent(headers?.path ?? '')
        const bytes = args instanceof Uint8Array ? [...args] : []
        if (path) files.set(path, bytes)
        return null
      }
      if (cmd === 'plugin:fs|remove') {
        files.clear()
        return null
      }
      return null
    })

    const cache = createTauriDownloadedFontCache()
    await cache.write('Inter', 'Regular', new Uint8Array([1, 2, 3, 4]).buffer)
    await clearDownloadedFontCache()

    await expect(downloadedFontCacheSummary()).resolves.toEqual({
      count: 0,
      byteLength: 0,
      updatedAt: null
    })
  })

  test('keeps every font entry when concurrent downloads write to the cache at once', async () => {
    const manifestPath = 'cache/v1/font-cache/v1/manifest'
    const files = new Map<string, number[]>([
      [
        manifestPath,
        [...encoder.encode(JSON.stringify({ updatedAt: 1, value: { version: 1, entries: {} } }))]
      ]
    ])
    // Hold the first manifest read until the second concurrent write also reads the manifest,
    // reproducing two parallel font downloads overlapping on disk I/O.
    let releaseFirstRead: (() => void) | null = null
    let manifestReads = 0
    await mockTauriIPC(async (cmd, args, options) => {
      if (cmd === 'plugin:fs|read_file') {
        const path = (args as { path?: string }).path
        const stored = path ? files.get(path) : undefined
        if (!stored) throw new Error('missing')
        if (path === manifestPath) {
          manifestReads += 1
          if (manifestReads === 1) {
            await new Promise<void>((resolve) => {
              const timer = setTimeout(resolve, 15)
              releaseFirstRead = () => {
                clearTimeout(timer)
                resolve()
              }
            })
          } else if (manifestReads === 2) {
            releaseFirstRead?.()
          }
        }
        return stored
      }
      if (cmd === 'plugin:fs|write_file') {
        const headers = (options as { headers?: { path?: string } } | undefined)?.headers
        const path = decodeURIComponent(headers?.path ?? '')
        const bytes = args instanceof Uint8Array ? [...args] : []
        if (path) files.set(path, bytes)
        return null
      }
      return null
    })

    const cache = createTauriDownloadedFontCache()
    await Promise.all([
      cache.write('Font Alpha', 'Regular', new Uint8Array([1, 2, 3]).buffer),
      cache.write('Font Beta', 'Regular', new Uint8Array([4, 5, 6, 7]).buffer)
    ])

    const summary = await downloadedFontCacheSummary()
    expect(summary.count).toBe(2)
    expect(summary.byteLength).toBe(7)
  })

  test('serializes clear after an in-flight write so no stale manifest entry remains', async () => {
    const manifestPath = 'cache/v1/font-cache/v1/manifest'
    const files = new Map<string, number[]>()
    let removeCalledDuringRead = false
    let readingManifest = false

    await mockTauriIPC(async (cmd, args, options) => {
      if (cmd === 'plugin:fs|read_file') {
        const path = (args as { path?: string }).path
        if (path === manifestPath) {
          readingManifest = true
          await new Promise<void>((resolve) => {
            setTimeout(resolve, 15)
          })
          readingManifest = false
        }
        const stored = path ? files.get(path) : undefined
        if (!stored) throw new Error('missing')
        return stored
      }
      if (cmd === 'plugin:fs|write_file') {
        const headers = (options as { headers?: { path?: string } } | undefined)?.headers
        const path = decodeURIComponent(headers?.path ?? '')
        const bytes = args instanceof Uint8Array ? [...args] : []
        if (path) files.set(path, bytes)
        return null
      }
      if (cmd === 'plugin:fs|remove') {
        if (readingManifest) removeCalledDuringRead = true
        files.clear()
        return null
      }
      return null
    })

    const cache = createTauriDownloadedFontCache()
    await Promise.all([
      cache.write('Font Alpha', 'Regular', new Uint8Array([1, 2, 3]).buffer),
      clearDownloadedFontCache()
    ])

    expect(removeCalledDuringRead).toBe(false)
    await expect(downloadedFontCacheSummary()).resolves.toEqual({
      count: 0,
      byteLength: 0,
      updatedAt: null
    })
  })
})
