//! `fill-geometry.ts` with the loop and chain drawing of `path-helpers.ts` it uses: path
//! commands encoded as `.fig` command blobs.

use super::paths::{chain_start, chains};
use super::rt::*;

/// Path commands as the blob builder collects them: a code and its arguments.
#[derive(Default)]
struct Sink {
    cmds: Vec<(u8, Vec<V>)>,
}

impl Sink {
    fn move_to(&mut self, x: V, y: V) {
        self.cmds.push((1, vec![x, y]));
    }
    fn line_to(&mut self, x: V, y: V) {
        self.cmds.push((2, vec![x, y]));
    }
    fn cubic_to(&mut self, args: Vec<V>) {
        self.cmds.push((4, args));
    }
    fn close(&mut self) {
        self.cmds.push((0, vec![]));
    }
    fn blob(&self) -> R<V> {
        let mut out = Vec::new();
        for (code, args) in &self.cmds {
            out.push(*code);
            for v in args {
                out.extend_from_slice(&(n(v)? as f32).to_le_bytes());
            }
        }
        Ok(V::Bytes(out))
    }
}

fn straight(seg: &V) -> R<bool> {
    let ts = super::curve::destructure(seg, "tangentStart", "seg")?;
    let te = get(seg, "tangentEnd")?;
    let zero = num(0.0);
    Ok(eq(&get(&ts, "x")?, &zero)
        && eq(&get(&ts, "y")?, &zero)
        && eq(&get(&te, "x")?, &zero)
        && eq(&get(&te, "y")?, &zero))
}

fn directed(path: &mut Sink, seg: &V, vertices: &V, forward: bool) -> R<()> {
    let (a, b) = if forward {
        ("start", "end")
    } else {
        ("end", "start")
    };
    let p0 = at(vertices, &get(seg, a)?)?;
    let p3 = at(vertices, &get(seg, b)?)?;
    let ts = get(seg, "tangentStart")?;
    let te = get(seg, "tangentEnd")?;
    if straight_parts(&ts, &te)? {
        let (x, y) = xy(&p3)?;
        path.line_to(x, y);
        return Ok(());
    }
    let (first, second) = if forward { (&ts, &te) } else { (&te, &ts) };
    let s = |p: &V, t: &V, k: &str| -> R<V> { add(&get(p, k)?, &get(t, k)?) };
    let args = vec![
        s(&p0, first, "x")?,
        s(&p0, first, "y")?,
        s(&p3, second, "x")?,
        s(&p3, second, "y")?,
        get(&p3, "x")?,
        get(&p3, "y")?,
    ];
    path.cubic_to(args);
    Ok(())
}

fn straight_parts(ts: &V, te: &V) -> R<bool> {
    let zero = num(0.0);
    Ok(eq(&get(ts, "x")?, &zero)
        && eq(&get(ts, "y")?, &zero)
        && eq(&get(te, "x")?, &zero)
        && eq(&get(te, "y")?, &zero))
}

struct Corner {
    start: (f64, f64),
    end: (V, V),
    handle_in: (f64, f64),
    handle_out: (f64, f64),
}

fn rounded(from: &V, corner: &V, after: &V, radius: &V) -> R<Option<Corner>> {
    let g = |p: &V, k: &str| -> R<f64> { arith(&get(p, k)?) };
    let in_len = {
        let dx = g(corner, "x")? - g(from, "x")?;
        hypot(dx, g(corner, "y")? - g(from, "y")?)
    };
    let out_len = {
        let dx = g(after, "x")? - g(corner, "x")?;
        hypot(dx, g(after, "y")? - g(corner, "y")?)
    };
    if le(radius, &num(0.0))? || in_len == 0.0 || out_len == 0.0 {
        return Ok(None);
    }
    let in_dir = (
        (g(corner, "x")? - g(from, "x")?) / in_len,
        (g(corner, "y")? - g(from, "y")?) / in_len,
    );
    let out_dir = (
        (g(after, "x")? - g(corner, "x")?) / out_len,
        (g(after, "y")? - g(corner, "y")?) / out_len,
    );
    let dot = in_dir.0 * out_dir.0 + in_dir.1 * out_dir.1;
    let turn = acos(max(-1.0, min(1.0, dot)));
    if turn <= 1e-6 {
        return Ok(None);
    }
    let half_tan = ferrigura_jsmath::node::tan(turn / 2.0);
    let reach = min(min(arith(radius)? * half_tan, in_len / 2.0), out_len / 2.0);
    let handle = (4.0 / 3.0) * ferrigura_jsmath::node::tan(turn / 4.0) * (reach / half_tan);
    let start = (
        g(corner, "x")? - in_dir.0 * reach,
        g(corner, "y")? - in_dir.1 * reach,
    );
    let end = (
        add(&get(corner, "x")?, &num(out_dir.0 * reach))?,
        add(&get(corner, "y")?, &num(out_dir.1 * reach))?,
    );
    let handle_in = (start.0 + in_dir.0 * handle, start.1 + in_dir.1 * handle);
    let handle_out = (
        arith(&end.0)? - out_dir.0 * handle,
        arith(&end.1)? - out_dir.1 * handle,
    );
    Ok(Some(Corner {
        start,
        end,
        handle_in,
        handle_out,
    }))
}

fn acos(x: f64) -> f64 {
    ferrigura_jsmath::node::acos(x)
}

fn draw_corner(path: &mut Sink, c: &Corner) {
    path.line_to(num(c.start.0), num(c.start.1));
    path.cubic_to(vec![
        num(c.handle_in.0),
        num(c.handle_in.1),
        num(c.handle_out.0),
        num(c.handle_out.1),
        c.end.0.clone(),
        c.end.1.clone(),
    ]);
}

fn radius_of(corner: &V, fallback: &V) -> R<V> {
    let r = get(corner, "cornerRadius")?;
    Ok(if nullish(&r) { fallback.clone() } else { r })
}

fn add_loop(path: &mut Sink, lp: &V, segments: &V, vertices: &V, radius: &V) -> R<()> {
    let l = get(lp, "length")?;
    if eq(&l, &num(0.0)) {
        return Ok(());
    }
    let first = at(segments, &get(lp, "0")?)?;
    let mut current = if eq(&l, &num(1.0)) {
        get(&first, "start")?
    } else {
        let second = at(segments, &get(lp, "1")?)?;
        if eq(&get(&first, "end")?, &get(&second, "start")?)
            || eq(&get(&first, "end")?, &get(&second, "end")?)
        {
            get(&first, "start")?
        } else {
            get(&first, "end")?
        }
    };
    let mut order = vec![current.clone()];
    for index in iterate(lp, "loop")? {
        let seg = at(segments, &index)?;
        current = if eq(&get(&seg, "start")?, &current) {
            get(&seg, "end")?
        } else {
            get(&seg, "start")?
        };
        order.push(current.clone());
    }
    let ln = n(&l)?;
    let ord = |i: f64| -> V {
        order
            .get(i as usize)
            .cloned()
            .filter(|_| i >= 0.0 && i.fract() == 0.0)
            .unwrap_or(V::Undefined)
    };
    let corner_at = |index: f64| -> R<Option<Corner>> {
        let incoming = at(segments, &at(lp, &num((index - 1.0 + ln) % ln))?)?;
        let outgoing = at(segments, &at(lp, &num(index % ln))?)?;
        if !straight(&incoming)? || !straight(&outgoing)? {
            return Ok(None);
        }
        let corner = at(vertices, &ord(index))?;
        let from = at(vertices, &ord((index - 1.0 + ln) % ln))?;
        let after = at(vertices, &ord((index + 1.0) % ln))?;
        rounded(&from, &corner, &after, &radius_of(&corner, radius)?)
    };
    let wrap = corner_at(ln)?;
    draw(path, wrap, &order[0], vertices, ln, corner_at, |i| {
        let seg = at(segments, &at(lp, &num(i))?)?;
        let forward = eq(&get(&seg, "start")?, &ord(i));
        Ok((seg, forward))
    })?;
    path.close();
    Ok(())
}

/// The moveTo and per-segment drawing loops share: `wrap` rounds the last corner.
fn draw(
    path: &mut Sink,
    wrap: Option<Corner>,
    first_vertex: &V,
    vertices: &V,
    count: f64,
    corner_at: impl Fn(f64) -> R<Option<Corner>>,
    segment_at: impl Fn(f64) -> R<(V, bool)>,
) -> R<()> {
    match &wrap {
        Some(c) => path.move_to(c.end.0.clone(), c.end.1.clone()),
        None => {
            let begin = at(vertices, first_vertex)?;
            let (x, y) = xy(&begin)?;
            path.move_to(x, y);
        }
    }
    let mut index = 0.0;
    while index < count {
        let last = index == count - 1.0;
        let corner = if last { None } else { corner_at(index + 1.0)? };
        let corner = if last { wrap.as_ref() } else { corner.as_ref() };
        if let Some(c) = corner {
            draw_corner(path, c);
        } else {
            let (seg, forward) = segment_at(index)?;
            directed(path, &seg, vertices, forward)?;
        }
        index += 1.0;
    }
    Ok(())
}

fn add_chain(path: &mut Sink, chain: &[f64], segments: &V, vertices: &V, radius: &V) -> R<()> {
    let first = chain_start(&nums(chain), segments)?;
    let mut order = vec![first.clone()];
    for index in chain {
        let seg = at(segments, &num(*index))?;
        let last = order[order.len() - 1].clone();
        order.push(if eq(&get(&seg, "start")?, &last) {
            get(&seg, "end")?
        } else {
            get(&seg, "start")?
        });
    }
    let l = chain.len();
    let closed = l > 2 && eq(&order[order.len() - 1], &first);
    let corner_at = |index: usize| -> R<Option<Corner>> {
        let incoming = at(segments, &num(chain[index - 1]))?;
        let outgoing = at(segments, &num(chain[index % l]))?;
        if !straight(&incoming)? || !straight(&outgoing)? {
            return Ok(None);
        }
        let corner = at(vertices, &order[index])?;
        let from = at(vertices, &order[index - 1])?;
        let after = at(vertices, &order[(index % l) + 1])?;
        rounded(&from, &corner, &after, &radius_of(&corner, radius)?)
    };
    let wrap = if closed { corner_at(l)? } else { None };
    draw(
        path,
        wrap,
        &first,
        vertices,
        l as f64,
        |i| corner_at(i as usize),
        |i| {
            let seg = at(segments, &num(chain[i as usize]))?;
            let forward = eq(&get(&seg, "start")?, &order[i as usize]);
            Ok((seg, forward))
        },
    )?;
    if closed {
        path.close();
    }
    Ok(())
}

fn add_open(path: &mut Sink, segments: &V, vertices: &V, radius: &V) -> R<()> {
    let mut visited = VSet::new();
    for chain in chains(segments)? {
        if chain.is_empty() {
            continue;
        }
        for index in &chain {
            visited.add(num(*index));
        }
        add_chain(path, &chain, segments, vertices, radius)?;
    }
    let mut i = 0.0;
    while i < len(segments)? {
        if !visited.has(&num(i)) {
            let seg = at(segments, &num(i))?;
            let x = get(&at(vertices, &get(&seg, "start")?)?, "x")?;
            let y = get(&at(vertices, &get(&seg, "start")?)?, "y")?;
            path.move_to(x, y);
            directed(path, &seg, vertices, true)?;
        }
        i += 1.0;
    }
    Ok(())
}

fn loops_blob(region: &V, segments: &V, vertices: &V, radius: &V) -> R<V> {
    let mut sink = Sink::default();
    for lp in iterate(&get(region, "loops")?, "region.loops")? {
        add_loop(&mut sink, &lp, segments, vertices, radius)?;
    }
    sink.blob()
}

pub fn regenerate_fill_geometry(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let existing = arg(a, 1);
    let radius = arg_or(a, 2, num(0.0));
    if eq(&get(&existing, "length")?, &num(0.0)) {
        return Ok(existing);
    }
    let vertices = super::curve::destructure(&network, "vertices", "network")?;
    let segments = get(&network, "segments")?;
    let regions = get(&network, "regions")?;
    let regions_len = get(&regions, "length")?;
    if eq(&regions_len, &get(&existing, "length")?) {
        let mut out = Vec::new();
        for (i, g) in array(&existing, "map", "existing")?.iter().enumerate() {
            let region = ati(&regions, i)?;
            let blob = loops_blob(&region, &segments, &vertices, &radius)?;
            let rule = get(&region, "windingRule")?;
            out.push(spread_with(
                g,
                vec![("windingRule", rule), ("commandsBlob", blob)],
            ));
        }
        return Ok(arr(out));
    }
    if eq(&get(&regions, "length")?, &num(0.0)) && eq(&get(&existing, "length")?, &num(1.0)) {
        let mut sink = Sink::default();
        add_open(&mut sink, &segments, &vertices, &radius)?;
        let first = ati(&existing, 0)?;
        return Ok(arr(vec![spread_with(
            &first,
            vec![("commandsBlob", sink.blob()?)],
        )]));
    }
    if lt(&num(0.0), &get(&regions, "length")?)? {
        let mut out = Vec::new();
        for region in array(&regions, "map", "regions")? {
            let blob = loops_blob(&region, &segments, &vertices, &radius)?;
            let rule = get(&region, "windingRule")?;
            out.push(obj(vec![("windingRule", rule), ("commandsBlob", blob)]));
        }
        return Ok(arr(out));
    }
    if lt(&num(0.0), &get(&segments, "length")?)? {
        let mut sink = Sink::default();
        add_open(&mut sink, &segments, &vertices, &radius)?;
        return Ok(arr(vec![obj(vec![
            ("windingRule", s("NONZERO")),
            ("commandsBlob", sink.blob()?),
        ])]));
    }
    Ok(arr(vec![]))
}
