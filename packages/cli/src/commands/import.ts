import { mkdir, readFile } from 'node:fs/promises'
import { basename, dirname, extname, resolve } from 'node:path'

import { defineCommand } from 'citty'

import { readCodeDocument } from '@pairdraw/core/io/formats/code'
import { readHTMLDocument, type ReadHTMLResult } from '@pairdraw/core/io/formats/html/import'
import { writeFileAtomic } from '@pairdraw/core/node/fs'
import type { SceneGraph } from '@pairdraw/scene-graph'

import { requireFile } from '#cli/app/client'
import { fmtList, ok, printError, printJSON } from '#cli/format'
import { writeDocumentFile } from '#cli/headless'

const OUTPUT_FORMATS = new Set(['fig', 'json'])

interface ImportArgs {
  file?: string
  output?: string
  format: string
  css?: string
  cssText?: string
  tailwind?: string
  tailwindFile?: string
  pageName: string
  json?: boolean
}

function defaultOutput(input: string, format: string): string {
  const base = basename(input, extname(input))
  return resolve(`${base}.${format}`)
}

async function readTextFile(path: string): Promise<string> {
  return readFile(requireFile(path), 'utf8')
}

async function cssTextForArgs(args: ImportArgs): Promise<string | undefined> {
  const cssParts = []
  if (args.css) cssParts.push(await readTextFile(args.css))
  if (args.cssText) cssParts.push(args.cssText)
  return cssParts.length > 0 ? cssParts.join('\n') : undefined
}

async function tailwindCandidatesForArgs(args: ImportArgs): Promise<string[] | undefined> {
  const parts = []
  if (args.tailwind) parts.push(args.tailwind)
  if (args.tailwindFile) parts.push(await readTextFile(args.tailwindFile))
  const classes = parts
    .flatMap((part) => part.split(/\s+/))
    .filter((className) => className.length > 0)
  return classes.length > 0 ? classes : undefined
}

/** Code sources are read by the code reader; markup by the HTML reader. */
const CODE_EXTENSIONS = new Set(['.jsx', '.tsx'])

function isCodeFile(path: string): boolean {
  return CODE_EXTENSIONS.has(extname(path).toLowerCase())
}

interface Imported {
  graph: SceneGraph
  styled?: ReadHTMLResult['styled']
  /** What a code paste could not keep, when the input was code. */
  report?: Awaited<ReturnType<typeof readCodeDocument>>['report']
}

async function importInput(args: ImportArgs): Promise<Imported> {
  const path = requireFile(args.file)
  const text = await readTextFile(path)
  if (!isCodeFile(path)) {
    const styled: ReadHTMLResult = await readHTMLDocument(text, {
      cssText: await cssTextForArgs(args),
      tailwind: await tailwindCandidatesForArgs(args),
      pageName: args.pageName
    })
    return { graph: styled.graph, styled: styled.styled }
  }
  const read = await readCodeDocument(text, {
    css: await cssTextForArgs(args),
    pageName: args.pageName
  })
  return { graph: read.graph, report: read.report }
}

async function writeOutput(args: ImportArgs, imported: Imported) {
  const format = args.format.toLowerCase()
  const output = args.output ? resolve(args.output) : defaultOutput(requireFile(args.file), format)

  await mkdir(dirname(output), { recursive: true })

  if (format === 'json') {
    const payload = imported.styled ?? imported.report
    await writeFileAtomic(output, `${JSON.stringify(payload, null, 2)}\n`, { symlink: 'follow' })
    return output
  }

  await writeDocumentFile(imported.graph, output)
  return output
}

export default defineCommand({
  meta: { name: 'import', description: 'Import HTML/CSS/Tailwind into a Pairdraw document' },
  args: {
    file: {
      type: 'positional',
      description: 'Input file path: HTML, or JSX/TSX code',
      required: true
    },
    output: {
      type: 'string',
      alias: 'o',
      description: 'Output file path (default: <name>.<format>)',
      required: false
    },
    format: {
      type: 'string',
      alias: 'f',
      description: 'Output format: fig or json (default: fig)',
      default: 'fig'
    },
    css: {
      type: 'string',
      description: 'CSS file to apply before conversion',
      required: false
    },
    cssText: {
      type: 'string',
      description: 'Inline CSS text to apply before conversion',
      required: false
    },
    tailwind: {
      type: 'string',
      description: 'Tailwind utility candidates to compile and apply',
      required: false
    },
    tailwindFile: {
      type: 'string',
      description: 'File containing Tailwind utility candidates',
      required: false
    },
    pageName: {
      type: 'string',
      description: 'Scene graph page name (default: DOM/CSS)',
      default: 'DOM/CSS'
    },
    json: {
      type: 'boolean',
      description: 'Print a machine-readable summary to stdout'
    }
  },
  async run({ args }) {
    const format = args.format.toLowerCase()
    if (!OUTPUT_FORMATS.has(format)) {
      printError(`Invalid format "${args.format}". Use fig or json.`)
      process.exit(1)
    }

    const imported = await importInput(args)
    const output = await writeOutput(args, imported)
    const pages = imported.graph.getPages()
    const summary = {
      input: requireFile(args.file),
      output,
      format,
      pages: pages.length,
      rootElements:
        imported.styled?.children.length ?? pages.flatMap((page) => page.childIds).length,
      ...(imported.report ? { report: imported.report } : {})
    }

    if (args.json) {
      await printJSON(summary)
      return
    }

    console.log(ok(`Converted ${summary.input} → ${summary.output}`))
    console.log(
      fmtList([
        {
          header: 'HTML/CSS import',
          details: summary
        }
      ])
    )
  }
})
