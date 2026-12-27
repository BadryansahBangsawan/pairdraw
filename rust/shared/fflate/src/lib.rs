// fflate 0.8.3 (https://github.com/101arrowz/fflate), mirrored in Rust. Its license:
//
// MIT License
//
// Copyright (c) 2026 Arjun Barrett
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! fflate 0.8.3's raw DEFLATE (`lib/index.cjs`): the streaming `Inflate` and `deflateSync` at its
//! default level. Ported line for line, typed-array quirks included (a read past the end is 0, a
//! write past the end is dropped), so output and failures match it byte for byte. Like fflate it
//! is lax: Huffman tables and a stored block's NLEN are not validated.

use std::sync::OnceLock;

const FLEB: [u8; 32] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0, 0, 0, 0,
];
const FDEB: [u8; 32] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 0, 0,
];
const CLIM: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const ERRORS: [&str; 5] = [
    "unexpected EOF",
    "invalid block type",
    "invalid length/literal",
    "invalid distance",
    "stream finished",
];

struct Tables {
    fl: Vec<u16>,
    revfl: Vec<i32>,
    fd: Vec<u16>,
    revfd: Vec<i32>,
    rev: Vec<u16>,
    flt: Vec<u8>,
    fdt: Vec<u8>,
    flm: Vec<u16>,
    flrm: Vec<u16>,
    fdm: Vec<u16>,
    fdrm: Vec<u16>,
}

fn freb(eb: &[u8; 32], mut start: u32) -> (Vec<u16>, Vec<i32>) {
    let mut b = vec![0u16; 31];
    for i in 0..31 {
        // `eb[-1]` is undefined, and `1 << undefined` is 1.
        start += 1 << if i == 0 { 0 } else { eb[i - 1] };
        b[i] = start as u16;
    }
    let mut r = vec![0i32; usize::from(b[30])];
    for i in 1..30 {
        for j in b[i]..b[i + 1] {
            r[usize::from(j)] = ((i32::from(j) - i32::from(b[i])) << 5) | i as i32;
        }
    }
    (b, r)
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let (mut fl, mut revfl) = freb(&FLEB, 2);
        fl[28] = 258;
        revfl[258] = 28;
        let (fd, revfd) = freb(&FDEB, 0);
        let rev = (0..32768u32)
            .map(|i| {
                let mut x = ((i & 0xaaaa) >> 1) | ((i & 0x5555) << 1);
                x = ((x & 0xcccc) >> 2) | ((x & 0x3333) << 2);
                x = ((x & 0xf0f0) >> 4) | ((x & 0x0f0f) << 4);
                ((((x & 0xff00) >> 8) | ((x & 0x00ff) << 8)) >> 1) as u16
            })
            .collect::<Vec<_>>();
        let mut flt = vec![8u8; 288];
        flt[144..256].fill(9);
        flt[256..280].fill(7);
        let fdt = vec![5u8; 32];
        let flm = h_map(&rev, &flt, 9, false);
        let flrm = h_map(&rev, &flt, 9, true);
        let fdm = h_map(&rev, &fdt, 5, false);
        let fdrm = h_map(&rev, &fdt, 5, true);
        Tables {
            fl,
            revfl,
            fd,
            revfd,
            rev,
            flt,
            fdt,
            flm,
            flrm,
            fdm,
            fdrm,
        }
    })
}

fn rev_at(rev: &[u16], v: usize) -> u32 {
    rev.get(v).map_or(0, |r| u32::from(*r))
}

/// `hMap`: a Huffman code (`r` false) or decoding table (`r` true) from code lengths.
fn h_map(rev: &[u16], cd: &[u8], mb: u8, r: bool) -> Vec<u16> {
    let mb = usize::from(mb);
    let mut l = vec![0u16; mb];
    for &c in cd {
        if c != 0
            && let Some(slot) = l.get_mut(usize::from(c) - 1)
        {
            *slot = slot.wrapping_add(1);
        }
    }
    let mut le = vec![0u16; mb];
    for i in 1..mb {
        le[i] = (u32::from(le[i - 1]) + u32::from(l[i - 1])).wrapping_shl(1) as u16;
    }
    let mut take = |c: u8| -> u32 {
        let slot = &mut le[usize::from(c) - 1];
        let v = *slot;
        *slot = v.wrapping_add(1);
        u32::from(v)
    };
    if r {
        let mut co = vec![0u16; 1 << mb];
        let rvb = 15 - mb as u32;
        for (i, &c) in cd.iter().enumerate() {
            if c != 0 {
                let sv = ((i << 4) | usize::from(c)) as u16;
                let r1 = mb as u32 - u32::from(c);
                let mut v = take(c) << r1;
                let m = v | ((1 << r1) - 1);
                while v <= m {
                    if let Some(slot) = co.get_mut((rev_at(rev, v as usize) >> rvb) as usize) {
                        *slot = sv;
                    }
                    v += 1;
                }
            }
        }
        co
    } else {
        cd.iter()
            .map(|&c| {
                if c == 0 {
                    0
                } else {
                    (rev_at(rev, take(c) as usize) >> (15 - u32::from(c))) as u16
                }
            })
            .collect()
    }
}

fn at(d: &[u8], i: usize) -> u32 {
    d.get(i).map_or(0, |b| u32::from(*b))
}

fn bits(d: &[u8], p: usize, m: u32) -> u32 {
    let o = p / 8;
    ((at(d, o) | (at(d, o + 1) << 8)) >> (p & 7)) & m
}

fn bits16(d: &[u8], p: usize) -> u32 {
    let o = p / 8;
    (at(d, o) | (at(d, o + 1) << 8) | (at(d, o + 2) << 16)) >> (p & 7)
}

fn shft(p: usize) -> usize {
    p.div_ceil(8)
}

fn max(a: &[u8]) -> u8 {
    a.iter().copied().max().unwrap_or(0)
}

/// fflate's error for code `i`.
fn err(i: usize) -> String {
    ERRORS[i].to_string()
}

/// A typed array: reads past its length are 0, writes past it are dropped.
fn put(buf: &mut [u8], i: usize, v: u8) {
    if let Some(slot) = buf.get_mut(i) {
        *slot = v;
    }
}

/// `cbuf`: grows the output to hold at least `l` bytes.
fn cbuf(buf: &mut Vec<u8>, l: usize) {
    if l > buf.len() {
        let n = (buf.len() * 2).max(l);
        buf.resize(n, 0);
    }
}

#[derive(Default)]
struct State {
    /// 0 while more input may follow, 1 for the last push.
    i: u8,
    b: usize,
    p: usize,
    f: u32,
    l: Option<Vec<u16>>,
    d: Option<Vec<u16>>,
    m: u8,
    n: u8,
}

/// `inflt` over a stream's window `buf`: returns the length of the bytes it hands back.
fn inflt(dat: &[u8], st: &mut State, buf: &mut Vec<u8>, resize: bool) -> Result<usize, String> {
    let t = tables();
    let sl = dat.len();
    if sl == 0 || (st.f != 0 && st.l.is_none()) {
        return Ok(buf.len());
    }
    let no_st = st.i != 0;
    let mut fin = st.f;
    let mut pos = st.p;
    let mut bt = st.b;
    let mut lm = st.l.clone();
    let mut dm = st.d.clone();
    let (mut lbt, mut dbt) = (st.m, st.n);
    let tbts = sl * 8;
    'blocks: loop {
        if lm.is_none() {
            fin = bits(dat, pos, 1);
            let kind = bits(dat, pos + 1, 3);
            pos += 3;
            if kind == 0 {
                let s = shft(pos) + 4;
                let l = (at(dat, s - 4) | (at(dat, s - 3) << 8)) as usize;
                let end = s + l;
                if end > sl {
                    if no_st {
                        return Err(err(0));
                    }
                    break 'blocks;
                }
                if resize {
                    cbuf(buf, bt + l);
                } else if bt + l > buf.len() {
                    // `buf.set(chunk, bt)` on a fixed `out` buffer.
                    return Err("RangeError: offset is out of bounds".to_owned());
                }
                buf[bt..bt + l].copy_from_slice(&dat[s..end]);
                bt += l;
                st.b = bt;
                pos = end * 8;
                st.p = pos;
                st.f = fin;
                if fin != 0 {
                    break 'blocks;
                }
                continue 'blocks;
            } else if kind == 1 {
                lm = Some(t.flrm.clone());
                dm = Some(t.fdrm.clone());
                lbt = 9;
                dbt = 5;
            } else if kind == 2 {
                let h_lit = bits(dat, pos, 31) as usize + 257;
                let hc_len = bits(dat, pos + 10, 15) as usize + 4;
                let tl = h_lit + bits(dat, pos + 5, 31) as usize + 1;
                pos += 14;
                let mut ldt = vec![0u8; tl];
                let mut clt = [0u8; 19];
                for i in 0..hc_len {
                    clt[CLIM[i]] = bits(dat, pos + i * 3, 7) as u8;
                }
                pos += hc_len * 3;
                let clb = max(&clt);
                let clbmsk = (1u32 << clb) - 1;
                let clm = h_map(&t.rev, &clt, clb, true);
                let mut i = 0;
                while i < tl {
                    let r = u32::from(clm[bits(dat, pos, clbmsk) as usize]);
                    pos += (r & 15) as usize;
                    let s = r >> 4;
                    if s < 16 {
                        put(&mut ldt, i, s as u8);
                        i += 1;
                    } else {
                        let (mut n, c) = match s {
                            16 => {
                                let n = 3 + bits(dat, pos, 3);
                                pos += 2;
                                (n, i.checked_sub(1).map_or(0, |p| ldt[p]))
                            }
                            17 => {
                                let n = 3 + bits(dat, pos, 7);
                                pos += 3;
                                (n, 0)
                            }
                            _ => {
                                let n = 11 + bits(dat, pos, 127);
                                pos += 7;
                                (n, 0)
                            }
                        };
                        while n > 0 {
                            put(&mut ldt, i, c);
                            i += 1;
                            n -= 1;
                        }
                    }
                }
                let (lt, dt) = ldt.split_at(h_lit);
                lbt = max(lt);
                dbt = max(dt);
                lm = Some(h_map(&t.rev, lt, lbt, true));
                dm = Some(h_map(&t.rev, dt, dbt, true));
            } else {
                return Err(err(1));
            }
            if pos > tbts {
                if no_st {
                    return Err(err(0));
                }
                break 'blocks;
            }
        }
        if resize {
            cbuf(buf, bt + 131_072);
        }
        let lms = (1u32 << lbt) - 1;
        let dms = (1u32 << dbt) - 1;
        let mut lpos = pos;
        let lmap = lm.clone().unwrap_or_default();
        let dmap = dm.clone().unwrap_or_default();
        loop {
            let c = u32::from(
                lmap.get((bits16(dat, pos) & lms) as usize)
                    .copied()
                    .unwrap_or(0),
            );
            let sym = c >> 4;
            pos += (c & 15) as usize;
            if pos > tbts {
                if no_st {
                    return Err(err(0));
                }
                break;
            }
            if c == 0 {
                return Err(err(2));
            }
            if sym < 256 {
                put(buf, bt, sym as u8);
                bt += 1;
            } else if sym == 256 {
                lpos = pos;
                lm = None;
                break;
            } else {
                let mut add = sym as usize - 254;
                if sym > 264 {
                    let i = sym as usize - 257;
                    let b = FLEB[i];
                    add = bits(dat, pos, (1 << b) - 1) as usize + usize::from(t.fl[i]);
                    pos += usize::from(b);
                }
                let d = u32::from(
                    dmap.get((bits16(dat, pos) & dms) as usize)
                        .copied()
                        .unwrap_or(0),
                );
                let dsym = (d >> 4) as usize;
                if d == 0 {
                    return Err(err(3));
                }
                pos += (d & 15) as usize;
                // `fd[31]` is undefined: the distance is NaN, and every copied byte reads 0.
                let mut dt = t.fd.get(dsym).map(|v| usize::from(*v));
                if dsym > 3 {
                    let b = FDEB[dsym];
                    dt = dt.map(|v| v + (bits16(dat, pos) & ((1 << b) - 1)) as usize);
                    pos += usize::from(b);
                }
                if pos > tbts {
                    if no_st {
                        return Err(err(0));
                    }
                    break;
                }
                if resize {
                    cbuf(buf, bt + 131_072);
                }
                let end = bt + add;
                match dt {
                    Some(dt) => {
                        if bt < dt {
                            return Err(err(3));
                        }
                        while bt < end {
                            let v = buf.get(bt - dt).copied().unwrap_or(0);
                            put(buf, bt, v);
                            bt += 1;
                        }
                    }
                    None => {
                        while bt < end {
                            put(buf, bt, 0);
                            bt += 1;
                        }
                    }
                }
            }
            lpos = pos;
        }
        st.l = lm.clone();
        st.p = lpos;
        st.b = bt;
        st.f = fin;
        if lm.is_some() {
            fin = 1;
            st.m = lbt;
            st.d = dm.clone();
            st.n = dbt;
        }
        if fin != 0 {
            break;
        }
    }
    Ok(bt.min(buf.len()))
}

/// `inflateSync(data, { out: new Uint8Array(out_len) })`: raw DEFLATE inflated into a buffer of
/// fixed size. Output past it is dropped (the buffer it returns is never longer than `out_len`),
/// and a stored block that does not fit fails as `TypedArray.prototype.set` does.
pub fn inflate_sync_into(dat: &[u8], out_len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; out_len];
    let mut st = State {
        i: 2,
        ..State::default()
    };
    let end = inflt(dat, &mut st, &mut buf, false)?;
    buf.truncate(end);
    Ok(buf)
}

/// fflate's streaming `Inflate`: each push hands back what it unpacked.
pub struct Inflate {
    s: State,
    o: Vec<u8>,
    p: Vec<u8>,
    d: bool,
}

impl Default for Inflate {
    fn default() -> Self {
        Self::new()
    }
}

impl Inflate {
    pub fn new() -> Self {
        Self {
            s: State::default(),
            o: vec![0; 32768],
            p: Vec::new(),
            d: false,
        }
    }

    /// `push(chunk, final)`; `ondata` sees each piece and may fail the stream.
    pub fn push(
        &mut self,
        chunk: &[u8],
        last: bool,
        ondata: &mut dyn FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.d {
            return Err(err(4));
        }
        if self.p.is_empty() {
            self.p = chunk.to_vec();
        } else {
            self.p.extend_from_slice(chunk);
        }
        self.d = last;
        self.s.i = u8::from(last);
        let bts = self.s.b;
        let dt = inflt(&self.p, &mut self.s, &mut self.o, true)?;
        let end = self.s.b.min(dt);
        ondata(self.o.get(bts.min(end)..end).unwrap_or_default())?;
        let start = self.s.b.saturating_sub(32768).min(dt);
        self.o = self.o[start..dt].to_vec();
        self.s.b = self.o.len();
        let consumed = (self.s.p / 8).min(self.p.len());
        self.p.drain(..consumed);
        self.s.p &= 7;
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Deflate

fn wbits(d: &mut [u8], p: usize, v: u32) {
    let v = v << (p & 7);
    let o = p / 8;
    if let Some(x) = d.get_mut(o) {
        *x |= v as u8;
    }
    if let Some(x) = d.get_mut(o + 1) {
        *x |= (v >> 8) as u8;
    }
}

fn wbits16(d: &mut [u8], p: usize, v: u32) {
    wbits(d, p, v);
    let v = v << (p & 7);
    if let Some(x) = d.get_mut(p / 8 + 2) {
        *x |= (v >> 16) as u8;
    }
}

struct Node {
    s: i32,
    f: u32,
    l: usize,
    r: usize,
}

fn ln(nodes: &[Node], n: usize, l: &mut [u16], d: u16) -> u16 {
    let node = &nodes[n];
    if node.s == -1 {
        let (a, b) = (node.l, node.r);
        ln(nodes, a, l, d + 1).max(ln(nodes, b, l, d + 1))
    } else {
        l[node.s as usize] = d;
        d
    }
}

/// `hTree`: code lengths at most `mb` bits from a frequency table.
fn h_tree(d: &[u16], mb: u16) -> (Vec<u8>, u8) {
    let mut nodes: Vec<Node> = Vec::new();
    let mut t: Vec<usize> = Vec::new();
    for (i, &f) in d.iter().enumerate() {
        if f != 0 {
            nodes.push(Node {
                s: i as i32,
                f: u32::from(f),
                l: 0,
                r: 0,
            });
            t.push(nodes.len() - 1);
        }
    }
    let s = t.len();
    let mut t2 = t.clone();
    if s == 0 {
        return (Vec::new(), 0);
    }
    if s == 1 {
        let sym = nodes[t[0]].s as usize;
        let mut v = vec![0u8; sym + 1];
        v[sym] = 1;
        return (v, 1);
    }
    t.sort_by_key(|&n| nodes[n].f);
    nodes.push(Node {
        s: -1,
        f: 25001,
        l: 0,
        r: 0,
    });
    t.push(nodes.len() - 1);
    let join = |nodes: &mut Vec<Node>, l: usize, r: usize| {
        nodes.push(Node {
            s: -1,
            f: nodes[l].f + nodes[r].f,
            l,
            r,
        });
        nodes.len() - 1
    };
    let (mut i0, mut i1, mut i2) = (0, 1, 2);
    t[0] = join(&mut nodes, t[0], t[1]);
    while i1 != s - 1 {
        let l = if nodes[t[i0]].f < nodes[t[i2]].f {
            i0 += 1;
            t[i0 - 1]
        } else {
            i2 += 1;
            t[i2 - 1]
        };
        let r = if i0 != i1 && nodes[t[i0]].f < nodes[t[i2]].f {
            i0 += 1;
            t[i0 - 1]
        } else {
            i2 += 1;
            t[i2 - 1]
        };
        t[i1] = join(&mut nodes, l, r);
        i1 += 1;
    }
    let max_sym = t2.iter().map(|&n| nodes[n].s).max().unwrap_or(0) as usize;
    let mut tr = vec![0u16; max_sym + 1];
    let mut mbt = ln(&nodes, t[i1 - 1], &mut tr, 0);
    if mbt > mb {
        let mut i = 0;
        let mut dt: i64 = 0;
        let lft = mbt - mb;
        let cst = 1i64 << lft;
        t2.sort_by(|&a, &b| {
            let (a, b) = (&nodes[a], &nodes[b]);
            tr[b.s as usize].cmp(&tr[a.s as usize]).then(a.f.cmp(&b.f))
        });
        while i < s {
            let sym = nodes[t2[i]].s as usize;
            if tr[sym] > mb {
                dt += cst - (1i64 << (mbt - tr[sym]));
                tr[sym] = mb;
            } else {
                break;
            }
            i += 1;
        }
        dt >>= lft;
        while dt > 0 {
            let sym = nodes[t2[i]].s as usize;
            if tr[sym] < mb {
                dt -= 1i64 << (mb - tr[sym] - 1);
                tr[sym] += 1;
            } else {
                i += 1;
            }
        }
        let mut i = i as isize;
        while i >= 0 && dt != 0 {
            let sym = nodes[t2[i as usize]].s as usize;
            if tr[sym] == mb {
                tr[sym] -= 1;
                dt += 1;
            }
            i -= 1;
        }
        mbt = mb;
    }
    (tr.iter().map(|&x| x as u8).collect(), mbt as u8)
}

/// `lc`: the run-length coded code lengths, and how many lengths they cover.
fn lc(c: &[u8]) -> (Vec<u16>, usize) {
    let mut s = c.len();
    while s > 0 {
        s -= 1;
        if c[s] != 0 {
            break;
        }
    }
    s += 1;
    let get = |i: usize| c.get(i).copied();
    let mut cl: Vec<u16> = Vec::new();
    let mut cln = get(0);
    let mut cls: i64 = 1;
    for i in 1..=s {
        if get(i) == cln && i != s {
            cls += 1;
        } else {
            let zero = cln.unwrap_or(0) == 0;
            if zero && cls > 2 {
                while cls > 138 {
                    cl.push(32754);
                    cls -= 138;
                }
                if cls > 2 {
                    cl.push(if cls > 10 {
                        (((cls - 11) << 5) | 28690) as u16
                    } else {
                        (((cls - 3) << 5) | 12305) as u16
                    });
                    cls = 0;
                }
            } else if cls > 3 {
                cl.push(u16::from(cln.unwrap_or(0)));
                cls -= 1;
                while cls > 6 {
                    cl.push(8304);
                    cls -= 6;
                }
                if cls > 2 {
                    cl.push((((cls - 3) << 5) | 8208) as u16);
                    cls = 0;
                }
            }
            while cls > 0 {
                cl.push(u16::from(cln.unwrap_or(0)));
                cls -= 1;
            }
            cls = 1;
            cln = get(i);
        }
    }
    cl.truncate(s);
    (cl, s)
}

fn clen(cf: &[u16], cl: &[u8]) -> u64 {
    cl.iter()
        .zip(cf)
        .map(|(l, f)| u64::from(*l) * u64::from(*f))
        .sum()
}

fn wfblk(out: &mut [u8], pos: usize, dat: &[u8]) -> usize {
    let s = dat.len();
    let o = shft(pos + 2);
    put(out, o, (s & 255) as u8);
    put(out, o + 1, ((s >> 8) & 255) as u8);
    put(out, o + 2, (s & 255) as u8 ^ 255);
    put(out, o + 3, ((s >> 8) & 255) as u8 ^ 255);
    for (i, b) in dat.iter().enumerate() {
        put(out, o + i + 4, *b);
    }
    (o + 4 + s) * 8
}

fn get16(a: &[u16], i: usize) -> u32 {
    a.get(i).map_or(0, |v| u32::from(*v))
}

fn get8(a: &[u8], i: usize) -> usize {
    a.get(i).map_or(0, |v| usize::from(*v))
}

struct Block<'a> {
    dat: &'a [u8],
    syms: &'a [i32],
    lf: &'a mut [u16],
    df: &'a [u16],
    eb: u64,
    bs: usize,
    bl: usize,
}

fn wblk(out: &mut [u8], last: bool, b: Block, mut p: usize) -> usize {
    let t = tables();
    wbits(out, p, u32::from(last));
    p += 1;
    b.lf[256] = b.lf[256].wrapping_add(1);
    let (dlt, mlb) = h_tree(b.lf, 15);
    let (ddt, mdb) = h_tree(b.df, 15);
    let (lclt, nlc) = lc(&dlt);
    let (lcdt, ndc) = lc(&ddt);
    let mut lcfreq = [0u16; 19];
    for x in lclt.iter().chain(&lcdt) {
        let k = usize::from(x & 31);
        lcfreq[k] = lcfreq[k].wrapping_add(1);
    }
    let (lct, mlcb) = h_tree(&lcfreq, 7);
    let mut nlcc = 19;
    while nlcc > 4 && get8(&lct, CLIM[nlcc - 1]) == 0 {
        nlcc -= 1;
    }
    let flen = ((b.bl + 5) << 3) as u64;
    let ftlen = clen(b.lf, &t.flt) + clen(b.df, &t.fdt) + b.eb;
    let dtlen = clen(b.lf, &dlt)
        + clen(b.df, &ddt)
        + b.eb
        + 14
        + 3 * nlcc as u64
        + clen(&lcfreq, &lct)
        + 2 * u64::from(lcfreq[16])
        + 3 * u64::from(lcfreq[17])
        + 7 * u64::from(lcfreq[18]);
    if flen <= ftlen && flen <= dtlen {
        return wfblk(out, p, &b.dat[b.bs..b.bs + b.bl]);
    }
    let dynamic = dtlen < ftlen;
    wbits(out, p, 1 + u32::from(dynamic));
    p += 2;
    let (lm, ll, dm, dl);
    if dynamic {
        lm = h_map(&t.rev, &dlt, mlb, false);
        ll = dlt.clone();
        dm = h_map(&t.rev, &ddt, mdb, false);
        dl = ddt.clone();
        let llm = h_map(&t.rev, &lct, mlcb, false);
        wbits(out, p, (nlc - 257) as u32);
        wbits(out, p + 5, (ndc - 1) as u32);
        wbits(out, p + 10, (nlcc - 4) as u32);
        p += 14;
        for (i, &k) in CLIM.iter().enumerate().take(nlcc) {
            wbits(out, p + 3 * i, get8(&lct, k) as u32);
        }
        p += 3 * nlcc;
        for clct in [&lclt, &lcdt] {
            for &x in clct.iter() {
                let len = usize::from(x & 31);
                wbits(out, p, get16(&llm, len));
                p += get8(&lct, len);
                if len > 15 {
                    wbits(out, p, u32::from((x >> 5) & 127));
                    p += usize::from(x >> 12);
                }
            }
        }
    } else {
        lm = t.flm.clone();
        ll = t.flt.clone();
        dm = t.fdm.clone();
        dl = t.fdt.clone();
    }
    for &sym in b.syms {
        if sym > 255 {
            let len = ((sym >> 18) & 31) as usize;
            wbits16(out, p, get16(&lm, len + 257));
            p += get8(&ll, len + 257);
            if len > 7 {
                wbits(out, p, ((sym >> 23) & 31) as u32);
                p += usize::from(FLEB[len]);
            }
            let dst = (sym & 31) as usize;
            wbits16(out, p, get16(&dm, dst));
            p += get8(&dl, dst);
            if dst > 3 {
                wbits16(out, p, ((sym >> 5) & 8191) as u32);
                p += usize::from(FDEB[dst]);
            }
        } else {
            wbits16(out, p, get16(&lm, sym as usize));
            p += get8(&ll, sym as usize);
        }
    }
    wbits16(out, p, get16(&lm, 256));
    p + get8(&ll, 256)
}

/// `deflateSync(dat)`: level 6, the memory level fflate picks from the input's length.
pub fn deflate_sync(dat: &[u8]) -> Vec<u8> {
    deflate(dat, 6)
}

/// `zlibSync(dat, { level })` for the levels 1 to 9; `None` for a level without compression.
pub fn zlib_sync(dat: &[u8], level: u8) -> Option<Vec<u8>> {
    if !(1..=9).contains(&level) {
        return None;
    }
    let mark: u8 = match level {
        1..=5 => 1,
        9 => 3,
        _ => 2,
    };
    let second = mark << 6;
    let mut out = vec![
        120,
        second | (31 - ((120 << 8 | u32::from(second)) % 31) as u8),
    ];
    out.extend(deflate(dat, level));
    let (mut a, mut b) = (1u32, 0u32);
    for piece in dat.chunks(2655) {
        for byte in piece {
            a += u32::from(*byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    out.extend((b << 16 | a).to_be_bytes());
    Some(out)
}

/// fflate's nice length and longest chain per level (`deo`).
const LEVELS: [(usize, i32); 9] = [
    (8, 4),
    (16, 8),
    (16, 16),
    (16, 32),
    (32, 32),
    (128, 128),
    (128, 256),
    (258, 1024),
    (258, 4096),
];

fn deflate(dat: &[u8], level: u8) -> Vec<u8> {
    let t = tables();
    let s = dat.len();
    let plvl = ((s as f64).ln().clamp(8.0, 13.0) * 1.5).ceil() as u32;
    let mut o = vec![0u8; s + 5 * (1 + s.div_ceil(7000))];
    let mut pos = 0;
    let (n, c) = LEVELS[usize::from(level) - 1];
    let msk = (1usize << plvl) - 1;
    let mut prev = vec![0u16; 32768];
    let mut head = vec![0u16; msk + 1];
    let bs1 = plvl.div_ceil(3);
    let bs2 = 2 * bs1;
    let byte =
        |i: isize| -> Option<u8> { usize::try_from(i).ok().and_then(|i| dat.get(i).copied()) };
    let num = |i: isize| u32::from(byte(i).unwrap_or(0));
    let hsh = |i: isize| ((num(i) ^ (num(i + 1) << bs1) ^ (num(i + 2) << bs2)) as usize) & msk;
    let mut syms = vec![0i32; 25000];
    let mut lf = [0u16; 288];
    let mut df = [0u16; 32];
    let (mut lc1, mut eb, mut li, mut wi, mut bs) = (0u32, 0u64, 0usize, 0usize, 0usize);
    let mut i = 0usize;
    let sym = |syms: &mut Vec<i32>, li: &mut usize, v: i32| {
        if let Some(slot) = syms.get_mut(*li) {
            *slot = v;
        }
        *li += 1;
    };
    while i + 2 < s {
        let hv = hsh(i as isize);
        let mut imod = i & 32767;
        let mut pimod = usize::from(head[hv]);
        prev[imod] = pimod as u16;
        head[hv] = imod as u16;
        if wi <= i {
            let rem = s - i;
            if (lc1 > 7000 || li > 24576) && rem > 423 {
                let block = Block {
                    dat,
                    syms: &syms[..li.min(syms.len())],
                    lf: &mut lf,
                    df: &df,
                    eb,
                    bs,
                    bl: i - bs,
                };
                pos = wblk(&mut o, false, block, pos);
                li = 0;
                lc1 = 0;
                eb = 0;
                bs = i;
                lf[..286].fill(0);
                df[..30].fill(0);
            }
            let (mut l, mut d) = (2usize, 0usize);
            let mut ch = c;
            let mut dif = imod.wrapping_sub(pimod) & 32767;
            if rem > 2 && hv == hsh(i as isize - dif as isize) {
                let maxn = n.min(rem) - 1;
                let maxd = 32767.min(i);
                let ml = 258.min(rem);
                loop {
                    ch -= 1;
                    if !(dif <= maxd && ch != 0 && imod != pimod) {
                        break;
                    }
                    let ii = i as isize;
                    let di = dif as isize;
                    if byte(ii + l as isize) == byte(ii + l as isize - di) {
                        let mut nl = 0usize;
                        while nl < ml && byte(ii + nl as isize) == byte(ii + nl as isize - di) {
                            nl += 1;
                        }
                        if nl > l {
                            l = nl;
                            d = dif;
                            if nl > maxn {
                                break;
                            }
                            let mmd = dif.min(nl - 2);
                            let mut md = 0;
                            for j in 0..mmd {
                                let ti = (i - dif + j) & 32767;
                                let pti = usize::from(prev[ti]);
                                let cd = ti.wrapping_sub(pti) & 32767;
                                if cd > md {
                                    md = cd;
                                    pimod = ti;
                                }
                            }
                        }
                    }
                    imod = pimod;
                    pimod = usize::from(prev[imod]);
                    dif += imod.wrapping_sub(pimod) & 32767;
                }
            }
            if d != 0 {
                let rl = t.revfl[l];
                let rd = t.revfd[d];
                sym(&mut syms, &mut li, 268_435_456 | (rl << 18) | rd);
                let lin = (rl & 31) as usize;
                let din = (rd & 31) as usize;
                eb += u64::from(FLEB[lin]) + u64::from(FDEB[din]);
                lf[257 + lin] = lf[257 + lin].wrapping_add(1);
                df[din] = df[din].wrapping_add(1);
                wi = i + l;
                lc1 += 1;
            } else {
                sym(&mut syms, &mut li, i32::from(dat[i]));
                lf[usize::from(dat[i])] = lf[usize::from(dat[i])].wrapping_add(1);
            }
        }
        i += 1;
    }
    i = i.max(wi);
    while i < s {
        sym(&mut syms, &mut li, i32::from(dat[i]));
        lf[usize::from(dat[i])] = lf[usize::from(dat[i])].wrapping_add(1);
        i += 1;
    }
    let block = Block {
        dat,
        syms: &syms[..li.min(syms.len())],
        lf: &mut lf,
        df: &df,
        eb,
        bs,
        bl: i - bs,
    };
    pos = wblk(&mut o, true, block, pos);
    o.truncate(shft(pos));
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        Inflate::new().push(data, true, &mut |piece| {
            out.extend_from_slice(piece);
            Ok(())
        })?;
        Ok(out)
    }

    #[test]
    fn round_trips_through_deflate_sync() {
        let text: Vec<u8> = b"pairdraw fflate mirror ".repeat(500);
        let packed = deflate_sync(&text);
        assert!(packed.len() < text.len());
        assert_eq!(inflate(&packed), Ok(text));
        assert_eq!(inflate(&deflate_sync(&[])), Ok(Vec::new()));
    }

    #[test]
    fn matches_fflate_on_known_streams() {
        // fflate.deflateSync(new TextEncoder().encode("hello")) in fflate 0.8.3.
        assert_eq!(deflate_sync(b"hello"), [203, 72, 205, 201, 201, 7, 0]);
        // A stored block whose NLEN is not the complement of LEN: fflate does not check it.
        assert_eq!(inflate(&[1, 2, 0, 0, 0, b'h', b'i']), Ok(b"hi".to_vec()));
    }

    #[test]
    fn reports_fflate_errors() {
        assert_eq!(inflate(&[7]), Err("invalid block type".to_string()));
        let mut inflater = Inflate::new();
        let mut sink = |_: &[u8]| Ok(());
        assert_eq!(inflater.push(&deflate_sync(b"x"), true, &mut sink), Ok(()));
        assert_eq!(
            inflater.push(&[], true, &mut sink),
            Err("stream finished".to_string())
        );
    }
}
