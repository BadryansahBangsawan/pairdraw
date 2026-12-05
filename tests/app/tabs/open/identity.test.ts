import { afterAll, describe, expect, test } from 'bun:test'
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { stat } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import type { DocumentSourceIdentity } from '@/app/document/io/types'
import { findTabByFileIdentity } from '@/app/tabs/open/identity'

const root = mkdtempSync(join(tmpdir(), 'pairdraw-identity-'))
afterAll(() => rmSync(root, { recursive: true, force: true }))

function tabShowing(path: string) {
  const identity: DocumentSourceIdentity = { handle: null, path }
  return { id: 'tab-1', store: { getSourceIdentity: () => identity } }
}

describe('finding the tab that already shows a file', () => {
  test('a file opened through a symlinked folder is the tab that shows it', async () => {
    // As ~/Dropbox links to ~/Library/CloudStorage/Dropbox: one file, two spellings.
    const real = join(root, 'CloudStorage', 'Dropbox')
    mkdirSync(real, { recursive: true })
    writeFileSync(join(real, 'design.fig'), 'fig')
    const link = join(root, 'Dropbox')
    symlinkSync(real, link)

    const tab = tabShowing(join(link, 'design.fig'))
    const found = await findTabByFileIdentity([tab], {
      handle: null,
      path: join(real, 'design.fig')
    })

    expect(found).toBe(tab)
  })
})

describe('finding the tab that already shows a desktop file', () => {
  /** Two spellings of one file, as ~/Dropbox links to ~/Library/CloudStorage/Dropbox. */
  function linkedFolders(name: string) {
    const real = join(root, name, 'CloudStorage', 'Dropbox')
    mkdirSync(real, { recursive: true })
    writeFileSync(join(real, 'design.fig'), 'fig')
    writeFileSync(join(real, 'other.fig'), 'fig')
    const link = join(root, name, 'Dropbox')
    symlinkSync(real, link)
    return { real, link }
  }

  test('a file opened through a symlinked folder is the tab that shows it', async () => {
    const { real, link } = linkedFolders('desktop-same')
    const tab = tabShowing(join(link, 'design.fig'))

    const found = await findTabByFileIdentity(
      [tab],
      { handle: null, path: join(real, 'design.fig') },
      { stat }
    )

    expect(found).toBe(tab)
  })

  test('another file in the linked folder is not that tab', async () => {
    const { real, link } = linkedFolders('desktop-other')
    const tab = tabShowing(join(link, 'design.fig'))

    const found = await findTabByFileIdentity(
      [tab],
      { handle: null, path: join(real, 'other.fig') },
      { stat }
    )

    expect(found).toBeNull()
  })

  test('a file that no longer exists matches only its own spelling', async () => {
    const { real, link } = linkedFolders('desktop-gone')
    const tab = tabShowing(join(link, 'gone.fig'))

    const found = await findTabByFileIdentity(
      [tab],
      { handle: null, path: join(real, 'gone.fig') },
      { stat }
    )

    expect(found).toBeNull()
  })
})
