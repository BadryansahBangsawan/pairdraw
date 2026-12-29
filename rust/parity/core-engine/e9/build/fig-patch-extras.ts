/**
 * Hand inputs for `fig-patch-rs` that reach the fresh-write branches of `writeFigFile`:
 * a crafted archive whose image name is not its SHA-1 (so `archiveImagesNamedForFigma` is
 * false), page guides, a behaviour, annotation categories, and a new image on the patched path.
 * Writes `rust/fig-patch-rs/extra-inputs.jsonl` (the crate's own `inputs.jsonl` plus these), which
 * `record` reads with `--inputs`.
 */
import { readFileSync, writeFileSync } from 'node:fs'

import { unzipSync, zipSync } from 'fflate'

const FIXTURES = new URL('../../../fixtures/', import.meta.url)
const OUT = new URL('../../../../fig-patch-rs/extra-inputs.jsonl', import.meta.url)
const BASE = new URL('../../../../fig-patch-rs/inputs.jsonl', import.meta.url)

const b64 = (bytes: Uint8Array) => Buffer.from(bytes).toString('base64')
const line = (script: unknown[]) =>
  JSON.stringify({ fn: 'runFigPatchScript', args: [JSON.stringify(script)] })
const open = (file: string) => ({ op: 'figOpenPatchable', file, name: 'a' })
const edit = (...ops: unknown[]) => ({ op: 'figPatchEdit', name: 'a', ops })
const save = (extra: Record<string, unknown> = {}) => ({
  op: 'figPatchSave',
  name: 'a',
  reopen: true,
  ...extra
})
/** The fixture with one image stored under a name that is not its SHA-1. */
const legacyImageArchive = (name: string) => {
  const parts = unzipSync(new Uint8Array(readFileSync(new URL(`${name}.fig`, FIXTURES))))
  return b64(zipSync({ ...parts, 'images/legacy-name': new Uint8Array([7, 8, 9]) }, { level: 9 }))
}

const circleLegacy = legacyImageArchive('circle-text')
const behaviour = JSON.stringify({ kind: 'switch', booleans: {}, numbers: {}, parts: {} })

const lines = [
  // Fresh write: guides, behaviour, categories and the archive's images all leave through
  // `writeFigFile` (`prepareFigExport`, `applyImportedCanvasFields`, `getPageColor`).
  line([
    { op: 'figFile', name: 'f', data: circleLegacy },
    open('f'),
    edit(
      { op: 'deleteNode', id: '0:7' },
      { op: 'updateNode', id: '0:1', changes: { guides: [{ id: 'g1', axis: 'x', position: 40 }] } },
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:1',
        overrides: {
          name: 'Ctl',
          pluginData: [{ pluginId: 'pairdraw', key: 'behaviour', value: behaviour }]
        }
      },
      { op: 'setAnnotationCategories', categories: [{ id: '12:5', label: 'Mine', isPreset: false, color: 'blue' }] }
    ),
    save({ documentName: 'Features' })
  ]),
  // Patched write with images the archive does not hold (`nameImagesForFigma`, `figImageEntries`).
  line([
    { op: 'figFile', name: 'f', data: b64(new Uint8Array(readFileSync(new URL('circle-text.fig', FIXTURES)))) },
    open('f'),
    edit(
      { op: 'ioSetImage', hash: 'aabbccdd', bytes: [1, 2, 3] },
      {
        op: 'createNode',
        type: 'RECTANGLE',
        parent: '0:3',
        overrides: {
          name: 'Img',
          width: 10,
          height: 10,
          fills: [
            {
              type: 'IMAGE',
              imageHash: 'aabbccdd',
              color: { r: 1, g: 1, b: 1, a: 1 },
              opacity: 1,
              visible: true
            }
          ]
        }
      }
    ),
    save()
  ])
]

const base = readFileSync(BASE, 'utf8').trim().split('\n')
writeFileSync(OUT, `${[...base, ...lines].join('\n')}\n`)
console.log(`Wrote ${base.length + lines.length} inputs to ${OUT.pathname}`)
