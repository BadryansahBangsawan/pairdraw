import type { DefaultTheme } from 'vitepress'

import { EN, EN_PROG, SITE_GROUPS } from './labels.ts'
import { sdkSidebar } from './sdk-sidebar.ts'
import { siteSidebar } from './sidebars.ts'
import { siteMessages } from './theme/landing/site/messages.ts'

/** The search button's word in each language. */
const searchLocales = () =>
  Object.fromEntries(
    Object.entries(siteMessages).map(([lang, { search }]) => [
      lang === 'en' ? 'root' : lang,
      { translations: { button: { buttonText: search, buttonAriaLabel: search } } }
    ])
  )

export const rootThemeConfig = (): DefaultTheme.Config => ({
  search: { provider: 'local', options: { locales: searchLocales() } },

  sidebar: siteSidebar('', EN, EN_PROG, SITE_GROUPS.en, sdkSidebar('')),

  socialLinks: [{ icon: 'github', link: 'https://github.com/BadryansahBangsawan/pairdraw' }],

  editLink: {
    pattern: 'https://github.com/BadryansahBangsawan/pairdraw/edit/main/packages/docs/:path'
  }
})
