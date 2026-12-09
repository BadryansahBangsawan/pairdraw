#!/usr/bin/env python3
# Usage: python3 rust/tools/wire-patch.py rust/<crate> [--dyn]
# rust-anything 5.2.0 generated wire.rs: `refresh` overwrites both local patches (rust/HANDOFF.md).
# Re-applies the local wire.rs patch after `refresh`: a marker-shaped value (undefined, NaN, ...)
# where the wire expects an object goes through the JSON bridge.
import sys
p = sys.argv[1] + '/src/wire.rs'
t = open(p).read()
old = "        Schema::Obj(fields) => {\n            let o = v.as_object().ok_or_else(|| mismatch(\"an object\", v))?;"
new = ("        // LOCAL PATCH (rust/HANDOFF.md): a marker such as `$undefined` is not an object\n"
       "        // here, so the call goes through the JSON bridge. Re-apply after `refresh`.\n"
       "        Schema::Obj(_) if is_marker_value(v) => {\n"
       "            return Err(mismatch(\"an object\", v));\n"
       "        }\n" + old)
if 'is_marker_value' not in t:
    assert t.count(old) == 1, 'anchor not found'
    t = t.replace(old, new)
    t += ('\nfn is_marker_value(v: &Value) -> bool {\n'
          '    ["$undefined", "$num", "$utf16", "$bigint", "$date", "$bytes", "$buffer", "$map", "$set"]\n'
          '        .iter()\n'
          '        .any(|m| marker(v, m).is_some())\n'
          '}\n')
    open(p, 'w').write(t)
print('patched' if 'is_marker_value' in t else 'not patched')
# --dyn: also the HANDOFF Dyn guard for $map/$set/$bytes/... results (schema-runtime-rs form).
if '--dyn' in sys.argv:
    t = open(p).read()
    old = "        Schema::Dyn => write_dyn(w, v),\n    }\n    Ok(())\n}"
    new = ("        // LOCAL PATCH (rust/HANDOFF.md): the wire has no tag for these markers, so the call\n"
           "        // goes through the JSON bridge, which revives them. Re-apply after `refresh`.\n"
           "        Schema::Dyn if carries_unwireable_marker(v) => {\n"
           "            return Err(mismatch(\"a value the binary wire carries\", v));\n"
           "        }\n" + old)
    if 'carries_unwireable_marker' not in t:
        assert t.count(old) == 1, 'dyn anchor not found'
        t = t.replace(old, new)
        t += ('\nfn carries_unwireable_marker(v: &Value) -> bool {\n'
              '    match v {\n'
              '        Value::Array(items) => items.iter().any(carries_unwireable_marker),\n'
              '        Value::Object(o) => {\n'
              '            ["$bytes", "$buffer", "$map", "$set", "$bigint", "$date"]\n'
              '                .iter()\n'
              '                .any(|m| marker(v, m).is_some())\n'
              '                || o.values().any(carries_unwireable_marker)\n'
              '        }\n'
              '        _ => false,\n'
              '    }\n'
              '}\n')
        open(p, 'w').write(t)
    print('dyn patched')
