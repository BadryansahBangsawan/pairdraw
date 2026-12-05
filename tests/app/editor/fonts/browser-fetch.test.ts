import { expect, test } from 'bun:test'

import { createBrowserWebFontFetch } from '@/app/editor/fonts/browser-fetch'

import { asDouble } from '#tests/helpers/doubles'

test('allows Bunny Fonts and Fontshare hosts configured in Font settings', async () => {
  const stubFetch = asDouble<typeof globalThis.fetch>(
    async () => new Response('ok', { status: 200 })
  )
  const webFontFetch = createBrowserWebFontFetch(stubFetch, 'https://app.pairdraw.dev')

  const bunny = await webFontFetch('https://fonts.bunny.net/css?family=inter')
  const bunnyAsset = await webFontFetch(
    'https://fonts.bunny.net/inter/files/inter-latin-400-normal.woff2'
  )
  const fontshare = await webFontFetch('https://api.fontshare.com/v2/fonts')
  const fontshareCdn = await webFontFetch('https://cdn.fontshare.com/wf/example.woff2')

  expect(bunny.status).toBe(200)
  expect(bunnyAsset.status).toBe(200)
  expect(fontshare.status).toBe(200)
  expect(fontshareCdn.status).toBe(200)

  await expect(webFontFetch('http://fonts.bunny.net/css?family=inter')).rejects.toThrow(
    'Unsupported web font host: fonts.bunny.net'
  )
  await expect(webFontFetch('https://untrusted.example/font.woff2')).rejects.toThrow(
    'Unsupported web font host: untrusted.example'
  )
})
