// Loads the native module built by `rust-anything build`.
const native = require('./core_vector_rs.node')

// Structured values cross as JSON text. JSON has no `undefined`, NaN, -0, bigint, Date, Map, Set
// or bytes, and Rust strings no lone surrogates: those travel as one-key marker objects
// (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$map": [[k, v]]}`, `{"$bytes": [...]}`, ...),
// the same markers recordings use. Plain marker-shaped objects are escaped under `$object`.
const MARKERS = ['$undefined', '$utf16', '$num', '$bigint', '$date', '$bytes', '$buffer', '$map', '$set', '$object']
const single = (v, key) => Object.keys(v).length === 1 && key in v
const looksLikeMarker = v => {
  const keys = Object.keys(v)
  return keys.length === 1 && MARKERS.includes(keys[0])
}
const enc = (v, key = '', skipToJson = false) => {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'number') return Number.isFinite(v) && !Object.is(v, -0) ? v : { $num: Object.is(v, -0) ? '-0' : String(v) }
  if (typeof v === 'string' && !v.isWellFormed()) return { $utf16: Array.from({ length: v.length }, (_, i) => v.charCodeAt(i)) }
  if (v === null || typeof v !== 'object') return v
  if (Array.isArray(v)) return v.map((x, i) => enc(x, String(i)))
  if (v instanceof Date) return { $date: Number.isNaN(v.getTime()) ? 'Invalid' : v.toISOString() }
  if (typeof Buffer !== 'undefined' && Buffer.isBuffer(v)) return { $buffer: Array.from(v) }
  if (v instanceof Uint8Array) return { $bytes: Array.from(v) }
  if (v instanceof Map) return { $map: [...v].map(([k, x]) => [enc(k), enc(x)]) }
  if (v instanceof Set) return { $set: [...v].map(x => enc(x)) }
  if (!skipToJson && typeof v.toJSON === 'function') return enc(v.toJSON(key), key, true)
  const plain = Object.fromEntries(
    Object.entries(v)
      .filter(([, x]) => typeof x !== 'function')
      .map(([k, x]) => [k, enc(x, k)])
  )
  return looksLikeMarker(plain) ? { $object: plain } : plain
}
const encode = v => JSON.stringify(enc(v))
const revive = v => Array.isArray(v) ? v.map(revive)
  : v !== null && typeof v === 'object'
    ? (single(v, '$object') && v.$object !== null && typeof v.$object === 'object' && !Array.isArray(v.$object)
        ? Object.fromEntries(Object.entries(v.$object).map(([k, x]) => [k, revive(x)]))
      : single(v, '$undefined') ? undefined
      : single(v, '$utf16') ? fromUnits(v.$utf16)
      : single(v, '$num') ? Number(v.$num)
      : single(v, '$bigint') ? BigInt(v.$bigint)
      : single(v, '$date') ? new Date(v.$date)
      : single(v, '$bytes') ? Uint8Array.from(v.$bytes)
      : single(v, '$buffer') ? Buffer.from(v.$buffer)
      : single(v, '$map') ? new Map(v.$map.map(([k, x]) => [revive(k), revive(x)]))
      : single(v, '$set') ? new Set(v.$set.map(revive))
      : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, revive(x)])))
    : v
// Most results carry no marker: skip the walk unless the text has one.
const decode = text => {
  const value = JSON.parse(text)
  return text.includes('"$') ? revive(value) : value
}
const fromUnits = (units) => {
  let out = ''
  for (let i = 0; i < units.length; i += 8192)
    out += String.fromCharCode.apply(null, Array.prototype.slice.call(units, i, i + 8192))
  return out
}

module.exports = { ...native }
const specs = {
  bendSegment: [[1, 1, 1, 1, 1], 'json', false],
  splitSegmentAt: [[1, 1, 1], 'json', false],
  removeVertex: [[1, 1], 'json', false],
  deleteVertex: [[1, 1], 'json', false],
  mirrorHandle: [[1, 1, 1], 'json', false],
  findOppositeHandle: [[1, 1, 1], 'json', false],
  findAllHandles: [[1, 1], 'json', false],
  fitCircleArc: [[1], 'json', false],
  isClosedThinCrescent: [[1], 'json', false],
  findConnectedComponents: [[1], 'json', false],
  extractSubNetwork: [[1, 1], 'json', false],
  isOpenVectorNetwork: [[1], 'json', false],
  evalCubic: [[1, 1, 1, 1, 1, 1, 1, 1, 1], 'json', false],
  splitCubicAt: [[1, 1, 1, 1, 1], 'json', false],
  segmentToAbsolute: [[1, 1], 'json', false],
  isLineSegment: [[1], 'json', false],
  cubicExtrema: [[1, 1, 1, 1], 'json', false],
  computeAccurateBounds: [[1], 'json', false],
  nearestPointOnCubic: [[1, 1, 1, 1, 1, 1, 1], 'json', false],
  nearestPointOnNetwork: [[1, 1, 1, 1], 'json', false],
  cutAtVertex: [[1, 1], 'json', false],
  breakAtVertex: [[1, 1], 'json', false],
  cutSegmentAt: [[1, 1, 1], 'json', false],
  joinEndpoints: [[1, 1, 1, 1], 'json', false],
  straightenSegment: [[1, 1], 'json', false],
  isSmoothVertex: [[1, 1], 'json', false],
  toggleVertexSmooth: [[1, 1], 'json', false],
  regenerateFillGeometry: [[1, 1, 1], 'json', false],
  simplifyFreehand: [[1, 1, 1], 'json', false],
  freehandNetwork: [[1, 1], 'json', false],
  vectorHandleId: [[1, 1], 'json', false],
  vectorHandleParts: [[1], 'json', false],
  findChainStart: [[1, 1], 'json', false],
  buildChains: [[1], 'json', false],
  strokeRuns: [[1], 'json', false],
  transformBoxPoints: [[1, 1, 1], 'json', false],
  vectorPointsBox: [[1, 1], 'json', false],
  boxCorners: [[1, 1], 'json', false],
  rotationAbout: [[1, 1, 1, 1], 'json', false],
  rotateBoxMatrix: [[1, 1], 'json', false],
  transformVectorPoints: [[1, 1, 1], 'json', false],
  scalesBox: [[1, 1], 'json', false],
  scaleBoxMatrix: [[1, 1, 1, 1], 'json', false],
  deleteVectorParts: [[1, 1, 1], 'json', false],
  duplicateVectorParts: [[1, 1, 1], 'json', false],
  rebaseVectorNetwork: [[1, 1], 'json', false],
  regionAtPoint: [[1, 1, 1], 'json', false],
  regionVertexIndices: [[1, 1], 'json', false],
  regionHatchPeriod: [[1], 'json', false],
  remapRegions: [[1, 1], 'json', false],
  reindexRegionLoops: [[1, 1, 1, 1], 'json', false],
}
const classes = {

}
const convert = result => result === 'json' ? decode : result === 'units' ? fromUnits : x => x
// An omitted structured argument is `undefined`, not a missing value.
const prepare = (a, structured) => Array.from({ length: Math.max(a.length, structured.length) }, (_, i) => structured[i] ? encode(a[i]) : a[i])
// Functions: [structured arguments, result kind, async].
for (const [name, [structured, result, isAsync]] of Object.entries(specs)) {
  const call = native[name]
  const out = convert(result)
  module.exports[name] = isAsync
    ? async (...a) => out(await call(...prepare(a, structured)))
    : (...a) => out(call(...prepare(a, structured)))
}
// Classes: a JS class around the native one, converting arguments and results.
const INNER = Symbol('native')
for (const [name, [ctor, methods]] of Object.entries(classes)) {
  const Native = native[name]
  const Wrapped = { [name]: class { constructor(...a) { this[INNER] = new Native(...prepare(a, ctor)) } } }[name]
  for (const [method, [structured, result]] of Object.entries(methods)) {
    const out = convert(result)
    Wrapped.prototype[method] = function (...a) { return out(this[INNER][method](...prepare(a, structured))) }
  }
  module.exports[name] = Wrapped
}
const effects = {

}
const kindOf = v => Array.isArray(v) ? 'array' : v instanceof Map ? 'map' : v instanceof Set ? 'set'
  : v instanceof Date ? 'date' : ArrayBuffer.isView(v) ? 'typed'
  : v !== null && typeof v === 'object' ? 'object' : 'value'
const merge = (old, fresh) => kindOf(old) !== 'value' && kindOf(old) === kindOf(fresh) && copyBack(old, fresh) ? old : fresh
const copyBack = (target, source) => {
  switch (kindOf(target)) {
    case 'array':
      target.length = source.length
      for (let i = 0; i < source.length; i++) target[i] = merge(target[i], source[i])
      return true
    case 'object': {
      const keys = Object.keys(source)
      const same = Object.keys(target).length === keys.length && Object.keys(target).every((k, i) => k === keys[i])
      const old = { ...target }
      if (!same) for (const k of Object.keys(target)) delete target[k]
      for (const k of keys) target[k] = merge(old[k], source[k])
      return true
    }
    case 'map': {
      const old = new Map(target)
      target.clear()
      for (const [k, v] of source) target.set(k, merge(old.get(k), v))
      return true
    }
    case 'set':
      target.clear()
      for (const v of source) target.add(v)
      return true
    case 'date':
      target.setTime(source.getTime())
      return true
    case 'typed':
      if (target.length !== source.length) return false
      for (let i = 0; i < source.length; i++) target[i] = source[i]
      return true
  }
  return false
}
for (const [name, [structured, changed, isAsync]] of Object.entries(effects)) {
  const call = native[name]
  const finish = (a, text) => {
    const r = decode(text)
    for (const i of changed) if (r.after[i] !== undefined || String(i) in r.after) copyBack(a[i], r.after[i])
    if (r.stdout) process.stdout.write(r.stdout)
    if (r.error !== null) throw new Error(r.error)
    return r.ret
  }
  module.exports[name] = isAsync
    ? async (...a) => finish(a, await call(...prepare(a, structured)))
    : (...a) => finish(a, call(...prepare(a, structured)))
}

// The binary wire (see rust-anything's `wire.rs`): arguments are written into `wIn`, results read
// from `wOut`; both are registered with the native module once.
let wIn = new Uint8Array(1 << 16), wOut = new Uint8Array(1 << 16)
// Its own ArrayBuffer: Bun (JavaScriptCore) may relocate a small typed array whose `.buffer`
// nobody read, and Rust then reads a length of 0 and reports `wire data ended early`.
const wLen = new Uint32Array(new ArrayBuffer(8))
let iv = new DataView(wIn.buffer), ov = new DataView(wOut.buffer), at = 0, p = 0
native.rustAnythingWireInit(wIn, wOut, wLen)
const regrow = () => native.rustAnythingWireInit(wIn, wOut, wLen)
// Runs a wire function; a result larger than `wOut` is fetched once `wOut` has grown.
const wireCall = fn => {
  if (wLen[1] !== 1) regrow()
  wLen[0] = at
  const n = fn()
  if (Number.isNaN(n)) return false
  if (n === Infinity) {
    p = 0
    throw new Error(rStr())
  }
  if (n < 0) {
    wOut = new Uint8Array(Math.max(wOut.length * 2, -n))
    ov = new DataView(wOut.buffer)
    native.rustAnythingWireInit(wIn, wOut, wLen)
    native.rustAnythingWireFlush()
  }
  p = 0
  return true
}

let busy = false
const need = n => {
  if (at + n <= wIn.length) return
  const grown = new Uint8Array(Math.max(wIn.length * 2, at + n))
  grown.set(wIn)
  wIn = grown
  iv = new DataView(wIn.buffer)
  regrow()
}
const wU8 = v => { need(1); iv.setUint8(at++, v) }
const wU32 = v => { need(4); iv.setUint32(at, v, true); at += 4 }
const wF64 = v => { need(8); iv.setFloat64(at, v, true); at += 8 }
const wUnits = s => {
  need(4 + 2 * s.length)
  iv.setUint32(at, s.length, true)
  at += 4
  for (let i = 0; i < s.length; i++) { iv.setUint16(at, s.charCodeAt(i), true); at += 2 }
}
const wStr = s => { wU8(4); wUnits(s) }
const wDyn = v => {
  switch (typeof v) {
    case 'undefined': wU8(0); return true
    case 'boolean': wU8(v ? 3 : 2); return true
    case 'number': wU8(4); wF64(v); return true
    case 'string': wU8(5); wUnits(v); return true
    case 'object':
      if (v === null) { wU8(1); return true }
      if (Array.isArray(v)) {
        wU8(6); wU32(v.length)
        for (let i = 0; i < v.length; i++) if (!wDyn(v[i])) return false
        return true
      }
      if (Object.getPrototypeOf(v) !== Object.prototype && Object.getPrototypeOf(v) !== null) return false
      {
        const keys = Object.keys(v)
        wU8(7); wU32(keys.length)
        for (const k of keys) { wUnits(k); if (!wDyn(v[k])) return false }
        return true
      }
  }
  return false
}
const rU8 = () => ov.getUint8(p++)
const rU32 = () => { const v = ov.getUint32(p, true); p += 4; return v }
const rF64 = () => { const v = ov.getFloat64(p, true); p += 8; return v }
// ignoreBOM: a leading U+FEFF is part of the string, not a byte-order mark.
const utf16 = new TextDecoder('utf-16le', { ignoreBOM: true })
const rUnits = (wellFormed) => {
  const n = rU32()
  let s
  if (n > 24 && wellFormed) s = utf16.decode(wOut.subarray(p, p + 2 * n))
  else {
    s = ''
    for (let i = 0; i < n; i++) s += String.fromCharCode(ov.getUint16(p + 2 * i, true))
  }
  p += 2 * n
  return s
}
// Tag 1: a string from Rust (well-formed); 4: raw code units, lone surrogates included.
const rStr = () => rUnits(rU8() === 1)
const rDyn = () => {
  switch (rU8()) {
    case 0: return undefined
    case 1: return null
    case 2: return false
    case 3: return true
    case 4: return rF64()
    case 5: return rUnits(false)
    case 6: { const n = rU32(); const a = new Array(n); for (let i = 0; i < n; i++) a[i] = rDyn(); return a }
    case 7: { const n = rU32(); const o = {}; for (let i = 0; i < n; i++) { const k = rUnits(false); put(o, k, rDyn()) } return o }
  }
}
const put = (o, k, v) => {
  if (k === '__proto__') Object.defineProperty(o, k, { value: v, writable: true, enumerable: true, configurable: true })
  else o[k] = v
}

// `bendSegment`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.bendSegment
const call = native.bendSegmentWire
const encode = (a0, a1, a2, a3, a4) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
if (!wDyn(a4)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.bendSegment = function bendSegment (a0, a1, a2, a3, a4) {
  try {
    if (arguments.length <= 5 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `splitSegmentAt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.splitSegmentAt
const call = native.splitSegmentAtWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["y"] = v3
break
}
case 2: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeCap"] = v3
break
}
case 3: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rF64()
}
}
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["network"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["newVertexIndex"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.splitSegmentAt = function splitSegmentAt (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `removeVertex`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.removeVertex
const call = native.removeVertexWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["y"] = v3
break
}
case 2: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeCap"] = v3
break
}
case 3: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rF64()
}
}
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.removeVertex = function removeVertex (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `deleteVertex`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.deleteVertex
const call = native.deleteVertexWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["y"] = v3
break
}
case 2: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeCap"] = v3
break
}
case 3: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rF64()
}
}
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rF64()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rF64()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.deleteVertex = function deleteVertex (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `mirrorHandle`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.mirrorHandle
const call = native.mirrorHandleWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.mirrorHandle = function mirrorHandle (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `findOppositeHandle`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.findOppositeHandle
const call = native.findOppositeHandleWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["segmentIndex"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["tangentField"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.findOppositeHandle = function findOppositeHandle (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `findAllHandles`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.findAllHandles
const call = native.findAllHandlesWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["segmentIndex"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["tangentField"] = v1
break
}
case 2: {
let v1
v1 = rF64()
o1["neighborIndex"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.findAllHandles = function findAllHandles (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `fitCircleArc`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.fitCircleArc
const call = native.fitCircleArcWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["cx"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["cy"] = v1
break
}
case 2: {
let v1
v1 = rF64()
o1["r"] = v1
break
}
case 3: {
let v1
v1 = rF64()
o1["startAngleDeg"] = v1
break
}
case 4: {
let v1
v1 = rF64()
o1["sweepDeg"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.fitCircleArc = function fitCircleArc (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `isClosedThinCrescent`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.isClosedThinCrescent
const call = native.isClosedThinCrescentWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rF64()
a2[i2] = v2
}
v1 = a2
}
o1["ordered"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.isClosedThinCrescent = function isClosedThinCrescent (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `findConnectedComponents`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.findConnectedComponents
const call = native.findConnectedComponentsWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.findConnectedComponents = function findConnectedComponents (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `extractSubNetwork`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.extractSubNetwork
const call = native.extractSubNetworkWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.extractSubNetwork = function extractSubNetwork (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `isOpenVectorNetwork`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.isOpenVectorNetwork
const call = native.isOpenVectorNetworkWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
t = rU8() === 1
return t
}
module.exports.isOpenVectorNetwork = function isOpenVectorNetwork (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `evalCubic`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.evalCubic
const call = native.evalCubicWire
const encode = (a0, a1, a2, a3, a4, a5, a6, a7, a8) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
if (!wDyn(a4)) return false
if (!wDyn(a5)) return false
if (!wDyn(a6)) return false
if (!wDyn(a7)) return false
if (!wDyn(a8)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rF64()
o0["x"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["y"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.evalCubic = function evalCubic (a0, a1, a2, a3, a4, a5, a6, a7, a8) {
  try {
    if (arguments.length <= 9 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5, a6, a7, a8) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `splitCubicAt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.splitCubicAt
const call = native.splitCubicAtWire
const encode = (a0, a1, a2, a3, a4) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
if (!wDyn(a4)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["p0"] = v1
break
}
case 1: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["cp1"] = v1
break
}
case 2: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["cp2"] = v1
break
}
case 3: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["p3"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["left"] = v0
break
}
case 1: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["p0"] = v1
break
}
case 1: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["cp1"] = v1
break
}
case 2: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["cp2"] = v1
break
}
case 3: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["p3"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["right"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.splitCubicAt = function splitCubicAt (a0, a1, a2, a3, a4) {
  try {
    if (arguments.length <= 5 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `segmentToAbsolute`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.segmentToAbsolute
const call = native.segmentToAbsoluteWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["p0"] = v0
break
}
case 1: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["cp1"] = v0
break
}
case 2: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["cp2"] = v0
break
}
case 3: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["p3"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.segmentToAbsolute = function segmentToAbsolute (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `isLineSegment`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.isLineSegment
const call = native.isLineSegmentWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
t = rU8() === 1
return t
}
module.exports.isLineSegment = function isLineSegment (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `cubicExtrema`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.cubicExtrema
const call = native.cubicExtremaWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rF64()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.cubicExtrema = function cubicExtrema (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `computeAccurateBounds`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.computeAccurateBounds
const call = native.computeAccurateBoundsWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rF64()
o0["x"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["y"] = v0
break
}
case 2: {
let v0
v0 = rF64()
o0["width"] = v0
break
}
case 3: {
let v0
v0 = rF64()
o0["height"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.computeAccurateBounds = function computeAccurateBounds (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `nearestPointOnCubic`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.nearestPointOnCubic
const call = native.nearestPointOnCubicWire
const encode = (a0, a1, a2, a3, a4, a5, a6) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
if (!wDyn(a4)) return false
if (!wDyn(a5)) return false
if (!wDyn(a6)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rF64()
o0["t"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["x"] = v0
break
}
case 2: {
let v0
v0 = rF64()
o0["y"] = v0
break
}
case 3: {
let v0
v0 = rF64()
o0["distance"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.nearestPointOnCubic = function nearestPointOnCubic (a0, a1, a2, a3, a4, a5, a6) {
  try {
    if (arguments.length <= 7 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5, a6) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `nearestPointOnNetwork`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.nearestPointOnNetwork
const call = native.nearestPointOnNetworkWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["segmentIndex"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.nearestPointOnNetwork = function nearestPointOnNetwork (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `cutAtVertex`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.cutAtVertex
const call = native.cutAtVertexWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["strokeCap"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
v3 = rDyn()
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["network"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["vertexIndices"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.cutAtVertex = function cutAtVertex (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `breakAtVertex`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.breakAtVertex
const call = native.breakAtVertexWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.breakAtVertex = function breakAtVertex (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `cutSegmentAt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.cutSegmentAt
const call = native.cutSegmentAtWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["strokeCap"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
v3 = rDyn()
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["network"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["vertexIndices"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.cutSegmentAt = function cutSegmentAt (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `joinEndpoints`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.joinEndpoints
const call = native.joinEndpointsWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
v3 = rDyn()
a3[i3] = v3
}
v2 = a3
}
o2["vertices"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
v3 = rDyn()
a3[i3] = v3
}
v2 = a3
}
o2["segments"] = v2
break
}
case 2: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
v3 = rDyn()
a3[i3] = v3
}
v2 = a3
}
o2["regions"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
o1["network"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rF64()
a2[i2] = v2
}
v1 = a2
}
o1["vertexIndices"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.joinEndpoints = function joinEndpoints (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `straightenSegment`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.straightenSegment
const call = native.straightenSegmentWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.straightenSegment = function straightenSegment (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `isSmoothVertex`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.isSmoothVertex
const call = native.isSmoothVertexWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
t = rU8() === 1
return t
}
module.exports.isSmoothVertex = function isSmoothVertex (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `toggleVertexSmooth`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.toggleVertexSmooth
const call = native.toggleVertexSmoothWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.toggleVertexSmooth = function toggleVertexSmooth (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `regenerateFillGeometry`: binary wire; the JSON version handles inputs of other shapes.
// Local patch: the wire decoder cannot carry the regions (a `commandsBlob` Uint8Array in each),
// so every call takes the JSON version.
{
const json = module.exports.regenerateFillGeometry
const call = native.regenerateFillGeometryWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return false
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["windingRule"] = v1
break
}
case 1: {
let v1
v1 = rDyn()
o1["commandsBlob"] = v1
break
}
case 2: {
let v1
{
const g2 = rU8()
if (g2 === 0) v1 = undefined
else if (g2 === 2) v1 = null
else {
if (rU8() === 0) v1 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
v4 = rDyn()
o4["type"] = v4
break
}
case 1: {
let v4
v4 = rDyn()
o4["color"] = v4
break
}
case 2: {
let v4
v4 = rF64()
o4["opacity"] = v4
break
}
case 3: {
let v4
v4 = rU8() === 1
o4["visible"] = v4
break
}
case 4: {
let v4
v4 = rDyn()
o4["blendMode"] = v4
break
}
case 5: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
if (rU8() === 0) v4 = null
else {
const n6 = rU32()
const a6 = new Array(n6)
for (let i6 = 0; i6 < n6; i6++) {
let v6
v6 = rDyn()
a6[i6] = v6
}
v4 = a6
}
}
}
o4["gradientStops"] = v4
break
}
case 6: {
let v4
v4 = rDyn()
o4["gradientTransform"] = v4
break
}
case 7: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["meshColumns"] = v4
break
}
case 8: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["meshRows"] = v4
break
}
case 9: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
if (rU8() === 0) v4 = null
else {
const n6 = rU32()
const a6 = new Array(n6)
for (let i6 = 0; i6 < n6; i6++) {
let v6
v6 = rDyn()
a6[i6] = v6
}
v4 = a6
}
}
}
o4["meshPoints"] = v4
break
}
case 10: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rStr()
}
}
o4["imageHash"] = v4
break
}
case 11: {
let v4
v4 = rDyn()
o4["imageScaleMode"] = v4
break
}
case 12: {
let v4
v4 = rDyn()
o4["imageTransform"] = v4
break
}
case 13: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["imageRotation"] = v4
break
}
case 14: {
let v4
v4 = rDyn()
o4["filters"] = v4
break
}
case 15: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rStr()
}
}
o4["sourceNodeId"] = v4
break
}
case 16: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["scale"] = v4
break
}
case 17: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["spacing"] = v4
break
}
case 18: {
let v4
v4 = rDyn()
o4["patternSpacing"] = v4
break
}
case 19: {
let v4
v4 = rDyn()
o4["patternTileType"] = v4
break
}
case 20: {
let v4
v4 = rDyn()
o4["verticalAlignment"] = v4
break
}
case 21: {
let v4
v4 = rDyn()
o4["horizontalAlignment"] = v4
break
}
case 22: {
let v4
v4 = rDyn()
o4["noiseType"] = v4
break
}
case 23: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rF64()
}
}
o4["density"] = v4
break
}
case 24: {
let v4
v4 = rDyn()
o4["noiseSize"] = v4
break
}
case 25: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rStr()
}
}
o4["customEffectId"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v3 = o4
}
a3[i3] = v3
}
v1 = a3
}
}
}
o1["fills"] = v1
break
}
case 3: {
let v1
{
const g2 = rU8()
if (g2 === 0) v1 = undefined
else if (g2 === 2) v1 = null
else {
v1 = rStr()
}
}
o1["fillStyleId"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.regenerateFillGeometry = function regenerateFillGeometry (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `simplifyFreehand`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.simplifyFreehand
const call = native.simplifyFreehandWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.simplifyFreehand = function simplifyFreehand (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `freehandNetwork`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.freehandNetwork
const call = native.freehandNetworkWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.freehandNetwork = function freehandNetwork (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `vectorHandleId`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.vectorHandleId
const call = native.vectorHandleIdWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.vectorHandleId = function vectorHandleId (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `vectorHandleParts`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.vectorHandleParts
const call = native.vectorHandlePartsWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["segmentIndex"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["tangentField"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.vectorHandleParts = function vectorHandleParts (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `findChainStart`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.findChainStart
const call = native.findChainStartWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.findChainStart = function findChainStart (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `buildChains`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.buildChains
const call = native.buildChainsWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.buildChains = function buildChains (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `strokeRuns`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.strokeRuns
const call = native.strokeRunsWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["start"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rF64()
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
v1 = rU8() === 1
o1["closed"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.strokeRuns = function strokeRuns (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `transformBoxPoints`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.transformBoxPoints
const call = native.transformBoxPointsWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rF64()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.transformBoxPoints = function transformBoxPoints (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `vectorPointsBox`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.vectorPointsBox
const call = native.vectorPointsBoxWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
case 2: {
let v1
v1 = rF64()
o1["width"] = v1
break
}
case 3: {
let v1
v1 = rF64()
o1["height"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
t = o1
}
}
}
return t
}
module.exports.vectorPointsBox = function vectorPointsBox (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `boxCorners`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.boxCorners
const call = native.boxCornersWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["x"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["y"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.boxCorners = function boxCorners (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `rotationAbout`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.rotationAbout
const call = native.rotationAboutWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.rotationAbout = function rotationAbout (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `rotateBoxMatrix`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.rotateBoxMatrix
const call = native.rotateBoxMatrixWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rF64()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.rotateBoxMatrix = function rotateBoxMatrix (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `transformVectorPoints`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.transformVectorPoints
const call = native.transformVectorPointsWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.transformVectorPoints = function transformVectorPoints (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `scalesBox`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.scalesBox
const call = native.scalesBoxWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
t = rU8() === 1
return t
}
module.exports.scalesBox = function scalesBox (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `scaleBoxMatrix`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.scaleBoxMatrix
const call = native.scaleBoxMatrixWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rF64()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.scaleBoxMatrix = function scaleBoxMatrix (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `deleteVectorParts`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.deleteVectorParts
const call = native.deleteVectorPartsWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["x"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["y"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeCap"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["strokeJoin"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["cornerRadius"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["handleMirroring"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["vertices"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["start"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["end"] = v2
break
}
case 2: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentStart"] = v2
break
}
case 3: {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
o2["tangentEnd"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["segments"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rStr()
o2["windingRule"] = v2
break
}
case 1: {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
if (rU8() === 0) v3 = null
else {
const n4 = rU32()
const a4 = new Array(n4)
for (let i4 = 0; i4 < n4; i4++) {
let v4
v4 = rDyn()
a4[i4] = v4
}
v3 = a4
}
a3[i3] = v3
}
v2 = a3
}
o2["loops"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.deleteVectorParts = function deleteVectorParts (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `duplicateVectorParts`: binary wire; the JSON version handles inputs of other shapes.
// Local patch: the result holds three `Map`s, which the wire decoder cannot carry, so every call
// takes the JSON version.
{
const json = module.exports.duplicateVectorParts
const call = native.duplicateVectorPartsWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return false
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["strokeCap"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
v3 = rDyn()
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["network"] = v0
break
}
case 1: {
let v0
v0 = rDyn()
o0["vertices"] = v0
break
}
case 2: {
let v0
v0 = rDyn()
o0["segments"] = v0
break
}
case 3: {
let v0
v0 = rDyn()
o0["regions"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.duplicateVectorParts = function duplicateVectorParts (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `rebaseVectorNetwork`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.rebaseVectorNetwork
const call = native.rebaseVectorNetworkWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rF64()
o0["x"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["y"] = v0
break
}
case 2: {
let v0
v0 = rF64()
o0["width"] = v0
break
}
case 3: {
let v0
v0 = rF64()
o0["height"] = v0
break
}
case 4: {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["x"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["y"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["strokeCap"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["strokeJoin"] = v3
break
}
case 4: {
let v3
v3 = rDyn()
o3["cornerRadius"] = v3
break
}
case 5: {
let v3
v3 = rDyn()
o3["handleMirroring"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["vertices"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["start"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["end"] = v3
break
}
case 2: {
let v3
v3 = rDyn()
o3["tangentStart"] = v3
break
}
case 3: {
let v3
v3 = rDyn()
o3["tangentEnd"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["segments"] = v1
break
}
case 2: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
v3 = rDyn()
o3["windingRule"] = v3
break
}
case 1: {
let v3
v3 = rDyn()
o3["loops"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v2 = o3
}
a2[i2] = v2
}
v1 = a2
}
o1["regions"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
o0["vectorNetwork"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.rebaseVectorNetwork = function rebaseVectorNetwork (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `regionAtPoint`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.regionAtPoint
const call = native.regionAtPointWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
t = rF64()
}
}
return t
}
module.exports.regionAtPoint = function regionAtPoint (a0, a1, a2) {
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `regionVertexIndices`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.regionVertexIndices
const call = native.regionVertexIndicesWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rF64()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.regionVertexIndices = function regionVertexIndices (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `regionHatchPeriod`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.regionHatchPeriod
const call = native.regionHatchPeriodWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.regionHatchPeriod = function regionHatchPeriod (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `remapRegions`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.remapRegions
const call = native.remapRegionsWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["windingRule"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
v3 = rF64()
a3[i3] = v3
}
v2 = a3
}
a2[i2] = v2
}
v1 = a2
}
o1["loops"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.remapRegions = function remapRegions (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}

// `reindexRegionLoops`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.reindexRegionLoops
const call = native.reindexRegionLoopsWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!wDyn(a0)) return false
if (!wDyn(a1)) return false
if (!wDyn(a2)) return false
if (!wDyn(a3)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["windingRule"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
if (rU8() === 0) v2 = null
else {
const n3 = rU32()
const a3 = new Array(n3)
for (let i3 = 0; i3 < n3; i3++) {
let v3
v3 = rF64()
a3[i3] = v3
}
v2 = a3
}
a2[i2] = v2
}
v1 = a2
}
o1["loops"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.reindexRegionLoops = function reindexRegionLoops (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
}
}
const guards = {

}
const JS_ERRORS = /^(TypeError|RangeError|SyntaxError|ReferenceError|URIError|EvalError): ([\s\S]*)$/
const jsError = e => {
  const message = typeof e?.message === 'string' ? e.message : ''
  const typed = JS_ERRORS.exec(message)
  if (typed) return new globalThis[typed[1]](typed[2])
  if (/Expected$/.test(e?.code)) return Object.assign(new TypeError(message), { code: e.code })
  if (message.startsWith('Rust panic:')) e.code = 'RUST_PANIC'
  return e
}
const illFormed = v => typeof v === 'string' ? !v.isWellFormed() : Array.isArray(v) && v.some(illFormed)
for (const [name, [isAsync, strings]] of Object.entries(guards)) {
  const f = module.exports[name]
  if (typeof f !== 'function') continue
  const check = a => {
    for (const i of strings) {
      if (illFormed(a[i])) throw new TypeError(`argument ${i + 1} of ${name} has a lone surrogate, which a Rust String cannot hold`)
    }
  }
  module.exports[name] = isAsync
    ? { [name]: async function (...a) { check(a); try { return await f(...a) } catch (e) { throw jsError(e) } } }[name]
    : { [name]: function (...a) { check(a); try { return f(...a) } catch (e) { throw jsError(e) } } }[name]
}
