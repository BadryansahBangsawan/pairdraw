//! The Rust port of `packages/fig/src/node-change/vector/`: vector networks, geometry paths,
//! and style override fills.

#![forbid(unsafe_code)]

mod jsv;

use emit::js;
use jsv::{
    Res, bytes, defined, iterate, join, kind, nullish, number_of, prop, same_value_zero,
    strict_equals, to_js_string, to_number, to_uint32, truthy,
};
use serde_json::{Map, Value, json};

const OUT_OF_BOUNDS: &str = "RangeError: Offset is outside the bounds of the DataView";

/// The style word Figma writes on the one segment a text path starts on.
const TEXT_PATH_START_SEGMENT: u32 = 0x1ff_ffff;

/// Port of `toKiwiWindingRule` (`packages/fig/src/node-change/vector/geometry.ts:10`).
pub fn to_kiwi_winding_rule(rule: Option<String>) -> Result<String, String> {
    Ok(if rule.as_deref() == Some("EVENODD") {
        "ODD"
    } else {
        "NONZERO"
    }
    .into())
}

/// Port of `fromKiwiWindingRule` (`packages/fig/src/node-change/vector/geometry.ts:15`).
pub fn from_kiwi_winding_rule(rule: Option<String>) -> Result<String, String> {
    let even_odd = matches!(rule.as_deref(), Some("ODD" | "EVENODD"));
    Ok(if even_odd { "EVENODD" } else { "NONZERO" }.into())
}

/// `{ ...v }`: the own enumerable properties of `v`.
fn spread(v: Option<&Value>) -> Map<String, Value> {
    let indexed = |items: Vec<Value>| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, x)| (i.to_string(), x))
            .collect()
    };
    match v {
        Some(Value::Object(o)) => match jsv::marker(o) {
            None => o.clone(),
            Some(("$object", inner)) => inner.as_object().cloned().unwrap_or_default(),
            Some(("$bytes" | "$buffer", _)) => indexed(
                bytes(v.unwrap_or(&Value::Null))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|b| json!(b))
                    .collect(),
            ),
            Some(_) => Map::new(),
        },
        Some(Value::Array(items)) => indexed(items.clone()),
        Some(Value::String(s)) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            indexed(units.chunks(1).map(js::utf16_string).collect())
        }
        _ => Map::new(),
    }
}

fn with_winding_rule(path: Option<&Value>, rule: Option<Value>) -> Value {
    let mut copy = spread(path);
    copy.insert("windingRule".into(), rule.unwrap_or_else(js::undefined));
    Value::Object(copy)
}

/// Port of `alignGeometryWindingRules` (`packages/fig/src/node-change/vector/geometry.ts:19`).
pub fn align_geometry_winding_rules(
    geometry: Value,
    vector_network: Option<Value>,
) -> Result<Value, String> {
    let network = vector_network.as_ref().and_then(defined);
    let regions = if nullish(network) {
        None
    } else {
        prop(network, "regions")?
    }
    .filter(|r| !r.is_null())
    .unwrap_or_else(|| json!([]));
    let geometry = defined(&geometry);
    let length = prop(geometry, "length")?;
    let region_count = prop(Some(&regions), "length")?;
    let region_rule = |i: usize| -> Res<Option<Value>> {
        prop(
            prop(Some(&regions), &i.to_string())?.as_ref(),
            "windingRule",
        )
    };
    if strict_equals(length.as_ref(), region_count.as_ref()) {
        let Some(Value::Array(paths)) = geometry else {
            return Err("TypeError: geometry.map is not a function".into());
        };
        let mut out = Vec::new();
        for (i, path) in paths.iter().enumerate() {
            out.push(with_winding_rule(defined(path), region_rule(i)?));
        }
        return Ok(Value::Array(out));
    }
    if length.as_ref().and_then(number_of) == Some(1.0)
        && kind(length.as_ref().unwrap_or(&Value::Null)).is_none_or(|k| k == "$num")
        && to_number(region_count.as_ref())? > 0.0
    {
        let Value::Array(items) = &regions else {
            return Err("TypeError: regions.every is not a function".into());
        };
        for i in 0..items.len() {
            let rule = region_rule(i)?;
            if !strict_equals(rule.as_ref(), region_rule(0)?.as_ref()) {
                return Ok(geometry.cloned().unwrap_or_else(js::undefined));
            }
        }
        let first = prop(geometry, "0")?;
        return Ok(json!([with_winding_rule(first.as_ref(), region_rule(0)?)]));
    }
    Ok(geometry.cloned().unwrap_or_else(js::undefined))
}

/// A `DataView` over a blob's bytes, read from the start.
struct Reader {
    data: Vec<u8>,
    at: usize,
}

impl Reader {
    fn new(data: Option<&Value>) -> Res<Self> {
        if nullish(data) {
            return Err(format!(
                "TypeError: Cannot read properties of {} (reading 'buffer')",
                if data.is_none() { "undefined" } else { "null" }
            ));
        }
        let data = data.and_then(bytes).ok_or_else(|| {
            "TypeError: First argument to DataView constructor must be an ArrayBuffer".to_owned()
        })?;
        Ok(Self { data, at: 0 })
    }

    fn word(&mut self) -> Res<[u8; 4]> {
        let word = self
            .data
            .get(self.at..self.at + 4)
            .and_then(|w| <[u8; 4]>::try_from(w).ok())
            .ok_or_else(|| OUT_OF_BOUNDS.to_owned())?;
        self.at += 4;
        Ok(word)
    }

    fn u32(&mut self) -> Res<u32> {
        self.word().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Res<Value> {
        self.word()
            .map(|w| js::number(f64::from(f32::from_le_bytes(w))))
    }
}

fn point(x: Value, y: Value) -> Value {
    json!({ "x": x, "y": y })
}

/// `readVectorNetworkBlob` (`packages/fig/src/node-change/vector/network.ts:28`).
fn read_network(data: Option<&Value>, table: Option<&Value>) -> Res<(Value, Vec<u32>)> {
    let mut r = Reader::new(data)?;
    let (vertex_count, segment_count, region_count) = (r.u32()?, r.u32()?, r.u32()?);
    let mut styles: Vec<(Option<Value>, Value)> = Vec::new();
    let entries = if nullish(table) {
        Vec::new()
    } else {
        iterate(table, "styleOverrideTable")?
    };
    for entry in entries {
        styles.push((prop(defined(&entry), "styleID")?, entry));
    }
    let mut vertices = Vec::new();
    for _ in 0..vertex_count {
        let style_index = f64::from(r.u32()?);
        let (x, y) = (r.f32()?, r.f32()?);
        let style = styles
            .iter()
            .rev()
            .find(|(key, _)| key.as_ref().and_then(number_of) == Some(style_index))
            .and_then(|(_, entry)| defined(entry));
        let read = |key: &str| -> Res<Option<Value>> {
            if nullish(style) {
                Ok(None)
            } else {
                prop(style, key)
            }
        };
        let mut vertex = Map::new();
        vertex.insert("x".into(), x);
        vertex.insert("y".into(), y);
        let mirroring = read("handleMirroring")?.filter(|m| !m.is_null());
        vertex.insert(
            "handleMirroring".into(),
            mirroring.unwrap_or_else(|| json!("NONE")),
        );
        for key in ["strokeCap", "strokeJoin"] {
            if let Some(value) = read(key)?.filter(|v| truthy(Some(v))) {
                vertex.insert(key.into(), value);
            }
        }
        if let Some(radius) = read("cornerRadius")? {
            vertex.insert("cornerRadius".into(), radius);
        }
        vertices.push(Value::Object(vertex));
    }
    let mut segments = Vec::new();
    let mut segment_styles = Vec::new();
    for _ in 0..segment_count {
        segment_styles.push(r.u32()?);
        let start = r.u32()?;
        let tangent_start = point(r.f32()?, r.f32()?);
        let end = r.u32()?;
        let tangent_end = point(r.f32()?, r.f32()?);
        segments.push(json!({ "start": start, "end": end,
            "tangentStart": tangent_start, "tangentEnd": tangent_end }));
    }
    let mut regions = Vec::new();
    for _ in 0..region_count {
        let rule = if r.u32()? & 1 == 1 {
            "NONZERO"
        } else {
            "EVENODD"
        };
        let mut loops = Vec::new();
        for _ in 0..r.u32()? {
            let mut indexes = Vec::new();
            for _ in 0..r.u32()? {
                indexes.push(r.u32()?);
            }
            loops.push(json!(indexes));
        }
        regions.push(json!({ "windingRule": rule, "loops": loops }));
    }
    let network = json!({ "vertices": vertices, "segments": segments, "regions": regions });
    Ok((network, segment_styles))
}

/// Port of `decodeVectorNetworkBlob` (`packages/fig/src/node-change/vector/network.ts:20`).
pub fn decode_vector_network_blob(
    data: Value,
    style_override_table: Option<Value>,
) -> Result<Value, String> {
    let table = style_override_table.as_ref().and_then(defined);
    read_network(defined(&data), table).map(|(network, _)| network)
}

/// Port of `resolveVectorNetwork` (`packages/fig/src/node-change/vector/geometry.ts:40`).
pub fn resolve_vector_network(nc: Value, blobs: Value) -> Result<Option<Value>, String> {
    resolve_vector_network_ref(&nc, &blobs)
}

/// `resolve_vector_network` over borrowed inputs, so callers need not copy the blob list.
pub fn resolve_vector_network_ref(nc: &Value, blobs: &Value) -> Result<Option<Value>, String> {
    let nc = defined(nc);
    let data = prop(nc, "vectorData")?;
    let Some(index) = (if nullish(data.as_ref()) {
        None
    } else {
        prop(data.as_ref(), "vectorNetworkBlob")?
    }) else {
        return Ok(None);
    };
    let n = to_number(Some(&index))?;
    let length = to_number(prop(defined(blobs), "length")?.as_ref())?;
    if n < 0.0 || n >= length {
        return Ok(None);
    }
    Ok(scaled_network(nc, data.as_ref(), blobs, &index).ok())
}

/// The `try` block of `resolveVectorNetwork`.
fn scaled_network(
    nc: Option<&Value>,
    data: Option<&Value>,
    blobs: &Value,
    index: &Value,
) -> Res<Value> {
    let blob = prop(Some(blobs), &to_js_string(Some(index)))?;
    let table = prop(data, "styleOverrideTable")?;
    let (mut network, _) = read_network(blob.as_ref(), table.as_ref())?;
    let ns = prop(data, "normalizedSize")?;
    let size = prop(nc, "size")?;
    let side = |key: &str| -> Res<Value> {
        let value = if nullish(size.as_ref()) {
            None
        } else {
            prop(size.as_ref(), key)?
        };
        Ok(value.filter(|v| !v.is_null()).unwrap_or_else(|| json!(0)))
    };
    let (node_w, node_h) = (side("x")?, side("y")?);
    let scale = |key: &str, node: &Value| -> Res<f64> {
        if !truthy(ns.as_ref()) {
            return Ok(1.0);
        }
        let n = to_number(prop(ns.as_ref(), key)?.as_ref())?;
        if n > 0.0 && to_number(Some(node))? > 0.0 {
            return Ok(to_number(Some(node))? / n);
        }
        Ok(1.0)
    };
    let (sx, sy) = (scale("x", &node_w)?, scale("y", &node_h)?);
    if sx != 1.0 || sy != 1.0 {
        let times = |v: &Value, s: f64| js::number(number_of(v).unwrap_or(f64::NAN) * s);
        if let Some(Value::Array(vertices)) = network.get_mut("vertices") {
            for v in vertices.iter_mut() {
                v["x"] = times(&v["x"], sx);
                v["y"] = times(&v["y"], sy);
            }
        }
        if let Some(Value::Array(segments)) = network.get_mut("segments") {
            for seg in segments.iter_mut() {
                for key in ["tangentStart", "tangentEnd"] {
                    seg[key] = point(times(&seg[key]["x"], sx), times(&seg[key]["y"], sy));
                }
            }
        }
    }
    Ok(network)
}

fn vertex_style_key(vertex: Option<&Value>) -> Res<String> {
    let read = |key: &str, fallback: &str| -> Res<Value> {
        Ok(prop(vertex, key)?
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| json!(fallback)))
    };
    let parts = [
        read("handleMirroring", "NONE")?,
        read("strokeCap", "")?,
        read("strokeJoin", "")?,
        read("cornerRadius", "")?,
    ];
    Ok(join(&parts, "|"))
}

/// Port of `buildStyleOverrideTable` (`packages/fig/src/node-change/vector/network.ts:124`).
pub fn build_style_override_table(network: Value) -> Result<Value, String> {
    let vertices = prop(defined(&network), "vertices")?;
    let mut style_to_id: Vec<(String, u32)> = Vec::new();
    let mut table = Vec::new();
    for vertex in iterate(vertices.as_ref(), "network.vertices")? {
        let vertex = defined(&vertex);
        let mirroring = prop(vertex, "handleMirroring")?
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| json!("NONE"));
        let cap = prop(vertex, "strokeCap")?;
        let join = prop(vertex, "strokeJoin")?;
        let radius = prop(vertex, "cornerRadius")?;
        let plain = mirroring == "NONE";
        if plain && !truthy(cap.as_ref()) && !truthy(join.as_ref()) && radius.is_none() {
            continue;
        }
        let key = vertex_style_key(vertex)?;
        if style_to_id.iter().any(|(k, _)| *k == key) {
            continue;
        }
        let id = style_to_id.len() as u32 + 1;
        style_to_id.push((key, id));
        let mut entry = Map::new();
        entry.insert("styleID".into(), json!(id));
        if !plain {
            entry.insert("handleMirroring".into(), mirroring);
        }
        for (name, value) in [("strokeCap", cap), ("strokeJoin", join)] {
            if let Some(value) = value.filter(|v| truthy(Some(v))) {
                entry.insert(name.into(), value);
            }
        }
        if let Some(radius) = radius {
            entry.insert("cornerRadius".into(), radius);
        }
        table.push(Value::Object(entry));
    }
    Ok(json!({ "table": table, "styleToId": { "$map": style_to_id } }))
}

/// An `ArrayBuffer` written through a `DataView`, kept only as far as it was written.
struct Writer {
    size: usize,
    buf: Vec<u8>,
    at: usize,
}

impl Writer {
    fn put(&mut self, value: Option<&Value>, float: bool) -> Res<()> {
        let n = to_number(value)?;
        if self.at + 4 > self.size {
            return Err(OUT_OF_BOUNDS.into());
        }
        let word = if float {
            (n as f32).to_le_bytes()
        } else {
            to_uint32(n).to_le_bytes()
        };
        if self.buf.len() < self.at + 4 {
            self.buf.resize(self.at + 4, 0);
        }
        self.buf[self.at..self.at + 4].copy_from_slice(&word);
        self.at += 4;
        Ok(())
    }

    fn u32(&mut self, value: Option<&Value>) -> Res<()> {
        self.put(value, false)
    }

    fn f32(&mut self, value: Option<&Value>) -> Res<()> {
        self.put(value, true)
    }
}

/// `ToIndex` on an `ArrayBuffer` length.
fn buffer_length(n: f64) -> Res<usize> {
    let n = if n.is_nan() { 0.0 } else { n.trunc() };
    if !(0.0..=9_007_199_254_740_991.0).contains(&n) {
        return Err("RangeError: Invalid array buffer length".into());
    }
    Ok(n as usize)
}

/// `styleToId?.get(vertexStyleKey(vertex)) ?? 0`.
fn vertex_style_id(style_to_id: Option<&Value>, vertex: Option<&Value>) -> Res<Value> {
    if nullish(style_to_id) {
        return Ok(json!(0));
    }
    let key = vertex_style_key(vertex)?;
    let Some(("$map", entries)) = style_to_id.and_then(Value::as_object).and_then(jsv::marker)
    else {
        return Err("TypeError: styleToId.get is not a function".into());
    };
    let found = entries.as_array().into_iter().flatten().find_map(|pair| {
        let pair = pair.as_array()?;
        (pair.first()?.as_str() == Some(key.as_str())).then(|| pair.get(1).cloned())?
    });
    Ok(found
        .filter(|v| !nullish(defined(v)))
        .unwrap_or_else(|| json!(0)))
}

/// Port of `encodeVectorNetworkBlob` (`packages/fig/src/node-change/vector/network.ts:158`).
pub fn encode_vector_network_blob(
    network: Value,
    style_to_id: Option<Value>,
    region_style_ids: Option<Value>,
) -> Result<Value, String> {
    let network = defined(&network);
    let style_to_id = style_to_id.as_ref().and_then(defined);
    let region_style_ids = region_style_ids.as_ref().and_then(defined);
    let field = |key: &str| prop(network, key);
    let regions = field("regions")?;
    let mut region_bytes = 0.0;
    for region in iterate(regions.as_ref(), "network.regions")? {
        region_bytes += 8.0;
        let loops = prop(defined(&region), "loops")?;
        for each in iterate(loops.as_ref(), "region.loops")? {
            region_bytes += 4.0 + to_number(prop(defined(&each), "length")?.as_ref())? * 4.0;
        }
    }
    let vertices = field("vertices")?;
    let vertex_count = prop(vertices.as_ref(), "length")?;
    let segments = field("segments")?;
    let segment_count = prop(segments.as_ref(), "length")?;
    let size = 12.0
        + to_number(vertex_count.as_ref())? * 12.0
        + to_number(segment_count.as_ref())? * 28.0
        + region_bytes;
    let mut w = Writer {
        size: buffer_length(size)?,
        buf: Vec::new(),
        at: 0,
    };
    w.u32(vertex_count.as_ref())?;
    w.u32(segment_count.as_ref())?;
    w.u32(prop(regions.as_ref(), "length")?.as_ref())?;
    for vertex in iterate(vertices.as_ref(), "network.vertices")? {
        let vertex = defined(&vertex);
        w.u32(Some(&vertex_style_id(style_to_id, vertex)?))?;
        w.f32(prop(vertex, "x")?.as_ref())?;
        w.f32(prop(vertex, "y")?.as_ref())?;
    }
    for segment in iterate(segments.as_ref(), "network.segments")? {
        let segment = defined(&segment);
        w.u32(Some(&json!(0)))?;
        w.u32(prop(segment, "start")?.as_ref())?;
        let tangent = prop(segment, "tangentStart")?;
        w.f32(prop(tangent.as_ref(), "x")?.as_ref())?;
        w.f32(prop(tangent.as_ref(), "y")?.as_ref())?;
        w.u32(prop(segment, "end")?.as_ref())?;
        let tangent = prop(segment, "tangentEnd")?;
        w.f32(prop(tangent.as_ref(), "x")?.as_ref())?;
        w.f32(prop(tangent.as_ref(), "y")?.as_ref())?;
    }
    let regions = field("regions")?;
    let Some(Value::Array(regions)) = regions else {
        return Err("TypeError: network.regions.entries is not a function".into());
    };
    for (index, region) in regions.iter().enumerate() {
        let region = defined(region);
        let style_id = if nullish(region_style_ids) {
            None
        } else {
            prop(region_style_ids, &index.to_string())?
        }
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!(0));
        let shifted = to_uint32(to_number(Some(&style_id))?).wrapping_shl(1);
        let rule = prop(region, "windingRule")?;
        let even_odd = rule.as_ref().and_then(Value::as_str) == Some("EVENODD");
        w.u32(Some(&json!(shifted | u32::from(!even_odd))))?;
        let loops = prop(region, "loops")?;
        w.u32(prop(loops.as_ref(), "length")?.as_ref())?;
        for each in iterate(loops.as_ref(), "region.loops")? {
            w.u32(prop(defined(&each), "length")?.as_ref())?;
            for segment_index in iterate(defined(&each), "loop")? {
                w.u32(defined(&segment_index))?;
            }
        }
    }
    let mut buf = w.buf;
    buf.resize(w.size, 0);
    Ok(json!({ "$bytes": buf }))
}

/// Port of `textPathStartSegment` (`packages/fig/src/node-change/vector/network.ts:235`).
pub fn text_path_start_segment(blob: Value) -> Result<f64, String> {
    let (_, styles) = read_network(defined(&blob), None)?;
    let index = styles
        .iter()
        .position(|w| w & TEXT_PATH_START_SEGMENT == TEXT_PATH_START_SEGMENT);
    Ok(index.map_or(0.0, |i| i as f64))
}

// ---------------------------------------------------------------------------------------------
// Style override fills & geometry paths (`packages/fig/src/node-change/vector/geometry.ts:85-124`)

fn map_set(entries: &mut Vec<(Value, Value)>, mut key: Value, value: Value) {
    if number_of(&key) == Some(0.0) {
        key = json!(0);
    }
    if let Some((_, slot)) = entries
        .iter_mut()
        .find(|(existing, _)| same_value_zero(Some(existing), Some(&key)))
    {
        *slot = value;
    } else {
        entries.push((key, value));
    }
}

fn map_get(map: &Value, key: Option<&Value>) -> Res<Option<Value>> {
    if nullish(defined(map)) {
        return Ok(None);
    }
    let Some(("$map", entries)) = map.as_object().and_then(jsv::marker) else {
        return Err("TypeError: fillsByStyleId?.get is not a function".into());
    };
    let key = key.and_then(defined);
    Ok(entries.as_array().into_iter().flatten().find_map(|pair| {
        let pair = pair.as_array()?;
        same_value_zero(pair.first().and_then(defined), key)
            .then(|| pair.get(1).and_then(defined).cloned())?
    }))
}

/// Port of `resolveStyleOverrideFills` (`packages/fig/src/node-change/vector/geometry.ts:85`).
pub fn resolve_style_override_fills_with(
    style_override_table: Value,
    colors: Value,
) -> Result<Value, String> {
    let table = if nullish(defined(&style_override_table)) {
        json!([])
    } else {
        style_override_table
    };
    let mut entries = Vec::new();
    for ov in iterate(Some(&table), "(styleOverrideTable ?? [])")? {
        let ov_def = defined(&ov);
        let fill_paints = prop(ov_def, "fillPaints")?;
        if truthy(fill_paints.as_ref()) {
            let len = prop(fill_paints.as_ref(), "length")?;
            if to_number(len.as_ref())? > 0.0 {
                let style_id = prop(ov_def, "styleID")?.unwrap_or_else(js::undefined);
                let converted = fig_paint::convert_fills_with(
                    fill_paints.unwrap_or_else(js::undefined),
                    colors.clone(),
                )?;
                map_set(&mut entries, style_id, Value::Array(converted));
            }
        }
    }
    Ok(json!({ "$map": entries }))
}

/// Port of `resolveVectorStyleOverrideFills` (`packages/fig/src/node-change/vector/geometry.ts:97`).
pub fn resolve_vector_style_override_fills_with(
    source: Value,
    colors: Value,
) -> Result<Value, String> {
    let vd = prop(defined(&source), "vectorData")?;
    let table = if nullish(vd.as_ref()) {
        js::undefined()
    } else {
        prop(vd.as_ref(), "styleOverrideTable")?.unwrap_or_else(js::undefined)
    };
    resolve_style_override_fills_with(table, colors)
}

fn copy_fill(fill: &Value) -> Res<Value> {
    let color = prop(defined(fill), "color")?;
    let mut out = spread(defined(fill));
    out.insert("color".into(), Value::Object(spread(color.as_ref())));
    if let Some(stops) = prop(defined(fill), "gradientStops")?.filter(|v| truthy(Some(v))) {
        let Value::Array(items) = stops else {
            return Err("TypeError: f.gradientStops.map is not a function".into());
        };
        let mut copied = Vec::with_capacity(items.len());
        for gs in items {
            let color = prop(defined(&gs), "color")?;
            let pos = prop(defined(&gs), "position")?.unwrap_or_else(js::undefined);
            copied.push(json!({
                "color": Value::Object(spread(color.as_ref())),
                "position": pos,
            }));
        }
        out.insert("gradientStops".into(), Value::Array(copied));
    }
    if let Some(gt) = prop(defined(fill), "gradientTransform")?.filter(|v| truthy(Some(v))) {
        out.insert("gradientTransform".into(), Value::Object(spread(Some(&gt))));
    }
    if let Some(pts) = prop(defined(fill), "meshPoints")?.filter(|v| truthy(Some(v))) {
        let Value::Array(items) = pts else {
            return Err("TypeError: f.meshPoints.map is not a function".into());
        };
        let mut copied = Vec::with_capacity(items.len());
        for pt in items {
            let pos = prop(defined(&pt), "position")?;
            let color = prop(defined(&pt), "color")?;
            copied.push(json!({
                "position": Value::Object(spread(pos.as_ref())),
                "color": Value::Object(spread(color.as_ref())),
            }));
        }
        out.insert("meshPoints".into(), Value::Array(copied));
    }
    for key in ["patternSpacing", "filters", "noiseSize"] {
        if let Some(v) = prop(defined(fill), key)?.filter(|v| truthy(Some(v))) {
            out.insert(key.into(), Value::Object(spread(Some(&v))));
        }
    }
    Ok(Value::Object(out))
}

pub fn copy_fills(fills: &Value) -> Res<Value> {
    let Some(Value::Array(items)) = defined(fills) else {
        return Err("TypeError: fills.map is not a function".into());
    };
    let mut out = Vec::with_capacity(items.len());
    for fill in items {
        out.push(copy_fill(fill)?);
    }
    Ok(Value::Array(out))
}

/// Port of `resolveGeometryPaths` (`packages/fig/src/node-change/vector/geometry.ts:104`).
pub fn resolve_geometry_paths(
    paths: Value,
    blobs: Value,
    fills_by_style_id: Value,
) -> Result<Vec<Value>, String> {
    resolve_geometry_paths_ref(paths, &blobs, fills_by_style_id)
}

/// `resolve_geometry_paths` over a borrowed blob list.
pub fn resolve_geometry_paths_ref(
    paths: Value,
    blobs: &Value,
    fills_by_style_id: Value,
) -> Result<Vec<Value>, String> {
    if !truthy(defined(&paths)) {
        return Ok(Vec::new());
    }
    if strict_equals(prop(defined(&paths), "length")?.as_ref(), Some(&json!(0))) {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for p in iterate(defined(&paths), "paths")? {
        let p_def = defined(&p);
        let Some(cb) = prop(p_def, "commandsBlob")? else {
            continue;
        };
        if to_number(Some(&cb))? < 0.0 {
            continue;
        }
        let blobs_len = to_number(prop(defined(blobs), "length")?.as_ref())?;
        if to_number(Some(&cb))? >= blobs_len {
            continue;
        }
        let blob = prop(defined(blobs), &to_js_string(Some(&cb)))?.unwrap_or_else(js::undefined);
        let blob_len = prop(defined(&blob), "length")?;
        if strict_equals(blob_len.as_ref(), Some(&json!(0))) {
            continue;
        }
        let style_id = prop(p_def, "styleID")?;
        let fills = if truthy(style_id.as_ref()) {
            map_get(&fills_by_style_id, style_id.as_ref())?
        } else {
            None
        };
        let wr = prop(p_def, "windingRule")?.and_then(|v| v.as_str().map(str::to_owned));
        let copied_fills = match fills {
            Some(ref f)
                if truthy(Some(f)) && to_number(prop(Some(f), "length")?.as_ref())? > 0.0 =>
            {
                copy_fills(f)?
            }
            _ => js::undefined(),
        };
        result.push(json!({
            "windingRule": from_kiwi_winding_rule(wr)?,
            "commandsBlob": blob,
            "fills": copied_fills,
        }));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_network() {
        let network = json!({
            "vertices": [{ "x": 1.5, "y": 2, "handleMirroring": "ANGLE" }, { "x": 0, "y": 0 }],
            "segments": [{ "start": 0, "end": 1, "tangentStart": { "x": 0, "y": 0 },
                "tangentEnd": { "x": 0.25, "y": 0 } }],
            "regions": [{ "windingRule": "EVENODD", "loops": [[0]] }]
        });
        let built = build_style_override_table(network.clone()).unwrap_or_default();
        assert_eq!(
            built["table"],
            json!([{ "styleID": 1, "handleMirroring": "ANGLE" }])
        );
        let blob = encode_vector_network_blob(network, Some(built["styleToId"].clone()), None)
            .unwrap_or_default();
        let table = json!([{ "styleID": 1, "handleMirroring": "ANGLE" }]);
        let decoded = decode_vector_network_blob(blob.clone(), Some(table)).unwrap_or_default();
        assert_eq!(decoded["vertices"][0]["handleMirroring"], "ANGLE");
        assert_eq!(decoded["regions"][0]["windingRule"], "EVENODD");
        assert_eq!(text_path_start_segment(blob), Ok(0.0));
        assert!(decode_vector_network_blob(json!({ "$bytes": [1, 2] }), None).is_err());
    }

    #[test]
    fn resolves_style_fills_and_geometry_paths() {
        let paint = json!({
            "type": "SOLID",
            "color": { "r": 1, "g": 0.32, "b": 0, "a": 1 },
            "opacity": 1,
            "visible": true,
            "blendMode": "NORMAL"
        });
        let map = resolve_style_override_fills_with(
            json!([{ "styleID": 4, "fillPaints": [paint] }]),
            Value::Null,
        )
        .unwrap();
        let paths = resolve_geometry_paths(
            json!([
                { "windingRule": "NONZERO", "commandsBlob": 0, "styleID": 4 },
                { "windingRule": "ODD", "commandsBlob": 1, "styleID": 0 }
            ]),
            json!([{ "$bytes": [1, 2, 3] }, { "$bytes": [4, 5] }]),
            map,
        )
        .unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0]["fills"][0]["color"]["r"], 1);
        assert_eq!(paths[1]["windingRule"], "EVENODD");
        assert_eq!(paths[1]["fills"], js::undefined());
    }
}
