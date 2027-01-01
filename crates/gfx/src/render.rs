//! Puts a list on a surface: only where something has changed, in bands, on
//! several threads.
use crate::geom::*;
use crate::image::{sample, Image};
use crate::list::*;
use crate::pixels::*;
use crate::pool::pool;
use crate::shape::{Shape, Span};
use std::collections::HashMap;

/// What lies below a piece of glass: small, and blurred.
pub(crate) struct Below { pub at: IRect, pub f: i32, pub x: i32, pub y: i32, pub w: usize, pub h: usize, raw: Vec<u32>, out: Vec<u32>, pub look: Look, used: bool, pub new: bool, pub far: Option<crate::gl::Under> }

#[derive(Default)]
pub struct Renderer { below: HashMap<u64, Below>, prev: Vec<(u64, IRect)>, size: (i32, i32), /// pixels drawn the last time
    pub drawn: i64, /// by the graphics card, where there is one
    pub fast: bool }

const GRID: i32 = 8;
const BAND: i32 = 48;

#[derive(Clone, Copy)]
struct Dst { p: *mut u32, w: i32, h: i32 }
unsafe impl Sync for Dst {}
unsafe impl Send for Dst {}
impl Dst {
    #[inline(always)]
    unsafe fn row(&self, y: i32, a: i32, b: i32) -> &'static mut [u32] { debug_assert!(y >= 0 && y < self.h && a >= 0 && b <= self.w); if b <= a { return &mut []; } unsafe { std::slice::from_raw_parts_mut(self.p.offset((y as isize) * self.w as isize + a as isize), (b - a) as usize) } }
}

impl Renderer {
    /// For what is on the screen all the time: drawn by the card if it can.
    pub fn fast() -> Renderer { Renderer { fast: true, ..Default::default() } }
    pub fn forget(&mut self) { self.prev.clear(); self.below.clear(); self.size = (0, 0); }
    /// What differs between the last list and this one, and how deep it lies
    /// (number of the item in the new list).
    fn diff(&self, l: &List) -> Vec<(IRect, usize)> {
        let mut r = vec![]; let (a, b) = (&self.prev, &l.items);
        let mut s = 0; while s < a.len() && s < b.len() && a[s].0 == b[s].h { s += 1; }
        let mut e = 0; while e < a.len() - s && e < b.len() - s && a[a.len() - 1 - e].0 == b[b.len() - 1 - e].h { e += 1; }
        let (a, b) = (&a[s..a.len() - e], &b[s..b.len() - e]); if a.is_empty() && b.is_empty() { return r; }
        let mut at: HashMap<u64, Vec<usize>> = HashMap::with_capacity(a.len()); for (i, x) in a.iter().enumerate().rev() { at.entry(x.0).or_default().push(i); }
        let mut there: Vec<Option<usize>> = vec![None; a.len()]; let mut last = -1isize;
        for (n, x) in b.iter().enumerate() { match at.get_mut(&x.h).and_then(|v| v.pop()) { Some(i) if i as isize > last => { last = i as isize; there[i] = Some(n); } Some(i) => { r.push((a[i].1, s)); r.push((x.b, s + n)); there[i] = Some(n); } None => r.push((x.b, s + n)) } }
        let mut z = s; for (i, t) in there.iter().enumerate() { match t { Some(n) => z = s + n + 1, None => r.push((a[i].1, z)) } }
        r
    }
    /// Straight onto the surface that is current, on a card that works in tiles: there nothing has to be kept and copied. False: nothing
    /// has changed since the last time.
    pub fn show(&mut self, l: &List, w: i32, h: i32) -> bool { if self.plan(l, irect(0, 0, w, h), &[], true).is_none() { return false; } self.drawn = w as i64 * h as i64; crate::gl::out(l, w, h, &mut self.below) }
    /// Draw. `also`: what has changed besides, in the pixels of the picture
    /// with this number; `clear`: begin with nothing instead of what was
    /// there. Returns where the surface is new.
    pub fn draw(&mut self, l: &List, dst: &Image, also: &[(u64, Region)], clear: bool) -> Region {
        let tiled = self.fast && crate::gl::tiled(); let Some(c) = self.plan(l, dst.rect(), also, tiled) else { return Region::default() };
        if self.fast && crate::gl::on() { if crate::gl::draw(l, dst, &c, &mut self.below, clear) { return c; } } else if dst.place() != crate::image::HERE { dst.px(); dst.set_place(crate::image::HERE); dst.touch(); }
        for i in &l.items { if let Op::Pic { i, .. } = &i.op { i.px(); } }
        let d = Dst { p: unsafe { dst.px_mut().as_mut_ptr() }, w: dst.w, h: dst.h };
        let mut jobs = vec![]; for r in &c.0 { let mut y = r.y0; while y < r.y1 { let e = ((y / BAND + 1) * BAND).min(r.y1); jobs.push(irect(r.x0, y, r.x1, e)); y = e; } }
        // in parts: each begins with glass whose light has to be taken first
        let n = l.items.len(); let (mut from, mut first) = (0, clear);
        let glass = |b: &HashMap<u64, Below>, i: usize| matches!(&l.items[i].op, Op::Glass { id, .. } if b.get(id).is_some_and(|b| b.new));
        let take = |b: &mut HashMap<u64, Below>, i: usize| if let Op::Glass { id, .. } = &l.items[i].op { if let Some(b) = b.get_mut(id) { b.take(&d, &c); } };
        if n > 0 && glass(&self.below, 0) { if clear { pool().run(jobs.len(), &|j| band(&[], &d, jobs[j], &HashMap::new(), true)); first = false; } take(&mut self.below, 0); }
        while from < n || first {
            let to = (from + 1..n).find(|i| glass(&self.below, *i)).unwrap_or(n); let (items, below) = (&l.items[from.min(n)..to], &self.below);
            pool().run(jobs.len(), &|j| band(items, &d, jobs[j], below, first)); first = false;
            if to < n { take(&mut self.below, to); } from = to;
        }
        dst.touch_in(&c); c
    }
    /// What has to be drawn anew; nothing: it is all there.
    fn plan(&mut self, l: &List, whole: IRect, also: &[(u64, Region)], tiled: bool) -> Option<Region> {
        let size = (whole.x1, whole.y1); let mut deep = if self.size != size { self.size = size; self.below.clear(); vec![(whole, 0)] } else { self.diff(l) };
        if !also.is_empty() { for (n, i) in l.items.iter().enumerate() {
            let Op::Pic { i: pic, m, .. } = &i.op else { continue }; let Some((_, r)) = also.iter().find(|a| a.0 == pic.tag()) else { continue };
            for r in &r.0 { let q = |v: i32, k: f32, o: f32| (v as f32 - o) / k; let d = crate::geom::rect(q(r.x0, m[0], m[1]), q(r.y0, m[2], m[3]), r.w() as f32 / m[0], r.h() as f32 / m[2]).out(); let d = if m[0] == 1.0 && m[2] == 1.0 { d } else { d.grow(1) }; deep.push((d.and(&i.b), n)); }
        } }
        self.prev.clear(); self.prev.extend(l.items.iter().map(|i| (i.h, i.b)));
        deep.retain(|d| !d.0.and(&whole).is_empty());
        if deep.is_empty() { self.drawn = 0; return None; }
        for d in &mut deep { d.0 = d.0.align(GRID).and(&whole); }
        for b in self.below.values_mut() { b.used = false; b.new = false; }
        // what changes below glass changes all around it
        for (n, i) in l.items.iter().enumerate() {
            let Op::Glass { s, look, id, .. } = &i.op else { continue };
            let at = s.r.out().and(&whole); if at.is_empty() { continue; } let m = (look.blur * 3.0).ceil() as i32;
            match self.below.get_mut(id) {
                Some(b) if b.at == at => {
                    b.used = true; let w = at.grow(m); let hit: Vec<IRect> = deep.iter().filter(|d| d.1 <= n && d.0.meets(&w)).map(|d| d.0).collect();
                    for r in hit { b.new = true; deep.push((r.grow(m).and(&at).align(GRID).and(&whole), n)); }
                }
                _ => {
                    let f = if tiled && look.matrix().is_none() { [16, 8].into_iter().find(|f| *f as f32 * 4.4 <= look.blur).unwrap_or(4) } else { [8, 4, 2, 1].into_iter().find(|f| *f as f32 <= look.blur / 2.6).unwrap_or(1) };
                    let g = at.grow(m).align(GRID).and(&whole); let (x, y) = (g.x0 / f, g.y0 / f); let (w, h) = (((g.x1 + f - 1) / f - x) as usize, ((g.y1 + f - 1) / f - y) as usize);
                    self.below.insert(*id, Below { at, f, x, y, w, h, raw: vec![], out: vec![], look: *look, used: true, new: true, far: None }); deep.push((g, n));
                }
            }
        }
        self.below.retain(|_, b| b.used);
        let mut c = Region::default(); for d in &deep { c.add(d.0); }
        self.drawn = c.area(); Some(c)
    }
}

impl Below {
    /// Make the changed part small, blur, and change the light.
    fn take(&mut self, d: &Dst, c: &Region) {
        if let Some(m) = self.look.matrix() {
            // (nothing is blurred: only what is new has to be worked out)
            let n = self.w * self.h; if self.out.len() != n { self.out = vec![0; n]; } let k = m.map(|r| [(r[0] * 256.0).round() as i32, (r[1] * 256.0).round() as i32, (r[2] * 256.0).round() as i32, (r[3] * 65280.0).round() as i32 + 128]); let (o, x0, y0, w) = (self.out.as_mut_ptr() as usize, self.x, self.y, self.w); let mine = irect(x0, y0, x0 + w as i32, y0 + self.h as i32).and(&irect(0, 0, d.w, d.h));
            for r in &c.0 { let r = r.and(&mine); if r.is_empty() { continue; } let rows = r.h() as usize; pool().run(rows.div_ceil(16), &|j| for y in r.y0 + (j * 16) as i32..(r.y0 + ((j + 1) * 16) as i32).min(r.y1) {
                let t = unsafe { std::slice::from_raw_parts_mut((o as *mut u32).add((y - y0) as usize * w + (r.x0 - x0) as usize), r.w() as usize) }; for (t, c) in t.iter_mut().zip(unsafe { d.row(y, r.x0, r.x1) }.iter()) { let c = *c; let v = [(c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32]; let q = |k: &[i32; 4]| ((v[0] * k[0] + v[1] * k[1] + v[2] * k[2] + k[3]) >> 8).clamp(0, 255) as u32; *t = 0xff000000 | q(&k[0]) << 16 | q(&k[1]) << 8 | q(&k[2]); }
            }); } return;
        }
        let f = self.f; let mine = irect(self.x * f, self.y * f, (self.x + self.w as i32) * f, (self.y + self.h as i32) * f).and(&irect(0, 0, d.w, d.h));
        if self.raw.len() != self.w * self.h { self.raw = vec![0; self.w * self.h]; } let raw = self.raw.as_mut_ptr() as usize; let (x0, y0, w) = (self.x, self.y, self.w);
        for r in &c.0 {
            let r = r.and(&mine); if r.is_empty() { continue; }
            let (cy0, cy1) = (r.y0 / f, (r.y1 + f - 1) / f); let n = (cy1 - cy0) as usize; let step = 4;
            pool().run(n.div_ceil(step), &|j| for cy in cy0 + (j * step) as i32..(cy0 + ((j + 1) * step) as i32).min(cy1) {
                let o = unsafe { std::slice::from_raw_parts_mut((raw as *mut u32).add((cy - y0) as usize * w), w) };
                let (a, b) = (r.x0 / f, (r.x1 + f - 1) / f); let rows = (cy * f)..((cy + 1) * f).min(d.h);
                if f == 1 { o[(a - x0) as usize..(b - x0) as usize].copy_from_slice(unsafe { d.row(cy, a, b) }); continue; }
                let (mut rb, mut ag) = (vec![0u32; (b - a) as usize], vec![0u32; (b - a) as usize]); let k = rows.len() as u32;
                for y in rows { let p: &[u32] = unsafe { d.row(y, a * f, (b * f).min(d.w)) }; add_cells(&mut rb, &mut ag, p, f as usize); }
                for i in 0..rb.len() { let n = k * ((((a + i as i32 + 1) * f).min(d.w) - (a + i as i32) * f) as u32); let q = |v: u32| (v + n / 2) / n; o[(a - x0) as usize + i] = q(rb[i] & 0xffff) | q(rb[i] >> 16) << 16 | q(ag[i] & 0xffff) << 8 | q(ag[i] >> 16) << 24; }
            });
        }
        let mut a = self.raw.clone(); let bx = boxes(self.look.blur / f as f32); let mut b = vec![0u32; a.len()];
        blur_turn(&a, &mut b, self.w, self.h, bx); blur_turn(&b, &mut a, self.h, self.w, bx);
        let l = self.look; let (s, g, t) = (l.sat, l.gain, l.tint.0);
        let p = a.as_mut_ptr() as usize; let n = a.len();
        pool().run(n.div_ceil(4096), &|j| for i in j * 4096..((j + 1) * 4096).min(n) {
            let p = unsafe { &mut *(p as *mut u32).add(i) }; let c = *p; let v = [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]; let y = v[0] * 0.3 + v[1] * 0.59 + v[2] * 0.11;
            let o = |i: usize| { let x = (y + (v[i] - y) * s) * g; (x + (t[i] * 255.0 - x) * t[3]).clamp(0.0, 255.0) as u32 };
            *p = 0xff000000 | o(0) << 16 | o(1) << 8 | o(2);
        });
        self.out = a;
    }
}
wide! {
    pub fn add_cells(rb: &mut [u32], ag: &mut [u32], p: &[u32], f: usize) { for ((rb, ag), c) in rb.iter_mut().zip(ag.iter_mut()).zip(p.chunks(f)) { for v in c { *rb += *v & 0x00ff00ff; *ag += (*v >> 8) & 0x00ff00ff; } } }
}
/// Blur the rows; the result lies on its side.
fn blur_turn(a: &[u32], o: &mut [u32], w: usize, h: usize, bx: [usize; 3]) {
    let op = o.as_mut_ptr() as usize; let step = 8;
    pool().run(h.div_ceil(step), &|j| {
        let mut l: Vec<[u32; 3]> = vec![[0; 3]; w]; let mut n = l.clone();
        for y in j * step..((j + 1) * step).min(h) {
            for (x, l) in l.iter_mut().enumerate() { let c = a[y * w + x]; *l = [(c >> 16 & 255) << 6, (c >> 8 & 255) << 6, (c & 255) << 6]; }
            for q in bx {
                if q == 0 { continue; }
                let k = 65536 / (2 * q as u32 + 1); let at = |i: isize, l: &Vec<[u32; 3]>| l[i.clamp(0, w as isize - 1) as usize];
                let mut s = [0u32; 3]; for i in -(q as isize)..=q as isize { let v = at(i, &l); for c in 0..3 { s[c] += v[c]; } }
                for i in 0..w { for c in 0..3 { n[i][c] = ((s[c] as u64 * k as u64 + 32768) >> 16) as u32; } let (v, u) = (at((i + q + 1) as isize, &l), at(i as isize - q as isize, &l)); for c in 0..3 { s[c] = s[c] + v[c] - u[c]; } }
                std::mem::swap(&mut l, &mut n);
            }
            for (x, l) in l.iter().enumerate() { unsafe { *(op as *mut u32).add(x * h + y) = 0xff000000 | ((l[0] + 32) >> 6).min(255) << 16 | ((l[1] + 32) >> 6).min(255) << 8 | ((l[2] + 32) >> 6).min(255); } }
        }
    });
}

/// Does this item hide everything below it in `r`?
pub(crate) fn hides(i: &Item, r: &IRect) -> bool {
    if i.bend.is_some() { return false; }
    if i.round.is_some() || !i.b.holds(r) { return false; }
    match &i.op {
        Op::Fill(s, Ink::One(c)) => c >> 24 == 255 && s.solid().holds(r),
        Op::Fill(s, Ink::Grad(g)) => g.opaque && s.solid().holds(r),
        Op::Pic { i, s, a: 255, tint: None, .. } => i.opaque && s.solid().holds(r),
        Op::Glass { s, a: 255, cut: None, .. } => s.solid().holds(r),
        _ => false,
    }
}

fn band(items: &[Item], d: &Dst, r: IRect, below: &HashMap<u64, Below>, clear: bool) {
    let start = items.iter().rposition(|i| hides(i, &r));
    if clear && start.is_none() { for y in r.y0..r.y1 { unsafe { d.row(y, r.x0, r.x1) }.fill(0); } }
    let mut tmp: Vec<u32> = Vec::new(); let mut m8: Vec<u8> = Vec::new();
    for i in &items[start.unwrap_or(0)..] {
        let b = i.b.and(&r); if b.is_empty() { continue; }
        match &i.round {
            None => block(&i.op, d, b, below, &mut tmp, &mut m8),
            Some(s) => for y in b.y0..b.y1 {
                let Some(p) = s.span(y) else { continue };
                let (x0, x1) = (b.x0.max(p.a), b.x1.min(p.d)); if x1 <= x0 { continue; }
                // at the edge of the round clip: draw, then take back the part outside
                let (l, q) = (x1.min(p.b).max(x0), x0.max(p.c).min(x1)); let (l, q) = if p.cy < 1.0 { (x1, x1) } else { (l, q.max(l)) };
                let row = unsafe { d.row(y, x0, x1) }; let save: Vec<u32> = row[..(l - x0) as usize].iter().chain(&row[(q - x0) as usize..]).copied().collect();
                block(&i.op, d, irect(x0, y, x1, y + 1), below, &mut tmp, &mut m8);
                let row = unsafe { d.row(y, x0, x1) }; let n = (l - x0) as usize;
                for (k, s) in save.iter().enumerate() { let x = if k < n { x0 + k as i32 } else { q + (k - n) as i32 }; let c = (p.cov(x) * 255.0 + 0.5) as u32; let v = &mut row[(x - x0) as usize]; *v = lerp(*s, *v, c); }
            }
        }
    }
}

/// The colour of a gradient (`t`: 0 to 255) at this pixel. What lies between
/// two steps of the screen is spread over the pixels around.
#[inline(always)]
fn grad_at(g: &Grad, t: f32, x: i32, by: &[u32; 8]) -> u32 {
    let t = t.clamp(0.0, 255.0); let i = t as usize; let (a, b, f) = (&g.lut[i], &g.lut[(i + 1).min(255)], t - i as f32); let u = (by[(x & 7) as usize] as f32 + 0.5) / 64.0;
    let q = |k: usize| (a[k] + (b[k] - a[k]) * f + u) as u32; q(3) << 24 | q(0) << 16 | q(1) << 8 | q(2)
}
/// The colour of a gradient along a row.
fn grad_row(g: &Grad, y: i32, x0: i32, out: &mut Vec<u32>, n: usize) {
    out.clear(); let fy = y as f32 + 0.5; let by = &BAYER[(y & 7) as usize];
    match g.kind {
        Kind::Linear(kx, ky, k) => { let mut t = ((x0 as f32 + 0.5) * kx + fy * ky + k) * 255.0; if kx == 0.0 { let p: [u32; 8] = std::array::from_fn(|i| grad_at(g, t, x0 + i as i32, by)); out.extend((0..n).map(|i| p[i & 7])); return; } for i in 0..n { out.push(grad_at(g, t, x0 + i as i32, by)); t += kx * 255.0; } }
        Kind::Radial(cx, cy, qx, qy) => { let dy = (fy - cy) * qy; for i in 0..n { let dx = ((x0 + i as i32) as f32 + 0.5 - cx) * qx; out.push(grad_at(g, (dx * dx + dy * dy).sqrt() * 255.0, x0 + i as i32, by)); } }
        Kind::Conic(cx, cy, turn) => for i in 0..n { let a = (fy - cy).atan2((x0 + i as i32) as f32 + 0.5 - cx) / std::f32::consts::TAU + turn; out.push(grad_at(g, a.rem_euclid(1.0) * 255.0, x0 + i as i32, by)); }
    }
}

fn ink_row(ink: &Ink, d: &Dst, y: i32, p: &Span, x0: i32, x1: i32, tmp: &mut Vec<u32>) {
    let (x0, x1) = (x0.max(p.a), x1.min(p.d)); if x1 <= x0 { return; }
    let row = unsafe { d.row(y, x0, x1) }; let (b, c) = (p.b.clamp(x0, x1), p.c.clamp(x0, x1)); let c = c.max(b); let q = (p.cy * 255.0 + 0.5) as u32;
    match ink {
        Ink::One(s) => {
            for x in (x0..b).chain(c..x1) { let v = &mut row[(x - x0) as usize]; *v = over(*v, mul(*s, (p.cov(x) * 255.0 + 0.5) as u32)); }
            let s = if q == 255 { *s } else { mul(*s, q) }; let mid = &mut row[(b - x0) as usize..(c - x0) as usize];
            if s >> 24 == 255 { mid.fill(s) } else { over_one(mid, s) }
        }
        Ink::Grad(g) => {
            grad_row(g, y, x0, tmp, (x1 - x0) as usize);
            for x in (x0..b).chain(c..x1) { let i = (x - x0) as usize; row[i] = over(row[i], mul(tmp[i], (p.cov(x) * 255.0 + 0.5) as u32)); }
            let (i, j) = ((b - x0) as usize, (c - x0) as usize);
            if q == 255 && g.opaque { row[i..j].copy_from_slice(&tmp[i..j]) } else if q == 255 { over_row(&mut row[i..j], &tmp[i..j]) } else { over_row_a(&mut row[i..j], &tmp[i..j], q) }
        }
    }
}

fn block(op: &Op, d: &Dst, b: IRect, below: &HashMap<u64, Below>, tmp: &mut Vec<u32>, m8: &mut Vec<u8>) {
    match op {
        Op::Fill(s, ink) => for y in b.y0..b.y1 { if let Some(p) = s.span(y) { ink_row(ink, d, y, &p, b.x0, b.x1, tmp); } },
        Op::Ring(s, inner, ink) => for y in b.y0..b.y1 {
            let Some(p) = s.span(y) else { continue }; let (x0, x1) = (b.x0.max(p.a), b.x1.min(p.d)); if x1 <= x0 { continue; }
            let Some(n) = inner.span(y) else { ink_row(ink, d, y, &p, x0, x1, tmp); continue };
            let whole = n.cy >= 1.0; let (hole0, hole1) = if whole { (n.b.clamp(x0, x1), n.c.clamp(x0, x1)) } else { (x1, x1) }; let hole1 = hole1.max(hole0);
            let row = unsafe { d.row(y, x0, x1) }; if let Ink::Grad(g) = ink { grad_row(g, y, x0, tmp, (x1 - x0) as usize); }
            for x in (x0..hole0).chain(hole1..x1) {
                let q = (p.cov(x) - n.cov(x)).max(0.0); if q <= 0.0 { continue; } let i = (x - x0) as usize; let c = match ink { Ink::One(c) => *c, Ink::Grad(_) => tmp[i] };
                row[i] = over(row[i], mul(c, (q * 255.0 + 0.5) as u32));
            }
        },
        Op::Shadow { s, sg, pad, c, cut } => {
            let t = tile(s.r.w as i32, s.r.h as i32, s.rad[0], *sg);
            let (ox, oy, w, h) = (s.r.x as i32 - pad, s.r.y as i32 - pad, s.r.w as i32 + 2 * pad, s.r.h as i32 + 2 * pad);
            for y in b.y0..b.y1 {
                let v = y - oy; let ty = if t.full { v } else if v < t.edge { v } else if v >= h - t.edge { h - 1 - v } else { t.edge - 1 };
                let line = &t.a[(ty * t.w) as usize..][..t.w as usize];
                let (n0, n1) = cut.as_ref().and_then(|c| c.span(y)).filter(|p| p.cy >= 1.0).map_or((b.x1, b.x1), |p| (p.b.clamp(b.x0, b.x1), p.c.clamp(b.x0, b.x1)));
                for (a, e) in [(b.x0, n0), (n1.max(n0), b.x1)] {
                    if e <= a { continue; }
                    m8.clear(); for x in a..e { let u = x - ox; let tx = if t.full { u } else if u < t.edge { u } else if u >= w - t.edge { w - 1 - u } else { t.edge - 1 }; m8.push(line[tx as usize]); }
                    if let Some(p) = cut.as_ref().and_then(|c| c.span(y)) { for x in a.max(p.a)..e.min(p.d) { let v = &mut m8[(x - a) as usize]; *v = (*v as f32 * (1.0 - p.cov(x))) as u8; } }
                    over_mask(unsafe { d.row(y, a, e) }, m8, *c);
                }
            }
        }
        Op::Pic { i, s, m, k, a, tint, whole } => {
            let l = i.level(if *whole { 1.0 } else { *k }); let (sw, sh, px, f) = (l.w, l.h, l.px(), l.w as f32 / i.w as f32);
            for y in b.y0..b.y1 {
                let Some(p) = s.span(y) else { continue }; let (x0, x1) = (b.x0.max(p.a), b.x1.min(p.d)); if x1 <= x0 { continue; }
                let row = unsafe { d.row(y, x0, x1) };
                let src: &[u32] = if *whole {
                    let (sx, sy) = (x0 + m[1].round() as i32, y + m[3].round() as i32); if sy < 0 || sy >= sh || sx < 0 || sx + (x1 - x0) > sw { continue; }
                    &px[(sy * sw + sx) as usize..][..(x1 - x0) as usize]
                } else {
                    let v = ((y as f32 + 0.5) * m[2] + m[3]) * f - 0.5; tmp.clear(); let (kx, u0) = (m[0] * f, ((x0 as f32 + 0.5) * m[0] + m[1]) * f - 0.5);
                    for n in 0..(x1 - x0) { tmp.push(sample(px, sw, sh, u0 + n as f32 * kx, v)); }
                    &tmp[..]
                };
                let mut own = Vec::new(); let src = if let Some(t) = tint { own.extend(src.iter().map(|c| mul(*t, c >> 24))); &own[..] } else { src };
                let (l, r) = (p.b.clamp(x0, x1), p.c.clamp(x0, x1)); let r = r.max(l);
                for x in (x0..l).chain(r..x1) { let n = (x - x0) as usize; row[n] = over(row[n], mul(src[n], (p.cov(x) * *a as f32 + 0.5) as u32)); }
                let (n, e) = ((l - x0) as usize, (r - x0) as usize); let q = (p.cy * *a as f32 + 0.5) as u32;
                if q == 255 && i.opaque && tint.is_none() { row[n..e].copy_from_slice(&src[n..e]) } else if q == 255 { over_row(&mut row[n..e], &src[n..e]) } else { over_row_a(&mut row[n..e], &src[n..e], q) }
            }
        }
        Op::Text { run, x, y, inks, .. } => for g in &run.glyphs {
            let r = g.m.rect().shift(x + g.x, y + g.y).and(&b); if r.is_empty() { continue; }
            let (gx, gy) = (x + g.x + g.m.x, y + g.y + g.m.y);
            for yy in r.y0..r.y1 {
                let o = ((yy - gy) * g.m.w + (r.x0 - gx)) as usize; let row = unsafe { d.row(yy, r.x0, r.x1) };
                match &g.pic { Some(i) => { let a = inks.first().map_or(255, |c| c >> 24); over_row_a(row, &i.px()[o..o + row.len()], a) } None => { let c = *inks.get(g.ink as usize).or(inks.first()).unwrap_or(&0); over_ink(row, &g.m.a[o..o + row.len()], c, lift(c)) } }
            }
        },
        Op::Mask { m, x, y, ink, sign, .. } => {
            let r = m.rect().shift(*x, *y).and(&b);
            for yy in r.y0..r.y1 {
                let o = ((yy - y - m.y) * m.w + (r.x0 - x - m.x)) as usize; let row = unsafe { d.row(yy, r.x0, r.x1) }; let line = &m.a[o..o + row.len()];
                match ink { Ink::One(c) if *sign => over_ink(row, line, *c, lift(*c)), Ink::One(c) => over_mask(row, line, *c), Ink::Grad(g) => { grad_row(g, yy, r.x0, tmp, row.len()); for ((v, c), q) in row.iter_mut().zip(tmp.iter()).zip(line) { *v = over(*v, mul(*c, *q as u32)); } } }
            }
        }
        Op::Wave { .. } | Op::Pour(_) => {}
        Op::Keep(s, ink) => for y in b.y0..b.y1 { let Some(p) = s.span(y) else { continue }; let (x0, x1) = (b.x0.max(p.a), b.x1.min(p.d)); if x1 <= x0 { continue; } match ink { Ink::One(c) => { tmp.clear(); tmp.resize((x1 - x0) as usize, *c); } Ink::Grad(g) => grad_row(g, y, x0, tmp, (x1 - x0) as usize) } for (v, k) in unsafe { d.row(y, x0, x1) }.iter_mut().zip(tmp.iter()) { *v = mul(*v, k >> 24); } }
        Op::Glass { s, id, a, cut, .. } => { let Some(g) = below.get(id) else { return }; if g.out.is_empty() { return; } glass(g, s, *a, d, b, tmp, cut.as_ref().map(|c| (&*c.0, c.1, c.2))) }
    }
}

/// An uneven rounding that the eye does not see: smooth light without steps.
pub(crate) const BAYER: [[u32; 8]; 8] = [[0, 32, 8, 40, 2, 34, 10, 42], [48, 16, 56, 24, 50, 18, 58, 26], [12, 44, 4, 36, 14, 46, 6, 38], [60, 28, 52, 20, 62, 30, 54, 22], [3, 35, 11, 43, 1, 33, 9, 41], [51, 19, 59, 27, 49, 17, 57, 25], [15, 47, 7, 39, 13, 45, 5, 37], [63, 31, 55, 23, 61, 29, 53, 21]];

fn glass(g: &Below, s: &Shape, a: u32, d: &Dst, b: IRect, tmp: &mut Vec<u32>, cut: Option<(&crate::path::Mask, i32, i32)>) {
    let b = cut.map_or(b, |(m, x, y)| b.and(&m.rect().shift(x, y))); let f = g.f as f32; let mut line: Vec<[u32; 3]> = Vec::new();
    for y in b.y0..b.y1 {
        let Some(p) = s.span(y) else { continue }; let (x0, x1) = (b.x0.max(p.a), b.x1.min(p.d)); if x1 <= x0 { continue; }
        let v = ((y as f32 + 0.5) / f - 0.5 - g.y as f32).clamp(0.0, (g.h - 1) as f32); let (r0, fy) = (v as usize, ((v - v.floor()) * 128.0) as u32); let r1 = (r0 + 1).min(g.h - 1);
        let u0 = ((x0 as f32 + 0.5) / f - 0.5 - g.x as f32).max(0.0); let c0 = u0 as usize; let c1 = ((((x1 as f32) / f) - g.x as f32) as usize + 2).min(g.w);
        line.clear();
        for c in c0..c1 { let (p, q) = (g.out[r0 * g.w + c], g.out[r1 * g.w + c]); let m = |s: u32| ((p >> s) & 255) * (128 - fy) + ((q >> s) & 255) * fy; line.push([m(16), m(8), m(0)]); }
        let last = line.len() - 1; let step = 65536.0 / f; let mut u = ((u0 - c0 as f32) * 65536.0) as u32; let by = &BAYER[(y & 7) as usize];
        tmp.clear();
        for x in x0..x1 {
            // (15 bits of place are left, 7 of them were used above)
            let i = ((u >> 16) as usize).min(last); let k = (u & 0xffff) >> 8; let (p, q) = (line[i], line[(i + 1).min(last)]); let t = by[(x & 7) as usize] * 512;
            let m = |c: usize| (p[c] * (256 - k) + q[c] * k + t) >> 15;
            tmp.push(0xff000000 | m(0).min(255) << 16 | m(1).min(255) << 8 | m(2).min(255));
            u += step as u32;
        }
        let row = unsafe { d.row(y, x0, x1) }; if let Some((m, mx, my)) = cut { let o = ((y - my - m.y) * m.w + x0 - mx - m.x) as usize; for ((v, t), c) in row.iter_mut().zip(tmp.iter()).zip(&m.a[o..]) { if *c > 0 { *v = lerp(*v, *t, (*c as u32 * a + 127) / 255); } } continue; } let (l, r) = (p.b.clamp(x0, x1), p.c.clamp(x0, x1)); let r = r.max(l);
        for x in (x0..l).chain(r..x1) { let n = (x - x0) as usize; row[n] = lerp(row[n], tmp[n], (p.cov(x) * a as f32 + 0.5) as u32); }
        let (n, e) = ((l - x0) as usize, (r - x0) as usize); let q = (p.cy * a as f32 + 0.5) as u32;
        if q == 255 { row[n..e].copy_from_slice(&tmp[n..e]) } else { mix_row(&mut row[n..e], &tmp[n..e], q) }
    }
}
