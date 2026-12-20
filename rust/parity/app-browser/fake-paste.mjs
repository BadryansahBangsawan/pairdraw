// The `@/app/editor/clipboard/paste/web` fake: the web paste seam `importBrowserCapture` calls.
export function pasteWebClipboardHTML(editor, html) {
  const handler = globalThis.__pairdrawFakePaste
  if (typeof handler !== 'function') {
    return Promise.resolve(false)
  }
  return handler(editor, html)
}
