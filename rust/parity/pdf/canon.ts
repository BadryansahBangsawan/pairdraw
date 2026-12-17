/**
 * Canonicalises the volatile bytes of a PDF written by the CLI recording: jsPDF's document ID
 * (`/ID`) and its creation/modification dates. The replacement keeps every byte length, so the
 * xref table stays valid, and leaves the rest of the document — content streams, embedded fonts,
 * text, images — byte for byte as the CLI wrote it, without turning the whole file into a wildcard.
 */
import { readFileSync, writeFileSync } from 'node:fs'

const path = process.argv[2]
if (!path) {
  console.error('usage: canon.ts <file.pdf>')
  process.exit(2)
}
const bytes = readFileSync(path)
const text = bytes.toString('latin1')
const id = '/ID [ <00000000000000000000000000000000> <00000000000000000000000000000000> ]'
const date = "D:20260102030405+00'00'"
const canonical = text
  .replace(/\/ID \[ <[0-9A-Fa-f]{32}> <[0-9A-Fa-f]{32}> \]/g, id)
  .replace(/D:\d{14}[+-]\d{2}'\d{2}'/g, date)
if (canonical.length !== text.length) {
  console.error('canon.ts: canonical form changed the PDF length')
  process.exit(1)
}
const output = Buffer.from(canonical, 'latin1')
writeFileSync(path, output)
