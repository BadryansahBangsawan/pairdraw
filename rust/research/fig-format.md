# `.fig` / Kiwi / `.pen` byte compatibility in Rust

Researched 2026-12-09 against the TS reference `003ed1ce49` (worktree `rust/rewrite`). Paths are
repository-relative. Experiments ran in a scratch directory outside the worktree, on bytes pulled
read-only from `tests/fixtures/*.fig`.

## Question

How can a Rust Pairdraw read and write `.fig` (ZIP + `fig-kiwi` container + Kiwi message), the
Figma clipboard payload, and `.pen` (JSON) so that files stay compatible with Figma and with
today's Pairdraw? Which crates, and what should "byte-compatible" mean as the equivalence bar?

## Verdict

1. **Kiwi: write our own small runtime-schema codec crate (~800 lines). Do not depend on
   `kiwi-schema`.** Pairdraw has to parse the schema at run time: every `.fig` and clipboard
   payload carries its own schema, and saves encode with the opened file's schema
   (`packages/core/src/io/formats/fig/export/setup.ts:346-365`). `kiwi-schema` 0.2.1 (evanw, last
   release 2023-09-03) has the right wire rules, but it lacks a text-schema parser, rejects unknown
   enum values, decodes `byte[]` into one `Value` per byte, uses a `HashMap` per message, and
   pre-allocates untrusted array lengths. Port `packages/kiwi/src/schema-runtime/{bb,interpreter,parser,binary}.ts`
   instead, and use `kiwi-schema`'s tests as a second oracle. Confidence: high.
2. **zstd: `zstd = "0.13.3"` (libzstd 1.5.7 through `zstd-sys 2.0.16+zstd.1.5.7`), using the
   one-shot `zstd::bulk::compress(data, level)`.** In my test it gives **byte-identical** output
   to Bun's `zstdCompressSync` and to `@hpcc-js/wasm-zstd` 1.16.2 at levels 3 and 9, on a 35 KB
   and a 46.9 MB message. The streaming `zstd::Encoder` that desktop uses today does not: it
   matches on 35 KB but differs on 46.9 MB. Do not use `ruzstd` for writing (its docs list only
   levels "Uncompressed" and "Fastest" as implemented). Confidence: high (measured).
3. **Deflate: `flate2 = "1.1"` on its default `miniz_oxide` backend.** No Rust crate reproduces
   fflate's deflate bytes, and none needs to. Pairdraw's fflate level 6, miniz_oxide 6, zlib 6 and
   9, and Figma's own encoder all gave different bytes for the same schema. Only the inflated
   bytes have to match. Confidence: high (measured).
4. **ZIP: `zip` (desktop pins 2.4.2; latest is 9.9.0), with explicit per-entry options: Stored
   for everything except `meta.json` and `fonts.json`, which are Deflated (what fflate and Figma
   write). Set a fixed `last_modified_time`.** Read archives through a memory-mapped file
   (`memmap2` 0.9) and the central directory, as `packages/fig/src/zip.ts` does. Confidence: medium-high.
5. **`.pen`: `serde_json = "1.0"` with the default `BTreeMap` map (no `preserve_order`), plus a
   custom number formatter based on `ryu-js` 1.0.4** (ECMAScript `Number::toString`), a
   JS-compatible `toFixed(3)`, and V8's key order for integer-like keys. Default serde_json number
   output differs from `JSON.stringify` (`100.0` vs `100`, `-0.0` vs `0`, `1e+20` vs
   `100000000000000000000`, `1e-6` vs `0.000001`). Confidence: high (measured).
6. **Equivalence bar (proposed):** byte-identical for `.pen` text, the Kiwi message (the
   uncompressed `dataRaw` and the schema bytes), the `fig-kiwi` framing, and an unchanged archive
   saved as is. Decoded-equal for compressed chunks and the ZIP container: same entry names,
   order, compression method and decompressed bytes. "Figma opens it" stays a manual acceptance
   check. Today's code meets no stronger bar: Pairdraw's own two save paths already write
   different ZIP and zstd bytes for the same document (evidence in §2 and §3).

## Evidence

### 1. Kiwi wire format and existing Rust crates

**Rules Pairdraw implements** (`packages/kiwi/src/schema-runtime/bb.ts`), the same as evanw/kiwi
(README native types: int/uint varint ≤5 bytes, int64/uint64 ≤9 bytes, float "normally 4 bytes
but zero uses 1 byte" and "denormal numbers become zero", string "UTF-8 null-terminated";
https://github.com/evanw/kiwi, fetched 2026-12-09):

| Item | Rule | Pairdraw | kiwi-schema 0.2.1 |
|---|---|---|---|
| uint | LEB128, at most 5 bytes; bits past 32 dropped | `bb.ts:92-116`, write `:215-222` | `lib.rs:107-121`, write `:483-497`: same |
| int | zigzag over uint | `bb.ts:118-121`, `:224-227` | `lib.rs:96-103`, `:478-480`: same |
| int64/uint64 | LEB128, 9th byte carries 8 bits | `bb.ts:123-143`, `:229-252` | `lib.rs:169-195`, `:528-541`: same |
| float | f32 bits rotated left 9 (exponent first), 4 bytes LE; exponent 0 → one `0` byte | `bb.ts:74-90`, `:190-213` | `lib.rs:126-148`, `:499-519`: same |
| string | UTF-8 + NUL; NUL inside throws; lone surrogate → U+FFFD | `bb.ts:254-298` | `lib.rs:522-525` (Rust `&str` cannot hold lone surrogates) |
| byte[] | varuint length + raw bytes | `bb.ts:60-66` | as `Array(Vec<Value::Byte>)` per byte, `lib.rs:1405-1418` |
| struct | every field in declaration order, no tags | `interpreter.ts:342-344`, `:430-441` | `lib.rs:1376-1384`: same |
| message | `(fieldId, value)*` in **schema declaration order**, terminated by `0` | `interpreter.ts:430-443` | `lib.rs:1457-1466`: same order |
| enum | varuint value | `interpreter.ts:275-276`, `:401-409` | `lib.rs:1366-1374` |
| binary schema | count; per def name, kind byte, fields (name, varint type, array byte, varuint id) | `binary.ts:7-60` | `Schema::decode`, `lib.rs:998` |

Pairdraw does several things the crate does not:
- It parses the **text** schema (`fig/schema/fig.kiwi`, 5,628 lines, 606 definitions) at run time
  (`packages/kiwi/src/fig/schema.ts:1-7`, `schema-runtime/parser.ts`). The crate only decodes
  binary schemas; its Rust example converts text with `kiwic --binary` first
  (https://github.com/evanw/kiwi/blob/master/examples/rust.md).
- **Header decoding**: only the named fields are read, and the rest stay as bytes until
  `decodeWhole` (`interpreter.ts:36-41`, `:128-145`, `:346-357`). The lazy page loading and the
  patch path depend on it.
- It refuses an array whose declared length exceeds the remaining bytes, before allocating
  (`interpreter.ts:155-169`). The crate calls `Vec::with_capacity(len)` on the untrusted length
  (`lib.rs:1412`).
- An unknown enum value decodes as `undefined`, so the field disappears
  (`interpreter.ts:276`). The crate returns `Err` (`lib.rs:1366-1374`).
- `[deprecated]` fields are skipped on decode and encode (`interpreter.ts:336`, `:433`). The
  shipped `fig.kiwi` has none, so this matters only for test schemas.

Crate status: `kiwi-schema` 0.2.1, updated 2023-09-03, repository evanw/kiwi (crates.io API,
2026-12-09). No Figma-specific Rust `.fig` reader turned up on crates.io (`fig-kiwi` does not
exist). A wider search was not done: **not verified**.

Codegen is ruled out: `exportSchema` encodes with the **opened file's** schema, because "Figma's
schema has more types and fields than ours"
(`packages/core/src/io/formats/fig/export/setup.ts:346-365`), and the patch path builds a codec
from each archive (`packages/fig/src/record-patch/index.ts:467-469`). The fixtures already carry
two schemas: 61,395 bytes raw (material3, nuxtui) and 74,549 bytes (slots, fig-kiwi version 106).

### 2. Compression

**What Pairdraw writes today:**
- Data chunk, full save in browser/CLI: zstd at the document's level (3/9/19 for
  fast/smaller/smallest, `packages/core/src/io/formats/fig/compression.ts:9-13`), through Bun
  `zstdCompressSync` or `@hpcc-js/wasm-zstd` 1.16.2 (`packages/kiwi/src/fig/container.ts:89-95`).
- Data chunk, full save on desktop: Rust `zstd::Encoder` streaming, `include_contentsize(true)`
  and pledged size (`desktop/src/files/fig.rs:156-171`; lockfile `zstd 0.13.3`,
  `zstd-sys 2.0.16+zstd.1.5.7`).
- Clipboard and other writers that cannot wait: Bun zstd at its default level, otherwise fflate
  `deflateSync` (`container.ts:55-60`). Inside the Tauri webview there is no `Bun`, so the
  clipboard writes deflate.
- Schema chunk: fflate `deflateSync` at its default level 6, raw deflate
  (`export/setup.ts:364`, `clipboard/encode.ts:29`; fflate 0.8.3 `esm/index.mjs:830` defaults
  the level to 6). A file opened from Figma keeps its original deflated schema bytes
  (`setup.ts:357-361`).
- The one hard requirement: "Figma rejects zstd frames that do not declare their decompressed
  size" (`fig.rs:160`, `container.ts:86-87`, asserted by `packages/kiwi/tests/container.test.ts:100-119`).

**Measured** (scratch copies of `slots.fig` and `material3.fig` chunks; Bun 1.4.2 reports zstd
commit `f8745da6`; hpcc reports 1.5.7):

| Encoder | 35,745 B message, L3 / L9 | 46,866,875 B message, L3 / L9 |
|---|---|---|
| Bun `zstdCompressSync` (and its default, which equals L3) | 11,978 / 10,461 | 4,470,145 / 4,007,985 |
| `@hpcc-js/wasm-zstd` `compress` | identical to Bun | identical to Bun |
| Rust `zstd::bulk::compress` 0.13.3 | **identical to Bun** | **identical to Bun** |
| Rust `zstd::Encoder` streaming + pledged size (desktop today) | identical | **differs**: 4,545,859 / 4,067,330 |
| Figma's original chunk | 11,105 | 4,560,463 |

Frame descriptor: Bun and `bulk` write `0x80` for the large input (4-byte content size), and
`0x60` (single segment) for the small one. All declare the content size.

Deflate of the 61,395 B schema: fflate 6 → 25,669 B; miniz_oxide 0.8.9 level 6 (direct and
through flate2 1.1.9) → 24,916 B; Python zlib raw 6 → 24,949 B, 9 → 24,907 B; Figma → 24,892 B.
All differ from each other. I did not try zlib-rs as a flate2 backend: **not verified**, but it
follows zlib's algorithm, not fflate's.

`ruzstd` 0.9.1: `CompressionLevel::Default/Better/Best` are marked "UNIMPLEMENTED"; only
`Uncompressed` and `Fastest` (~level 1) work
(https://docs.rs/ruzstd/0.9.1/ruzstd/encoding/enum.CompressionLevel.html). It is fine as a
pure-Rust decoder, but cannot match level 3/9/19 output.

**Is byte-identical compressed output required?** No test asserts it. The tests assert a
round trip, a declared content size, and that size shrinks with the level
(`container.test.ts:100-119`). Merges are compared as decoded messages
(`packages/fig/tests/record-patch/index.test.ts:157-199`, `expect(spliced).toEqual(merged)`).
The one byte-equality test is "an unchanged opened document saves as the opened bytes"
(`tests/engine/io/fig/import/lazy-pages.test.ts:40-54`). It holds because `exportFigFile`
returns the original archive untouched (`packages/core/src/io/formats/fig/export/index.ts:112-133`).

### 3. ZIP container

**What Figma writes** (central directory of all six fixture `.fig` files): first entry
`canvas.fig`, then `thumbnail.png`, `meta.json`, a directory entry `images/`, then images.
Methods: everything **Stored** except `meta.json`, which is **Deflated** (nuxtui: 750 entries,
749 stored + 1 deflated). Flags `0x0808` (data descriptor + UTF-8), creator Unix, extract
version 20, a 45-byte extra field (`0x5455` extended timestamp + `0x000a` NTFS times).
fig-kiwi versions 101 and 106.

**What Pairdraw writes:**
- Browser/CLI full save and **every patched save, desktop included**: fflate `zipSync` with
  `canvas.fig`, `thumbnail.png`, images and fonts at `level: 0` (Stored), and `meta.json` and
  `fonts.json` at the default level (Deflated, level 6) (`packages/fig/src/archive.ts:282-302`;
  patch path `record-patch/index.ts:545-575` → `core/src/kiwi/fig/session/archive/access.ts:60`).
  The timestamp is `Date.now()` in **local time** (fflate 0.8.3 `esm/index.mjs:1902-1905`), so
  output changes with wall clock and time zone. No ZIP64.
- Desktop full save: Rust `zip` 2.4.2 with `default-features = false`, **every entry Stored,
  `meta.json` included** (`desktop/src/files/fig.rs:184-200`, `desktop/Cargo.toml:40`). Without
  the `time` feature the timestamp is fixed at 1980-01-01 (`zip-2.4.2/src/types.rs:137-147`,
  `write.rs:557-561`).
- No `images/` directory entry in either writer.

So the same document already saves to different ZIP bytes depending on the path. Byte identity
of the container has never been a contract.

**Reading:** Pairdraw reads the central directory, refuses anything other than Stored/Deflated,
and checks every entry's CRC-32 and bomb limits (`packages/fig/src/zip.ts:38-85`, `:103-109`,
`:148-182`, `:189-225`). It uses 32-bit sizes only, so no ZIP64 read support.

Crates (crates.io API, 2026-12-09): `zip` 9.9.0 ("reading and writing"); `rc-zip` 5.4.1 ("an
I/O-agnostic implementation", reading-focused; writer not verified); `async_zip` 0.0.19
(pre-1.0). `zip` is already in the desktop tree and is the only mature writer.

### 4. Patch path (`record-patch`)

`patchFigMessage` (`packages/fig/src/record-patch/index.ts:499-542`) scans the message
(`:416-465`) and keeps every top-level field other than `nodeChanges`/`blobs` as raw byte
slices. It keeps each record as a byte slice plus a decoded header (id, parent, type,
parentIndex), decodes only the records an edit touched, merges fields with `{...record, ...set}`
minus `unset` (`record-patch/fields.ts`), re-encodes only those records, and splices
`varuint(fieldId) varuint(count) bytes…` back in the original field order. Untouched records
are copied byte for byte. A changed record is written in schema field order, which loses
Figma's original field order inside it.

For Rust this means:
- Keep the decompressed message as one owned buffer (`Vec<u8>` or `Bytes`), and represent
  records as `(Range<usize>, header)`. Never build a full value tree for a large file.
- The codec needs `skip(field)` and `read_header(def, kept_fields)` that are exactly as
  strict as the TS ones (`interpreter.ts:291-333`), or scans will land on different offsets.
- A record decoded for patching needs an **ordered, lossless** value type (unknown fields can't
  exist, since the schema comes from the file, but enum values outside the schema can; see traps).
- Re-encoding must follow schema declaration order, which `kiwi-schema` also does (`lib.rs:1457-1466`).

### 5. Figma clipboard HTML

Encode (`packages/fig/src/clipboard/encode.ts:12-34`): a `fig-kiwi` container from the
**Pairdraw** schema (fflate-deflated) plus a message (`type NODE_CHANGES`, `pasteFileKey
'pairdraw'`, …), compressed with the default compressor (§2), then Base64 (`js-base64`
`fromUint8Array`). It is wrapped as
`<meta charset='utf-8'><span data-metadata="<!--(figmeta)…(/figmeta)-->"></span><span data-buffer="<!--(figma)…(/figma)-->"></span>`.
The meta is `encode(JSON.stringify({fileKey, pasteID, dataType:'scene'}))`.

Decode (`clipboard/import.ts`): two **regexes**, not an HTML parser:
`/\(figmeta\)(.*?)\(\/figmeta\)/` (no `s` flag) and `/\(figma\)(.*?)\(\/figma\)/s`. Base64 is
checked with `js-base64` `isValid`, which strips whitespace, makes padding optional, and accepts
the URL-safe alphabet (js-base64 3.9.3 `base64.mjs:209-214`, `:198`). The decoder then reads the
schema from chunk 0 and decompresses chunk 1, deflate or zstd.

Rust: the `regex` crate (lazy `.*?` and `(?s)` work) and `base64` 0.22. Note that
`base64::engine::general_purpose::STANDARD` is **stricter** than js-base64. Strip whitespace, map
`-_` to `+/`, and decode with `DecodePaddingMode::Indifferent` to accept the same inputs.

### 6. `.pen`

Write: `JSON.stringify(sortKeys(document), null, 2) + "\n"`
(`packages/pen/src/write.ts:1161-1163`). `sortKeys` sorts by code point (`write.ts:1022-1033`;
test `packages/pen/tests/writer.test.ts:327-338`). Numbers pass through
`rounded = Number(value.toFixed(3))`, with non-finite → 0 (`write.ts:174-176`), and
`snapCoordinate` (`write.ts:170-172`). Read: comments stripped, then `JSON.parse` + Valibot
(`packages/pen/src/schema.ts:440-445`). Tests require a **text fixed point** (write → read →
write gives identical text, `writer.test.ts:76-83`), sorted 2-space output with one trailing
newline (`:66-74`).

serde_json: the default `Map` is a `BTreeMap` (`serde_json-1.0.151/src/map.rs:3`). `String`
order is UTF-8 byte order, which equals code-point order, so **`preserve_order` would be
wrong**. Sorted output comes for free. The pretty printer indents with 2 spaces. Floats go
through `ryu`. Measured with serde_json 1.0.151 vs Bun 1.4.2:

| Value | `JSON.stringify` | serde_json (`f64`) |
|---|---|---|
| `1`, `100` | `1`, `100` | `1.0`, `100.0` |
| `-0` | `0` | `-0.0` |
| `1e20` | `100000000000000000000` | `1e+20` |
| `1.2345678901234568e20` | `123456789012345680000` | `1.2345678901234568e+20` |
| `1e-6` | `0.000001` | `1e-6` |
| `1e-7`, `1e21`, `0.1+0.2`, `5e-324`, `1.5e300` | same in both | same in both |

`ryu-js` 1.0.4 ("ECMAScript compliant", boa-dev, crates.io 2026-12-09) implements
`Number::prototype::toString`. Plug it into a `serde_json::ser::Formatter::write_f64` override,
and print integral values the way JS does. **Not yet tested** against the table above.

## Semantic traps for the port

1. **Enum values the schema does not name vanish.** TS decodes them as `undefined`
   (`packages/kiwi/src/schema-runtime/interpreter.ts:276`), so a re-encoded record drops the field.
   A strict Rust codec would fail the whole file instead. Match TS (drop) or decide otherwise.
2. **Floats are f32 on the wire.** `-0`, `NaN` with exponent 0, and denormals encode as one `0`
   byte (`bb.ts:200-204`). A recorded TS value is the exact f32 widened to f64. Rust must store
   `f32` and widen the same way, and must not round-trip through decimal text.
3. **int64/uint64 decode as JS `BigInt`, uint as an unsigned `>>> 0` number, enum as its
   name.** Recorded JSON cases need a fixed rendering for these
   (`interpreter.ts:263-276`; schema uses int64/uint64 at `fig.kiwi:2545`, `:2655`, `:4308`, …).
4. **Message field order is schema declaration order, not field-id order or insertion order**
   (`interpreter.ts:432`). A Rust encoder that iterates a `HashMap` or sorts by id gives other bytes.
5. **Strings**: a lone surrogate is written as U+FFFD (`bb.ts:257-270`, test
   `packages/kiwi/tests/schema-runtime.test.ts:46-60`), NUL throws, and decoding uses
   `TextDecoder` replacement. Rust strings are valid UTF-8, so the surrogate case only arises at
   the JS boundary. `String::from_utf8_lossy` replacement granularity vs `TextDecoder` is
   **not verified**.
6. **Strictness must match exactly**: an unknown field id throws (`interpreter.ts:354`),
   truncation throws (`bb.ts:10-12`), and an over-long array throws before allocating
   (`interpreter.ts:161-169`). Error message text appears in CLI output, so record it.
7. **zstd: use `bulk::compress`, not the streaming `Encoder`**, if compressed bytes should
   match TS on large documents (measured in §2). Desktop full saves already differ from
   browser/CLI saves today (`desktop/src/files/fig.rs:161-171`).
8. **Deflate bytes differ from fflate in every Rust backend.** Compare schema chunks after
   inflating, and keep an opened file's `figSchemaDeflated` verbatim
   (`export/setup.ts:357-361`), as TS does.
9. **ZIP timestamps**: fflate writes local wall-clock time (`fflate esm/index.mjs:1902`), Rust
   `zip` writes 1980-01-01 unless `time` is on. Normalize the DOS date/time in recorded cases.
   Entry order is insertion order in both (`archive.ts:291-301`).
10. **ZIP method for `meta.json`**: fflate and Figma deflate it, desktop Rust stores it
    (`fig.rs:198`). Pick one; I recommend Deflated, as Figma does.
11. **`meta.json` content**: key order is fixed by object literal order, and colour channels are
    `Math.fround` values printed by `JSON.stringify` (`packages/fig/src/archive.ts:231-249`). In
    Rust, widen the f32 to f64 and use a JS-compatible float formatter, not `f32` `Display`.
    `exported_at` is `toISOString()` (millisecond precision, `Z`).
12. **`renameFigArchive` re-zips** the whole archive, spreading `meta.json` keys in their stored
    order (`archive.ts:265-280`). Here `preserve_order` (indexmap) **is** needed, unlike `.pen`.
13. **`.pen` `toFixed(3)` rounds exact ties half-up; Rust `{:.3}` rounds them half-to-even.**
    Measured: `0.0625` → JS `0.063`, Rust `0.062`; `2.0625` → `2.063` vs `2.062`
    (`packages/pen/src/write.ts:175`). `-0.0004` → JS `-0.000` → `Number` → `-0` →
    `JSON.stringify` `0`.
14. **Integer-like object keys**: V8 enumerates them first in numeric order, whatever the sort,
    so `{"b","10","9","a"}` prints as `"9","10","b","a"` (measured). A `BTreeMap` gives
    `"10","9","a","b"`. This applies to any `.pen` map keyed by numeric-looking ids
    (`write.ts:1026-1030`).
15. **serde_json number output** differs from `JSON.stringify` (§6 table). Non-finite numbers:
    TS writes 0 (`write.ts:175`), while serde_json writes `null` for a non-finite `f64` (`ser.rs:1022`).
16. **Clipboard Base64 leniency** (js-base64 `isValid`/`toUint8Array`) is wider than the `base64`
    crate's standard engine. The meta regex is single-line, the buffer regex is not
    (`clipboard/import.ts:31-33`).
17. **Clipboard compression depends on the runtime**: zstd in Bun, deflate in the webview
    (`container.ts:59-60`). Record clipboard cases decoded, not as Base64 text.
18. **Limits**: data chunk ≤1 GiB, and past 64 MiB at most 200× expansion
    (`container.ts:123-127`). Archive ≤100,000 entries, ≤1 GiB per entry, ≤2 GiB total
    (`zip.ts:103-109`). The zstd declared-size pre-check is `container.ts:220-264`. Error
    strings appear in outputs.

## Large files (measured read-only)

| Fixture | Archive | Entries | `canvas.fig` | Data chunk (zstd) | Raw Kiwi message | Ratio |
|---|---|---|---|---|---|---|
| nuxtui.fig | 85.7 MB | 750 | 16.8 MB | 16,768,481 B | **240,414,523 B** | 14.3× |
| material3.fig | 57.3 MB | 93 | 4.6 MB | 4,560,463 B | 46,866,875 B | 10.3× |

Python's libzstd decoded nuxtui's chunk in 0.08 s. Images make up the rest of the archive and
are Stored, so they can be served as slices of a memory map with no copy. A Rust reader should:
mmap the archive (`memmap2`); read the central directory; borrow Stored entries and inflate only
`meta.json`; decompress the data chunk once into one 240 MB buffer (the declared frame size allows
exact pre-allocation); index records as byte ranges with headers; and decode pages lazily, as the
TS reader does. A fully owned value tree for 240 MB of Kiwi would cost several times that in
heap. Rust peak memory was **not measured**.

## Open questions for the owner

Answered: 1 by ADR-014 (identical content, compared after decoding); 2 and 3 by ADR-039
(Deflated `meta.json`; an unknown enum value decodes as absent, as in TS).

1. Equivalence bar for `.fig`: (a) byte-identical Kiwi message, schema bytes, framing and `.pen`
   text, with compressed chunks and ZIP compared after decoding (recommended); (b) also
   byte-identical zstd (feasible with `bulk::compress`, but forbids the streaming encoder and
   ties us to libzstd 1.5.7); or (c) only "decodes to the same message".
2. `meta.json` in the ZIP: Deflated (Figma's and today's browser/patch path, recommended) or
   Stored (today's desktop full save)?
3. Enum values the schema does not name: keep TS's silent drop (port the bug as is) or keep them
   as numbers so a resave doesn't lose them?
4. Should Figma acceptance ("Figma opens the saved file") be a manual checkpoint gate for each
   `.fig` writer milestone? It cannot be automated offline.

## Sources

- Pairdraw at `003ed1ce49`: `packages/kiwi/src/schema-runtime/{bb,interpreter,binary,parser}.ts`,
  `packages/kiwi/src/fig/{container,codec,protocol,schema}.ts`, `packages/kiwi/src/fig/schema/fig.kiwi`,
  `packages/fig/src/{zip,archive}.ts`, `packages/fig/src/record-patch/{index,fields}.ts`,
  `packages/fig/src/clipboard/{encode,import}.ts`, `packages/core/src/io/formats/fig/{compression.ts,export/index.ts,export/setup.ts,export/patch/index.ts}`,
  `desktop/src/files/fig.rs`, `desktop/Cargo.toml`, `desktop/Cargo.lock`, `packages/pen/src/{write,schema}.ts`;
  tests `packages/kiwi/tests/{container,schema-runtime,compiled-schema}.test.ts`,
  `packages/fig/tests/record-patch/index.test.ts`, `tests/engine/io/fig/import/lazy-pages.test.ts`,
  `packages/pen/tests/writer.test.ts`.
- fflate 0.8.3 `node_modules/fflate/esm/index.mjs` (lines 830, 1893-1925, 2311-2348); js-base64 3.9.3 `base64.mjs:193-214`.
- evanw/kiwi README and `examples/rust.md`, https://github.com/evanw/kiwi (fetched 2026-12-09).
- `kiwi-schema` 0.2.1 source (crate tarball from static.crates.io), `src/lib.rs`.
- `zip` 2.4.2 source (`src/types.rs:137-147`, `src/write.rs:557-571`) from the local cargo registry.
- `serde_json` 1.0.151 source (`src/map.rs:3`, `src/ser.rs:1022`).
- ruzstd 0.9.1 docs: https://docs.rs/ruzstd/0.9.1/ruzstd/encoding/enum.CompressionLevel.html
- crates.io API (2026-12-09) for current versions: kiwi-schema 0.2.1, ruzstd 0.9.1, zip 9.9.0,
  rc-zip 5.4.1, async_zip 0.0.19, zstd 0.14.5, flate2 1.1.11, zlib-rs 0.6.9, serde_json 1.0.157,
  base64 0.23.1, ryu-js 1.0.4, memmap2 0.9.12.
- Own measurements (scratch, now deleted): Bun 1.4.2 + `@hpcc-js/wasm-zstd` 1.16.2 vs a Rust
  probe (zstd 0.13.3, flate2 1.1.9, miniz_oxide 0.8.9, serde_json 1.0.151, toolchain 1.99.1) on
  chunks extracted from `tests/fixtures/slots.fig` and `material3.fig`; Python 3.14 `zipfile` /
  `compression.zstd` for headers and sizes.

DONE
