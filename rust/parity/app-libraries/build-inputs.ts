/**
 * Writes `rust/parity/app-libraries/inputs.jsonl`: one `runAppLibrariesScript` case per script.
 * Each script lists its operations in order; `$r<index>[.<field>]` in an argument refers to the
 * result of the operation at that zero-based index (materialized component ids, inserted ids).
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/app-libraries/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

type Op = Record<string, unknown>

class B {
  ops: Op[] = []
  add(op: Op): number {
    this.ops.push(op)
    return this.ops.length - 1
  }
  ref(index: number, field?: string): string {
    return `$r${index}${field ? `.${field}` : ''}`
  }
}

const scripts: Op[][] = []
const script = (b: B): void => {
  scripts.push(b.ops)
}

const BUTTON = { name: 'Button', key: 'button', width: 80, height: 32 }
const CARD = { name: 'Card', key: 'card', width: 200, height: 120 }

// --- preferences, review and publish dialog ------------------------------------------------
{
  const b = new B()
  b.add({ op: 'readLibraryCatalogSource' })
  b.add({ op: 'writeLibraryCatalogSource', source: 'storage' })
  b.add({ op: 'readLibraryCatalogSource' })
  b.add({ op: 'writeLibraryCatalogSource', source: 'local' })
  b.add({ op: 'readLibraryPriority', libraryId: 'acme' })
  b.add({ op: 'writeLibraryPriority', libraryId: 'acme', priority: 5 })
  b.add({ op: 'readLibraryPriority', libraryId: 'acme' })
  b.add({ op: 'readLibraryPriority', libraryId: 'other' })
  b.add({ op: 'writeLibraryPriority', libraryId: 'beta', priority: 2.5 })
  b.add({ op: 'readLibraryPriority', libraryId: 'beta' })
  b.add({ op: 'libraryReviewRequest' })
  b.add({
    op: 'openLibraryReview',
    libraryId: 'acme',
    assetKey: 'button',
    instanceIds: ['0:3', '0:4'],
    initialInstanceId: '0:4'
  })
  b.add({ op: 'libraryReviewRequest' })
  b.add({ op: 'closeLibraryReview' })
  b.add({ op: 'libraryReviewRequest' })
  b.add({ op: 'publishLibraryDialogOpen' })
  b.add({ op: 'openPublishLibraryDialog' })
  b.add({ op: 'publishLibraryDialogOpen' })
  script(b)
}
for (const priority of [{ $num: 'NaN' }, { $num: 'Infinity' }, { $num: '-Infinity' }]) {
  const b = new B()
  b.add({ op: 'writeLibraryPriority', libraryId: 'acme', priority })
  script(b)
}

// --- cacheUntilRejection --------------------------------------------------------------------
{
  const b = new B()
  b.add({
    op: 'cacheUntilRejection',
    slot: 's1',
    steps: [{ error: 'publish failed' }, { value: 'revision' }, { error: 'ignored' }, { value: 'ignored' }]
  })
  b.add({
    op: 'cacheUntilRejection',
    slot: 's2',
    steps: [{ error: 'one' }, { error: 'two' }, { value: 7 }, { value: 8 }]
  })
  script(b)
}

// --- createRevision + relink pure functions -------------------------------------------------
{
  const b = new B()
  const old = b.add({
    op: 'createRevision',
    as: 'old',
    libraryId: 'old-ds',
    name: 'Old DS',
    assets: [
      { name: 'Button', key: 'button', width: 80, height: 32 },
      { name: 'Card', key: 'card-v1', width: 200, height: 120 },
      { name: 'Badge', key: 'badge', width: 40, height: 20 },
      { name: 'Chip', key: 'chip', width: 40, height: 20 },
      {
        name: 'Toggle',
        key: 'toggle',
        variants: [
          { name: 'Size=Small', values: { Size: 'Small' } },
          { name: 'Size=Large', values: { Size: 'Large' } }
        ]
      }
    ]
  })
  const next = b.add({
    op: 'createRevision',
    as: 'new',
    libraryId: 'new-ds',
    name: 'New DS',
    assets: [
      { name: 'Primary button', key: 'button', width: 96, height: 36 },
      { name: 'Card', key: 'card-v2', width: 220, height: 130 },
      { name: 'Chip', key: 'chip-a', width: 40, height: 20 },
      {
        name: 'Toggle',
        key: 'toggle',
        variants: [
          { name: 'Size=Medium', values: { Size: 'Medium' } },
          { name: 'Size=Small', values: { Size: 'Small' } }
        ]
      },
      { name: 'Badge', key: 'badge-a', width: 40, height: 20 },
      { name: 'Badge', key: 'badge-b', width: 44, height: 20 }
    ]
  })
  const mButton = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'button' })
  const mCard = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'card-v1' })
  const mBadge = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'badge' })
  const mChip = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'chip' })
  const mToggle = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'toggle' })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mButton, 'componentId') }
  })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mButton, 'componentId') }
  })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mCard, 'componentId') }
  })
  b.add({ op: 'findMissingLibraries', available: [] })
  b.add({ op: 'findMissingLibraries', available: ['old-ds'] })
  const plan = b.add({
    op: 'planLibraryRelink',
    fromLibraryId: 'old-ds',
    targetRevision: 'new',
    as: 'plan'
  })
  b.add({ op: 'planRelinkedInstances', plan: 'plan' })
  b.add({ op: 'materializeFixture', revision: 'new', assetKey: 'button' })
  b.add({ op: 'materializeFixture', revision: 'new', assetKey: 'card-v2' })
  b.add({ op: 'materializeFixture', revision: 'new', assetKey: 'toggle' })
  b.add({ op: 'planRelinkedInstances', plan: 'plan' })
  b.add({ op: 'graphState' })
  b.add({ op: 'planLibraryRelink', fromLibraryId: 'old-ds', targetRevision: 'new' })
  b.add({ op: 'scopeLibraryUpdateGroups', groups: [], allPages: false })
  script(b)
  void old
  void next
  void mBadge
  void mChip
  void mToggle
  void plan
}

// --- relinkMissingLibrary direct, undo and redo ---------------------------------------------
{
  const b = new B()
  b.add({
    op: 'createRevision',
    as: 'old',
    libraryId: 'gone',
    name: 'Gone',
    assets: [
      { name: 'Button', key: 'button', width: 80, height: 32 },
      { name: 'Card', key: 'card', width: 200, height: 120 }
    ]
  })
  b.add({
    op: 'createRevision',
    as: 'new',
    libraryId: 'replacement',
    name: 'Replacement',
    assets: [{ name: 'Button', key: 'button', width: 96, height: 36 }]
  })
  const mButton = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'button' })
  const mCard = b.add({ op: 'materializeFixture', revision: 'old', assetKey: 'card' })
  const insButton = b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mButton, 'componentId') }
  })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mCard, 'componentId') }
  })
  b.add({ op: 'relinkMissingLibrary', fromLibraryId: 'gone', targetRevision: 'new' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  b.add({ op: 'undo' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  b.add({ op: 'redo' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  script(b)
  void insButton
}

// --- memory catalog happy path --------------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r1',
    libraryId: 'acme',
    name: '  Acme UI  ',
    assets: [
      BUTTON,
      CARD,
      {
        name: 'Toggle',
        key: 'toggle',
        variants: [
          { name: 'Size=Small', values: { Size: 'Small' } },
          { name: 'Size=Large', values: { Size: 'Large' } }
        ]
      }
    ]
  })
  b.add({ op: 'catalogList', catalog: 'cat' })
  b.add({ op: 'catalogGet', catalog: 'cat', libraryId: 'acme' })
  const r2 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r2',
    libraryId: 'acme',
    name: 'Acme UI',
    description: 'second',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [{ name: 'Button', key: 'button', width: 120, height: 40 }]
  })
  b.add({ op: 'catalogList', catalog: 'cat' })
  b.add({ op: 'catalogGet', catalog: 'cat', libraryId: 'acme' })
  b.add({
    op: 'catalogGet',
    catalog: 'cat',
    libraryId: 'acme',
    revisionId: b.ref(r1, 'revisionId')
  })
  b.add({ op: 'createRevision', as: 'r3', libraryId: 'acme', name: 'Acme UI', previousRevisionId: b.ref(r2, 'revisionId'), assets: [{ name: 'Card', key: 'card', width: 220, height: 130 }] })
  script(b)
  void r1
}

// --- memory catalog error paths -------------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'catalogGet', catalog: 'cat', libraryId: 'missing' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'catalogGet', catalog: 'cat', libraryId: 'acme', revisionId: 'nope' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'acme', name: 'Acme', previousRevisionId: 'stale', assets: [BUTTON] })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'Bad Id', name: 'Bad', assets: [BUTTON] })
  script(b)
}

// --- local catalog --------------------------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'localCatalogCreate', as: 'local', databaseName: 'local-ds' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'local',
    as: 'r1',
    libraryId: 'local-ds',
    name: 'Local DS',
    assets: [BUTTON, CARD]
  })
  b.add({ op: 'catalogList', catalog: 'local' })
  b.add({ op: 'catalogGet', catalog: 'local', libraryId: 'local-ds' })
  b.add({
    op: 'createRevision',
    as: 'extra',
    libraryId: 'extra',
    name: 'Extra',
    assets: [{ name: 'Chip', key: 'chip', width: 40, height: 20 }]
  })
  b.add({ op: 'localCacheRevision', catalog: 'local', revision: 'extra', updateLatest: false })
  b.add({ op: 'catalogList', catalog: 'local' })
  b.add({
    op: 'localCacheRevision',
    catalog: 'local',
    revision: 'extra',
    updateLatest: true
  })
  b.add({ op: 'catalogList', catalog: 'local' })
  b.add({ op: 'catalogGet', catalog: 'local', libraryId: 'extra' })
  b.add({
    op: 'createRevision',
    as: 'r2',
    libraryId: 'local-ds',
    name: 'Local DS',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [{ name: 'Button', key: 'button', width: 96, height: 36 }]
  })
  b.add({ op: 'localCacheRevision', catalog: 'local', revision: 'r2', updateLatest: true })
  b.add({ op: 'catalogList', catalog: 'local' })
  b.add({ op: 'catalogGet', catalog: 'local', libraryId: 'local-ds' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'localCatalogCreate', as: 'local', databaseName: 'local-empty' })
  b.add({ op: 'catalogGet', catalog: 'local', libraryId: 'nope' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'localCatalogCreate', as: 'local', databaseName: 'local-conflict' })
  b.add({ op: 'catalogPublish', catalog: 'local', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'catalogPublish', catalog: 'local', libraryId: 'acme', name: 'Acme', previousRevisionId: 'stale', assets: [BUTTON] })
  script(b)
}

// --- storage catalog happy path and errors --------------------------------------------------
{
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'storage',
    as: 'r1',
    libraryId: 'design',
    name: 'Design system',
    assets: [BUTTON, CARD]
  })
  b.add({ op: 'storeObjects', store: 'objects' })
  b.add({ op: 'catalogPublish', as: 'zeta', catalog: 'storage', libraryId: 'zeta', name: 'Zeta', assets: [{ name: 'Z', key: 'z', width: 10, height: 10 }] })
  b.add({ op: 'catalogPublish', as: 'alpha', catalog: 'storage', libraryId: 'alpha', name: 'alpha', assets: [{ name: 'A', key: 'a', width: 10, height: 10 }] })
  b.add({ op: 'catalogList', catalog: 'storage' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design' })
  const r2 = b.add({
    op: 'catalogPublish',
    catalog: 'storage',
    as: 'r2',
    libraryId: 'design',
    name: 'Design system',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [{ name: 'Button', key: 'button', width: 120, height: 40 }]
  })
  b.add({ op: 'storeObjects', store: 'objects' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r2, 'revisionId') })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: 'missing' })
  void r1
  void b
  script(new B())
  script(b)
}
{
  // invalid JSON revision
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId'), find: '{', replace: '{not' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // wrong shape revision
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({
    op: 'storePutRevisionRaw',
    store: 'objects',
    libraryId: 'design',
    revisionId: b.ref(r1, 'revisionId'),
    text: '{"manifest":{"schemaVersion":1},"graph":{"nodes":"none"}}'
  })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // corrupted content hash
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId'), find: 'Button', replace: 'Corrupted' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // revision hash mismatch
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId'), find: '"name":"Design system"', replace: '"name":"Other"' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // identity mismatch
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId'), find: '"libraryId":"design"', replace: '"libraryId":"other"' })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // malformed latest manifest
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'storePutRaw', store: 'objects', key: 'pairdraw/libraries/design/manifest.json', text: '{bad' })
  b.add({ op: 'catalogList', catalog: 'storage' })
  script(b)
}
{
  // oversize revision
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storePutOversizeRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'catalogGet', catalog: 'storage', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // stale pointer conflict
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', previousRevisionId: 'stale', assets: [BUTTON] })
  script(b)
}
{
  // provider without conditional ETags
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'storeConfig', store: 'objects', staleEtags: true })
  b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', previousRevisionId: b.ref(r1, 'revisionId'), assets: [BUTTON] })
  script(b)
}
{
  // provider without getObjectValue
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'storeConfig', store: 'objects', hasGetObjectValue: false })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', assets: [BUTTON] })
  b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'design', name: 'Design system', previousRevisionId: b.ref(r1, 'revisionId'), assets: [BUTTON] })
  script(b)
}
{
  // invalid input rejected before writing
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'catalogPublish', catalog: 'storage', libraryId: 'Bad Id', name: 'Bad', assets: [BUTTON] })
  script(b)
}

// --- routed catalog -------------------------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'routed-a' })
  b.add({ op: 'memoryCatalogCreate', as: 'mem' })
  b.add({ op: 'routedSource', routed: 'routed' })
  b.add({ op: 'catalogPublish', catalog: 'routed', as: 'r1', libraryId: 'routed-ds', name: 'Routed DS', assets: [BUTTON] })
  b.add({ op: 'catalogList', catalog: 'mem' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'mem' })
  b.add({ op: 'routedSource', routed: 'routed' })
  const r2 = b.add({
    op: 'catalogPublish',
    catalog: 'routed',
    as: 'r2',
    libraryId: 'routed-ds',
    name: 'Routed DS',
    previousRevisionId: b.ref(3, 'revisionId'),
    assets: [{ name: 'Button', key: 'button', width: 90, height: 36 }]
  })
  b.add({ op: 'catalogList', catalog: 'mem' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'routed-ds', revisionId: b.ref(r2, 'revisionId') })
  b.add({ op: 'routedUseLocal', routed: 'routed' })
  b.add({ op: 'routedSource', routed: 'routed' })
  b.add({ op: 'catalogList', catalog: 'routed' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'routed-ds', revisionId: b.ref(r2, 'revisionId') })
  script(b)
}
{
  // remote offline falls back to cached local
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'remote', store: 'objects' })
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'routed-b' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'remote' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'routed',
    as: 'r1',
    libraryId: 'design',
    name: 'Design',
    assets: [BUTTON]
  })
  b.add({ op: 'storeConfig', store: 'objects', fail: 'offline' })
  b.add({ op: 'catalogList', catalog: 'routed' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // corrupted remote is reported, not replaced by cached data
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'remote', store: 'objects' })
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'routed-c' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'remote' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'routed',
    libraryId: 'design',
    name: 'Design',
    assets: [BUTTON]
  })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'design', revisionId: b.ref(r1, 'revisionId'), find: 'Button', replace: 'Corrupted' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'design', revisionId: b.ref(r1, 'revisionId') })
  script(b)
}
{
  // unreachable remote with nothing cached reports remote failure
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'remote', store: 'objects' })
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'routed-d' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'remote' })
  b.add({ op: 'storeConfig', store: 'objects', fail: 'offline' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'design', revisionId: 'r1' })
  script(b)
}
{
  // missing everywhere is not found
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'remote', store: 'objects' })
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'routed-e' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'remote' })
  b.add({ op: 'catalogGet', catalog: 'routed', libraryId: 'design' })
  script(b)
}

// --- service builtin library ----------------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceListLibraries', service: 's' })
  b.add({ op: 'serviceGetRevision', service: 's', libraryId: 'pairdraw-basics' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'pairdraw-basics' })
  b.add({ op: 'serviceListComponents', service: 's', libraryId: 'pairdraw-basics' })
  b.add({
    op: 'serviceInsert',
    service: 's',
    input: { libraryId: 'pairdraw-basics', assetKey: 'pairdraw-basics/button', x: 10, y: 20 }
  })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  script(b)
}
{
  // unknown revision of the builtin is not substituted
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'pairdraw-basics', revisionId: 'missing-revision' })
  script(b)
}
{
  // a catalog copy of Pairdraw Basics replaces the built-in one
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    libraryId: 'pairdraw-basics',
    name: 'Pairdraw Basics',
    assets: [{ name: 'Custom', key: 'custom', width: 10, height: 10 }]
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceListLibraries', service: 's' })
  script(b)
}

// --- LibraryService insert/update flow ------------------------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r1',
    libraryId: 'acme',
    name: 'Acme UI',
    assets: [
      { name: 'Button', key: 'button', width: 80, height: 32 },
      { name: 'Card', key: 'card', width: 200, height: 120 }
    ]
  })
  const r2 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r2',
    libraryId: 'acme',
    name: 'Acme UI',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [
      { name: 'Button', key: 'button', width: 120, height: 32 },
      { name: 'Card', key: 'card', width: 260, height: 120 }
    ]
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceCatalogSource', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'serviceListLibraries', service: 's' })
  b.add({ op: 'serviceListComponents', service: 's' })
  const insButton = b.add({
    op: 'serviceInsert',
    service: 's',
    input: { libraryId: 'acme', assetKey: 'button', x: 10, y: 20 }
  })
  const insCard = b.add({
    op: 'serviceInsert',
    service: 's',
    input: { libraryId: 'acme', assetKey: 'card', x: 10, y: 80 }
  })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceState', service: 's' })
  const groups = b.add({ op: 'serviceGetUpdateGroups', service: 's', as: 'g1' })
  b.add({ op: 'serviceScopeGroups', service: 's', groups: 'g1', allPages: false, as: 'g1page' })
  b.add({ op: 'scopeLibraryUpdateGroups', groups: 'g1', allPages: false })
  b.add({ op: 'scopeLibraryUpdateGroups', groups: 'g1', allPages: true })
  b.add({
    op: 'serviceApplyInstanceUpdate',
    service: 's',
    instanceId: b.ref(insButton, 'id')
  })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'graphState' })
  b.add({ op: 'undo' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  b.add({ op: 'redo' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'serviceApplyAssetUpdate', service: 's', libraryId: 'acme', assetKey: 'card' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'graphState' })
  script(b)
  void r2
  void insCard
  void groups
}
{
  // applyUpdate (library-wide)
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r1',
    libraryId: 'acme',
    name: 'Acme UI',
    assets: [
      { name: 'Button', key: 'button', width: 80, height: 32 },
      { name: 'Card', key: 'card', width: 200, height: 120 }
    ]
  })
  b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r2',
    libraryId: 'acme',
    name: 'Acme UI',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [
      { name: 'Button', key: 'button', width: 120, height: 32 },
      { name: 'Card', key: 'card', width: 260, height: 120 }
    ]
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'button', x: 0, y: 0 } })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'card', x: 0, y: 80 } })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceApplyUpdate', service: 's', libraryId: 'acme' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'graphState' })
  b.add({ op: 'undo' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  b.add({ op: 'redo' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  script(b)
}
{
  // applyUpdateGroups, applyInstanceIdsUpdate, applyAllUpdates
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r1',
    libraryId: 'acme',
    name: 'Acme UI',
    assets: [
      { name: 'Button', key: 'button', width: 80, height: 32 },
      { name: 'Card', key: 'card', width: 200, height: 120 }
    ]
  })
  b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r2',
    libraryId: 'acme',
    name: 'Acme UI',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [
      { name: 'Button', key: 'button', width: 120, height: 32 },
      { name: 'Card', key: 'card', width: 260, height: 120 }
    ]
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  const ins1 = b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'button', x: 0, y: 0 } })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'card', x: 0, y: 80 } })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceGetUpdateGroups', service: 's', as: 'g' })
  b.add({ op: 'serviceApplyUpdateGroups', service: 's', groups: 'g', label: 'Custom label' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'undo' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'redo' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'serviceApplyInstanceIdsUpdate', service: 's', libraryId: 'acme', assetKey: 'button', instanceIds: [b.ref(ins1, 'id')] })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  script(b)
}
{
  // applyAllUpdates
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    as: 'r1',
    libraryId: 'acme',
    name: 'Acme UI',
    assets: [BUTTON]
  })
  b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    libraryId: 'acme',
    name: 'Acme UI',
    previousRevisionId: b.ref(r1, 'revisionId'),
    assets: [{ name: 'Button', key: 'button', width: 120, height: 32 }]
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'button', x: 0, y: 0 } })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceApplyAllUpdates', service: 's' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'historyState' })
  b.add({ op: 'graphState' })
  script(b)
}

// --- LibraryService insert error paths and restore -----------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'button' } })
  script(b)
}
{
  // disabled library rejects an unpinned insert
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r1', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceDisable', service: 's', libraryId: 'acme' })
  b.add({ op: 'serviceInsert', service: 's', input: { libraryId: 'acme', assetKey: 'button' } })
  script(b)
}
{
  // a pinned insert into a disabled library does not re-enable it; missing asset restores binding
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r1', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  const r2 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r2', libraryId: 'acme', name: 'Acme', previousRevisionId: b.ref(r1, 'revisionId'), assets: [{ name: 'Button', key: 'button', width: 120, height: 32 }] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceDisable', service: 's', libraryId: 'acme' })
  b.add({
    op: 'serviceInsertOutcome',
    service: 's',
    input: { libraryId: 'acme', assetKey: 'button', revisionId: b.ref(r1, 'revisionId') }
  })
  b.add({ op: 'graphState' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r2, 'revisionId') })
  b.add({
    op: 'serviceInsertOutcome',
    service: 's',
    input: { libraryId: 'acme', assetKey: 'missing', revisionId: b.ref(r1, 'revisionId') }
  })
  b.add({ op: 'graphState' })
  b.add({ op: 'serviceState', service: 's' })
  script(b)
}
{
  // pinned insert with older revision does not move the document's binding
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r1', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  const r2 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r2', libraryId: 'acme', name: 'Acme', previousRevisionId: b.ref(r1, 'revisionId'), assets: [{ name: 'Button', key: 'button', width: 120, height: 32 }] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r2, 'revisionId') })
  b.add({
    op: 'serviceInsert',
    service: 's',
    input: { libraryId: 'acme', assetKey: 'button', revisionId: b.ref(r1, 'revisionId'), x: 5, y: 5 }
  })
  b.add({ op: 'graphState' })
  b.add({ op: 'serviceListLibraries', service: 's' })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceState', service: 's' })
  script(b)
}
{
  // materialize and getRevision
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r1', libraryId: 'acme', name: 'Acme', assets: [BUTTON, CARD] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'serviceMaterialize', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId'), assetKey: 'button' })
  b.add({ op: 'serviceMaterialize', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId'), assetKey: 'button' })
  b.add({ op: 'serviceGetRevision', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'graphState' })
  script(b)
}
{
  // materialize missing asset error
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', as: 'r1', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceMaterialize', service: 's', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId'), assetKey: 'missing' })
  script(b)
}
{
  // listComponents filters and priority ordering
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'acme', name: 'Acme', assets: [BUTTON, CARD] })
  b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'beta', name: 'Beta', assets: [{ name: 'Input', key: 'input', width: 100, height: 30 }] })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'acme' })
  b.add({ op: 'serviceDisable', service: 's', libraryId: 'acme' })
  b.add({ op: 'serviceSetPriority', service: 's', libraryId: 'acme', priority: 5 })
  b.add({ op: 'serviceSetPriority', service: 's', libraryId: 'beta', priority: 10 })
  b.add({ op: 'serviceListComponents', service: 's' })
  b.add({ op: 'serviceListComponents', service: 's', name: '  butt ' })
  b.add({ op: 'serviceListComponents', service: 's', libraryId: 'beta' })
  b.add({ op: 'serviceListComponents', service: 's', enabledOnly: true })
  b.add({ op: 'serviceListComponents', service: 's', enabledOnly: false })
  script(b)
}
{
  // restoreLibraryCatalogSource
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'stored' })
  b.add({ op: 'catalogPublish', catalog: 'stored', libraryId: 'stored-kit', name: 'Stored kit', assets: [{ name: 'Button', key: 'button', width: 10, height: 10 }] })
  b.add({ op: 'serviceCreate', as: 's' })
  b.add({ op: 'restoreCatalogSource', service: 's', source: 'storage', factory: { catalog: 'stored' } })
  b.add({ op: 'serviceListLibraries', service: 's' })
  b.add({ op: 'restoreCatalogSource', service: 's', source: 'local', factory: { error: 'Storage is not configured' } })
  b.add({ op: 'serviceCatalogSource', service: 's' })
  b.add({ op: 'serviceCreate', as: 's2' })
  b.add({ op: 'restoreCatalogSource', service: 's2', source: 'storage', factory: { error: 'Storage is not configured' } })
  b.add({ op: 'serviceCatalogSource', service: 's2' })
  b.add({ op: 'restoreCatalogSource', service: 's2', source: 'local' })
  b.add({ op: 'serviceCatalogSource', service: 's2' })
  script(b)
}
{
  // activeStorageLibraryCatalog success and list
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'activeStorageLibraryCatalog', as: 'active', complete: true, objects: 'objects' })
  b.add({ op: 'catalogList', catalog: 'active' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'activeStorageLibraryCatalog', complete: false })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'activeStorageLibraryCatalog', complete: true })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'activeStorageLibraryCatalog', complete: true, adapterAvailable: false, objects: 'objects' })
  script(b)
}

// --- service relink -------------------------------------------------------------------------
{
  const b = new B()
  b.add({
    op: 'createRevision',
    as: 'gone',
    libraryId: 'gone',
    name: 'Gone',
    assets: [BUTTON, CARD]
  })
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({
    op: 'catalogPublish',
    catalog: 'cat',
    libraryId: 'replacement',
    name: 'Replacement',
    assets: [BUTTON]
  })
  const mButton = b.add({ op: 'materializeFixture', revision: 'gone', assetKey: 'button' })
  const mCard = b.add({ op: 'materializeFixture', revision: 'gone', assetKey: 'card' })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mButton, 'componentId') }
  })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mCard, 'componentId') }
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'serviceRelink', service: 's', fromLibraryId: 'gone', toLibraryId: 'replacement' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  b.add({ op: 'historyState' })
  b.add({ op: 'undo' })
  b.add({ op: 'graphState' })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'redo' })
  b.add({ op: 'graphState' })
  b.add({ op: 'serviceRefresh', service: 's' })
  b.add({ op: 'serviceState', service: 's' })
  script(b)
}
{
  // refresh reports an integrity error instead of a missing library
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'storage', store: 'objects' })
  b.add({ op: 'createRevision', as: 'rev', libraryId: 'replacement', name: 'Replacement', assets: [BUTTON] })
  const mButton = b.add({ op: 'materializeFixture', revision: 'rev', assetKey: 'button' })
  b.add({
    op: 'catalogPublish',
    catalog: 'storage',
    libraryId: 'replacement',
    name: 'Replacement',
    assets: [BUTTON]
  })
  // the ctx.graph materialized revision has a revisionId from the fixture; publish a matching
  // revision by finding the stored revision key from the published manifest is not available, so
  // materialize the fixture after publishing is not possible; corrupt the published revision by
  // replacing its text and enable via a document binding to the fixture revision id (same id).
  const m0 = b.add({ op: 'catalogList', catalog: 'storage' })
  void mButton
  void m0
  script(b)
}
{
  // genuine integrity error through a routed storage catalog with a corrupted revision
  const b = new B()
  b.add({ op: 'objectStoreCreate', as: 'objects' })
  b.add({ op: 'storageCatalogCreate', as: 'remote', store: 'objects' })
  b.add({ op: 'routedCreate', as: 'routed', databaseName: 'service-corrupt' })
  b.add({ op: 'routedUseStorage', routed: 'routed', remote: 'remote' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'routed', libraryId: 'replacement', name: 'Replacement', assets: [BUTTON] })
  b.add({ op: 'storeCorruptRevision', store: 'objects', libraryId: 'replacement', revisionId: b.ref(r1, 'revisionId'), find: 'Button', replace: 'Corrupted' })
  b.add({ op: 'createRevision', as: 'rev', libraryId: 'replacement', name: 'Replacement', assets: [BUTTON] })
  const mButton = b.add({ op: 'materializeFixture', revision: 'rev', assetKey: 'button' })
  b.add({
    op: 'createNode',
    type: 'INSTANCE',
    overrides: { componentId: b.ref(mButton, 'componentId') }
  })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'routed' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceRefresh', service: 's' })
  script(b)
}

// --- publication discovery and selective publish -------------------------------------------
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'Button', componentKey: 'button', width: 80, height: 32 } })
  const cButton = b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'Card', componentKey: 'card', width: 200, height: 120 } })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceDiscoverPublication', service: 's' })
  b.add({
    op: 'servicePublishSelected',
    service: 's',
    libraryId: 'mysys',
    name: 'My System',
    selectedAssetKeys: ['button']
  })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'serviceDiscoverPublication', service: 's' })
  b.add({ op: 'updateNode', id: b.ref(cButton), changes: { width: 120 } })
  b.add({ op: 'serviceDiscoverPublication', service: 's' })
  b.add({
    op: 'servicePublishSelected',
    service: 's',
    libraryId: 'mysys',
    name: 'My System 2',
    description: 'second',
    selectedAssetKeys: ['button']
  })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  script(b)
  void cButton
}
{
  // selective publish with an existing publication but no changes selected
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'Button', componentKey: 'button', width: 80, height: 32 } })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceDiscoverPublication', service: 's' })
  b.add({ op: 'servicePublishSelected', service: 's', libraryId: 'mysys', name: 'My System', selectedAssetKeys: ['button'] })
  b.add({ op: 'servicePublishSelected', service: 's', libraryId: 'mysys', name: 'My System', selectedAssetKeys: ['nope'] })
  script(b)
}
{
  // service.publish direct with an asset selection and key assignment
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'My Button', width: 80, height: 32 } })
  b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'Other', componentKey: 'other', width: 40, height: 20 } })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'servicePublish', service: 's', libraryId: 'pub', name: 'Pub', selectKeys: ['0:3'] })
  b.add({ op: 'serviceState', service: 's' })
  b.add({ op: 'graphState' })
  script(b)
}
{
  // unreadable unrelated library does not block partial updates (service with failing catalog)
  // covered by storage/routed tests; invalid library id publish error here.
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'createNode', type: 'COMPONENT', overrides: { name: 'Button', componentKey: 'button', width: 80, height: 32 } })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'servicePublish', service: 's', libraryId: 'Bad Id', name: 'Bad', selectKeys: ['button'] })
  script(b)
}
{
  // enable unknown library / missing active editor priority error
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceEnable', service: 's', libraryId: 'nope' })
  script(b)
}
{
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  b.add({ op: 'serviceCreate', as: 's', catalog: 'cat' })
  b.add({ op: 'serviceBindEditor', service: 's' })
  b.add({ op: 'serviceSetPriority', service: 's', libraryId: 'acme', priority: { $num: 'NaN' } })
  script(b)
}
{
  // unlessMissing
  const b = new B()
  b.add({ op: 'memoryCatalogCreate', as: 'cat' })
  const r1 = b.add({ op: 'catalogPublish', catalog: 'cat', libraryId: 'acme', name: 'Acme', assets: [BUTTON] })
  b.add({ op: 'unlessMissing', catalog: 'cat', libraryId: 'acme', revisionId: b.ref(r1, 'revisionId') })
  b.add({ op: 'unlessMissing', catalog: 'cat', libraryId: 'acme' })
  b.add({ op: 'unlessMissing', catalog: 'cat', libraryId: 'missing' })
  b.add({ op: 'useLibraryService' })
  script(b)
}

const lines = scripts.map((ops) =>
  JSON.stringify({ fn: 'runAppLibrariesScript', args: [JSON.stringify({ ops })] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
