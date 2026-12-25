/** What became of a file a visitor dropped. */
export type OpenedFile = { opened: true } | { opened: false; reason: 'not-yet' }

/**
 * Opens a design file in the page, without sending it anywhere. The viewer is not part of the
 * site yet; when it is, this function hands it the file, and nothing else on the page changes.
 */
export function openDesignFile(_file: File): Promise<OpenedFile> {
  return Promise.resolve({ opened: false, reason: 'not-yet' })
}
