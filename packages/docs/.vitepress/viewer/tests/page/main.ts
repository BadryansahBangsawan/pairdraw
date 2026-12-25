import './site.css'

/** Stands in for the site's drop place: the same dynamic import and call as `files/open.ts`. */
const left = new AbortController()
const pick = document.querySelector<HTMLInputElement>('#pick')
async function open(): Promise<void> {
  const file = pick?.files?.[0]
  if (!file) return
  const { showDesignFile } = await import('#docs/viewer/show')
  const { opened } = await showDesignFile(file, {
    language: new URLSearchParams(location.search).get('lang') ?? 'en',
    appURL: '/download',
    left: left.signal,
    bar: document.querySelector('.site-chrome.bar'),
    onTone: (tone) => (document.body.dataset.tone = tone ?? '')
  }).catch(() => ({ opened: 'lost' }))
  document.body.dataset.opened = String(opened)
}

pick?.addEventListener('change', () => void open())
document.addEventListener('visitor-left', () => left.abort())
