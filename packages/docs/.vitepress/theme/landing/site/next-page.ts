import { withBase, type DefaultTheme } from 'vitepress'

const flatten = (items: DefaultTheme.SidebarItem[]): string[] =>
  items.flatMap((item) => [...(item.link ? [item.link] : []), ...flatten(item.items ?? [])])

const address = (relativePath: string): string =>
  `/${relativePath.replace(/(?:(^|\/)index)?\.md$/, '$1')}`

/** The page after this one in the sidebar. */
export function nextPage(groups: DefaultTheme.SidebarItem[], relativePath: string): string | null {
  const links = flatten(groups)
  const at = links.indexOf(address(relativePath))
  const next = at === -1 ? undefined : links.at(at + 1)
  return next ? withBase(next) : null
}
