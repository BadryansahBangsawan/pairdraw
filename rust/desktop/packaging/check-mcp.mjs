// Checks the MCP program of a built package as a client meets it:
//
//   node check-mcp.mjs <the package's app program> <document to open>
//
// Opens the app in a home folder of its own, waits for the copy of the MCP program it keeps for
// clients, and asks that copy, over stdio, for `initialize`, `tools/list` and the open documents.
// Then it closes the app and asks again: the answer must say that the app is not running.
// On Linux, run it where a window can open (xvfb-run, dbus-run-session).
import { existsSync } from 'node:fs'
import { basename, resolve } from 'node:path'

import {
  cleanUp,
  documents,
  programForClients,
  session,
  start,
  stop,
  textOf
} from './running-app.mjs'

const [app, document] = process.argv.slice(2).map((path) => resolve(path))
if (!app || !document) throw new Error('usage: node check-mcp.mjs <app program> <document>')

const running = start(app, document)
let failed = true
try {
  const copy = await programForClients()
  if (!existsSync(copy)) throw new Error(`no program at ${copy}`)

  const [hello, listed, open] = await session(copy, [['tools/list', {}], documents])
  if (!hello.serverInfo?.name) throw new Error('initialize names no server')
  if (!listed.tools?.some((tool) => tool.name === 'list_documents')) {
    throw new Error('tools/list lists no list_documents')
  }
  const said = textOf(open)
  if (open.isError || !said.includes(basename(document, '.fig'))) {
    throw new Error(`list_documents does not name the open document: ${said}`)
  }
  console.log(`${copy}: ${listed.tools.length} tools, and the running app answered`)

  stop(running)
  const [, closed] = await session(copy, [documents])
  const answer = textOf(closed)
  if (!closed.isError || !answer.includes('not running')) {
    throw new Error(`with the app closed the answer was: ${answer}`)
  }
  console.log('With the app closed, the program says that the app is not running')
  failed = false
} finally {
  stop(running)
  cleanUp(failed)
}
process.exit(failed ? 1 : 0)
