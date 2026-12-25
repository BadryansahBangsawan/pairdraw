import { createRequire } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { transformerTwoslash } from '@shikijs/vitepress-twoslash'
import { createFileSystemTypesCache } from '@shikijs/vitepress-twoslash/cache-fs'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vitepress'
import llmstxt from 'vitepress-plugin-llms'

import { ensureBrandAssets } from '@pairdraw/brand-tools'
import { ensureDemoDocument } from '@pairdraw/demo-tools'
import { appSourceConfig } from '@pairdraw/vite-config/app-source'

import { pageHead } from './landing-head.ts'
import { docsLocales } from './locales.ts'
import { rootThemeConfig } from './root-theme.ts'
import {
  LOCALE_PREFIXES,
  SITE_URL,
  applyPageSeo,
  siteHead,
  withAlternateSitemapLinks
} from './seo.ts'
import { pageTree, writeSiteFiles } from './site-files.ts'

await Promise.all([ensureBrandAssets(['docs']), ensureDemoDocument()])

const require = createRequire(import.meta.url)
const configDir = dirname(fileURLToPath(import.meta.url))
const docsRoot = dirname(configDir)
const packagesRoot = dirname(docsRoot)
const repoRoot = dirname(packagesRoot)
// The pages of the SDK mount its components, compiled from source.
const appSource = appSourceConfig()
const REPLACED_PARTS = {
  VPNav: 'SiteHeader.vue',
  VPLocalNav: 'DocsBar.vue',
  VPFooter: 'NoFooter.vue'
}
const fastBuild = process.env.PAIRDRAW_DOCS_FAST_BUILD === '1'

const llmsPlugin = llmstxt({
  ...(SITE_URL ? { domain: SITE_URL } : {}),
  ignoreFiles: LOCALE_PREFIXES.map((locale) => `${locale}/**`),
  generateLLMsTxt: !fastBuild,
  generateLLMsFullTxt: !fastBuild,
  generateLLMFriendlyDocsForEachPage: !fastBuild,
  injectLLMHint: false,
  customTemplateVariables: {
    title: 'Pairdraw',
    description:
      'Open-source design editor for you and the coding agent you already use. Opens Figma .fig files and gives agents an MCP server, a CLI, and a programmable scene graph.',
    details:
      'Use this file as the compact map for agents. For complete Markdown content, fetch llms-full.txt beside it.'
  }
})

export default defineConfig({
  title: 'Pairdraw',
  description:
    'Open-source design editor for you and the coding agent you already use. Reads and saves Figma .fig files.',
  cleanUrls: true,
  lastUpdated: true,
  appearance: true,

  // A sitemap names absolute addresses, so only a site published at `SITE_URL` has one.
  ...(SITE_URL
    ? { sitemap: { hostname: SITE_URL, transformItems: withAlternateSitemapLinks } }
    : {}),

  head: siteHead,

  transformPageData: applyPageSeo,
  transformHead: pageHead,

  // The language switcher links every locale from every page, so a page without a translation
  // gets a 302 to its English text; robots.txt exists only for the published site.
  buildEnd(siteConfig) {
    const pages = pageTree(docsRoot, LOCALE_PREFIXES)
    const written = writeSiteFiles(siteConfig.outDir, pages, LOCALE_PREFIXES, SITE_URL)
    console.log(
      `Language fallbacks: ${written.fallbacks}; robots.txt: ${written.robots ? 'written' : 'none'}`
    )
  },

  markdown: {
    codeTransformers: [
      transformerTwoslash({
        typesCache: createFileSystemTypesCache({
          dir: resolve(configDir, 'cache/twoslash')
        }),
        twoslashOptions: {
          // The workspace's `typescript` is the TypeScript 6 API package, which carries no
          // `lib.*.d.ts`; Twoslash reads them from a full TypeScript 6 install instead.
          tsLibDirectory: dirname(require.resolve('typescript-lib/lib/lib.d.ts')),
          compilerOptions: {
            baseUrl: repoRoot,
            paths: {
              '@pairdraw/vue': ['packages/vue/src/index.ts'],
              '@pairdraw/vue/*': ['packages/vue/src/*'],
              '#vue/*': ['packages/vue/src/*'],
              '@pairdraw/scene-graph': ['packages/scene-graph/src/index.ts'],
              '@pairdraw/scene-graph/*': ['packages/scene-graph/src/*'],
              '#scene-graph/*': ['packages/scene-graph/src/*']
            }
          }
        }
      })
    ]
  },

  vite: {
    resolve: {
      alias: [
        { find: '#docs-api', replacement: resolve(docsRoot, 'programmable/sdk/api') },
        { find: '#docs', replacement: configDir },
        // The theme's own parts that the site replaces, the way VitePress documents it.
        ...Object.entries(REPLACED_PARTS).map(([part, ours]) => ({
          find: new RegExp(`^.*/${part}\\.vue$`),
          replacement: resolve(configDir, 'theme/landing/site', ours)
        })),
        ...appSource.alias
      ]
    },
    define: appSource.define,
    worker: appSource.worker,
    plugins: [...appSource.plugins, tailwindcss(), llmsPlugin]
  },

  locales: docsLocales,

  themeConfig: rootThemeConfig()
})
