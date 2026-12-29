/**
 * Writes `rust/shared/scene-graph/src/types/generated.rs` from `table.json`: the Rust
 * `SceneNode`, every type it reaches, the ordered `NodePatch`, decoding from marker JSON with the
 * TS checker's error strings (`check.ts`), and encoding to its canonical text. The hand-written
 * `value.rs` beside it holds the slots, strings, records, paths and primitives.
 *
 * Usage, from the worktree root: bun rust/parity/scene-graph/types/gen/rust.ts
 */
import { spawnSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

import { byUnits, describe, loadTable, type Member, type NamedType, TYPES_DIR, type TypeRef } from '../table.ts'

const OUT = join(TYPES_DIR, '../../../shared/scene-graph/src/types/generated.rs')

const table = loadTable()
const types = new Map<string, NamedType>(table.types.map((t) => [t.name, t]))
const ROOT = table.root

function named(name: string): NamedType {
  const type = types.get(name)
  if (!type) throw new Error(`no type ${name}`)
  return type
}

// --- Names ------------------------------------------------------------------------------------

const KEYWORDS = new Set(
  'as async await break const continue crate dyn else enum extern false fn for gen if impl in let loop match mod move mut pub ref return self static struct super trait true try type unsafe use where while abstract become box do final macro override priv typeof unsized virtual yield'.split(
    ' '
  )
)

/** `GUID` → `Guid`, `DrawIOEdgeSource` → `DrawIoEdgeSource`: no all-caps runs for clippy. */
function rustName(name: string): string {
  return name.replace(/[A-Z]{2,}(?=[A-Z][a-z]|[0-9]|$)/g, (run) => run[0] + run.slice(1).toLowerCase())
}

function snake(name: string): string {
  const text = rustName(name)
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1_$2')
    .toLowerCase()
  return KEYWORDS.has(text) ? `${text}_` : text
}

function variantName(value: string, taken: Set<string>): string {
  const parts = value.split(/[^A-Za-z0-9]+/).filter((p) => p !== '')
  let name = parts.map((p) => p[0].toUpperCase() + p.slice(1).toLowerCase()).join('')
  if (name === '' || /^[0-9]/.test(name)) name = `V${name}`
  if (taken.has(name)) throw new Error(`enum variant ${name} repeats (${value})`)
  taken.add(name)
  return name
}

const KIND_NAMES: Record<string, string> = {
  boolean: 'Boolean',
  number: 'Number',
  string: 'String',
  array: 'Array',
  object: 'Object',
  bytes: 'Bytes',
  map: 'Map'
}

function kindOfRef(ref: TypeRef): string {
  switch (ref.k) {
    case 'array':
    case 'tuple':
      return 'array'
    case 'record':
      return 'object'
    case 'ref':
      return named(ref.name).kind === 'enum' ? 'string' : 'object'
    default:
      return ref.k
  }
}

function lit(text: string): string {
  return JSON.stringify(text)
}

// --- Type references --------------------------------------------------------------------------

/** `shared`: the value stands apart from the node, and copies of the node share it. */
type RustRef = TypeRef & { shared?: true }

/**
 * Wide types that most nodes lack or that are only read once made: in the node itself each takes
 * its full width in every node, and in every entry of a patch.
 */
const SHARED = new Set(['SourceMetadata', 'TextPathData', 'LibraryAssetSource'])

function sharedRef(ref: TypeRef): RustRef {
  return ref.k === 'ref' && SHARED.has(ref.name) ? { ...ref, shared: true } : ref
}

function strip(ref: RustRef, flag: 'null' | 'undefined' | 'shared'): RustRef {
  const copy: RustRef = { ...ref }
  delete copy[flag]
  return copy
}

/** A stable identifier for a reference, naming its decode and encode functions. */
function refKey(ref: RustRef): string {
  if (ref.undefined) return `undef_${refKey(strip(ref, 'undefined'))}`
  if (ref.null) return `opt_${refKey(strip(ref, 'null'))}`
  if (ref.shared) return `shared_${refKey(strip(ref, 'shared'))}`
  switch (ref.k) {
    case 'number':
      return 'num'
    case 'string':
      return 'str'
    case 'boolean':
      return 'bool'
    case 'bytes':
    case 'unknown':
      return ref.k
    case 'ref':
      return snake(ref.name).replace(/_$/, '')
    case 'array':
      return `vec_${refKey(ref.of)}`
    case 'tuple':
      return `tup_${ref.items.map(refKey).join('_')}`
    case 'record':
      return `rec_${refKey(ref.of)}`
    case 'map':
      return `map_${refKey(ref.key)}_${refKey(ref.value)}`
  }
}

function rustType(ref: RustRef): string {
  if (ref.k === 'unknown') return 'Unknown'
  if (ref.undefined) return `Slot<${rustType(strip(ref, 'undefined'))}>`
  if (ref.null) return `Option<${rustType(strip(ref, 'null'))}>`
  if (ref.shared) return `Shared<${rustType(strip(ref, 'shared'))}>`
  switch (ref.k) {
    case 'number':
      return 'f64'
    case 'string':
      return 'JsString'
    case 'boolean':
      return 'bool'
    case 'bytes':
      return 'Vec<u8>'
    case 'ref':
      return rustName(ref.name)
    case 'array':
      return `Vec<${rustType(ref.of)}>`
    case 'tuple':
      return `(${ref.items.map(rustType).join(', ')})`
    case 'record':
      return `Record<${rustType(ref.of)}>`
    case 'map':
      return `JsMap<${rustType(ref.key)}, ${rustType(ref.value)}>`
  }
}

const refFns = new Map<string, RustRef>()
const decNeeded = new Set<string>()
const encNeeded = new Set<string>()

function isEnum(ref: TypeRef): boolean {
  return ref.k === 'ref' && named(ref.name).kind === 'enum'
}

/** The decode function of a reference: `fn(Val, &Path, desc) -> Result<T, String>`. */
function decFn(ref: RustRef): string {
  if (ref.k === 'unknown') return 'dec_unknown'
  if (!ref.null && !ref.undefined && !ref.shared) {
    if (ref.k === 'number') return 'dec_num'
    if (ref.k === 'string') return 'dec_str'
    if (ref.k === 'boolean') return 'dec_bool'
    if (ref.k === 'bytes') return 'dec_bytes'
    if (ref.k === 'ref') return isEnum(ref) ? `dec_enum::<${rustName(ref.name)}>` : `decode_${refKey(ref)}`
  }
  const key = refKey(ref)
  refFns.set(key, ref)
  decNeeded.add(key)
  return `d_${key}`
}

/** The encode function of a reference: `fn(&T, &mut Vec<u16>)`. */
function encFn(given: RustRef): string {
  const ref = given.null || given.undefined ? given : strip(given, 'shared')
  if (ref.k === 'unknown') return 'enc_unknown'
  if (!ref.null && !ref.undefined) {
    if (ref.k === 'string') return 'enc_str'
    if (ref.k === 'bytes') return 'enc_bytes'
    if (ref.k === 'ref') return isEnum(ref) ? 'enc_enum' : `encode_${refKey(ref)}`
  }
  const key = refKey(ref)
  refFns.set(key, ref)
  encNeeded.add(key)
  return `e_${key}`
}

/** One reference's helpers: a one-line body over the generic helpers of `value.rs`. */
function refFunctions(key: string, ref: RustRef): string[] {
  const t = rustType(ref)
  let dec = ''
  let enc = ''
  if (ref.undefined) {
    const inner = strip(ref, 'undefined')
    dec = `dec_slot(v, p, desc, ${decFn(inner)})`
    enc = `enc_slot(x, out, ${encFn(inner)})`
  } else if (ref.null) {
    const inner = strip(ref, 'null')
    dec = `dec_opt(v, p, desc, ${decFn(inner)})`
    enc = `enc_opt(x, out, ${encFn(inner)})`
  } else if (ref.shared) {
    dec = `${decFn(strip(ref, 'shared'))}(v, p, desc).map(Shared::from)`
  } else {
    switch (ref.k) {
      case 'number':
        enc = 'enc_num(*x, out)'
        break
      case 'boolean':
        enc = 'enc_bool(*x, out)'
        break
      case 'array':
        dec = `dec_vec(v, p, desc, ${lit(describe(ref.of))}, ${decFn(ref.of)})`
        enc = `enc_vec(x, out, ${encFn(ref.of)})`
        break
      case 'record':
        dec = `dec_record(v, p, desc, ${lit(describe(ref.of))}, ${decFn(ref.of)})`
        enc = `enc_entries(&x.0, out, ${encFn(ref.of)})`
        break
      case 'map':
        dec = `dec_map(v, p, desc, (${lit(describe(ref.key))}, ${decFn(ref.key)}), (${lit(describe(ref.value))}, ${decFn(ref.value)}))`
        enc = `enc_map(x, out, ${encFn(ref.key)}, ${encFn(ref.value)})`
        break
      case 'tuple': {
        const n = ref.items.length
        const names = ref.items.map((_, i) => `x${i}`)
        dec = `let Val::Arr(items) = v else {\n        return Err(expected(p, desc));\n    };\n    let Ok([${names.join(', ')}]) = <[Val; ${n}]>::try_from(items) else {\n        return Err(expected(p, desc));\n    };\n    Ok((${ref.items.map((item, i) => `${decFn(item)}(x${i}, &Path::Index(p, ${i}), ${lit(describe(item))})?`).join(', ')}))`
        enc = `enc_raw("[", out);\n${ref.items.map((item, i) => `${i > 0 ? '    enc_raw(",", out);\n' : ''}    ${encFn(item)}(&x.${i}, out);`).join('\n')}\n    enc_raw("]", out);`
        break
      }
      default:
        throw new Error(`no function for ${key}`)
    }
  }
  const parts: string[] = []
  if (decNeeded.has(key)) {
    if (dec === '') throw new Error(`no decoder for ${key}`)
    parts.push(`fn d_${key}(v: Val, p: &Path<'_>, desc: &str) -> Result<${t}, String> {\n    ${dec}\n}\n`)
  }
  const param = ref.null || ref.undefined ? t : ref.k === 'array' ? `[${rustType(ref.of)}]` : ref.k === 'map' ? `[(${rustType(ref.key)}, ${rustType(ref.value)})]` : t
  if (encNeeded.has(key)) parts.push(`fn e_${key}(x: &${param}, out: &mut Vec<u16>) {\n    ${enc}\n}\n`)
  return parts
}

// --- Members ----------------------------------------------------------------------------------

interface Slotted {
  member: Member
  /**
   * Held in `Field` (absent, undefined, value) rather than plainly: every node member (a
   * top-level key admits `undefined`, as `Partial<SceneNode>` does without
   * `exactOptionalPropertyTypes`), and nested members that are optional or admit `undefined`.
   */
  field: boolean
  /** The reference the value decodes with: the member's type without `undefined` when a field. */
  inner: RustRef
  ident: string
}

function slotted(member: Member, root: boolean): Slotted {
  const field = root || member.optional || member.type.undefined === true
  const type = root ? sharedRef(member.type) : member.type
  const inner = field && type.k !== 'unknown' ? strip(type, 'undefined') : type
  return { member, field, inner, ident: snake(member.name) }
}

function memberType(s: Slotted): string {
  return s.field ? `Field<${rustType(s.inner)}>` : rustType(s.inner)
}

/** Decodes `value` at path `at` into the member's slot expression. */
function memberDecode(s: Slotted): string {
  const desc = lit(describe(s.member.type))
  if (!s.field) return `Some(${decFn(s.inner)}(value, &at, ${desc})?)`
  return `dec_field(value, &at, ${desc}, ${decFn(s.inner)})?`
}

// --- Named types ------------------------------------------------------------------------------

const out: string[] = []

/** `js_enum!` invocations are not formatted by rustfmt, so they are wrapped here. */
function emitEnum(type: NamedType & { kind: 'enum' }): void {
  const taken = new Set<string>()
  const items = type.values.map((value) => `${variantName(value, taken)} = ${lit(value)},`)
  const lines: string[] = []
  let line = '   '
  for (const item of items) {
    if (line.length + 1 + item.length > 100) {
      lines.push(line)
      line = '   '
    }
    line += ` ${item}`
  }
  lines.push(line)
  out.push(`js_enum! {\n${rustName(type.name)} {\n${lines.join('\n')}\n}\n}\n`)
}

function sortedMembers(fields: Member[]): Member[] {
  return [...fields].sort((a, b) => byUnits(a.name, b.name))
}

/**
 * Typed objects that also keep the order their keys were stored in, as a JS object does, for TS
 * code that serialises them as stored: `iconGlyph` hashes `JSON.stringify` of vector regions
 * (ADR-029, update 2026-12-10). Their canonical encoding is unchanged.
 */
const LENGTH_ORDER_TYPES = new Set([ROOT, 'CharacterStyleOverride'])

const STORED_ORDER = new Set([
  'VectorRegion',
  'Fill',
  'Stroke',
  'GradientStop',
  'FontFeature',
  'CharacterStyleOverride',
  'ShadowEffect',
  'NoiseEffect',
  'TextureEffect',
  'ShaderEffect',
  'NoiseEffectParams',
  'TextureEffectParams'
])

function emitObject(type: NamedType & { kind: 'object' }): void {
  const name = rustName(type.name)
  const ordered = STORED_ORDER.has(type.name)
  const root = type.name === ROOT
  const lengthOrder = LENGTH_ORDER_TYPES.has(type.name)
  // A layout grid the TS type forbids (a script's `layoutGrids` setter value) is kept as given in
  // a raw slot, as the TS graph keeps it; every typed field stays at its default.
  const rawSlot = type.name === 'LayoutGrid'
  const members = sortedMembers(type.fields).map((m) => slotted(m, root))
  const idents = new Set(members.map((s) => s.ident))
  if (idents.size !== members.length) throw new Error(`${type.name}: member names collide in snake case`)
  const key = refKey({ k: 'ref', name: type.name })
  const decls =
    members.map((s) => `    pub ${s.ident}: ${memberType(s)},`).join('\n') +
    (ordered ? '\n    /// The order its keys were stored in.\n    pub key_order: KeyOrder,' : '') +
    (lengthOrder ? '\n    /// The key orders of the nested lineHeight and letterSpacing lengths.\n    pub text_length_orders: TextLengthOrders,' : '') +
    (rawSlot
      ? '\n    /// A value a script stored in this grid slot as given, where the TS type forbids it:\n    /// every typed field stays at its default and the encoder writes the value back as it is.\n    pub raw: Option<js_value::JsValue>,'
      : '')
  // A struct of `Field`s only (the node itself) decodes into its `Default` (every member
  // absent); any other struct collects its members in locals first.
  const allFields = members.every((s) => s.field)
  const slot = (s: Slotted): string => (allFields ? `x.${s.ident}` : `f_${s.ident}`)
  const locals =
    (allFields
      ? `    let mut x = ${name}::default();`
      : members.map((s) => `    let mut f_${s.ident} = ${s.field ? 'Field::Absent' : 'None'};`).join('\n')) +
    (ordered ? '\n    let mut key_order = KeyOrder::default();' : '') +
    (lengthOrder && !allFields ? '\n    let mut text_length_orders = TextLengthOrders::default();' : '')
  const lengthField = (name: string): string | null =>
    name === 'lineHeight' ? 'line_height' : name === 'letterSpacing' ? 'letter_spacing' : null
  const capture = (s: Slotted): string => {
    if (!lengthOrder) return ''
    const field = lengthField(s.member.name)
    if (!field) return ''
    const target = allFields ? `x.text_length_orders.${field}` : `text_length_orders.${field}`
    return `                if let Some(order) = text_length_order(&value) {\n                    ${target} = order;\n                }\n`
  }
  const arms = members
    .map((s) => {
      const cap = capture(s)
      return ordered
        ? `            Some(${lit(s.member.name)}) => {\n${cap}                key_order.saw(${lit(s.member.name)});\n                ${slot(s)} = ${memberDecode(s)}\n            }`
        : cap
          ? `            Some(${lit(s.member.name)}) => {\n${cap}                ${slot(s)} = ${memberDecode(s)}\n            }`
          : `            Some(${lit(s.member.name)}) => ${slot(s)} = ${memberDecode(s)},`
    })
    .join('\n')
  const checks = members
    .filter((s) => !s.member.optional)
    .map((s) =>
      s.field
        ? `    need_field(&${slot(s)}, p, ${lit(s.member.name)})?;`
        : `    let f_${s.ident} = need(f_${s.ident}, p, ${lit(s.member.name)})?;`
    )
    .join('\n')
  const result = allFields
    ? ordered
      ? '    x.key_order = key_order;\n    Ok(x)'
      : '    Ok(x)'
    : `    Ok(${name} {\n${members.map((s) => `        ${s.ident}: f_${s.ident},`).join('\n')}${ordered ? '\n        key_order,' : ''}${lengthOrder ? '\n        text_length_orders,' : ''}\n    })`
  const writes = members
    .map((s) => `    o.${s.field ? 'field' : 'member'}(${lit(s.member.name)}, &x.${s.ident}, ${encFn(s.inner)});`)
    .join('\n')
  const encodeBody = members.length === 0 ? '    ObjectWriter::new(out).end();' : `    let mut o = ObjectWriter::new(out);\n${writes}\n    o.end();`
  const rawEncode = rawSlot
    ? '    if let Some(raw) = &x.raw {\n        out.extend(js_value::to_marker_json(raw).encode_utf16());\n        return;\n    }\n'
    : ''
  // The setter's raw slot reaches the strict decoder as the one-key marker it wraps, so a value
  // no layout grid object could be still decodes while the ill-typed fixtures stay refused.
  const rawEntry = rawSlot
    ? `    if let [(key, value)] = entries.as_slice()
        && key_text(key).as_deref() == Some("$rawGrid")
    {
        return Ok(${name} {
            raw: Some(js_value_of(value)),
            ..Default::default()
        });
    }
`
    : ''
  out.push(`#[derive(Clone, Debug, ${allFields ? 'Default, ' : ''}PartialEq)]
pub struct ${name} {
${decls}
}

fn decode_${key}(v: Val, p: &Path<'_>, desc: &str) -> Result<${name}, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(p, desc));
    };
${rawEntry}${locals}
    for (key, value) in entries {
        let at = Path::Member(p, &key);
        match key_text(&key).as_deref() {
${arms}
            _ => return Err(unknown_field(&at)),
        }
    }
${checks}
${result}
}

fn encode_${key}(x: &${name}, out: &mut Vec<u16>) {
${rawEncode}${encodeBody}
}
${rawSlot ? rawHelper() : ''}`)
}

/// The raw-slot decoder's value: a `Val` as the JS value the bindings pass.
function rawHelper(): string {
  return `
/// A raw grid slot's value as a JS value.
fn js_value_of(val: &Val) -> js_value::JsValue {
    use js_value::JsValue;
    match val {
        Val::Undefined => JsValue::Undefined,
        Val::Null => JsValue::Null,
        Val::Bool(b) => JsValue::Bool(*b),
        Val::Num(n) => JsValue::Number(*n),
        Val::Str(s) => JsValue::String(s.clone()),
        Val::Arr(items) => JsValue::Array(items.iter().map(js_value_of).collect()),
        Val::Obj(entries) => {
            let mut object = js_value::JsObject::new();
            for (key, value) in entries {
                object.insert(key.as_slice(), js_value_of(value));
            }
            JsValue::Object(object)
        }
        Val::Bytes(bytes) => JsValue::Bytes(bytes.clone()),
        Val::Map(entries) => JsValue::Map(
            entries
                .iter()
                .map(|(key, value)| (js_value_of(key), js_value_of(value)))
                .collect(),
        ),
        Val::Set(items) => JsValue::Set(items.iter().map(js_value_of).collect()),
        Val::BigInt(text) => JsValue::BigInt(String::from_utf16_lossy(text)),
        Val::Date(text) => JsValue::Date(String::from_utf16_lossy(text)),
    }
}
`
}
function emitKeyed(type: NamedType & { kind: 'keyed' }): void {
  const name = rustName(type.name)
  const entry = `${name}Entry`
  const members = sortedMembers(type.fields).map((m) => slotted(m, false))
  const taken = new Set<string>()
  const variants = members.map((s) => ({ s, variant: variantName(s.member.name, taken) }))
  const key = refKey({ k: 'ref', name: type.name })
  const valueType = (s: Slotted): string => (s.member.optional ? `Slot<${rustType(s.inner)}>` : rustType(s.inner))
  const decode = (s: Slotted, variant: string): string => {
    const desc = lit(describe(s.member.type))
    if (!s.member.optional) return `${entry}::${variant}(${decFn(s.inner)}(value, &at, ${desc})?)`
    return `${entry}::${variant}(dec_slot(value, &at, ${desc}, ${decFn(s.inner)})?)`
  }
  const required = variants.filter((v) => !v.s.member.optional)
  out.push(`/// One entry of \`${type.name}\`, a record over a fixed key set kept in JavaScript key order.
#[derive(Clone, Debug, PartialEq)]
pub enum ${entry} {
${variants.map((v) => `    ${v.variant}(${valueType(v.s)}),`).join('\n')}
}

impl ${entry} {
    pub fn key(&self) -> &'static str {
        match self {
${variants.map((v) => `            ${entry}::${v.variant}(_) => ${lit(v.s.member.name)},`).join('\n')}
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ${name}(pub Vec<${entry}>);

fn decode_${key}(v: Val, p: &Path<'_>, desc: &str) -> Result<${name}, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(p, desc));
    };
    let mut list = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let at = Path::Member(p, &key);
        list.push(match key_text(&key).as_deref() {
${variants.map((v) => `            Some(${lit(v.s.member.name)}) => ${decode(v.s, v.variant)},`).join('\n')}
            _ => return Err(unknown_field(&at)),
        });
    }
${required
  .map(
    (v) =>
      `    if !list.iter().any(|e| matches!(e, ${entry}::${v.variant}(_))) {\n        return Err(missing(&Path::Field(p, ${lit(v.s.member.name)})));\n    }`
  )
  .join('\n')}
    Ok(${name}(list))
}

fn encode_${key}(x: &${name}, out: &mut Vec<u16>) {
    enc_raw("{", out);
    for (i, e) in x.0.iter().enumerate() {
        if i > 0 {
            enc_raw(",", out);
        }
        enc_raw(&format!("\\"{}\\":", e.key()), out);
        match e {
${variants
  .map((v) => {
    const write = v.s.member.optional ? `enc_slot(x, out, ${encFn(v.s.inner)})` : `${encFn(v.s.inner)}(x, out)`
    return `            ${entry}::${v.variant}(x) => ${write},`
  })
  .join('\n')}
        }
    }
    enc_raw("}", out);
}
`)
}

function emitUnion(type: NamedType & { kind: 'union' }): void {
  const name = rustName(type.name)
  const key = refKey({ k: 'ref', name: type.name })
  const tagUnits = `&[${[...type.tag].map((c) => c.charCodeAt(0)).join(', ')}]`
  out.push(`#[derive(Clone, Debug, PartialEq)]
pub enum ${name} {
${type.variants.map((v) => `    ${rustName(v.type)}(${rustName(v.type)}),`).join('\n')}
}

fn decode_${key}(v: Val, p: &Path<'_>, desc: &str) -> Result<${name}, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(p, desc));
    };
    const TAG: &[u16] = ${tagUnits};
    let tag = entries.iter().find(|(k, _)| k == TAG).and_then(|(_, v)| match v {
        Val::Str(s) => key_text(s),
        _ => None,
    });
    let v = Val::Obj(entries);
    match tag.as_deref() {
${type.variants
  .map(
    (variant) =>
      `        Some(${variant.tags.map(lit).join(' | ')}) => {\n            decode_${refKey({ k: 'ref', name: variant.type })}(v, p, ${lit(variant.type)}).map(${name}::${rustName(variant.type)})\n        }`
  )
  .join('\n')}
        _ => Err(format!(
            "InvalidField: {}: expected {}",
            Path::Field(p, ${lit(type.tag)}),
            ${lit(`${type.name}["${type.tag}"]`)}
        )),
    }
}

fn encode_${key}(x: &${name}, out: &mut Vec<u16>) {
    match x {
${type.variants.map((v) => `        ${name}::${rustName(v.type)}(x) => encode_${refKey({ k: 'ref', name: v.type })}(x, out),`).join('\n')}
    }
}
`)
}

function emitOneOf(type: NamedType & { kind: 'oneOf' }): void {
  const name = rustName(type.name)
  const key = refKey({ k: 'ref', name: type.name })
  const members = type.members.map((m) => ({ m, kind: kindOfRef(m), variant: KIND_NAMES[kindOfRef(m)] }))
  out.push(`#[derive(Clone, Debug, PartialEq)]
pub enum ${name} {
${members.map((x) => `    ${x.variant}(${rustType(x.m)}),`).join('\n')}
}

fn decode_${key}(v: Val, p: &Path<'_>, desc: &str) -> Result<${name}, String> {
    match v.kind() {
${members.map((x) => `        ${lit(x.kind)} => ${decFn(x.m)}(v, p, ${lit(describe(x.m))}).map(${name}::${x.variant}),`).join('\n')}
        _ => Err(expected(p, desc)),
    }
}

fn encode_${key}(x: &${name}, out: &mut Vec<u16>) {
    match x {
${members.map((x) => `        ${name}::${x.variant}(x) => ${encFn(x.m)}(x, out),`).join('\n')}
    }
}
`)
}

// --- Node patch -------------------------------------------------------------------------------

function emitPatch(): void {
  const rootType = named(ROOT)
  if (rootType.kind !== 'object') throw new Error('the root is not an object')
  const members = sortedMembers(rootType.fields).map((m) => slotted(m, true))
  const taken = new Set<string>()
  const variants = members.map((s) => ({ s, variant: variantName(s.member.name, taken) }))
  const lengthStyle = (v: { s: Slotted }): 'none' | 'opt' | 'one' =>
    v.s.member.name === 'lineHeight' ? 'opt' : v.s.member.name === 'letterSpacing' ? 'one' : 'none'
  const payload = (v: { s: Slotted }): string => {
    const style = lengthStyle(v)
    if (style === 'opt') return 'Slot<Option<OrderedLength>>'
    if (style === 'one') return 'Slot<OrderedLength>'
    return `Slot<${rustType(v.s.inner)}>`
  }
  out.push(`/// One field a partial node sets, holding \`undefined\` or a value.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeField {
${variants.map((v) => `    ${v.variant}(${payload(v)}),`).join('\n')}
}

impl NodeField {
    pub fn name(&self) -> &'static str {
        match self {
${variants.map((v) => `            NodeField::${v.variant}(_) => ${lit(v.s.member.name)},`).join('\n')}
        }
    }
}

/// A partial node (what a script passes to \`createNode\` or \`updateNode\`), in its own key order.
/// Every key admits \`undefined\`, as \`Partial<SceneNode>\` does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodePatch(pub Vec<NodeField>);

pub(crate) fn decode_node_patch(v: Val) -> Result<NodePatch, String> {
    let p = &Path::Root;
    let Val::Obj(entries) = v else {
        return Err(expected(p, ${lit(`Partial<${ROOT}>`)}));
    };
    let mut list = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let at = Path::Member(p, &key);
        list.push(match key_text(&key).as_deref() {
${variants
  .map((v) => {
    const style = lengthStyle(v)
    const desc = lit(describe(v.s.member.type))
    if (style === 'opt') return `            Some(${lit(v.s.member.name)}) => NodeField::${v.variant}(dec_ordered_opt_length_slot(value, &at, ${desc})?),`
    if (style === 'one') return `            Some(${lit(v.s.member.name)}) => NodeField::${v.variant}(dec_ordered_length_slot(value, &at, ${desc})?),`
    return `            Some(${lit(v.s.member.name)}) => NodeField::${v.variant}(dec_slot(value, &at, ${desc}, ${decFn(v.s.inner)})?),`
  })
  .join('\n')}
            _ => return Err(unknown_field(&at)),
        });
    }
    Ok(NodePatch(list))
}

pub(crate) fn encode_node_patch(x: &NodePatch, out: &mut Vec<u16>) {
    enc_raw("{", out);
    for (i, f) in x.0.iter().enumerate() {
        if i > 0 {
            enc_raw(",", out);
        }
        enc_raw(&format!("\\"{}\\":", f.name()), out);
        match f {
${variants
  .map((v) => {
    const style = lengthStyle(v)
    if (style === 'opt') return `            NodeField::${v.variant}(x) => enc_ordered_opt_length_slot(x, out),`
    if (style === 'one') return `            NodeField::${v.variant}(x) => enc_ordered_length_slot(x, out),`
    return `            NodeField::${v.variant}(x) => enc_slot(x, out, ${encFn(v.s.inner)}),`
  })
  .join('\n')}
        }
    }
    enc_raw("}", out);
}

fn dec_ordered_length_slot(v: Val, p: &Path<'_>, desc: &str) -> Result<Slot<OrderedLength>, String> {
    let key_order = text_length_order(&v).unwrap_or_default();
    dec_slot(v, p, desc, |v, p, desc| {
        Ok(OrderedLength {
            length: decode_text_length(v, p, desc)?,
            key_order: key_order.clone(),
        })
    })
}

fn dec_ordered_opt_length_slot(
    v: Val,
    p: &Path<'_>,
    desc: &str,
) -> Result<Slot<Option<OrderedLength>>, String> {
    let key_order = text_length_order(&v).unwrap_or_default();
    dec_slot(v, p, desc, |v, p, desc| {
        Ok(d_opt_text_length(v, p, desc)?.map(|length| OrderedLength {
            length,
            key_order: key_order.clone(),
        }))
    })
}

fn enc_ordered_length_slot(x: &Slot<OrderedLength>, out: &mut Vec<u16>) {
    enc_slot(x, out, |x: &OrderedLength, out| encode_text_length(&x.length, out));
}

fn enc_ordered_opt_length_slot(x: &Slot<Option<OrderedLength>>, out: &mut Vec<u16>) {
    enc_slot(x, out, |x: &Option<OrderedLength>, out| {
        enc_opt(x, out, |x: &OrderedLength, out| {
            encode_text_length(&x.length, out);
        });
    });
}

pub(crate) fn decode_node(v: Val) -> Result<${rustName(ROOT)}, String> {
    decode_${refKey({ k: 'ref', name: ROOT })}(v, &Path::Root, ${lit(ROOT)})
}

pub(crate) fn encode_node(x: &${rustName(ROOT)}, out: &mut Vec<u16>) {
    encode_${refKey({ k: 'ref', name: ROOT })}(x, out);
}
`)
}

// --- File -------------------------------------------------------------------------------------

for (const type of table.types) {
  switch (type.kind) {
    case 'enum':
      emitEnum(type)
      break
    case 'object':
      emitObject(type)
      break
    case 'keyed':
      emitKeyed(type)
      break
    case 'union':
      emitUnion(type)
      break
    case 'oneOf':
      emitOneOf(type)
      break
  }
}
emitPatch()

// Generating a helper can reach further helpers; run until no new one appears.
let helpers: string[] = []
for (let size = -1; size !== decNeeded.size + encNeeded.size; ) {
  size = decNeeded.size + encNeeded.size
  helpers = [...refFns.keys()].sort(byUnits).flatMap((key) => {
    const ref = refFns.get(key)
    return ref ? refFunctions(key, ref) : []
  })
}
helpers.sort(byUnits)

const header = `// @generated by rust/parity/scene-graph/types/gen/rust.ts from table.json. Do not edit.
//
// The node model of \`${table.source}\`: \`${ROOT}\` and every type it reaches, the ordered
// \`NodePatch\`, decoding from marker JSON with the TS checker's error strings
// (\`rust/parity/scene-graph/types/check.ts\`), and encoding to its canonical text.

use super::value::*;
`
// rustfmt from the crate's folder, so `cargo fmt --check` accepts the file as written.
const formatted = spawnSync('rustfmt', ['--edition', '2024', '--emit', 'stdout'], {
  cwd: dirname(OUT),
  input: `${header}\n${out.join('\n')}\n${helpers.join('\n')}`,
  encoding: 'utf8',
  env: { ...process.env, RUSTUP_TOOLCHAIN: 'stable' },
  maxBuffer: 1 << 28
})
if (formatted.status !== 0) throw new Error(`rustfmt failed: ${formatted.stderr}`)
writeFileSync(OUT, formatted.stdout)
console.log(`generated.rs: ${table.types.length} types, ${helpers.length} helpers`)
