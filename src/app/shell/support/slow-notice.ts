import type { LoadFailureText } from './load-failure'

const SLOW_NOTICE_ID = 'boot-slow-notice'

/**
 * A sibling notice over the still-booting page: it never replaces `#app` or the splash, so a load
 * that finishes after the deadline simply removes it and the app stays mounted.
 */
export function showSlowLoadNotice(text: LoadFailureText, doc: Document = document): void {
  hideSlowLoadNotice(doc)
  const notice = doc.createElement('aside')
  notice.id = SLOW_NOTICE_ID
  notice.setAttribute('role', 'status')

  const heading = doc.createElement('h2')
  heading.textContent = text.heading
  notice.append(heading)

  const body = doc.createElement('p')
  body.textContent = text.body
  notice.append(body)

  const reload = doc.createElement('button')
  reload.type = 'button'
  reload.className = 'boot-notice-reload'
  reload.textContent = text.reload
  reload.addEventListener('click', () => doc.defaultView?.location.reload())
  notice.append(reload)

  doc.body.append(notice)
}

export function hideSlowLoadNotice(doc: Document = document): void {
  doc.getElementById(SLOW_NOTICE_ID)?.remove()
}
