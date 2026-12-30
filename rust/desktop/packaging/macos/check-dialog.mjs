// Checks on a Mac that the app of a built package lives through a dialog of the system while an agent is at work:
//
//   node check-dialog.mjs <the package's app program> <document to open>
//
// An agent draws a frame, and one second later, while its label still pulses, File > Open is chosen. AppKit runs a loop
// of its own for the dialog, in which the app's timers and drawing go on. The dialog stays open for longer than those
// wait, Escape closes it, and the app must answer the agent as before. Then the app is ended as by a crash several
// times: macOS may not ask whether to open the windows again, which keeps the app from answering.
// It presses the menu with System Events, which the machine must allow (Privacy & Security > Accessibility). "Reduce
// motion" must be off (Accessibility > Display; GitHub's machines have it on): the label stands still with it, so does the
// app during the dialog, and an app that ends there would pass.
import { execFile, execFileSync } from 'node:child_process'
import { copyFileSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { promisify } from 'node:util'

import {
  cleanUp,
  connect,
  documents,
  home,
  programForClients,
  session,
  start,
  stop,
  textOf,
  until
} from '../running-app.mjs'

const STAYS_OPEN_MS = 8_000
const CRASHES = 3

const [app, original] = process.argv.slice(2).map((path) => resolve(path))
if (!app || !original) throw new Error('usage: node check-dialog.mjs <app program> <document>')

const stillness =
  'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion'
const still = execFileSync('osascript', ['-l', 'JavaScript', '-e', stillness], { encoding: 'utf8' })
if (still.trim() !== 'false') throw new Error('"Reduce motion" is on, so nothing would move')

// The app saves what the agent draws.
const document = join(home, basename(original))
copyFileSync(original, document)

/** What System Events answers about the app `child`. */
async function events(child, command) {
  const script = `tell application "System Events" to tell (first process whose unix id is ${child.pid})
${command}
end tell`
  const { stdout } = await promisify(execFile)('osascript', ['-e', script], { timeout: 30_000 })
  return stdout.trim()
}

const windows = async (child) => Number(await events(child, 'count windows'))

function alive(child, when) {
  if (child.exitCode === null && child.signalCode === null) return
  throw new Error(`the app ended ${when}: ${child.signalCode ?? child.exitCode}`)
}

/** Waits until the app at work lists the open document. */
async function answers(program, when) {
  await until(`answer of the app ${when}`, async () => {
    const [, open] = await session(program, [documents])
    return !open.isError && textOf(open).includes(basename(document, '.fig'))
  })
}

let running = start(app, document)
let client
let failed = true
try {
  const program = await programForClients()
  await answers(program, 'after its start')
  client = await connect(program)
  await until('window', () => windows(running))
  const before = await windows(running)
  for (const turn of [1, 2]) {
    const jsx = `<Frame name="Turn ${turn}" w={200} h={100} bg="#1F3D2E" />`
    const drawn = await client.ask('tools/call', { name: 'render', arguments: { jsx } })
    if (drawn.isError) throw new Error(`render: ${textOf(drawn)}`)
    await sleep(1000)
    await events(running, 'set frontmost to true')
    // The answer may only come once the dialog is closed.
    const pressed = events(
      running,
      'click menu item "Open…" of menu 1 of menu bar item "File" of menu bar 1'
    ).catch((error) => error)
    await until('dialog', async () => {
      alive(running, 'when the dialog opened')
      return (await windows(running)) > before
    })
    const end = Date.now() + STAYS_OPEN_MS
    while (Date.now() < end) {
      alive(running, 'while the dialog was open')
      await sleep(200)
    }
    if ((await windows(running)) <= before) throw new Error('the dialog closed by itself')
    await events(running, 'key code 53')
    await until('closed dialog', async () => {
      alive(running, 'when the dialog closed')
      return (await windows(running)) === before
    })
    await pressed
    const open = await client.ask(...documents)
    if (open.isError) throw new Error(`after the dialog: ${textOf(open)}`)
    console.log(`Dialog ${turn} stayed open for ${STAYS_OPEN_MS / 1000} s, and the app answers`)
  }

  const read = (...args) => execFileSync('defaults', ['read', ...args], { encoding: 'utf8' }).trim()
  const identifier = read(join(dirname(dirname(app)), 'Info'), 'CFBundleIdentifier')
  if (read(identifier, 'ApplePersistenceIgnoreState') !== '1') {
    throw new Error(`${identifier} leaves its windows to macOS`)
  }
  for (let crash = 1; crash <= CRASHES; crash++) {
    stop(running, 'SIGABRT')
    await until('end of the app', () => running.signalCode ?? running.exitCode)
    running = start(app, document)
    await answers(program, `after crash ${crash}`)
  }
  console.log(`The app answers after ${CRASHES} crashes`)
  failed = false
} finally {
  client?.close()
  stop(running)
  cleanUp(failed)
}
process.exit(failed ? 1 : 0)
