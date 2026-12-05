import { expect, test } from 'bun:test'

import { createBrowserWebFontFetch } from '@/app/editor/fonts/browser-fetch'

test('allows Bunny Fonts and Fontshare hosts configured in Font settings', async () => {
  const stubFetch = (async () => new Response('ok', { status: 200 })) as typeof globalThis.fetch
  const webFontFetch = createBrowserWebFontFetch(stubFetch, 'https://app.pairdraw.dev')

  const bunny = await webFontFetch('https://fonts.bunny.net/css?family=inter')
  const fontshare = await webFontFetch('https://api.fontshare.com/v2/fonts')

  expect(bunny.status).toBe(200)
  expect(fontshare.status).toBe(200)
})
