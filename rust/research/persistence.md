# Persistence for the Rust rewrite: save, autosave, recovery, crash safety, migration

## Question

How should the native Rust app save documents, autosave, keep recovery copies and drafts, survive
crashes, and react to outside changes, so that it behaves the way the TS app does at reference
commit `003ed1ce49`? And how does the existing data move over at cutover: recovery copies and
drafts in the webview's IndexedDB, preferences in localStorage, and credentials in the keychain?

Design files are user data. Every rule below is about never losing a document and never writing
half of one.

## Verdict

1. **Atomic save: port `desktop/src/files/write.rs` as it is.** It already does what the
   alternatives do and more: a hidden temp file beside the target, `sync_all` (on Apple targets
   Rust's std issues `F_FULLFSYNC`), rename over the target (`MoveFileExW` with
   `REPLACE_EXISTING | WRITE_THROUGH` on Windows), best-effort parent fsync, mode kept, a symlink's
   target replaced rather than the link, locked and read-only files refused, the scope checks,
   and structured error codes. Do not switch to `tempfile` 3.27.0 `persist`: its docs say it
   syncs neither the file nor the directory. Do not switch to `atomic-write-file` 0.3.1 either:
   it replaces the symlink itself instead of its target, so behaviour would change. Do not use
   `ReplaceFileW`: one documented failure (1176) leaves the replaced file gone.
2. **Recovery copies and drafts: a directory of files under the app data folder**
   (`~/Library/Application Support/engineer.badry.pairdraw/recovery/` and `.../drafts/`), each
   entry being `<id>.fig` plus `<id>.json` meta, both written through the same atomic commit. The
   meta file goes last and acts as the commit marker. Use files, not SQLite: entries are whole
   `.fig` blobs (the test fixtures reach 86 MB), there is one writer process, and files keep the
   bytes readable by the CLI and by people. rusqlite 0.43.0 in WAL mode would also work, but it
   adds nothing a rename does not already give.
3. **File watching: `notify` 8.2.0 + `notify-debouncer-full` 0.6.0**, the same versions
   tauri-plugin-fs 2.6.0 runs today, with the same 500 ms delay and the same rules (ignore
   metadata-only changes, inspect modify/remove, follow renames by `dev:ino`).
4. **Migration: a one-time export from a final TS release ("bridge release"), not a Rust reader
   of WebKit's IndexedDB.** The TS app already reads its own stores. WebKit's on-disk format
   (salted SHA-256 origin folders, `IndexedDB.sqlite3`, record values in WebKit's internal
   structured-clone wire format, Blobs stored as separate `N.blob` files) has no external spec and
   changes with WebKit releases.
5. **Credentials need no data migration** if the Rust app keeps service
   `engineer.badry.pairdraw.credentials` and the `v1:<integration>:<profile>:<field>` account
   names, and keeps using keyring 4.x. On macOS, expect one keychain access prompt per item,
   because today's builds are ad-hoc signed (`"signingIdentity": "-"`). Not verified by a test.

Pin: `notify = "=8.2.0"`, `notify-debouncer-full = "=0.6.0"`, `keyring = "=4.1.6"` (the version
in the lockfile), `file-id = "=0.2.3"`, `zstd` and `zip` as they are in `desktop/Cargo.lock`. No new
crate is needed for atomic writes. **Confidence:** high for the save, watch and credential parts
(read in source). Medium for the migration plan: the WebKit paths are read from WebKit `main`
source, and I did not open the owner's real data, as the brief required.

## 1. Current behaviour (rules, with path:line)

All app paths are relative to the worktree.

### Save and what a failed save leaves on disk
- R1. The desktop save writes the bytes through `write_document_file` → `commit`
  (`desktop/src/files/write.rs:138-194`). It checks the scope on the path and on the resolved
  target (`:143-145`) and refuses a read-only or locked existing file before touching anything
  (`:157-159`, `:124-133`). It creates `.<name>.<pid>.<seq>.tmp` beside the target with
  `create_new` (`:49-73`), copies the old file's permissions (`:176-177`), writes, `sync_all`
  (`:180`), renames over the target (`:75-111`, `:186`), then syncs the parent and ignores any
  error there (`:113-120`, `:187`).
- R2. If anything fails before the rename, the temp file is removed and the old file is left
  untouched (`write.rs:190-192`; tests `an_interrupted_write_keeps_the_previous_file` `:389`,
  `an_existing_file_stays_when_its_directory_takes_no_new_file` `:572`). If the process is
  **killed** between create and rename, the hidden temp file stays. Nothing sweeps it later (no
  cleanup code found; not verified beyond grep).
- R3. A symlink is resolved and its target is replaced, so the link stays a link
  (`write.rs:18-47`, test `:502`). A missing file is created beside its canonical parent
  (`:35-44`).
- R4. Errors are classified into `read_only | locked | disk_full | volume_missing |
  permission_denied | invalid_input | unknown` (`write.rs:294-327`). The TS side stores the
  result as `saveFailure` (`src/app/document/save-failure.ts:15-57`). Autosave stays off until a
  later save clears it (`src/app/document/io/write.ts:33-35`, `:74-82`).
- R5. `.fig` bytes are built in Rust on a blocking thread (zstd at Figma's level, a stored zip of
  `canvas.fig`, `thumbnail.png`, `meta.json`, images and fonts) (`desktop/src/files/fig.rs:126-221`),
  returned to the webview, and then written by R1. A `.pen` is serialized in TS
  (`src/app/document/io/source/actions.ts:140-151`).
- R6. Save As on desktop builds the file first, switches the source to the new path, and if the
  write fails, restores the previous source (`src/app/document/io/save/actions.ts:123-170`). It
  then sets `autosaveEnabled` back to the preference (`source/actions.ts:569-576`).
- R7. After a successful save to the document's own place (`afterSave`,
  `source/actions.ts:216-231`): recovery marks the version protected (its copy goes), the draft is
  released, the file goes into Recent, older backups of the file are deleted except this
  document's own, **the watcher is restarted because the rename replaced the inode** (`:228-229`),
  and the disk fingerprint is refreshed.
- R8. Before a manual save builds its bytes, a recovery copy is written first, because the export
  is the biggest allocation and the page can die in it. A failed recovery write never blocks the
  save (`source/actions.ts:233-242`, `save/actions.ts:81-88`).
- R9. One export gate per document serializes autosave, Save, Save As, recovery and drafts, so
  two full exports never overlap (`source/actions.ts:179-181`).

### Autosave
- R10. Autosave fires 3000 ms after the last content revision (a trailing debounce with no max
  wait) (`src/app/document/autosave/create.ts:67-73`). Rendering and layout do not advance the
  revision (`create.ts:11`).
- R11. Autosave writes only when all of these hold (`create.ts:29-36`, `source/actions.ts:282`):
  the revision is newer than the saved one; `autosaveEnabled`; no `saveFailure`; the document has
  a writable source; and no disk-change question is open. A writable source on desktop means a
  file path, a browser file handle, or a storage binding (`src/app/document/io/source/state.ts:43-44`).
- R12. `autosaveEnabled` starts from the `files.autosave` preference, default `true`
  (`src/app/editor/session/types.ts:29`, `src/app/settings/preferences/store.ts:191`). It is
  forced to `false` for imported formats that cannot be written back (`.drawio`, `.mmd`, `.html`)
  (`source/actions.ts:384-395`) and to `true` for storage documents (`:419`, `:516`). File ›
  Autosave changes every open local document (`src/app/tabs/index.ts:799-806`).
- R13. Requests coalesce: one save runs at a time, and the newest requested revision wins
  (`create.ts:38-65`).
- R14. Before writing, autosave compares the file's `mtime` and `size` with the fingerprint taken
  at open or at the last save. A mismatch raises the disk-change flow instead of writing. A stat
  that fails skips the write silently ("fail closed"), and recovery keeps the edits
  (`source/actions.ts:296-311`).
- R15. Autosave failures are quiet (no toast for each attempt). They set `saveFailure`
  (`create.ts:48-51`, `source/actions.ts:284-286`).
- R16. Autosave is flushed when the window loses focus or becomes hidden
  (`src/app/document/close/use.ts:23-25`) and before a close or quit (R30).

### Recovery (IndexedDB `pairdraw-recovery`)
- R17. Database `pairdraw-recovery` version 2 has store `meta` (keyPath `id`) and store `fig`
  (key = id). Moving from v1 cleared both stores (`src/app/document/recovery/idb.ts:24-40`). A
  row's meta is `{id, documentName, updatedAt (ISO), byteLength, formatVersion: 1, source?:
  {handleName, path, file?: {size, lastModified}}}` (`recovery/types.ts:23-34`,
  `recovery/meta.ts:43-73`). The bytes are a full `.fig` built **without a renderer** (no
  thumbnail render path) (`source/actions.ts:163-168`). They are stored as a Blob where the engine
  accepts one, otherwise as a `Uint8Array` (`src/app/storage/idb/binary.ts:5-64`).
- R18. What a copy is for (`recovery/controller.ts:77-82`): no copy when the draft keeps the
  changes; a **backup of a file** when the document has a desktop path or a file handle (no
  storage binding); a **recovery copy** when it has no writable source; none for storage
  documents.
- R19. Schedule: debounce 3000 ms, max wait 10000 ms (`controller.ts:123-131`). It skips a
  file's backup while autosave covers the file (`:127`; `autosaveCovers` =
  `autosaveEnabled && !saveFailure && !diskChangePending`, `source/actions.ts:183-184`). When
  autosave stops covering a file, a backup is written at once (`controller.ts:133-138`). Nothing
  is written if the revision equals the protected one, or if there are no changes (undo back to
  saved) (`:87`, `:112-113`).
- R20. Turning recovery off deletes this document's copy (`controller.ts:140-164`). The
  preference `recovery.enabled` defaults to `true` (`settings/preferences/store.ts:193`).
- R21. If IndexedDB fails, the store copies what it can into memory and keeps working in memory
  for the session, with one warning (`recovery/store.ts:19-57`). Without IndexedDB it starts in
  memory (`:86-89`). Store operations are serialized (`:23-30`).
- R22. **When a backup is offered:** when a `.fig` file opens with a file identity
  (`src/app/tabs/index.ts:706-709`) and recovery is on (`recovery/recovered.ts:35`).
  `takeFileBackup` picks the newest matching backup. It drops it if it is older than the file's
  `modifiedAt` (browser only; "desktop bytes carry no date", `tabs/index.ts:707`) and deletes the
  other certain matches (`recovery/backups.ts:112-131`). Desktop matching is **by exact path
  string** (`src/app/tabs/open/identity.ts:76-82`, `backups.ts:56-58`). The answers are Save
  (apply the backup and save it into the file), Save As (open it apart), Don't Save (delete it),
  and Later (keep it) (`recovered.ts:59-98`).
- R23. **Startup dialog:** it opens only on route `/` with recovery on
  (`src/components/recovery/RecoveryDialog.vue:59-66`). It lists every copy with no source, plus
  file backups older than 7 days (`FILE_BACKUP_UNCLAIMED_MS`, `backups.ts:15`, `:137-140`;
  `tabs/index.ts:728-731`). **This is not expiry: no code deletes old copies.** The 7 days is
  only the point after which an unclaimed file backup also shows at startup.
- R24. On an explicit persist (close or quit), a file that autosave fully covers gets no backup
  (`source/actions.ts:588-592`).

### Drafts (IndexedDB `pairdraw-cloud-local`, provider `draft`)
- R25. A new document with no file, storage or download name keeps its changes as a draft. The
  draft is written 2000 ms after an edit (max wait 10000 ms) and marks the document **saved**
  (`src/app/document/drafts/controller.ts:63-169`). This is also active on desktop:
  `IS_BROWSER` is `typeof window !== 'undefined'` (`packages/core/src/constants.ts:9`); test runs
  are off unless `?drafts` is set (`src/app/runtime/config.ts:78`).
- R26. The stores are `meta`/`fig`/`thumb` in `pairdraw-cloud-local` v1
  (`src/app/storage/local-store/idb.ts:23-31`). A draft row has `providerId: 'draft'` and
  `syncStatus: 'pending'`, so cache eviction never drops it (`drafts/store.ts:109-124`). Writing
  the draft deletes the recovery copy (`source/actions.ts:193-194`).
- R27. Windows learn of draft writes and deletes over `BroadcastChannel('pairdraw:drafts')`
  (`drafts/store.ts:28-61`). A draft deleted in another window is not recreated, and its changes
  go back to recovery (`controller.ts:97-103`). The draft is released on a save to a real target
  (`controller.ts:184-188`). Discard keeps an adopted draft's last content (`:189-196`).

### Quit and close
- R28. Native quit asks every editor window. Any "no" cancels the whole quit. A window that
  closes counts as an answer. The app exits after the last "yes" (`desktop/src/system/quit.rs:55-106`).
  On macOS the app keeps running with no windows (`quit.rs:47-53`).
- R29. In each window (`src/app/tabs/index.ts:843-854`): persist the session, flush every
  document's autosave with a **5000 ms budget each** (a timeout shows a toast and the prompt still
  runs) (`:790`, `:813-841`), persist drafts, then `confirmAllDocuments`.
- R30. `confirmAllDocuments` (`src/app/document/close/all.ts:10-52`): one dirty document gets the
  Save / Don't Save / Cancel prompt. Two or more get a review prompt first (cancel, discard all,
  or review each). Discarded documents lose their recovery copy, and the others persist one now.
  If the document set changed while the prompts were open, the quit is refused.
- R31. When WebKit's page process dies, the window reloads, and the new page offers what recovery
  kept (`desktop/src/system/window.rs:9-22`, macOS only).

### Outside changes
- R32. The desktop watch uses tauri-plugin-fs `watch` on the file path with `delayMs: 500`. A
  metadata-only modify is ignored; any other modify or a remove is inspected. Events within
  1000 ms of our own last write are ignored (`src/app/document/io/watch/targets.ts:4-6`, `:16-28`,
  `:76-84`). The last write time is set before the write and again after the rename
  (`io/write.ts:45`, `:62-64`).
- R33. Inspect (`targets.ts:51-74`): if a file is present, adopt its identity and raise disk
  change. If it is gone, look for the same `dev:ino` in the folder
  (`desktop/src/files/identity.rs:25-43`); found means rename followed (`source/actions.ts:346-358`),
  not found means the file is gone: drop the writable source, warn once, and the next Save becomes
  Save As (`source/actions.ts:365-373`).
- R34. On a disk change (`src/app/document/io/watch/guard.ts:16-66`): with no unsaved edits,
  reload at once. With unsaved edits, ask Reload / Keep mine; one question at a time across tabs
  (`watch/prompt.ts`). Keep mine adopts the new fingerprint, so the next save overwrites the
  outside change (`src/app/document/io/create.ts:48-50`). While the question is open, autosave
  waits (R11).
- R35. Browser file handles poll every 2000 ms, only while the page is visible (`targets.ts:100-140`).
  This path does not exist in a native app.
- R36. `outside-writes.ts` counts writes to the in-memory document from outside the editor's
  history (collaboration). It is not about disk (`src/app/document/io/outside-writes.ts:1-17`).

### File identity
- R37. Window routing keys documents by `canonicalize(path)`, or by the literal path when that
  fails (`desktop/src/launch/documents.rs:1-19`).
- R38. Tab de-duplication compares path strings, then `dev`+`ino` (so symlinked spellings match).
  Windows compares the spelling only (`src/app/tabs/open/identity.ts:30-69`).
- R39. Rename following uses `dev:ino` on Unix and the volume serial + file id (`file-id` 0.2.3)
  on Windows (`desktop/src/files/identity.rs:49-87`).
- R40. Recovery backups match by the **exact stored path string** (R22). A backup taken under one
  spelling is not offered when the file opens under another.

## 2. Rust equivalents

| Concern | Today | Rust option | Notes |
|---|---|---|---|
| Durable replace (Unix) | `write.rs` temp + `sync_all` + `rename` + parent sync | keep `write.rs` | std `File::sync_all` = `fcntl(F_FULLFSYNC)` on `target_vendor = "apple"` (rustc 1.99.1 `library/std/src/sys/fs/unix.rs:1263-1270`) |
| Durable replace (Windows) | `MoveFileExW(REPLACE_EXISTING \| WRITE_THROUGH)` `write.rs:75-106` | keep | `ReplaceFileW` keeps ACLs and creation time, but error 1176 without a backup name leaves "the replaced file no longer exists" (Microsoft Learn, ReplaceFileW, updated 2025-07-01) |
| `tempfile` 3.27.0 `persist` | — | not chosen | doc: "neither the file contents nor the containing directory are synchronized" (`tempfile-3.27.0/src/file/mod.rs`, `TempPath::persist`); Windows path uses `MoveFileExW` without `WRITE_THROUGH` (`src/file/imp/windows.rs:103-109`) |
| `atomic-write-file` 0.3.1 | — | not chosen | fsyncs the file only; "the symlink is replaced" (docs.rs 0.3.1); Windows keeps no permissions |
| Watch | tauri-plugin-fs 2.6.0 → `notify` 8 + `notify-debouncer-full` 0.6 (`tauri-plugin-fs-2.6.0/Cargo.toml:80-90`, `src/watcher.rs:5-70`) | same crates directly | notify's default macOS backend is FSEvents (`notify-8.2.0/Cargo.toml:69-70`) |
| Ignore our own writes | 1000 ms window after our write (`targets.ts:4`, `:80`) | keep the window for parity, and also record the `(dev, ino, mtime, size)` our rename produced and ignore events whose current fingerprint equals it | the fingerprint is the real guard; the window alone hides an outside write that lands within 1 s (trap T6) |
| Recovery store | IndexedDB + memory fallback | files in `$APPDATA/recovery/` + memory fallback | `$APPDATA` = `~/Library/Application Support/engineer.badry.pairdraw` (data dir + identifier, the same rule `scope.rs:46-54` uses for `$APPLOCALDATA`) |
| Expiry | none (R23) | none | keep; the 7-day rule only lists at startup |
| Multi-window | `BroadcastChannel` + native per-window quit vote | one process: a shared `DraftStore` with an in-process event (for example `tokio::sync::broadcast`) and a direct quit loop | no IPC needed |
| Identity | `canonicalize`, `dev:ino`, `file-id` | the same std + `file-id` 0.2.3 | already Rust |

**Recovery entry write order (crash-safe without a database):**
1. `commit(<id>.fig.partial → <id>.fig)` with the atomic write (fsync file, rename, parent sync).
2. `commit(<id>.json)`, holding the meta of R17 plus `figSha256`.
3. On list: read only `*.json`. A `.fig` without meta, or a meta whose hash does not match, is
   an interrupted write. Keep the previous pair: write the new pair under a new generation name
   (`<id>.<gen>.fig`) and delete the older generation only after the meta of the new one landed.
   This keeps the "old copy or new copy, never half" rule even when the `.fig` is large.
4. Remove = delete the meta first, then the `.fig`.

**Why not SQLite (rusqlite 0.43.0, WAL):** a transaction would give the same atomicity, but
multi-MB blobs in SQLite mean the whole blob is rewritten per update, there is a single file to
corrupt, and the CLI and people could no longer pick up a recovery copy as a plain `.fig`. Choose
it only if the owner wants one file for all app state.

## 3. Migration at cutover

### Where the data lives today (the owner's data was not opened, as the brief required)
- **macOS (WKWebView).** wry 0.57.0 uses `WKWebsiteDataStore::defaultDataStore` unless a
  `data_store_identifier` is set (`wry-0.57.0/src/wkwebview/mod.rs:234-244`). The editor sets
  none; only the built-in browser does (`desktop/src/system/browser.rs:73-91`). The app is not
  sandboxed (`desktop/Entitlements.plist` holds only `audio-input`). WebKit's default directory
  for an uncontained app is `~/Library/WebKit/<bundle id>/WebsiteData/`, with general storage in
  `Default/` (WebKit `main`, `UIProcess/WebsiteData/Cocoa/WebsiteDataStoreCocoa.mm`:
  `websiteDataDirectoryFileSystemRepresentation`, `"Default"`). Inside it, each origin is
  `<salted SHA-256 of top origin>/<salted SHA-256 of frame origin>/`, with the salt in a `salt`
  file (`NetworkProcess/storage/NetworkStorageManager.cpp`, `originDirectoryPath`, `encode`).
  Below that are `IndexedDB/` and `LocalStorage/` (`OriginStorageManager.cpp`,
  `toStorageIdentifier`). The database file is `<encoded db name>/IndexedDB.sqlite3`
  (`WebCore/Modules/indexeddb/server/SQLiteIDBBackingStore.cpp`, `fullDatabasePathForDirectory`,
  `encodeDatabaseName`). So the expected path is
  `~/Library/WebKit/engineer.badry.pairdraw/WebsiteData/Default/<h>/<h>/IndexedDB/pairdraw-recovery/IndexedDB.sqlite3`.
  The page origin is `tauri://localhost`. Not verified on disk.
- **Linux (WebKitGTK).** Tauri points the data directory at `$APPLOCALDATA`, and the fs plugin
  denies `databases/`, `localstorage/`, `storage/` and others there
  (`tauri-plugin-fs-2.6.0/permissions/deny-webview-data.toml:3-38`). The layout below them is the
  same WebKit code. Not verified on disk.
- **Windows (WebView2).** `$APPLOCALDATA/EBWebView` (`deny-webview-data.toml:41-48`). This is
  Chromium's IndexedDB (LevelDB plus blob files), a different format again. Not verified.

### Can Rust read it?
Only with difficulty, and it would be fragile:
- Records sit in table `Records(objectStoreID, key TEXT COLLATE IDBKEY, value, recordID)`. The
  key uses a custom collation, and `value` holds the IDB value bytes
  (`SQLiteIDBBackingStore.cpp`, schema constant). The value bytes are WebKit's
  structured-clone wire format. Its only description is in-tree ("See JavaScriptCore's
  StructuredCloneTags.h for a description of the wire format", `SerializedScriptValue.cpp`), and
  it is versioned per WebKit release.
- Recovery bytes stored as a **Blob** (the default when the engine accepts Blobs,
  `binary.ts:34-64`) live outside the row, as `<rowid>.blob` files referenced from `BlobRecords` /
  `BlobFiles` (`SQLiteIDBBackingStore.cpp`, `addRecord`). A reader would have to decode the clone
  format to follow a Blob reference to its file.
- The origin folder names are salted hashes, so a reader must reproduce WebKit's `encode` with
  the stored salt.

### Recommendation: a bridge release that exports, then the Rust app reads only its own folder
1. Ship one last TS release that, at start-up and from a menu item ("Export recovery data for
   the new app"), writes every recovery row (`getRecoveryStore().list()/read()`,
   `recovery/store.ts`) and every draft (`listDrafts()/readDraft()`, `drafts/store.ts:88-102`)
   into `$APPDATA/recovery/` and `$APPDATA/drafts/` in the Rust layout of §2. It writes through a
   new Tauri command that reuses `write.rs::commit`. The same step writes the localStorage
   `pairdraw:*` values as one `settings-export.json` (§4).
2. **Idempotent:** entries are named by their existing id; running it twice rewrites the same
   files; a final `migration.json` marker records `{appVersion, exportedAt, counts}`. The
   export deletes nothing in IndexedDB, so the old app keeps working if the owner goes back.
3. On first start, the Rust app imports `settings-export.json` once (marker), and reads the
   recovery and drafts folders as its own stores.
4. If the marker is missing but `~/Library/WebKit/engineer.badry.pairdraw/` exists (an existence
   check only), the Rust app says that the old app may still hold unsaved work and how to export
   it.

**Risks:** the owner skips the bridge release (mitigated by step 4); a very large row fails to
export (log it per id and continue, never abort the batch); disk full during export (atomic
writes leave either complete entries or none; the marker is written last). The Rust reader
alternative risks silent misreads after any WebKit update, plus three formats across three
platforms.

## 4. Settings and credentials

- **Preferences:** `localStorage['pairdraw:preferences:v1']` (`settings/preferences/store.ts:217`,
  `:389`) plus other keys. Grep finds **61 literal `pairdraw:*` keys** in `src/app`, for example
  `pairdraw:session-tabs` and `pairdraw:recent-documents`; the rest are built at runtime, which
  fits the inventory's ~108. None of them carries over by itself. They go through the bridge
  export (§3). The Rust app should validate the imported JSON with the same schema fallbacks
  (each field uses `v.fallback`, `store.ts:282-285`), so a bad value falls back to its default.
- **IndexedDB, 9 databases** (`src/app/storage/idb/database-names.ts:2-13`): `recovery` and
  `cloud-local` (drafts, plus cached storage canvases) need migration. `libraries` and
  `token-sources` need it if those features are kept. `chats`, `credentials` (the browser
  fallback), `outbox`, `skills` and `diagnostics` depend on the feature audit; most of them belong
  to features proposed to be dropped.
- **Keychain:** service `engineer.badry.pairdraw.credentials`, accounts
  `v1:<integration>:<profile>:<field>` plus `v1:system:default:availability`
  (`desktop/src/credentials.rs:12-13`, `:228-243`), written through keyring 4.1.6 (apple-native,
  windows-native and zbus secret-service stores, `desktop/Cargo.lock`). The **entries carry over**
  if the Rust app uses the same service, account names and keyring stores. On macOS the item ACL
  trusts the creating app's code signature. Today's builds are ad-hoc signed
  (`desktop/tauri.conf.json:94`), so a new binary will probably trigger an access prompt per item
  (already handled by `credential_access_paused` / `credential_retry_access`,
  `credentials.rs:294-310`). Not verified by a test. On Windows, the Credential Manager target
  name format comes from `windows-native-keyring-store`, so keep the same crate to keep the names
  (not verified).

## 5. Production-patterns triggers and the tests that prove them

Triggers present: a stored data format change in an app in use (expand-then-contract: the bridge
export keeps the old store intact), double-submit or retry (Save, autosave and quit can overlap,
so idempotent and coalesced saves), and crash recovery of user data. Off by default and not
needed: event sourcing, CQRS, SQLite-as-journal, sagas.

| Pattern | Test (must fail without it) |
|---|---|
| Atomic replace | Child process saves a 50 MB `.fig` in a loop; parent sends `SIGKILL` at random offsets, 200 runs; the target hashes to either the old or the new bytes, never anything else. Port the existing `write.rs` tests (`:389-690`). |
| Durable before rename | The writer closure fails after a partial write (ENOSPC injected): old bytes stay, no temp file (`write.rs:389`). |
| Autosave never writes a partial or overwrites an outside change | Change the file on disk between export and write: no write, disk-change prompt (R14). A failing stat: no write, document stays dirty. |
| Idempotent and coalesced save | 10 concurrent `request_save(v)` calls: exactly one export and one write per distinct newest revision (R13); Save during autosave waits on the export gate (R9). |
| Recovery survives a crash | Edit a sourceless document, wait 3.1 s (or keep editing 10.1 s for max wait), `SIGKILL`, relaunch: the startup dialog lists it and the bytes open. Kill during a recovery write: the previous generation is listed (§2 order). |
| Backup offered on reopen | Edit a file with autosave off, kill, reopen the file: Save / Save As / Don't Save / Later behave as R22 (port `tests/e2e/app/recovered-changes.spec.ts`). |
| Quit with unsaved changes | 0, 1 and 2+ dirty documents: no prompt / single prompt / review prompt; Cancel keeps all; Don't Save drops recovery copies (R30; port `tests/e2e/app/unsaved-changes.spec.ts`). Autosave flush hang: a 5 s timeout, then the prompt (R29). |
| Outside change | No edits: reload; edits: prompt; our own save: no prompt; rename: followed; delete: source dropped (R32-R34; port `tests/e2e/app/disk-change.spec.ts`, `tests/app/document/io/watch/*.test.ts`). |
| Migration (expand-contract) | Export twice: identical file tree; SHA-256 of every exported `.fig` equals the IndexedDB bytes; the old app still opens its rows after export. |

## 6. Recommended design

- `persist::write` = the `write.rs` module moved unchanged into the core crate (scope checks
  included). The `.fig` builder from `fig.rs` runs on a worker thread.
- Per document: a `DocumentPersistence` actor that owns the revision, saved revision, export gate,
  autosave timer (3000 ms trailing), recovery timer (3000/10000 ms), draft timer (2000/10000 ms),
  fingerprint and watcher. One `tokio` task or one thread per document, so all its persistence is
  serialized just as the TS export gate does.
- App-wide: `RecoveryStore` and `DraftStore` over `$APPDATA/{recovery,drafts}` with a memory
  fallback and a one-time warning; a `quit()` that runs R29-R30 over all windows in one process.
- Watcher: watch the **parent directory**, non-recursive, filtered to the file name. This avoids
  the re-arm gap after each rename (R7) while keeping R32-R34's decisions.
- Crash: a Rust panic takes the whole app down, unlike today's WebKit page crash plus reload
  (R31). Run document commands under `catch_unwind` where the engine allows it, and rely on the
  recovery schedule. Worst-case loss is about 10 s of edits plus the export time, as today. Do
  not do disk work in a panic hook.

**Interaction-parity checks** (record in TS, replay against Rust, compare the outcomes and the
files on disk): save (bytes, mode, symlink kept, error code for read-only, locked and missing
volume); autosave (fires at 3 s, not for imported formats, not while a disk prompt is open, not
after a failure, flush on blur and quit); reopen (tab de-duplication across symlink spellings,
backup offered only for the exact path); recovery (sourceless listed at startup, file backup
listed after 7 days, nothing expires, recovery off deletes the copy); quit with unsaved changes
(0/1/2+ prompts, cancel, discard, 5 s flush timeout); outside change (reload, prompt, keep-mine
overwrites on next save, rename followed, delete drops the source, own write silent).

## Semantic traps for the port

- T1. **"7-day expiry" is not expiry.** Nothing deletes old copies (`backups.ts:15`, `:137-140`).
  Adding a cleanup would change behaviour.
- T2. **Backups match by exact path string** (`identity.ts:80`), while tabs match by `dev:ino`
  (`identity.ts:46-55`) and windows by canonical path (`documents.rs:16-19`). Three different
  identity rules; keep all three, or get the owner's yes to unify them.
- T3. **Desktop backups are never dropped as older than the file**, because desktop opens pass no
  `modifiedAt` (`tabs/index.ts:707-708`, `backups.ts:120-122`). A Rust port that passes the
  file's mtime would silently drop backups.
- T4. **Recovery `.fig` bytes differ from saved `.fig` bytes:** recovery builds without the
  renderer (`source/actions.ts:163-168` vs `:153-161`), so the thumbnail differs. A byte-for-byte
  diff between a save and a recovery copy is expected to fail.
- T5. **A draft marks the document saved** (`drafts/controller.ts:120`), so quit does not prompt
  for a new document that has a draft. A port that treats "has no file" as dirty adds prompts.
- T6. **The 1000 ms own-write window also hides real outside writes** inside that second
  (`targets.ts:80`). Keep it for parity; the extra fingerprint check (§2) only ever adds detection.
- T7. **Leftover temp files after a kill** (`.<name>.<pid>.<seq>.tmp`) are never swept (R2).
  The hidden name keeps them out of Finder, but they take disk space.
- T8. **Autosave's debounce has no max wait** (`create.ts:72`), while recovery's has 10 s
  (`controller.ts:130`). Continuous editing never autosaves until a pause, a blur or a quit.
- T9. **Keep mine adopts the new fingerprint** (`io/create.ts:48-50`), so the next autosave
  overwrites the outside change with no second question.
- T10. **A failed autosave does not retry by itself:** `saveFailure` blocks autosave until a
  manual save succeeds (`create.ts:33`); recovery then backs the file up (`source/actions.ts:204-206`).
- T11. **The `mtime` resolution and source** come from tauri-plugin-fs `stat` (milliseconds)
  (`source/actions.ts:73-76`). Rust `Metadata::modified` gives nanoseconds; compare at the same
  resolution, or the first autosave after the cutover reports a false disk change.
- T12. **Recovery v1→v2 cleared the stores** (`idb.ts:34-37`): rows in the owner's data are all
  v2 shape with `formatVersion: 1`.

## Open questions for the owner

1. Bridge release with an export (recommended), or should the Rust app try to read WebKit's
   IndexedDB itself?
2. Recovery and drafts as plain files in `~/Library/Application Support/engineer.badry.pairdraw/`
   (recommended), or one SQLite file?
3. Keep the three identity rules (T2) exactly, or make backups also match symlinked spellings?
4. Keep "nothing expires" (T1), or add a cleanup (for example 30 days) as a new rule?
5. Sweep leftover `.tmp` files from killed saves (T7), or keep today's behaviour?
6. Will the Rust app be signed with a real Developer ID? That decides whether keychain prompts
   appear once now and never again after updates.

## Sources

- Pairdraw at `003ed1ce49` (paths and lines above).
- Rust std 1.99.1 source, `library/std/src/sys/fs/unix.rs:1263-1285` (`F_FULLFSYNC`).
- tempfile 3.27.0 source (`src/file/mod.rs` `persist` docs; `src/file/imp/windows.rs:95-115`).
- atomic-write-file 0.3.1, https://docs.rs/atomic-write-file/0.3.1/atomic_write_file/ (fetched 2026-12-09).
- tauri-plugin-fs 2.6.0 source (`Cargo.toml:80-90`, `src/watcher.rs`, `permissions/deny-webview-data.toml`).
- notify 8.2.0 source (`Cargo.toml:69-71`); notify-debouncer-full 0.6.0.
- wry 0.57.0 source, `src/wkwebview/mod.rs:234-244`.
- WebKit `main` (fetched 2026-12-09): `Source/WebKit/UIProcess/WebsiteData/Cocoa/WebsiteDataStoreCocoa.mm`,
  `Source/WebKit/NetworkProcess/storage/NetworkStorageManager.cpp`,
  `Source/WebKit/NetworkProcess/storage/OriginStorageManager.cpp`,
  `Source/WebCore/Modules/indexeddb/server/SQLiteIDBBackingStore.cpp`,
  `Source/WebCore/bindings/js/SerializedScriptValue.cpp` — https://github.com/WebKit/WebKit.
- Microsoft Learn, ReplaceFileW (updated 2025-07-01),
  https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew.
- keyring 4.1.6 (`desktop/Cargo.lock`); rusqlite 0.43.0 (local registry, not used).

DONE
