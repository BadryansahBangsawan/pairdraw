import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import * as v from 'valibot'
import type { HeadConfig } from 'vitepress'

/**
 * Where the site is published, from `PAIRDRAW_DOCS_SITE_URL`. Pairdraw's documentation and landing
 * page are published at https://pairdraw.dev; the variable still gives canonical and alternate
 * links, the sitemap, and social images their address, so a build without it stays domain-free.
 */
export const SITE_URL = process.env.PAIRDRAW_DOCS_SITE_URL?.trim().replace(/\/+$/, '') || null

const REPOSITORY_URL = 'https://github.com/BadryansahBangsawan/pairdraw'

const docsRoot = fileURLToPath(new URL('..', import.meta.url))

const RootManifestSchema = v.pipe(v.string(), v.parseJson(), v.object({ version: v.string() }))
const { version } = v.parse(
  RootManifestSchema,
  readFileSync(resolve(docsRoot, '../../package.json'), 'utf8')
)

/**
 * Search engines read the product from the English home page. It is written into the page's
 * head at build time, so it never takes part in hydration.
 */
const SOFTWARE_APPLICATION = {
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'Pairdraw',
  applicationCategory: 'DesignApplication',
  operatingSystem: 'Windows, macOS, Linux',
  offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
  url: REPOSITORY_URL,
  description:
    'Open-source design editor that opens Figma .fig files, runs on your computer, and lets the coding agent you already use draw with you.',
  softwareVersion: version,
  license: 'https://opensource.org/licenses/MIT',
  ...(SITE_URL ? { screenshot: `${SITE_URL}/screenshot.png` } : {}),
  downloadUrl: `${REPOSITORY_URL}/releases/latest`,
  featureList: [
    'Opens and saves Figma .fig files',
    'Coding agents that design on the canvas, over MCP',
    'Headless CLI for inspection, linting, and export',
    'Desktop app for macOS, Windows, and Linux',
    'Vue SDK for embedding the editor'
  ]
}

export const LOCALE_PREFIXES = ['de', 'fr', 'es', 'it', 'pl', 'ru'] as const

const LOCALES: Record<string, { hreflang: string; ogLocale: string; prefix: string }> = {
  en: { hreflang: 'en', ogLocale: 'en_US', prefix: '' },
  de: { hreflang: 'de', ogLocale: 'de_DE', prefix: '/de' },
  fr: { hreflang: 'fr', ogLocale: 'fr_FR', prefix: '/fr' },
  es: { hreflang: 'es', ogLocale: 'es_ES', prefix: '/es' },
  it: { hreflang: 'it', ogLocale: 'it_IT', prefix: '/it' },
  pl: { hreflang: 'pl', ogLocale: 'pl_PL', prefix: '/pl' },
  ru: { hreflang: 'ru', ogLocale: 'ru_RU', prefix: '/ru' }
}

export const siteHead: HeadConfig[] = [
  // What a page without scripts shows open or leaves out hangs on this.
  ['script', {}, "document.documentElement.classList.add('js')"],
  ['link', { rel: 'icon', href: '/favicon.ico', sizes: 'any' }],
  ['link', { rel: 'icon', type: 'image/png', href: '/brand/favicon-96x96.png', sizes: '96x96' }],
  ['link', { rel: 'icon', type: 'image/svg+xml', href: '/brand/favicon.svg' }],
  ['link', { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' }],
  ['link', { rel: 'alternate', type: 'text/plain', title: 'llms.txt', href: '/llms.txt' }],
  [
    'link',
    { rel: 'alternate', type: 'text/plain', title: 'llms-full.txt', href: '/llms-full.txt' }
  ],
  ['meta', { property: 'og:type', content: 'website' }],
  ['meta', { property: 'og:site_name', content: 'Pairdraw' }],
  // Social images must be absolute, so only a published site has them.
  ...(SITE_URL
    ? ([
        ['meta', { property: 'og:image', content: `${SITE_URL}/social.png` }],
        ['meta', { property: 'og:image:width', content: '2400' }],
        ['meta', { property: 'og:image:height', content: '1260' }],
        ['meta', { property: 'og:image:alt', content: 'Pairdraw — Open-Source Design Editor' }],
        ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
        ['meta', { name: 'twitter:image', content: `${SITE_URL}/social.png` }]
      ] satisfies [string, Record<string, string>][])
    : [])
]

type SitemapItem = {
  url: string
  links?: Array<{ lang: string; url: string }>
}

type PageDataLike = {
  relativePath: string
  title?: string
  description?: string
  frontmatter: {
    head?: HeadConfig[]
  }
}

function stripLocalePrefix(path: string): string {
  return path.replace(new RegExp(`^(${LOCALE_PREFIXES.join('|')})/`), '')
}

function localeKeyForPath(path: string): string {
  return LOCALE_PREFIXES.find((prefix) => path.startsWith(`${prefix}/`)) ?? 'en'
}

function slugForPath(path: string): string {
  return stripLocalePrefix(path)
    .replace(/\.md$/, '')
    .replace(/\/index$/, '')
    .replace(/^index$/, '')
    .replace(/\/$/, '')
}

function localizedUrl(base: string, slug: string, prefix: string): string {
  if (slug) return `${base}${prefix}/${slug}`
  return `${base}${prefix || ''}`
}

function availableLocalesForPage(relativePath: string) {
  const canonicalPath = stripLocalePrefix(relativePath)

  return Object.values(LOCALES).filter((locale) => {
    const localeDirectory = locale.prefix.replace(/^\//, '')
    return existsSync(resolve(docsRoot, localeDirectory, canonicalPath))
  })
}

/** Adds each page's translations to its sitemap entry; the sitemap exists only with `SITE_URL`. */
export function withAlternateSitemapLinks<T extends SitemapItem>(items: T[]): T[] {
  const base = SITE_URL
  if (!base) return items
  const linksBySlug = new Map<string, Array<{ lang: string; url: string }>>()

  for (const item of items) {
    const path = new URL(item.url, base).pathname.replace(/^\//, '')
    const slug = slugForPath(path)
    const localeKey = localeKeyForPath(path)
    const locale = LOCALES[localeKey]
    const links = linksBySlug.get(slug) ?? []
    links.push({ lang: locale.hreflang, url: new URL(item.url, base).href })
    linksBySlug.set(slug, links)
  }

  return items.map((item) => {
    const path = new URL(item.url, base).pathname.replace(/^\//, '')
    return { ...item, links: linksBySlug.get(slugForPath(path)) }
  })
}

export function applyPageSeo(pageData: PageDataLike): void {
  const localeKey = localeKeyForPath(pageData.relativePath)
  const locale = LOCALES[localeKey]
  const slug = slugForPath(pageData.relativePath)

  pageData.frontmatter.head ??= []
  const head = pageData.frontmatter.head

  head.push(['meta', { property: 'og:locale', content: locale.ogLocale }])
  if (pageData.relativePath === 'index.md') {
    head.push(['script', { type: 'application/ld+json' }, JSON.stringify(SOFTWARE_APPLICATION)])
  }

  const locales = availableLocalesForPage(pageData.relativePath)
  for (const localeOption of locales) {
    if (localeOption.prefix !== locale.prefix) {
      head.push(['meta', { property: 'og:locale:alternate', content: localeOption.ogLocale }])
    }
  }

  // Canonical and alternate links must be absolute, so only a published site has them.
  if (SITE_URL) {
    const pageUrl = localizedUrl(SITE_URL, slug, locale.prefix)
    head.push(['link', { rel: 'canonical', href: pageUrl }])
    head.push(['meta', { property: 'og:url', content: pageUrl }])
    for (const localeOption of locales) {
      head.push([
        'link',
        {
          rel: 'alternate',
          hreflang: localeOption.hreflang,
          href: localizedUrl(SITE_URL, slug, localeOption.prefix)
        }
      ])
    }
    const enSlug = slug ? `${SITE_URL}/${slug}` : SITE_URL
    head.push(['link', { rel: 'alternate', hreflang: 'x-default', href: enSlug }])
  }

  if (pageData.title) {
    const ogTitle = `${pageData.title} — Pairdraw`
    head.push(['meta', { property: 'og:title', content: ogTitle }])
    head.push(['meta', { name: 'twitter:title', content: ogTitle }])
  }

  if (pageData.description) {
    head.push(['meta', { property: 'og:description', content: pageData.description }])
    head.push(['meta', { name: 'twitter:description', content: pageData.description }])
    head.push(['meta', { name: 'description', content: pageData.description }])
  }
}
