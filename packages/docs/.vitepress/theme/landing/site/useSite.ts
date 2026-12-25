import { useData, withBase } from 'vitepress'
import { computed, shallowRef } from 'vue'

import { STOPS, type StopTone } from '../tour/stops'
import { siteMessagesFor } from './messages'

/**
 * The colour under the header while the camera is over a stop. Only the browser sets it; a page
 * rendered ahead of time takes the `tone` of its frontmatter.
 */
export const liveTone = shallowRef<StopTone | null>(null)

/** The words around every page, and where its links go, in the page's language. */
export function useSite() {
  const { lang, localeIndex, frontmatter, page } = useData()
  const messages = computed(() => siteMessagesFor(lang.value))
  const prefix = computed(() => (localeIndex.value === 'root' ? '' : `/${localeIndex.value}`))
  const home = computed(() => withBase(`${prefix.value}/`))
  const drawn = computed(
    () => typeof frontmatter.value.tone === 'string' || page.value.isNotFound === true
  )
  const tone = computed<StopTone>(() => {
    if (!drawn.value) return 'white'
    if (liveTone.value) return liveTone.value
    return STOPS.find((stop) => stop.tone === frontmatter.value.tone)?.tone ?? 'paper'
  })
  return {
    messages,
    home,
    tone,
    /** Whether this page is a drawing of its own, not a page of the docs. */
    drawn,
    link: (path: string): string => withBase(`${prefix.value}${path}`)
  }
}
