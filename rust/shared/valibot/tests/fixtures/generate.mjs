// Writes expected.json: Valibot 1.5.0's safeParse results for the cases tests/issues.rs builds.
// Run from the worktree root with Node (not Bun):
//   node rust/shared/valibot/tests/fixtures/generate.mjs > rust/shared/valibot/tests/fixtures/expected.json
import * as v from '../../../../../node_modules/valibot/dist/index.mjs'

const enc = (x) => {
  if (x === undefined) return '<undefined>'
  if (typeof x === 'number' && !Number.isFinite(x)) return `<${x}>`
  if (typeof x === 'number' && Object.is(x, -0)) return '<-0>'
  if (typeof x === 'bigint') return `<${x}n>`
  if (Array.isArray(x)) return x.map(enc)
  if (x && typeof x === 'object') {
    if (Object.getPrototypeOf(x) !== Object.prototype) return `<${x.constructor.name}>`
    return Object.fromEntries(Object.entries(x).map(([k, val]) => [k, enc(val)]))
  }
  return x
}
const issue = (i) => ({
  kind: i.kind,
  type: i.type,
  input: enc(i.input),
  expected: i.expected,
  received: i.received,
  message: i.message,
  path: i.path?.map((p) => [p.type, p.origin, enc(p.key), enc(p.value)]) ?? null,
  issues: i.issues?.map(issue) ?? null
})
const result = (r) => ({
  success: r.success,
  typed: r.typed,
  output: enc(r.output),
  issues: r.issues?.map(issue) ?? null
})

const num = v.number()
const fin = v.pipe(v.number(), v.finite())
const said = (issue) => `said ${issue.received} with ${issue.issues?.length ?? 'no'} issues`
const row = v.strictTuple([fin, fin, fin])
// packages/scene-graph/src/paints/schema.ts `paintTransformSchema`
const paintTransform = v.union(
  [
    v.pipe(
      v.strictTuple([row, row]),
      v.transform(([[m00, m01, m02], [m10, m11, m12]]) => ({ m00, m01, m02, m10, m11, m12 }))
    ),
    v.strictObject({ m00: fin, m01: fin, m02: fin, m10: fin, m11: fin, m12: fin })
  ],
  (issue) => `Expected [[a, b, c], [d, e, f]] or { m00, m01, m02, m10, m11, m12 } but received ${issue.received}`
)
const tree = v.object({ name: v.string(), children: v.optional(v.array(v.lazy(() => tree))) })
const cases = {
  number_string: [num, '1'],
  number_nan: [num, NaN],
  number_ok: [num, 5],
  string_number: [v.string(), 5],
  boolean_null: [v.boolean(), null],
  unknown_undefined: [v.unknown(), undefined],
  stringify_quote: [num, 'a"b'],
  stringify_object: [num, {}],
  stringify_array: [num, []],
  stringify_undefined: [num, undefined],
  stringify_bigint: [num, 10n],
  stringify_true: [num, true],
  stringify_map: [num, new Map()],
  stringify_set: [num, new Set()],
  stringify_bytes: [num, new Uint8Array([1])],
  stringify_date: [num, new Date(0)],
  stringify_big_number: [v.string(), 1e21],
  stringify_neg_zero: [v.string(), -0],
  object_issues: [
    v.object({ a: num, b: v.optional(v.string()), c: v.optional(num, 7) }),
    { a: 'x', b: 5, extra: 1 }
  ],
  object_missing: [v.object({ a: num, b: v.optional(v.string()), c: v.optional(num, 7) }), {}],
  object_null: [v.object({ a: num }), null],
  object_array_input: [v.object({ a: num }), []],
  strict_object: [v.strictObject({ a: num }), { a: 1, z: 2, y: 3 }],
  loose_object: [v.looseObject({ a: num }), { a: 1, z: 2 }],
  array_items: [v.array(num), [1, '2', null]],
  nested_path: [v.object({ list: v.array(v.object({ v: num })) }), { list: [{ v: 1 }, { v: 'x' }] }],
  tuple_short: [v.tuple([num, v.string()]), [1]],
  tuple_long: [v.tuple([num, v.string()]), [1, 'a', 3]],
  union_untyped: [v.union([num, v.literal('none')]), 'x'],
  union_ok: [v.union([num, v.literal('none')]), 'none'],
  union_typed: [v.union([v.object({ a: num }), v.object({ b: v.string() })]), { a: 'x', b: 1 }],
  union_one_typed: [v.union([v.object({ a: num }), v.string()]), { a: 'x' }],
  variant_unknown: [
    v.variant('type', [
      v.object({ type: v.literal('a'), x: num }),
      v.object({ type: v.literal('b'), y: v.string() })
    ]),
    { type: 'c' }
  ],
  variant_option: [
    v.variant('type', [
      v.object({ type: v.literal('a'), x: num }),
      v.object({ type: v.literal('b'), y: v.string() })
    ]),
    { type: 'b', y: 1 }
  ],
  variant_missing: [v.variant('type', [v.object({ type: v.literal('a') })]), {}],
  picklist: [v.picklist(['NONE', 'ANGLE']), 'X'],
  record_values: [v.record(v.string(), num), { a: 1, b: 'x' }],
  record_keys: [v.record(v.pipe(v.string(), v.minLength(2)), num), { a: 1, bb: 2 }],
  nullable_null: [v.nullable(num), null],
  nullable_string: [v.nullable(num), 'x'],
  optional_default: [v.optional(num, 3), undefined],
  min_max_low: [v.pipe(num, v.minValue(0), v.maxValue(10)), -1],
  min_max_high: [v.pipe(num, v.minValue(0), v.maxValue(10)), 11],
  finite: [v.pipe(num, v.finite()), Infinity],
  integer: [v.pipe(num, v.integer()), 1.5],
  pipe_continues: [v.pipe(num, v.minValue(5), v.integer()), 1.5],
  pipe_breaks: [v.pipe(v.string(), v.minLength(3), v.trim(), v.minLength(1)), 'a'],
  min_length: [v.pipe(v.string(), v.minLength(3)), 'ab'],
  length: [v.pipe(v.array(num), v.length(3)), [1]],
  length_after_issue: [v.pipe(v.array(num), v.length(3)), ['x']],
  non_empty: [v.pipe(v.string(), v.nonEmpty()), ''],
  non_empty_message: [v.pipe(v.string(), v.nonEmpty('Expected text')), ''],
  trim_ok: [v.pipe(v.string(), v.trim(), v.minLength(1)), '  ab '],
  trim_empty: [v.pipe(v.string(), v.trim(), v.minLength(1)), '   '],
  transform: [v.pipe(v.string(), v.transform((s) => s.length)), 'abc'],
  check_message: [v.pipe(num, v.check((n) => n > 2, 'too small')), 1],
  check_default: [v.pipe(num, v.check((n) => n > 2)), 1],
  raw_check: [v.pipe(v.unknown(), v.rawCheck(({ addIssue }) => addIssue({ message: 'bad' }))), 5],
  raw_check_label: [
    v.pipe(v.unknown(), v.rawCheck(({ addIssue }) => addIssue({ label: 'thing', expected: 'x' }))),
    5
  ],
  parse_json_shape: [v.pipe(v.string(), v.parseJson(), v.object({ a: num })), '{"a":"x"}'],
  parse_json_marker: [v.pipe(v.string(), v.parseJson()), '{"$num":"NaN"}'],
  description: [v.pipe(v.string(), v.description('text')), 'a'],
  custom_type_message: [v.number('need a number'), 'x'],
  lazy_recursive: [tree, { name: 'a', children: [{ name: 1 }, { name: 'b', children: [{ name: 2 }] }] }],
  lazy_ok: [tree, { name: 'a', children: [{ name: 'b', extra: 1 }] }],
  lazy_by_input: [v.lazy((input) => (typeof input === 'string' ? v.string() : v.number())), true],
  lazy_expects: [v.union([v.lazy(() => num), v.string()]), true],
  min_entries_object: [v.pipe(v.record(v.string(), num), v.minEntries(2)), { a: 1 }],
  min_entries_ok: [v.pipe(v.record(v.string(), num), v.minEntries(2)), { a: 1, b: 2 }],
  min_entries_after_issue: [v.pipe(v.record(v.string(), num), v.minEntries(2)), { a: 'x' }],
  min_entries_array: [v.pipe(v.array(num), v.minEntries(1)), []],
  min_entries_string: [v.pipe(v.string(), v.minEntries(3)), 'ab'],
  min_entries_message: [v.pipe(v.object({}), v.minEntries(1, 'need one')), {}],
  min_entries_null: [v.pipe(v.unknown(), v.minEntries(1)), null],
  min_entries_undefined: [v.pipe(v.unknown(), v.minEntries(1)), undefined],
  max_length_string: [v.pipe(v.string(), v.maxLength(2)), 'abc'],
  max_length_array: [v.pipe(v.array(num), v.maxLength(1)), [1, 2]],
  max_length_ok: [v.pipe(v.string(), v.nonEmpty(), v.maxLength(3)), 'abc'],
  strict_tuple_ok: [v.strictTuple([num, num]), [1, 2]],
  strict_tuple_extra: [v.strictTuple([num, num]), [1, 2, 3, 4]],
  strict_tuple_short: [v.strictTuple([num, num]), [1]],
  strict_tuple_item_and_extra: [v.strictTuple([num, num]), ['x', 2, 3]],
  strict_tuple_finite_and_extra: [v.strictTuple([fin]), [Infinity, 2]],
  strict_tuple_not_array: [v.strictTuple([num]), 'x'],
  strict_tuple_message: [v.strictTuple([num], 'one item'), [1, 2]],
  union_message_fn_untyped: [v.union([v.string(), num], said), true],
  union_message_fn_typed: [v.union([v.pipe(num, v.minValue(5)), v.pipe(num, v.maxValue(1))], said), 3],
  union_message_fn_single: [v.union([num, v.pipe(v.string(), v.minLength(3))], said), 'ab'],
  union_message_fn_ok: [v.union([v.string(), num], said), 1],
  transform_rows_ok: [paintTransform, [[1, 0, 0], [0, 1, 0]]],
  transform_rows_extra_row: [paintTransform, [[1, 0, 0], [0, 1, 0], [0, 0, 1]]],
  transform_rows_extra_value: [paintTransform, [[1, 0, 0, 9], [0, 1, 0]]],
  transform_rows_short: [paintTransform, [[1, 0], [0, 1, 0]]],
  transform_rows_infinite: [paintTransform, [[1, 0, Infinity], [0, 1, 0]]],
  transform_fields_ok: [paintTransform, { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }],
  transform_fields_extra: [paintTransform, { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0, x: 1 }],
  transform_fields_nan: [paintTransform, { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: NaN }],
  transform_string: [paintTransform, 'x'],
  transform_null: [paintTransform, null]
}

const out = {}
const outcome = (schema, input) => {
  try {
    return result(v.safeParse(schema, input))
  } catch (error) {
    return { thrown: `${error.constructor.name}: ${error.message}` }
  }
}
for (const [name, [schema, input]] of Object.entries(cases)) out[name] = outcome(schema, input)
const ab = v.object({ a: num, b: num })
out.abort_early = result(v.safeParse(ab, { a: 'x', b: 'y' }, { abortEarly: true }))
out.is_false = v.is(ab, { a: 1, b: 'y' })
out.is_true = v.is(ab, { a: 1, b: 2 })
out.parse_json_error = v.safeParse(v.pipe(v.string(), v.parseJson()), '{').issues.map((i) => [i.kind, i.type, i.expected])
console.log(JSON.stringify(out, null, 1))
