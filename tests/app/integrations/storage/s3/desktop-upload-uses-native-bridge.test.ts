import { afterEach, describe, expect, test } from 'bun:test'

import type { Channel } from '@tauri-apps/api/core'

import { createS3StorageAdapter } from '@/app/integrations/storage/s3/adapter'
import type { ProxyHttpBodyMessage, ProxyHttpHead, ProxyHttpRequest } from '@/app/tauri/http'

import { asDouble } from '#tests/helpers/doubles'
import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

type ProxyInvokeArgs = { request: ProxyHttpRequest; onBody: Channel<ProxyHttpBodyMessage> }

function respondProxy(args: unknown, status = 200, etag = '"v1"'): ProxyHttpHead {
  const { request, onBody } = args as ProxyInvokeArgs
  setTimeout(() => {
    onBody.onmessage({ done: true })
  })
  return {
    status,
    headers: [{ name: 'etag', value: etag }],
    url: request.url
  }
}

function createCORSBlockingXHR(onOpen: (method: string, url: string) => void) {
  return class CORSBlockedXHR {
    responseType = ''
    responseText = ''
    status = 0
    upload: { onprogress: ((event: ProgressEvent) => void) | null } = { onprogress: null }
    onload: (() => void) | null = null
    onerror: (() => void) | null = null

    open(method: string, url: string) {
      onOpen(method, url)
    }

    setRequestHeader() {
      return undefined
    }

    getAllResponseHeaders() {
      return ''
    }

    send() {
      queueMicrotask(() => this.onerror?.())
    }
  }
}

const originalXHR = globalThis.XMLHttpRequest

afterEach(async () => {
  if (originalXHR === undefined) {
    Reflect.deleteProperty(globalThis, 'XMLHttpRequest')
  } else {
    globalThis.XMLHttpRequest = originalXHR
  }
  await clearTauriMocks()
})

describe('S3 uploads on the desktop app', () => {
  test('route document saves with upload progress through the Tauri HTTP bridge instead of browser XHR', async () => {
    const proxiedURLs: string[] = []
    const xhrURLs: string[] = []

    await mockTauriIPC((command, args) => {
      if (command !== 'proxy_http_request') throw new Error(`Unexpected IPC command: ${command}`)
      const { request } = args as ProxyInvokeArgs
      proxiedURLs.push(`${request.method ?? 'GET'} ${request.url}`)
      return respondProxy(args)
    })

    // Tauri's WebView exposes XMLHttpRequest, which is still subject to browser CORS.
    globalThis.XMLHttpRequest = asDouble<typeof XMLHttpRequest>(
      createCORSBlockingXHR((method, url) => {
        xhrURLs.push(`${method} ${url}`)
      })
    )

    const adapter = createS3StorageAdapter({
      profileId: 'default',
      preferences: {
        endpoint: 'https://storage.example.com',
        bucket: 'designs',
        region: 'auto'
      },
      async resolveCredential() {
        return 'secret'
      }
    })

    const saved = await adapter.putDocument(
      'doc-desktop',
      new Uint8Array([1, 2, 3]),
      { name: 'Desktop Doc', updatedAt: '2026-01-01T00:00:00.000Z' },
      () => undefined
    )

    expect(saved.revision).toBe('"v1"')
    expect(xhrURLs).toEqual([])
    expect(proxiedURLs).toEqual([
      'PUT https://storage.example.com/designs/pairdraw_storage/canvases/doc-desktop.fig?x-id=PutObject',
      'PUT https://storage.example.com/designs/pairdraw_storage/canvases/doc-desktop.meta.json?x-id=PutObject'
    ])
  })
})
