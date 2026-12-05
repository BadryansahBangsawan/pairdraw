import { afterAll, describe, expect, test } from 'bun:test'

import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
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
