import { liveTone } from '../site/useSite'

/**
 * Opens a design file over the page, without sending it anywhere, until `left` is aborted. The
 * viewer is fetched now, not with the page; false when it cannot be. A file the viewer refuses was
 * opened too: it says why.
 */
export async function openDesignFile(
  file: File,
  appURL: string,
  left: AbortSignal
): Promise<boolean> {
  try {
    const { showDesignFile } = await import('#docs/viewer/show')
    const toneBefore = liveTone.value
    await showDesignFile(file, {
      language: document.documentElement.lang,
      appURL,
      left,
      bar: document.querySelector('.site-chrome.bar'),
      onTone: (tone) => {
        liveTone.value = tone ? (tone === 'light' ? 'paper' : 'night') : toneBefore
      }
    })
    return true
  } catch {
    return false
  }
}
