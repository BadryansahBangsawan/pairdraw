import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
// Makes the Chromium profiles the tests read, with the storage code WebView2 has too. Beside each
// profile lies what the page itself read back (`expected.txt`), which is what the reader must give.
//
//   node make-profiles.mjs <folder> [<name> ...]     without names all that are in the repository
//
// In LevelDB, which Chromium uses unless an experiment says otherwise:
// `closed`         written in three runs, each closed as usual, and often enough to be compacted
// `killed`         the browser was killed (SIGKILL), so the newest data is in the log only
// `undone`         killed inside a transaction that had already written to the disk
// In the SQLite databases of the experiment:
// `sqlite-killed`  as `undone`: committed data in the log only, and a transaction that never ended
// `sqlite-moved`   written in LevelDB, and moved by Chromium itself
// `both`           other data in each of the two, and what Chromium reads with the experiment over
// Too large for the repository, with blobs of several megabytes and thousands of records:
// `large`, `sqlite-large`, `sqlite-closed`
//
// Needs `playwright` with its Chromium.
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const { chromium } = createRequire(import.meta.url)('playwright')

const ORIGIN = 'http://tauri.localhost'
const [target, ...names] = process.argv.slice(2)
if (!target) throw new Error('usage: make-profiles.mjs <folder> [<name> ...]')
const out = resolve(target)
/** Mostly empty pages. */
const PACKED = ['sqlite-killed', 'sqlite-moved', 'both']

const LEVELDB = ''
const SQLITE = 'IdbSqliteBackingStore,DomStorageSqlite'
/** Moves IndexedDB when it is no longer used, and localStorage after a time without changes. */
const MOVE =
  'IdbSqliteOnDiskRollout:stage/MigrateDataToSqliteGentle,' +
  'DomStorageSqliteMigration:DomStorageSqliteMigrationInactivityTimeoutParam/2s'

async function open(profile, features) {
  const context = await chromium.launchPersistentContext(profile, {
    headless: true,
    args: features ? [`--enable-features=${features}`] : [],
    // Playwright switches features of its own off with the same flag; the last one wins.
    ignoreDefaultArgs: ['--password-store=basic']
  })
  await context.route('**/*', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>storage</title>' })
  )
  const page = context.pages()[0] ?? (await context.newPage())
  await page.goto(`${ORIGIN}/`)
  await page.addScriptTag({ content: `(${library})()` })
  return { context, page }
}

/** Runs in the page: what the scenarios write with, and the text `repr.rs` writes too. */
function library() {
  const done = (request) =>
    new Promise((resolve, reject) => {
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
  const finished = (transaction) =>
    new Promise((resolve, reject) => {
      transaction.oncomplete = () => resolve()
      transaction.onabort = () => reject(transaction.error)
    })

  /** Bytes that do not compress, the same in every run. */
  function noise(length, seed = 1) {
    const bytes = new Uint8Array(length)
    let state = seed
    for (let index = 0; index < length; index++) {
      state = (Math.imul(state, 1103515245) + 12345) >>> 0
      bytes[index] = state >>> 16
    }
    return bytes
  }

  function database(name, version, stores) {
    const request = indexedDB.open(name, version)
    request.onupgradeneeded = () => {
      for (const [store, options] of Object.entries(stores)) {
        if (!request.result.objectStoreNames.contains(store))
          request.result.createObjectStore(store, options)
      }
    }
    return done(request)
  }

  async function write(name, version, stores, change) {
    const db = await database(name, version, stores)
    const transaction = db.transaction(Object.keys(stores), 'readwrite')
    change((store) => transaction.objectStore(store))
    await finished(transaction)
    db.close()
  }

  const LOCAL = ['pairdraw-cloud-local', 1, { meta: { keyPath: 'id' }, fig: {}, thumb: {} }]
  const RECOVERY = ['pairdraw-recovery', 2, { meta: { keyPath: 'id' }, fig: {} }]
  const LIBRARIES = ['pairdraw-libraries', 1, { revisions: {}, latest: {} }]
  const SHAPES = ['pairdraw-shapes', 1, { values: {} }]

  function quote(text) {
    if (text.length > 300) {
      let hash = 0x811c9dc5
      for (let index = 0; index < text.length; index++)
        hash = Math.imul(hash ^ text.charCodeAt(index), 0x01000193) >>> 0
      return `text ${text.length} ${hash.toString(16)}`
    }
    let quoted = '"'
    for (let index = 0; index < text.length; index++) {
      const unit = text.charCodeAt(index)
      quoted +=
        unit >= 0x20 && unit < 0x7f && unit !== 0x22 && unit !== 0x5c
          ? text[index]
          : `\\u${unit.toString(16).padStart(4, '0')}`
    }
    return `${quoted}"`
  }
  function bits(number) {
    const view = new DataView(new ArrayBuffer(8))
    view.setFloat64(0, number)
    return view.getBigUint64(0).toString(16).padStart(16, '0')
  }
  function digest(bytes) {
    let hash = 0x811c9dc5
    for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0
    return `bytes ${bytes.length} ${hash.toString(16)}`
  }
  async function repr(value) {
    if (value === undefined) return 'undefined'
    if (value === null || typeof value === 'boolean') return String(value)
    if (typeof value === 'number') return `number ${bits(value)}`
    if (typeof value === 'string') return quote(value)
    if (value instanceof Boolean || value instanceof Number || value instanceof String)
      return repr(value.valueOf())
    if (value instanceof Date) return `date ${bits(value.getTime())}`
    if (value instanceof Blob) return digest(new Uint8Array(await value.arrayBuffer()))
    if (value instanceof ArrayBuffer) return digest(new Uint8Array(value))
    if (ArrayBuffer.isView(value))
      return digest(new Uint8Array(value.buffer, value.byteOffset, value.byteLength))
    if (Array.isArray(value)) {
      const items = []
      for (let index = 0; index < value.length; index++) items.push(await repr(value[index]))
      return `[${items.join(', ')}]`
    }
    if (value instanceof Set) return repr([...value])
    if (value instanceof Map) {
      const entries = []
      for (const [key, member] of value) entries.push(`${await repr(key)} => ${await repr(member)}`)
      return `map{${entries.join(', ')}}`
    }
    const members = []
    for (const [key, member] of Object.entries(value))
      members.push(`${quote(key)}: ${await repr(member)}`)
    return `{${members.join(', ')}}`
  }

  async function dump() {
    const lines = []
    for (let index = 0; index < localStorage.length; index++) {
      const key = localStorage.key(index)
      lines.push(`localStorage ${quote(key)} = ${quote(localStorage.getItem(key))}`)
    }
    for (const { name } of await indexedDB.databases()) {
      const db = await done(indexedDB.open(name))
      for (const store of db.objectStoreNames) {
        lines.push(`store ${quote(name)} ${quote(store)}`)
        const objects = db.transaction(store).objectStore(store)
        const [keys, values] = await Promise.all([
          done(objects.getAllKeys()),
          done(objects.getAll())
        ])
        for (const [index, key] of keys.entries())
          lines.push(
            `record ${quote(name)} ${quote(store)} ${await repr(key)} = ${await repr(values[index])}`
          )
      }
      db.close()
    }
    // By UTF-16 unit, as `Array.sort` does: the lines are ASCII.
    return `${lines.sort().join('\n')}\n`
  }

  Object.assign(window, { done, finished, noise, write, LOCAL, RECOVERY, LIBRARIES, SHAPES, dump })
}

/** The records the app stores, in every shape a version of it stored them. */
async function first(wrapped) {
  const { noise, write, LOCAL, RECOVERY, LIBRARIES, SHAPES } = window
  localStorage.setItem('pairdraw-settings', JSON.stringify({ theme: 'dark', zoom: 1.25 }))
  localStorage.setItem('pairdraw-recent', JSON.stringify(['/home/a.fig', 'C:\\Gambar\\é.fig']))
  localStorage.setItem('pairdraw-nama', 'Désain — 設計 🎨')
  localStorage.setItem('empty', '')
  localStorage.setItem('clef-é', 'latin')
  localStorage.setItem('鍵', '\ud83c\udfa8')
  localStorage.setItem('removed', 'gone')

  await write(...LOCAL, (store) => {
    const meta = (id, more) => ({
      id,
      providerId: 'local',
      name: `Canvas ${id}`,
      updatedAt: '2026-12-01T10:00:00.000Z',
      revision: 1,
      syncStatus: 'pending',
      lastSyncedAt: null,
      lastSyncError: null,
      tombstoned: false,
      hasFig: true,
      hasThumb: false,
      ...more
    })
    store('meta').put(meta('a', { figSize: 3000, lastOpenedAt: undefined }))
    store('meta').put(meta('b', { name: 'Désain', remoteRevision: null }))
    store('meta').put(meta('c', { name: '設計 🎨 العربية', profileId: 'p', containerId: 'q' }))
    store('meta').put(meta('deleted'))
    store('fig').put(new Blob([noise(3000)]), 'a')
    store('fig').put(new Uint8Array(noise(5000).buffer, 1000, 2000), 'b')
    store('fig').put(noise(1234, 7).buffer, 'c')
    store('fig').put(new Blob([noise(99)]), 'deleted')
    store('thumb').put(new Blob([]), 'a')
    store('thumb').put(new Uint8Array(0), 'b')
    // Over 64 KiB in LevelDB, so Chromium keeps the serialized value in a blob of its own.
    store('thumb').put(noise(wrapped, 3), 'c')
  })

  await write(...RECOVERY, (store) => {
    store('meta').put({
      id: 'draft',
      documentName: 'Tanpa judul',
      updatedAt: '2026-12-02T00:00:00.000Z',
      byteLength: 4000,
      formatVersion: 1,
      source: { handleName: null, path: 'C:\\x\\é.fig', file: { size: 1, lastModified: 1.5 } }
    })
    store('fig').put(new Blob([noise(4000, 9)]), 'draft')
  })

  // Layers keep their instances' overrides in Maps, and one paint may appear in many of them.
  await write(...LIBRARIES, (store) => {
    const fill = { type: 'SOLID', color: { r: 1, g: 0.5, b: 0, a: 1 }, opacity: 1 }
    const overrides = new Map([
      [
        '1:2',
        new Map([
          ['fills', [fill]],
          ['name', 'Tombol 設計'],
          ['visible', false]
        ])
      ],
      [
        '1:3',
        new Map([
          ['fills', [fill, fill]],
          ['hash', noise(20)]
        ])
      ],
      ['empty', new Map()]
    ])
    const layers = Array.from({ length: 50 }, (_, index) => ({
      id: `1:${index}`,
      fills: [fill],
      overrides
    }))
    store('revisions').put(
      { layers, images: { thumb: noise(40).subarray(8, 24) }, tags: new Set(['a', 1]) },
      ['kit', 'r1']
    )
    store('latest').put('r1', 'kit')
  })

  const cycleFree = {
    map: new Map([
      [1, 'one'],
      [new Date(7), null],
      [{ a: 1 }, [new Map()]]
    ])
  }
  const shared = new Uint8Array([1, 2, 3, 4])
  const sparse = [1, , 3]
  sparse[40] = 'far'
  await write(...SHAPES, (store) => {
    const values = store('values')
    values.put(undefined, 'undefined')
    values.put(null, 'null')
    values.put([true, false], 'booleans')
    values.put([0, -0, 1, -1, 2 ** 31, -(2 ** 31), 2 ** 53, 0.1, NaN, -Infinity], 'numbers')
    values.put(new Date(Date.UTC(2026, 11, 28)), 'date')
    values.put(['', 'plain', 'é', 'x設', 'ab設計', '🎨'], 'strings')
    values.put({ 1: 'one', z: { y: [{ x: [] }, {}] }, a: 1, 4294967295: 0 }, 'nested')
    values.put([cycleFree, cycleFree, { first: cycleFree.map }], 'maps')
    values.put(
      {
        floats: new Float32Array([1, 2.5]),
        empty: new Uint8Array(0),
        list: [new Uint16Array([1, 2]).subarray(1)]
      },
      'typed'
    )
    values.put([new Boolean(true), new Number(2), new String('設')], 'boxed')
    values.put(sparse, 'sparse')
    // One object in two places, and two views over one buffer.
    values.put(
      { shared, again: shared, view: shared.subarray(1, 3), buffer: shared.buffer },
      'shared'
    )
    values.put(
      {
        blobs: [new Blob([noise(10)]), new Blob([noise(20)])],
        file: new File([noise(30)], 'é.fig')
      },
      'blobs'
    )
    values.put('compressible '.repeat(20_000), 'long')
    values.put(
      { text: 'compressible '.repeat(9000), blob: new Blob([noise(50)]), raw: noise(wrapped, 5) },
      'wrapped'
    )
    values.put(new DataView(new ArrayBuffer(12), 4, 4), 'data view')
    values.put('number', 1.5)
    values.put('date', new Date(5))
    values.put('array', ['a', 2, [new Date(3)]])
    values.put('binary', new Uint8Array([9, 8]))
    values.put('text', 'clé 設計')
  })
  await write('pairdraw-gone', 1, { probe: {} }, (store) =>
    store('probe').put(new Blob([noise(5)]), 'p')
  )
}

/** Rewrites, deletes and clears. */
async function second() {
  const { done, noise, write, LOCAL, RECOVERY, SHAPES } = window
  localStorage.removeItem('removed')
  localStorage.setItem('pairdraw-settings', JSON.stringify({ theme: 'light', zoom: 2 }))
  await done(indexedDB.deleteDatabase('pairdraw-gone'))
  await write(...LOCAL, (store) => {
    for (const name of ['meta', 'fig']) store(name).delete('deleted')
    store('meta').put({ id: 'a', name: 'Rewritten', revision: 2, tombstoned: true, figSize: 10 })
    store('fig').put(new Blob([noise(10, 4)]), 'a')
  })
  await write(...RECOVERY, (store) => {
    store('meta').clear()
    store('fig').clear()
  })
  await write(...RECOVERY, (store) => {
    store('meta').put({
      id: 'new',
      documentName: 'After clear',
      updatedAt: '',
      byteLength: 1,
      formatVersion: 1
    })
    store('fig').put(new Blob([noise(500, 11)]), 'new')
  })
  // Enough for LevelDB to write tables and to merge them.
  for (let round = 0; round < 60; round++) {
    await write(...SHAPES, (store) => {
      for (let index = 0; index < 4; index++)
        store('values').put(
          { round, text: `${round} ${index} `.repeat(8000) },
          `rewritten ${index}`
        )
    })
  }
  await write(...SHAPES, (store) => {
    for (let index = 0; index < 4; index++)
      store('values').put({ round: 'last', index }, `rewritten ${index}`)
  })
  for (let round = 0; round < 40; round++) {
    localStorage.setItem('rewritten', `${round} `.repeat(20_000))
    await new Promise((resolve) => setTimeout(resolve, 1))
  }
  localStorage.setItem('rewritten', 'last')
}

/** Opens and leaves a database, which is when Chromium moves them. */
async function touch() {
  const { done, RECOVERY } = window
  const db = await done(indexedDB.open(RECOVERY[0]))
  db.close()
}

/** Little data that says which of two runs wrote it. */
async function mark(text) {
  const { noise, write, RECOVERY } = window
  localStorage.setItem('written', text)
  localStorage.setItem(text, '')
  await write(...RECOVERY, (store) => {
    store('meta').put({ id: 'draft', documentName: text })
    store('meta').put({ id: text })
    store('fig').put(new Blob([noise(text.length)]), 'draft')
  })
}

async function many() {
  const { noise, write, LOCAL } = window
  for (let index = 0; index < 4; index++)
    await write(...LOCAL, (store) =>
      store('fig').put(new Blob([noise(6_000_000 + index, index + 1)]), `large ${index}`)
    )
  await write(...LOCAL, (store) => store('fig').put(noise(9_000_000, 77), 'large bytes'))
  for (let round = 0; round < 30; round++)
    await write(...LOCAL, (store) => {
      for (let index = 0; index < 500; index++) {
        const id = `many ${(round * 137 + index * 7) % 6000}`
        if ((round + index) % 5 === 0) store('meta').delete(id)
        else
          store('meta').put({
            id,
            round,
            name: `Canvas ${index} 設計`,
            fill: Array.from(noise(60, index)),
            text: String.fromCharCode(...noise(600, index))
          })
      }
    })
  for (let index = 0; index < 300; index++)
    localStorage.setItem(`many ${index}`, `${index} 設`.repeat(500))
}

/** Leaves a transaction open that has written, deleted and cleared. */
async function unfinished() {
  const { done, noise, SHAPES } = window
  const db = await done(indexedDB.open(SHAPES[0]))
  const values = db.transaction('values', 'readwrite').objectStore('values')
  await done(values.put('never', 'text'))
  await done(values.delete('nested'))
  await done(values.put({ a: 'never' }, 'added'))
  await done(values.clear())
  await done(values.put(noise(60_000), 'after'))
  window.open.last = values
  // Requests keep the transaction alive; every read makes it write what it holds.
  const again = () => (values.count().onsuccess = () => setTimeout(() => 0) && again())
  again()
}

const LOCAL_STORAGE_WRITES = 7000
const pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds))

/** The processes whose command line names `profile`: this browser's own, and nobody else's. */
function kill(profile) {
  const list = execFileSync('ps', ['-eo', 'pid=,args='], { encoding: 'utf8', maxBuffer: 1 << 26 })
  for (const line of list.split('\n')) {
    const [, pid, command] = /^\s*(\d+) (.*)$/.exec(line) ?? []
    if (command?.includes(`--user-data-dir=${profile}`) && Number(pid) !== process.pid)
      try {
        process.kill(Number(pid), 'SIGKILL')
      } catch {
        // Its parent took it along.
      }
  }
}

function keep(profile, name) {
  const kept = join(out, name)
  rmSync(kept, { recursive: true, force: true })
  mkdirSync(kept, { recursive: true })
  // `LocalStorage` is the SQLite one.
  const localStorage = ['Local Storage', 'LocalStorage', 'LocalStorage-wal']
  for (const folder of ['IndexedDB', ...localStorage]) {
    const from = join(profile, 'Default', folder)
    if (!existsSync(from)) continue
    // The locks and LevelDB's diary say nothing about the data, and the diary names local paths.
    cpSync(from, join(kept, folder), {
      recursive: true,
      filter: (path) => !/[\\/](LOCK|LOG|LOG\.old)$/.test(path)
    })
  }
}

function finish(name, expected) {
  const kept = join(out, name)
  writeFileSync(join(kept, 'expected.txt'), expected)
  if (!PACKED.includes(name)) return
  execFileSync('tar', ['czf', `${kept}.tar.gz`, '--owner=0', '--group=0', '-C', out, name])
  rmSync(kept, { recursive: true })
}

/** Runs `steps`, each a browser: its features, what the page does, and how long it stays. */
async function scenario(name, steps, killed) {
  const profile = join(tmpdir(), `webview-storage-${process.pid}-${name}`)
  let expected = ''
  try {
    for (const [index, { before, features, run, argument, stay = 500 }] of steps.entries()) {
      if (before) {
        before(profile)
        // The state Chromium finds: it tidies up what it does not use.
        keep(profile, name)
      }
      const { context, page } = await open(profile, features)
      if (run) await page.evaluate(run, argument)
      const last = index === steps.length - 1
      // Only then: what holds a blob keeps Chromium from moving the data.
      if (last) expected = await page.evaluate(() => window.dump())
      await pause(last && killed ? LOCAL_STORAGE_WRITES : stay)
      if (last && killed) {
        if (killed !== true) await page.evaluate(killed)
        await pause(500)
        kill(profile)
        await context.close().catch(() => undefined)
      } else await context.close()
    }
    if (!steps.at(-1).before) keep(profile, name)
    finish(name, expected)
  } finally {
    rmSync(profile, { recursive: true, force: true })
  }
}

/** Chromium has no moment to stop it at while it moves IndexedDB, when both are there. */
const indexedDb = (profile) => join(profile, 'Default', 'IndexedDB')
const hide = (profile) => renameSync(indexedDb(profile), join(profile, 'moving'))
const show = (profile) => cpSync(join(profile, 'moving'), indexedDb(profile), { recursive: true })

const start = (features, argument) => ({ features, run: first, argument })
const scenarios = {
  closed: [[start(LEVELDB, 70_000), { run: second }, {}], false],
  killed: [[start(LEVELDB, 70_000)], true],
  undone: [[start(LEVELDB, 70_000)], unfinished],
  'sqlite-killed': [[start(SQLITE, 500)], unfinished],
  'sqlite-moved': [
    [start(LEVELDB, 66_000), { features: MOVE, run: touch, stay: 15_000 }, {}],
    false
  ],
  both: [
    [
      { features: LEVELDB, run: mark, argument: 'LevelDB' },
      { before: hide, features: SQLITE, run: mark, argument: 'SQLite' },
      { before: show }
    ],
    false
  ],
  large: [[start(LEVELDB, 70_000), { run: many }, { run: second }], true],
  'sqlite-large': [
    [start(SQLITE, 70_000), { features: SQLITE, run: many }, { features: SQLITE, run: second }],
    true
  ],
  'sqlite-closed': [
    [start(SQLITE, 70_000), { features: SQLITE, run: second }, { features: SQLITE }],
    false
  ]
}
const inRepository = Object.keys(scenarios).filter((name) => !/large|sqlite-closed/.test(name))
await Promise.all(
  (names.length ? names : inRepository).map((name) => scenario(name, ...scenarios[name]))
)
