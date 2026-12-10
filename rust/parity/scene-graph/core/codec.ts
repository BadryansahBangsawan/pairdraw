/**
 * The value markers the S1 parity driver writes and reads, so nothing JSON drops is lost:
 * `undefined` as `{"$undefined":true}`, NaN, the infinities and -0 as `{"$num":"NaN"}`, a `Map` as
 * `{"$map":[[key,value],...]}`, a `Set` as `{"$set":[...]}` and a `Uint8Array` as
 * `{"$bytes":[...]}` (the byte list the other recordings use). Object keys keep JavaScript's own
 * order (integer-like keys first).
 */

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function encodeNumber(value: number): string {
  if (Number.isNaN(value)) return '{"$num":"NaN"}'
  if (value === Infinity) return '{"$num":"Infinity"}'
  if (value === -Infinity) return '{"$num":"-Infinity"}'
  if (Object.is(value, -0)) return '{"$num":"-0"}'
  return String(value)
}

/** `value` as JSON text with the markers above. */
export function encode(value: unknown): string {
  if (value === undefined) return '{"$undefined":true}'
  if (value === null) return 'null'
  if (typeof value === 'boolean') return value ? 'true' : 'false'
  if (typeof value === 'number') return encodeNumber(value)
  if (typeof value === 'string') return JSON.stringify(value)
  if (Array.isArray(value)) return `[${value.map(encode).join(',')}]`
  if (value instanceof Uint8Array) return `{"$bytes":[${value.join(',')}]}`
  if (value instanceof Map) {
    const entries = [...value.entries()].map(([k, v]) => `[${encode(k)},${encode(v)}]`)
    return `{"$map":[${entries.join(',')}]}`
  }
  if (value instanceof Set) return `{"$set":[${[...value].map(encode).join(',')}]}`
  if (typeof value === 'object') {
    const fields = Object.keys(value).map(
      (key) => `${JSON.stringify(key)}:${encode(Reflect.get(value, key))}`
    )
    return `{${fields.join(',')}}`
  }
  throw new TypeError(`Cannot encode a ${typeof value}`)
}

const NUMBERS: Record<string, number> = {
  NaN: Number.NaN,
  Infinity: Number.POSITIVE_INFINITY,
  '-Infinity': Number.NEGATIVE_INFINITY,
  '-0': -0
}

function isByte(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= 255
}

/** The JS value a parsed JSON value with the markers above stands for. */
export function decode(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(decode)
  if (!isRecord(value)) return value
  const keys = Object.keys(value)
  if (keys.length === 1) {
    const [key] = keys
    const inner = value[key]
    if (key === '$undefined' && inner === true) return undefined
    if (key === '$num' && typeof inner === 'string' && inner in NUMBERS) return NUMBERS[inner]
    if (key === '$bytes' && Array.isArray(inner) && inner.every(isByte))
      return Uint8Array.from(inner)
    if (key === '$set' && Array.isArray(inner)) return new Set(inner.map(decode))
    if (key === '$map' && Array.isArray(inner)) {
      const entries: Array<[unknown, unknown]> = []
      for (const entry of inner) {
        if (!Array.isArray(entry) || entry.length !== 2) return decodeObject(value, keys)
        entries.push([decode(entry[0]), decode(entry[1])])
      }
      return new Map(entries)
    }
  }
  return decodeObject(value, keys)
}

function decodeObject(value: Record<string, unknown>, keys: string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  // `defineProperty`, so a `__proto__` key stays an own field as `JSON.parse` made it.
  for (const key of keys)
    Object.defineProperty(out, key, {
      value: decode(value[key]),
      enumerable: true,
      writable: true,
      configurable: true
    })
  return out
}
