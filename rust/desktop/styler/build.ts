import { resolve } from 'node:path'

const outFile = process.argv[2]
if (!outFile) {
  console.error('usage: bun run styler/build.ts <out-file>')
  process.exit(1)
}

const entry = resolve(import.meta.dirname, 'entry.ts')

const stubNodeModules = {
  name: 'stub-node-fs-for-browser',
  setup(build: Bun.PluginBuilder) {
    build.onResolve({ filter: /^node:fs(\/promises)?$/ }, (args) => ({
      path: args.path,
      namespace: 'empty-node-stub'
    }))
    build.onLoad({ filter: /.*/, namespace: 'empty-node-stub' }, () => ({
      contents:
        'export function readFile() { throw new Error("node:fs/promises is unavailable in the webview styler"); }',
      loader: 'js'
    }))
  }
}

const result = await Bun.build({
  entrypoints: [entry],
  target: 'browser',
  format: 'iife',
  minify: true,
  sourcemap: 'none',
  define: {
    'import.meta.resolve': '(() => { throw new Error("import.meta.resolve is unavailable in the webview styler") })'
  },
  plugins: [stubNodeModules]
})

if (!result.success) {
  for (const log of result.logs) console.error(log)
  process.exit(1)
}

const output = result.outputs[0]
if (!output) {
  console.error('styler build produced no output')
  process.exit(1)
}

await Bun.write(outFile, await output.text())
