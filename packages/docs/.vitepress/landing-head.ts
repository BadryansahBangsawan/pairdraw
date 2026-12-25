import type { HeadConfig, TransformContext } from 'vitepress'

import { STOPS } from './theme/landing/tour/stops.ts'
import { tourBootScript } from './theme/landing/tour/window.ts'

/** The faces every page shows first, by the script its language is written in. */
const LATIN = [/\/bricolage-latin\.[\w-]+\.woff2$/, /\/instrument-sans-latin\.[\w-]+\.woff2$/]
const CYRILLIC = [/\/inter-cyrillic\.[\w-]+\.woff2$/]

/**
 * Fetches the first faces with the page instead of after its styles, and on the landing puts
 * the camera on its stop before anything is painted.
 */
export function pageHead({ pageData, assets }: TransformContext): HeadConfig[] {
  const faces = pageData.relativePath.startsWith('ru/') ? CYRILLIC : LATIN
  const head: HeadConfig[] = assets
    .filter((asset) => faces.some((face) => face.test(asset)))
    .map((href) => [
      'link',
      { rel: 'preload', href, as: 'font', type: 'font/woff2', crossorigin: '' }
    ])
  if (/^(\w\w\/)?index\.md$/.test(pageData.relativePath)) {
    head.push(['script', {}, tourBootScript(STOPS.map(({ id, map }) => ({ id, ...map })))])
  }
  return head
}
