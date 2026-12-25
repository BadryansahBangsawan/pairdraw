import { createApp } from 'vue'

import DesignViewer from './DesignViewer.ce.vue'
import DetailsPanel from './DetailsPanel.ce.vue'
import LayerList from './LayerList.ce.vue'
import PageCanvas from './PageCanvas.ce.vue'
import RefusalStage from './RefusalStage.ce.vue'

export interface ShowOptions {
  /** The page's language, as `<html lang>` gives it. */
  language: string
  /** Where the visitor gets the app. */
  appURL: string
  /** The page's own bar, which stays in use over the opened file. */
  bar?: Element | null
  /** Aborted when the visitor goes to another page. */
  left?: AbortSignal
  /** Called with the colour under the bar, and with null when the page is back. */
  onTone?: (tone: 'light' | 'dark' | null) => void
}

/**
 * The viewer's styles. The site puts the styles of every component in the one sheet each page
 * loads; those of a `.ce.vue` file stay in its script, so they come with the viewer.
 */
function styles(): HTMLStyleElement {
  const sheet = document.createElement('style')
  sheet.textContent = [DesignViewer, DetailsPanel, LayerList, PageCanvas, RefusalStage]
    .flatMap((part: object) => ('styles' in part ? part.styles : []))
    .join('\n')
  return sheet
}

/** Puts everything beside `bar` out of reach, and gives back the way to undo it. */
function setAside(bar: Element | null | undefined, viewer: Element): () => void {
  const aside: HTMLElement[] = []
  const rest = (parent: Element, keep: Element): void => {
    for (const child of parent.children) {
      if (child === keep || child === viewer || !(child instanceof HTMLElement) || child.inert)
        continue
      child.inert = true
      aside.push(child)
    }
  }
  let keep = bar ?? viewer
  while (keep !== document.body && keep.parentElement) {
    rest(keep.parentElement, keep)
    keep = keep.parentElement
  }
  return () => {
    for (const element of aside) element.inert = false
  }
}

/**
 * Opens a file over the page. Resolves once it is drawn or refused; the viewer stays open. Rejects,
 * with the page back as it was, when the viewer's own code cannot be fetched.
 */
export function showDesignFile(file: File, options: ShowOptions): Promise<{ opened: boolean }> {
  const { language, appURL, bar, left, onTone } = options
  if (left?.aborted) return Promise.resolve({ opened: true })
  const from = document.activeElement
  const host = document.createElement('div')
  const sheet = styles()
  document.head.append(sheet)
  document.body.append(host)
  const bringBack = setAside(bar, host)
  const scroll = document.documentElement.style.overflow
  document.documentElement.style.overflow = 'hidden'
  return new Promise((resolve, reject) => {
    const close = (): void => {
      left?.removeEventListener('abort', leave)
      bar?.removeEventListener('click', home)
      app.unmount()
      host.remove()
      sheet.remove()
      bringBack()
      document.documentElement.style.overflow = scroll
      onTone?.(null)
      if (from instanceof HTMLElement) from.focus()
    }
    const leave = (): void => {
      close()
      resolve({ opened: true })
    }
    /** A link of the bar to this very page changes no page, so it closes the file itself. */
    const home = (event: Event): void => {
      const link = event.target instanceof Element ? event.target.closest('a') : null
      if (link?.origin === location.origin && link.pathname === location.pathname) leave()
    }
    const app = createApp(DesignViewer, {
      file,
      language,
      appURL,
      onTone: (tone: 'light' | 'dark') => onTone?.(tone),
      onSettled: (opened: boolean) => resolve({ opened }),
      onLost: () => {
        close()
        reject(new Error('The viewer could not be fetched'))
      },
      onClose: leave
    })
    left?.addEventListener('abort', leave)
    bar?.addEventListener('click', home)
    app.mount(host)
  })
}
