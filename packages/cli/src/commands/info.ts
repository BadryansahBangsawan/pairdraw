import { defineCommand } from 'citty'

import type { InfoResult } from '@pairdraw/core/rpc'

import { appTargetOptions } from '#cli/app/target'
import { bold, fmtHistogram, fmtSummary, kv, printJSON } from '#cli/format'
import { loadRPCData } from '#cli/rpc-data'

export default defineCommand({
  meta: {
    name: 'info',
    description: 'Show document info (pages, node counts, fonts, reader diagnostics)'
  },
  args: {
    file: {
      type: 'positional',
      description: 'Document file path (omit to connect to running app)',
      required: false
    },
    ...appTargetOptions,
    json: { type: 'boolean', description: 'Output as JSON' }
  },
  async run({ args }) {
    const data = await loadRPCData<InfoResult>(args.file, 'info', undefined, args)

    if (args.json) {
      await printJSON(data)
      return
    }

    console.log('')
    console.log(bold(`  ${data.pages} pages, ${data.totalNodes} nodes`))
    console.log('')

    const pageItems = Object.entries(data.pageCounts).map(([label, value]) => ({ label, value }))
    console.log(fmtHistogram(pageItems, { unit: 'nodes' }))

    console.log('')
    console.log(fmtSummary(data.types))

    if (data.fonts.length > 0) {
      console.log('')
      console.log(kv('Fonts', data.fonts.join(', ')))
    }

    // What the reader could not use, named by the components a person would look at.
    if (data.diagnostics.length > 0) {
      console.log('')
      const components = data.diagnosticComponents ?? []
      const top = components.slice(0, 3).map((entry) => entry.name)
      const more = components.length - top.length
      const names = top.length > 0 ? `; ${top.join(', ')}${more > 0 ? ` (+${more} more)` : ''}` : ''
      console.log(
        kv(
          'Reader notes',
          `${data.diagnostics.map((entry) => `${entry.kind} ×${entry.count}`).join(', ')}${names}`
        )
      )
    }
    console.log('')
  }
})
