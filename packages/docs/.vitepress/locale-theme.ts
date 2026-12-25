import type { DefaultTheme } from 'vitepress'

import type { ProgrammableLabels, SidebarLabels, SiteGroups } from './labels.ts'
import { sdkSidebar } from './sdk-sidebar.ts'
import { siteSidebar } from './sidebars.ts'

export const localeThemeConfig = (
  prefix: string,
  sidebar: SidebarLabels,
  prog: ProgrammableLabels,
  groups: SiteGroups
): DefaultTheme.Config => ({
  // Not every canonical page has a maintained translation. Locale switches return
  // to the locale home instead of inventing a corresponding URL that may 404.
  i18nRouting: false,
  sidebar: siteSidebar(prefix, sidebar, prog, groups, sdkSidebar(prefix))
})
