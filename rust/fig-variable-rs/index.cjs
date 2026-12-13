// Loads the native module built by `rust-anything build`.
const native = require('./fig_variable_rs.node')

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
  variableConsumptionEntries: [[1], 'json', false],
  mergeVariableConsumptionMaps: [[1, 1], 'json', false],
  linearVariableExpression: [[1, 0], 'json', false],
  resolveVariableConsumptionEntry: [[1], 'json', false],
  unsupportedExpressionData: [[1], 'json', false],
  numericVariableAssignmentScales: [[0], 'json', false],
  numericVariableBindingScales: [[1, 0, 1], 'json', false],
  sourceVariableBindingScales: [[1], 'json', false],
  pluginDataNodeChange: [[1], 'json', false],
  withoutTokenPluginData: [[1], 'json', false],
  readModeConditions: [[1], 'json', false],
  readModeAttribute: [[1], 'json', false],
  modeAttributePluginData: [[1], 'json', false],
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

// `referencesVariable`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.referencesVariable
const call = native.referencesVariableWire
const encode = (a0) => {
at = 0
if (a0 === undefined) {
wU8(0)
} else if (a0 === null) {
return false
wU8(2)
} else {
wU8(1)
if (typeof a0 !== 'string') return false
wStr(a0)
}
return true
}
const decode = () => {
let t
t = rU8() === 1
return t
}
module.exports.referencesVariable = function referencesVariable (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of referencesVariable has a lone surrogate, which a Rust String cannot hold')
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

// `variableConsumptionEntries`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.variableConsumptionEntries
const call = native.variableConsumptionEntriesWire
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
{
const g2 = rU8()
if (g2 === 0) v1 = undefined
else if (g2 === 2) v1 = null
else {
v1 = rF64()
}
}
o1["nodeField"] = v1
break
}
case 1: {
let v1
{
const g2 = rU8()
if (g2 === 0) v1 = undefined
else if (g2 === 2) v1 = null
else {
{
const o3 = {}
const n3 = rU8()
for (let j3 = 0; j3 < n3; j3++) {
switch (rU8()) {
case 0: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
{
const o5 = {}
const n5 = rU8()
for (let j5 = 0; j5 < n5; j5++) {
switch (rU8()) {
case 0: {
let v5
v5 = rDyn()
o5["boolValue"] = v5
break
}
case 1: {
let v5
v5 = rDyn()
o5["textValue"] = v5
break
}
case 2: {
let v5
v5 = rDyn()
o5["floatValue"] = v5
break
}
case 3: {
let v5
v5 = rDyn()
o5["colorValue"] = v5
break
}
case 4: {
let v5
v5 = rDyn()
o5["alias"] = v5
break
}
case 5: {
let v5
v5 = rDyn()
o5["symbolIdValue"] = v5
break
}
case 6: {
let v5
v5 = rDyn()
o5["propRefValue"] = v5
break
}
case 7: {
let v5
v5 = rDyn()
o5["mapValue"] = v5
break
}
case 8: {
let v5
v5 = rDyn()
o5["colorArrayValue"] = v5
break
}
case 9: {
let v5
v5 = rDyn()
o5["fontStyleValue"] = v5
break
}
case 10: {
let v5
v5 = rDyn()
o5["expressionValue"] = v5
break
}
default: {
const k5 = rStr()
put(o5, k5, rDyn())
}
}
}
v3 = o5
}
}
}
o3["value"] = v3
break
}
case 1: {
let v3
{
const g4 = rU8()
if (g4 === 0) v3 = undefined
else if (g4 === 2) v3 = null
else {
v3 = rStr()
}
}
o3["dataType"] = v3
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
o3["resolvedDataType"] = v3
break
}
default: {
const k3 = rStr()
put(o3, k3, rDyn())
}
}
}
v1 = o3
}
}
}
o1["variableData"] = v1
break
}
case 2: {
let v1
{
const g2 = rU8()
if (g2 === 0) v1 = undefined
else if (g2 === 2) v1 = null
else {
v1 = rStr()
}
}
o1["variableField"] = v1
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
module.exports.variableConsumptionEntries = function variableConsumptionEntries (a0) {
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

// `mergeVariableConsumptionMaps`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.mergeVariableConsumptionMaps
const call = native.mergeVariableConsumptionMapsWire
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
const o0 = {}
for (let i0 = 0; i0 < n0; i0++) {
const k0 = rStr()
let v0
v0 = rDyn()
put(o0, k0, v0)
}
t = o0
}
return t
}
module.exports.mergeVariableConsumptionMaps = function mergeVariableConsumptionMaps (a0, a1) {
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

// `linearVariableExpression`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.linearVariableExpression
const call = native.linearVariableExpressionWire
const encode = (a0, a1) => {
at = 0
if (!wDyn(a0)) return false
if (a1 === undefined) {
wU8(0)
} else if (a1 === null) {
return false
wU8(2)
} else {
wU8(1)
if (typeof a1 !== 'number') return false
wF64(a1)
}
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
o1["multiplier"] = v1
break
}
case 1: {
let v1
v1 = rDyn()
o1["reference"] = v1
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
module.exports.linearVariableExpression = function linearVariableExpression (a0, a1) {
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

// `resolveVariableConsumptionEntry`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.resolveVariableConsumptionEntry
const call = native.resolveVariableConsumptionEntryWire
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
v1 = rStr()
o1["field"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["variableId"] = v1
break
}
case 2: {
let v1
v1 = rF64()
o1["multiplier"] = v1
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
module.exports.resolveVariableConsumptionEntry = function resolveVariableConsumptionEntry (a0) {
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

// `unsupportedExpressionData`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.unsupportedExpressionData
const call = native.unsupportedExpressionDataWire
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
{
const g1 = rU8()
if (g1 === 0) v0 = undefined
else if (g1 === 2) v0 = null
else {
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rU8() === 1
}
}
o2["boolValue"] = v2
break
}
case 1: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rStr()
}
}
o2["textValue"] = v2
break
}
case 2: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
v2 = rF64()
}
}
o2["floatValue"] = v2
break
}
case 3: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
v4 = rF64()
o4["r"] = v4
break
}
case 1: {
let v4
v4 = rF64()
o4["g"] = v4
break
}
case 2: {
let v4
v4 = rF64()
o4["b"] = v4
break
}
case 3: {
let v4
v4 = rF64()
o4["a"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["colorValue"] = v2
break
}
case 4: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["sessionID"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["localID"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["guid"] = v4
break
}
case 1: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rStr()
o6["key"] = v6
break
}
case 1: {
let v6
{
const g7 = rU8()
if (g7 === 0) v6 = undefined
else if (g7 === 2) v6 = null
else {
v6 = rStr()
}
}
o6["version"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["assetRef"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["alias"] = v2
break
}
case 5: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["sessionID"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["localID"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["guid"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["symbolIdValue"] = v2
break
}
case 6: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["sessionID"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["localID"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["defId"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["propRefValue"] = v2
break
}
case 7: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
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
{
const o7 = {}
const n7 = rU8()
for (let j7 = 0; j7 < n7; j7++) {
switch (rU8()) {
case 0: {
let v7
v7 = rDyn()
o7["key"] = v7
break
}
case 1: {
let v7
v7 = rDyn()
o7["guidKey"] = v7
break
}
case 2: {
let v7
v7 = rDyn()
o7["value"] = v7
break
}
default: {
const k7 = rStr()
put(o7, k7, rDyn())
}
}
}
v6 = o7
}
a6[i6] = v6
}
v4 = a6
}
}
}
o4["values"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["mapValue"] = v2
break
}
case 8: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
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
o4["colors"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["colorArrayValue"] = v2
break
}
case 9: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["value"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["dataType"] = v6
break
}
case 2: {
let v6
v6 = rDyn()
o6["resolvedDataType"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["asString"] = v4
break
}
case 1: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["value"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["dataType"] = v6
break
}
case 2: {
let v6
v6 = rDyn()
o6["resolvedDataType"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["asFloat"] = v4
break
}
case 2: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
{
const o6 = {}
const n6 = rU8()
for (let j6 = 0; j6 < n6; j6++) {
switch (rU8()) {
case 0: {
let v6
v6 = rDyn()
o6["value"] = v6
break
}
case 1: {
let v6
v6 = rDyn()
o6["dataType"] = v6
break
}
case 2: {
let v6
v6 = rDyn()
o6["resolvedDataType"] = v6
break
}
default: {
const k6 = rStr()
put(o6, k6, rDyn())
}
}
}
v4 = o6
}
}
}
o4["asVariations"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["fontStyleValue"] = v2
break
}
case 10: {
let v2
{
const g3 = rU8()
if (g3 === 0) v2 = undefined
else if (g3 === 2) v2 = null
else {
{
const o4 = {}
const n4 = rU8()
for (let j4 = 0; j4 < n4; j4++) {
switch (rU8()) {
case 0: {
let v4
{
const g5 = rU8()
if (g5 === 0) v4 = undefined
else if (g5 === 2) v4 = null
else {
v4 = rStr()
}
}
o4["expressionFunction"] = v4
break
}
case 1: {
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
o4["expressionArguments"] = v4
break
}
default: {
const k4 = rStr()
put(o4, k4, rDyn())
}
}
}
v2 = o4
}
}
}
o2["expressionValue"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v0 = o2
}
}
}
o0["value"] = v0
break
}
case 1: {
let v0
{
const g1 = rU8()
if (g1 === 0) v0 = undefined
else if (g1 === 2) v0 = null
else {
v0 = rStr()
}
}
o0["dataType"] = v0
break
}
case 2: {
let v0
{
const g1 = rU8()
if (g1 === 0) v0 = undefined
else if (g1 === 2) v0 = null
else {
v0 = rStr()
}
}
o0["resolvedDataType"] = v0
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
module.exports.unsupportedExpressionData = function unsupportedExpressionData (a0) {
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

// `numericVariableAssignmentScales`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.numericVariableAssignmentScales
const call = native.numericVariableAssignmentScalesWire
const encode = (a0) => {
at = 0
if (a0 === undefined) {
wU8(0)
} else if (a0 === null) {
return false
wU8(2)
} else {
wU8(1)
if (typeof a0 !== 'number') return false
wF64(a0)
}
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const o0 = {}
for (let i0 = 0; i0 < n0; i0++) {
const k0 = rStr()
let v0
v0 = rF64()
put(o0, k0, v0)
}
t = o0
}
return t
}
module.exports.numericVariableAssignmentScales = function numericVariableAssignmentScales (a0) {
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

// `numericVariableBindingScales`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.numericVariableBindingScales
const call = native.numericVariableBindingScalesWire
const encode = (a0, a1, a2) => {
at = 0
if (!wDyn(a0)) return false
if (typeof a1 !== 'number') return false
wF64(a1)
if (!wDyn(a2)) return false
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const o0 = {}
for (let i0 = 0; i0 < n0; i0++) {
const k0 = rStr()
let v0
v0 = rF64()
put(o0, k0, v0)
}
t = o0
}
return t
}
module.exports.numericVariableBindingScales = function numericVariableBindingScales (a0, a1, a2) {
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

// `sourceVariableBindingScales`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.sourceVariableBindingScales
const call = native.sourceVariableBindingScalesWire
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
const o0 = {}
for (let i0 = 0; i0 < n0; i0++) {
const k0 = rStr()
let v0
v0 = rF64()
put(o0, k0, v0)
}
t = o0
}
return t
}
module.exports.sourceVariableBindingScales = function sourceVariableBindingScales (a0) {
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

// `pluginDataNodeChange`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.pluginDataNodeChange
const call = native.pluginDataNodeChangeWire
const encode = (a0) => {
at = 0
if (!wDyn(a0)) return false
return true
}
const decode = () => {
let t
t = rDyn()
return t
}
module.exports.pluginDataNodeChange = function pluginDataNodeChange (a0) {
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

// `withoutTokenPluginData`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.withoutTokenPluginData
const call = native.withoutTokenPluginDataWire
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
v1 = rStr()
o1["pluginId"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["key"] = v1
break
}
case 2: {
let v1
v1 = rStr()
o1["value"] = v1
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
module.exports.withoutTokenPluginData = function withoutTokenPluginData (a0) {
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

// `readModeConditions`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.readModeConditions
const call = native.readModeConditionsWire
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
const o0 = {}
for (let i0 = 0; i0 < n0; i0++) {
const k0 = rStr()
let v0
v0 = rStr()
put(o0, k0, v0)
}
t = o0
}
return t
}
module.exports.readModeConditions = function readModeConditions (a0) {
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

// `readModeAttribute`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.readModeAttribute
const call = native.readModeAttributeWire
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
t = rStr()
}
}
return t
}
module.exports.readModeAttribute = function readModeAttribute (a0) {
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

// `modeAttributePluginData`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.modeAttributePluginData
const call = native.modeAttributePluginDataWire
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
v1 = rStr()
o1["pluginId"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["key"] = v1
break
}
case 2: {
let v1
v1 = rStr()
o1["value"] = v1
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
module.exports.modeAttributePluginData = function modeAttributePluginData (a0) {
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
const guards = {

}
const JS_ERRORS = /^(TypeError|RangeError|SyntaxError|ReferenceError|URIError|EvalError|ValiError): ([\s\S]*)$/
const jsError = e => {
  const message = typeof e?.message === 'string' ? e.message : ''
  const typed = JS_ERRORS.exec(message)
  if (typed) {
    if (typeof globalThis[typed[1]] !== 'function') {
      const named = new Error(typed[2])
      named.name = typed[1]
      return named
    }
    return new globalThis[typed[1]](typed[2])
  }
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
