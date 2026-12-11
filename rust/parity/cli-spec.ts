// Dumps the TS CLI's command tree (meta, args in declaration order, subcommand order, whether a
// command runs), the IO format table `formats` prints and the tools `tool list` and `tool describe`
// print (name, effect, description, argument JSON Schema), as JSON, so the Rust CLI renders the
// same help, parses the same flags and lists the same formats and tools.
// Use (from packages/cli, which resolves @valibot/to-json-schema):
//   cd packages/cli && bun ../../rust/parity/cli-spec.ts > ../../rust/app/src/spec.json
import { toJsonSchema } from '@valibot/to-json-schema'

import { IORegistry } from '../../packages/core/src/io'
import { toolChangesDocument } from '../../packages/core/src/tools'
import { COMMANDS } from '../../packages/cli/src/commands'
import { CLI_IO_FORMATS } from '../../packages/cli/src/headless'
import { CLI_TOOLS } from '../../packages/cli/src/session/tools'

const { version } = await import('../../packages/cli/package.json')

type Def = Record<string, unknown>

async function value<T>(input: T | (() => T | Promise<T>) | Promise<T>): Promise<T> {
  return typeof input === 'function' ? await (input as () => T)() : await input
}

async function dump(def: Def): Promise<unknown> {
  const meta = (await value(def.meta as Def | undefined)) ?? {}
  const rawArgs = (await value(def.args as Record<string, Def> | undefined)) ?? {}
  const args = Object.entries(rawArgs).map(([name, arg]) => ({ name, ...arg }))
  const subs = await value(def.subCommands as Record<string, Def> | undefined)
  const subCommands = subs
    ? await Promise.all(
        Object.entries(subs).map(async ([name, sub]) => ({ key: name, ...((await dump(await value(sub))) as object) }))
      )
    : undefined
  return { meta, args, run: typeof def.run === 'function', subCommands }
}

const tree = await dump({
  meta: {
    name: 'pairdraw',
    description:
      'Pairdraw CLI — inspect, export, and lint design documents, and drive the running app',
    version
  },
  subCommands: COMMANDS
})
const io = new IORegistry(CLI_IO_FORMATS)
const formats = io.listFormats().map((format) => ({
  id: format.id,
  label: format.label,
  role: format.role,
  category: format.category,
  extensions: format.extensions,
  mimeTypes: format.mimeTypes,
  support: format.support
}))
const readable = io.listReadableFormats().map((format) => format.id)
const writable = io.listWritableFormats().map((format) => format.id)
const tools = CLI_TOOLS.map((def) => ({
  name: def.name,
  effect: toolChangesDocument(def) ? 'write' : 'read',
  description: def.description,
  schema: toJsonSchema(def.input, { errorMode: 'ignore', typeMode: 'input' })
}))
process.stdout.write(
  `${JSON.stringify({ commands: tree, formats, readable, writable, tools }, null, 2)}\n`
)
