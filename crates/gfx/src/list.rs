//! What is to be drawn, as a list. Two lists can be compared: only where they
//! differ, something is drawn anew.
use crate::geom::*;
use crate::image::Image;
use crate::path::{Mask, Path, Xf};
use crate::shape::Shape;
use crate::text::{Run, Text};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// What a shape is filled with. The places of a gradient are shares of the
/// shape: (0, 0) is its top left corner, (1, 1) its bottom right.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    One(Color),
    Linear((f32, f32), (f32, f32), Vec<(f32, Color)>),
    Radial((f32, f32), f32, Vec<(f32, Color)>),
    Oval((f32, f32), (f32, f32), Vec<(f32, Color)>),
    Conic((f32, f32), f32, Vec<(f32, Color)>),
}
impl From<Color> for Paint { fn from(c: Color) -> Paint { Paint::One(c) } }
impl Paint {
    /// From top to bottom.
    pub fn down(a: Color, b: Color) -> Paint { Paint::Linear((0.0, 0.0), (0.0, 1.0), vec![(0.0, a), (1.0, b)]) }
    pub fn slant(a: Color, b: Color) -> Paint { Paint::Linear((0.0, 0.0), (1.0, 1.0), vec![(0.0, a), (1.0, b)]) }
    pub fn fade(&self, k: f32) -> Paint {
        let f = |s: &Vec<(f32, Color)>| s.iter().map(|(t, c)| (*t, c.fade(k))).collect();
        match self { Paint::One(c) => Paint::One(c.fade(k)), Paint::Linear(a, b, s) => Paint::Linear(*a, *b, f(s)), Paint::Radial(c, r, s) => Paint::Radial(*c, *r, f(s)), Paint::Oval(c, r, s) => Paint::Oval(*c, *r, f(s)), Paint::Conic(c, t, s) => Paint::Conic(*c, *t, f(s)) }
    }
    /// (a round light that is not as wide as its shape)
    pub fn scale(self, x: f32, y: f32) -> Paint { match self { Paint::Radial(c, r, s) => Paint::Oval(c, (r * x, r * y), s), p => p } }
    pub fn is_clear(&self) -> bool { match self { Paint::One(c) => c.a() < 0.002, Paint::Linear(_, _, s) | Paint::Radial(_, _, s) | Paint::Oval(_, _, s) | Paint::Conic(_, _, s) => s.iter().all(|c| c.1.a() < 0.002) } }
}

pub enum Kind { Linear(f32, f32, f32), Radial(f32, f32, f32, f32), Conic(f32, f32, f32) }
/// The colours stand here finer than a screen shows them (0 to 255, already
/// multiplied), so that a long gradient has no steps.
pub struct Grad { pub lut: Box<[[f32; 4]; 256]>, pub kind: Kind, pub h: u64, pub opaque: bool }
#[derive(Clone)]
pub enum Ink { One(u32), Grad(Arc<Grad>) }

/// How the light changes that comes through glass.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub blur: f32, pub sat: f32, pub gain: f32, pub tint: Color }
impl Look {
    /// Other colours for everything below: 1 none at all, 2 to 4 for eyes that confuse red (2),
    /// green (3) or blue (4) with others, 5 the opposite, 6 stronger. `k`: how much of it.
    pub fn filter(kind: u8, k: f32) -> Look { Look { blur: 0.0, sat: k.clamp(0.0, 1.0), gain: -(kind.clamp(1, 6) as f32), tint: Color([0.0; 4]) } }
    /// Three rows: how much red, green and blue make the new colour, and what is added. None: this is glass.
    pub fn matrix(&self) -> Option<[[f32; 4]; 3]> {
        if self.gain >= 0.0 { return None; } let one = |i: usize, j: usize| (i == j) as u8 as f32; let kind = (-self.gain) as u8;
        // what such an eye sees (Machado and others, 2009), and what is lost goes where it can be seen
        let lost = |sim: [[f32; 3]; 3], to: [[f32; 3]; 3]| { let mut m = [[0.0; 4]; 3]; for i in 0..3 { for j in 0..3 { m[i][j] = one(i, j) + (0..3).map(|k| to[i][k] * (one(k, j) - sim[k][j])).sum::<f32>(); } } m }; let red = [[0.0, 0.0, 0.0], [0.7, 1.0, 0.0], [0.7, 0.0, 1.0]];
        let full = match kind {
            2 => lost([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]], red),
            3 => lost([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]], red),
            4 => lost([[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]], [[1.0, 0.0, 0.7], [0.0, 1.0, 0.7], [0.0, 0.0, 0.0]]),
            5 => [[-1.0, 0.0, 0.0, 1.0], [0.0, -1.0, 0.0, 1.0], [0.0, 0.0, -1.0, 1.0]], 6 => [[1.6, 0.0, 0.0, -0.3], [0.0, 1.6, 0.0, -0.3], [0.0, 0.0, 1.6, -0.3]], _ => [[0.299, 0.587, 0.114, 0.0]; 3],
        };
        let mut m = full; for i in 0..3 { for j in 0..4 { m[i][j] = one(i, j) + (full[i][j] - one(i, j)) * self.sat; } } Some(m)
    }
}

pub struct Tile { pub full: bool, pub edge: i32, pub w: i32, pub h: i32, pub a: Vec<u8> }

#[derive(Clone)]
pub enum Op {
    Fill(Shape, Ink),
    Ring(Shape, Shape, Ink),
    Shadow { s: Shape, sg: f32, pad: i32, c: u32, cut: Option<Shape> },
    /// `m`: from the pixel on the screen to the one in the picture
    Pic { i: Arc<Image>, s: Shape, m: [f32; 4], k: f32, a: u32, tint: Option<u32>, whole: bool },
    /// `free`: a place between pixels and how much larger than the pictures of
    /// the letters (only the graphics card can do that)
    Text { run: Arc<Run>, x: i32, y: i32, inks: Arc<[u32]>, free: Option<[f32; 3]> },
    /// `sign`: a symbol, as heavy as the letters next to it
    Mask { m: Arc<Mask>, x: i32, y: i32, ink: Ink, free: Option<[f32; 3]>, sign: bool },
    /// `cut`: only where this covers (writing made of glass), moved by so much, and how far its edges bend what is seen through them
    Glass { s: Shape, look: Look, id: u64, a: u32, cut: Option<(Arc<Mask>, i32, i32, f32)> },
    /// What is there already stays as far as the ink is opaque.
    Keep(Shape, Ink),
    /// Two whole pictures, and a ring of water that goes from the one to the other: what was recorded before `from` is seen within it, what
    /// came after that around it (only a card that works in tiles can do that, see `Rec::half`).
    Wave { from: usize, w: Wave },
    /// What was recorded as wet before this (see `Rec::sheet`), cut out like a drop.
    Pour(Arc<Pour>),
}
/// A drop: a body with round corners (`turn`: how it is held, in radians; `wobble`: how far it is from being even), and a second one that
/// it melts together with when they come closer than `melt`. What lies on it is bent at the edge (`lens`: by how much, `edge`: how far in),
/// and blurred. `rim`: the light on its edge; `shade`: how dark the shadow is, how wide, how far below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour { pub body: Rect, pub rad: [f32; 4], pub turn: f32, pub wobble: f32, pub with: Rect, pub with_rad: f32, pub melt: f32, pub lens: f32, pub edge: f32, pub blur: f32, pub rim: f32, pub shade: [f32; 3], pub a: f32,
    /// the sheet that it is cut from
    pub sheet: Rect }
/// The ring: from where it comes, how far it is, how broad it is, how far it pushes what is seen through it, how much light it catches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave { pub x: f32, pub y: f32, pub r: f32, pub w: f32, pub push: f32, pub light: f32 }
/// A flat sheet and how it is seen: any four corners, as if it were held at a slant. Straight lines stay straight.
#[derive(Clone, Debug)]
pub struct Bend { /// from the sheet (as a share of it) to the screen
    there: [f32; 9], /// from a dot on the screen to the sheet
    pub back: [f32; 9], r: Rect, /// how far things may reach beyond it (a shadow)
    pub sheet: IRect, /// what of the screen may be drawn on
    seen: IRect }
impl Bend {
    pub fn new(r: Rect, q: [[f32; 2]; 4], seen: IRect) -> Option<Bend> {
        if r.w < 2.0 || r.h < 2.0 { return None; } let [a, b, c, d] = q;
        // (a sheet that is folded over, or turned around, is none)
        let turn = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]); if [turn(a, b, c), turn(b, c, d), turn(c, d, a), turn(d, a, b)].iter().any(|t| !t.is_finite() || *t < 1.0) { return None; }
        let far = [(a, [r.x, r.y]), (b, [r.right(), r.y]), (c, [r.right(), r.bottom()]), (d, [r.x, r.bottom()])].iter().map(|(p, q)| (p[0] - q[0]).abs().max((p[1] - q[1]).abs())).fold(0.0, f32::max); if far < 0.05 { return None; }
        let (x1, x2, x3) = (b[0] - c[0], d[0] - c[0], a[0] - b[0] + c[0] - d[0]); let (y1, y2, y3) = (b[1] - c[1], d[1] - c[1], a[1] - b[1] + c[1] - d[1]); let det = x1 * y2 - x2 * y1; if det.abs() < 1e-3 { return None; }
        let (g, h) = ((x3 * y2 - x2 * y3) / det, (x1 * y3 - x3 * y1) / det); let m = [b[0] - a[0] + g * b[0], d[0] - a[0] + h * d[0], a[0], b[1] - a[1] + g * b[1], d[1] - a[1] + h * d[1], a[1], g, h, 1.0];
        let n = [m[4] * m[8] - m[5] * m[7], m[2] * m[7] - m[1] * m[8], m[1] * m[5] - m[2] * m[4], m[5] * m[6] - m[3] * m[8], m[0] * m[8] - m[2] * m[6], m[2] * m[3] - m[0] * m[5], m[3] * m[7] - m[4] * m[6], m[1] * m[6] - m[0] * m[7], m[0] * m[4] - m[1] * m[3]];
        // (from there to the dots of the sheet; in its middle the last number is 1)
        let o = [(a[0] + b[0] + c[0] + d[0]) / 4.0, (a[1] + b[1] + c[1] + d[1]) / 4.0]; let w = n[6] * o[0] + n[7] * o[1] + n[8]; if w.abs() < 1e-9 { return None; } let mut k = [0.0; 9];
        for i in 0..3 { k[i] = (n[i] * r.w + n[6 + i] * r.x) / w; k[3 + i] = (n[3 + i] * r.h + n[6 + i] * r.y) / w; k[6 + i] = n[6 + i] / w; }
        Some(Bend { there: m, back: k, r, sheet: r.out().grow(400), seen })
    }
    /// Where a point of the sheet is seen; none if it is behind the eye.
    pub fn at(&self, x: f32, y: f32) -> Option<[f32; 2]> { let (u, v) = ((x - self.r.x) / self.r.w, (y - self.r.y) / self.r.h); let m = &self.there; let w = m[6] * u + m[7] * v + m[8]; (w > 0.08).then(|| [(m[0] * u + m[1] * v + m[2]) / w, (m[3] * u + m[4] * v + m[5]) / w]) }
    /// The dots on the screen that this part of it may touch.
    pub fn out(&self, b: &IRect) -> IRect { let p = [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].map(|(x, y)| self.at(x as f32, y as f32)); let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]); for p in p { let Some(p) = p else { return self.seen }; for i in 0..2 { lo[i] = lo[i].min(p[i]); hi[i] = hi[i].max(p[i]); } } rect(lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]).out().grow(1).and(&self.seen) }
}
#[derive(Clone)]
pub struct Item { pub op: Op, pub clip: IRect, pub round: Option<Arc<Shape>>, pub b: IRect, pub h: u64, /// everything about it is meant for a flat sheet, and the sheet is seen bent (`b` is where it is then)
    pub bend: Option<Arc<Bend>>, /// belongs to the sheet of a `Pour`
    pub wet: bool }
#[derive(Default, Clone)]
pub struct List { pub items: Vec<Item> }
impl List {
    /// The picture that is all there is to see on a screen of this size, dot for dot: a game or a film that has the whole
    /// of it, with nothing above. The card can show such a one from where the program drew it.
    pub fn sole(&self, w: i32, h: i32) -> Option<&Arc<Image>> {
        let all = IRect { x0: 0, y0: 0, x1: w, y1: h }; let l = self.items.iter().rev().find(|i| !i.b.and(&all).is_empty())?; if l.round.is_some() || l.bend.is_some() || l.b.and(&all) != all { return None; }
        match &l.op { Op::Pic { i, s, m, a: 255, tint: None, whole: true, .. } if i.opaque && (i.w, i.h) == (w, h) && m[1].abs() < 0.5 && m[3].abs() < 0.5 && s.solid().holds(&all) => Some(i), _ => None }
    }
}

pub struct H(pub u64);
impl H {
    pub fn u(&mut self, v: u64) -> &mut Self { self.0 = (self.0 ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15); self.0 ^= self.0 >> 29; self }
    pub fn f(&mut self, v: f32) -> &mut Self { self.u(v.to_bits() as u64) }
    fn r(&mut self, r: &Rect) -> &mut Self { self.f(r.x).f(r.y).f(r.w).f(r.h) }
    fn s(&mut self, s: &Shape) -> &mut Self { self.r(&s.r); for q in s.rad { self.f(q); } self }
    fn i(&mut self, i: &Ink) -> &mut Self { match i { Ink::One(c) => self.u(*c as u64), Ink::Grad(g) => self.u(g.h) } }
    pub fn c(&mut self, c: Color) -> &mut Self { for v in c.0 { self.f(v); } self }
}

/// Where and how the next things are drawn.
#[derive(Clone)]
struct State { s: f32, x: f32, y: f32, clip: IRect, round: Option<Arc<Shape>>, a: f32, bend: Option<Arc<Bend>> }

/// Records a list. Everything is given in points; a screen with a fine grid
/// has more pixels for each.
pub struct Rec { pub list: List, st: State, stack: Vec<State>, pub scale: f32, glasses: u64, /// things move: letters may stand between two pixels
    pub fluid: bool, card: bool, wet: bool }

impl Rec {
    pub fn new(w: i32, h: i32, scale: f32) -> Rec {
        Rec { list: List::default(), st: State { s: scale, x: 0.0, y: 0.0, clip: irect(0, 0, w, h), round: None, a: 1.0, bend: None }, stack: vec![], scale, glasses: 0, fluid: false, card: false, wet: false }
    }
    /// For a `Renderer::fast`: what moves or grows is drawn once and then only moved.
    pub fn fast(w: i32, h: i32, scale: f32) -> Rec { Rec { card: crate::gl::on(), ..Rec::new(w, h, scale) } }
    /// The size letters are drawn in while things grow and shrink.
    fn home(&self) -> Option<f32> { if !self.card || !self.fluid || self.st.s <= 0.0 { return None; } let z = self.st.s / self.scale; if (z - 1.0).abs() < 0.0008 && self.st.bend.is_none() { return None; } Some(self.scale * if (0.7..1.3).contains(&z) { 1.0 } else { 2f32.powf((z.log2() * 2.0).round() / 2.0) }) }
    pub fn save(&mut self) { self.stack.push(self.st.clone()); }
    pub fn restore(&mut self) { if let Some(s) = self.stack.pop() { self.st = s; } }
    pub fn with(&mut self, f: impl FnOnce(&mut Rec)) { self.save(); let n = self.stack.len(); f(self); self.stack.truncate(n); self.restore(); }
    pub fn shift(&mut self, x: f32, y: f32) { self.st.x += x * self.st.s; self.st.y += y * self.st.s; }
    pub fn zoom(&mut self, k: f32, cx: f32, cy: f32) { self.st.x += cx * self.st.s * (1.0 - k); self.st.y += cy * self.st.s * (1.0 - k); self.st.s *= k; }
    pub fn fade(&mut self, a: f32) { self.st.a *= a.clamp(0.0, 1.0); }
    pub fn alpha(&self) -> f32 { self.st.a }
    pub fn zoomed(&self) -> f32 { self.st.s }
    /// Its place in pixels.
    pub fn dev(&self, r: Rect) -> Rect { let s = &self.st; rect(s.x + r.x * s.s, s.y + r.y * s.s, r.w * s.s, r.h * s.s) }
    /// On whole pixels, so that edges are sharp when nothing moves.
    fn snap(&self, r: Rect) -> Rect {
        let d = self.dev(r); if self.fluid { return d; }
        // (a thin line is equally thick wherever it lies)
        let side = |a: f32, l: f32, thin: bool| if l <= 0.0 { (a.round(), 0.0) } else if thin { let n = l.round().max(1.0); ((a + (l - n) / 2.0).round(), n) } else { let x = a.round(); (x, ((a + l).round() - x).max(1.0)) };
        let (x, w) = side(d.x, d.w, r.w <= 2.0 && r.h >= 8.0); let (y, h) = side(d.y, d.h, r.h <= 2.0 && r.w >= 8.0); rect(x, y, w, h)
    }
    /// The same for what has soft corners: a square stays a square, and all of one size are equally large.
    fn snap_round(&self, r: Rect, soft: bool) -> Rect {
        let d = self.dev(r); if self.fluid || !soft || d.w <= 0.0 || (d.w - d.h).abs() > 0.02 { return self.snap(r); }
        let n = d.w.round().max(1.0); rect((d.cx() - n / 2.0).round(), (d.cy() - n / 2.0).round(), n, n)
    }
    /// What follows lies in a square with soft corners: move with it onto the pixels, so that it is in its very middle.
    pub fn settle(&mut self, r: Rect) { if self.fluid { return; } let (d, s) = (self.dev(r), self.snap_round(r, true)); self.st.x += s.cx() - d.cx(); self.st.y += s.cy() - d.cy(); }
    pub fn clip(&mut self, r: Rect) { let d = self.snap(r); self.st.clip = self.st.clip.and(&irect(d.x.round() as i32, d.y.round() as i32, d.right().round() as i32, d.bottom().round() as i32)); }
    pub fn clip_round(&mut self, r: Rect, rad: [f32; 4]) { self.clip(r); if rad.iter().any(|q| *q > 0.0) { let k = self.st.s; self.st.round = Some(Arc::new(Shape::corners(self.snap_round(r, true), rad.map(|q| q * k)))); } }
    pub fn clipped(&self) -> IRect { self.st.clip }
    /// What follows is drawn on a sheet that covers `r`, and the sheet is bent until its corners (upper left, upper right, lower
    /// right, lower left) lie at `q`. Only the graphics card can do that; the processor leaves it flat.
    pub fn bend(&mut self, r: Rect, q: [[f32; 2]; 4]) {
        if !self.card || self.st.bend.is_some() { return; } let d = self.dev(r); let s = &self.st; let q = q.map(|p| [s.x + p[0] * s.s, s.y + p[1] * s.s]); let Some(e) = Bend::new(d, q, s.clip) else { return };
        self.st.clip = e.sheet; self.st.round = None; self.st.bend = Some(Arc::new(e));
    }
    /// From here on another picture of the whole screen is drawn, which `wave` lays around this one. None: that cannot be done here.
    pub fn half(&self) -> Option<usize> { (self.card && crate::gl::tiled() && self.stack.is_empty()).then_some(self.list.items.len()) }
    /// The two pictures become one.
    pub fn wave(&mut self, from: usize, w: Wave) {
        let s = &self.st; let w = Wave { x: s.x + w.x * s.s, y: s.y + w.y * s.s, r: w.r * s.s, w: (w.w * s.s).max(1.0), push: w.push * s.s, light: w.light }; let b = s.clip; let mut h = H(0x77); h.u(from as u64); for v in [w.x, w.y, w.r, w.w, w.push, w.light] { h.f(v); }
        self.push(Op::Wave { from, w }, b, h.0);
    }
    /// What follows lies on a sheet of its own, until `pour` cuts a drop out of it. False: that cannot be done here, draw it as it is.
    pub fn sheet(&mut self) -> bool { let can = self.card && crate::gl::tiled() && self.st.bend.is_none() && !self.wet; self.wet |= can; can }
    pub fn pour(&mut self, p: Pour) {
        self.wet = false; let s = &self.st; let z = s.s; let q = Pour { body: self.dev(p.body), rad: p.rad.map(|r| r * z), wobble: p.wobble * z, with: self.dev(p.with), with_rad: p.with_rad * z, melt: p.melt * z, lens: p.lens * z, edge: (p.edge * z).max(1.0), blur: p.blur * z, shade: [p.shade[0], (p.shade[1] * z).max(1.0), p.shade[2] * z], a: p.a * s.a, sheet: self.dev(p.sheet), ..p };
        let m = q.shade[1] * 2.6 + q.shade[2].abs() + q.wobble.abs() + 2.0; let far = q.body.w.hypot(q.body.h) / 2.0; let b = q.body; let mut b = if q.turn == 0.0 { b } else { rect(b.cx() - far, b.cy() - far, far * 2.0, far * 2.0) }; if q.with.w > 0.0 { b = b.or(&q.with); }
        let b = rect(b.x - m, b.y - m, b.w + 2.0 * m, b.h + 2.0 * m).out(); let mut h = H(0x99); h.r(&q.body).r(&q.with).r(&q.sheet); for v in q.rad.into_iter().chain([q.turn, q.wobble, q.with_rad, q.melt, q.lens, q.edge, q.blur, q.rim, q.a]).chain(q.shade) { h.f(v); } self.push(Op::Pour(Arc::new(q)), b, h.0);
    }
    /// Can anything of this be seen?
    pub fn sees(&self, r: Rect) -> bool { self.st.a > 0.002 && self.dev(r).out().meets(&self.st.clip) }

    fn push(&mut self, op: Op, b: IRect, h: u64) {
        let clip = self.st.clip; let b = b.and(&clip); if b.is_empty() { return; } let bend = self.st.bend.clone();
        // (on a bent sheet a straight edge is no row of dots any more: it cuts like a round one)
        let round = self.st.round.clone().or_else(|| bend.as_ref().filter(|e| clip != e.sheet).map(|_| Arc::new(Shape::rect(rect(clip.x0 as f32, clip.y0 as f32, clip.w() as f32, clip.h() as f32))))).filter(|r| !r.solid().holds(&b));
        let b = match &bend { Some(e) => e.out(&b), None => b }; if b.is_empty() { return; }
        let mut k = H(h); k.u(b.x0 as u64).u(b.y0 as u64).u(b.x1 as u64).u(b.y1 as u64); if let Some(r) = &round { k.s(r); } if let Some(e) = &bend { for v in e.back { k.f(v); } }
        k.u(self.wet as u64); self.list.items.push(Item { op, clip, round, b, h: k.0, bend, wet: self.wet });
    }
    fn ink(&self, p: &Paint, r: &Rect) -> Ink {
        let a = self.st.a;
        let (stops, kind) = match p {
            Paint::One(c) => return Ink::One(c.fade(a).premul()),
            Paint::Linear(p0, p1, s) => {
                let (x0, y0, x1, y1) = (r.x + p0.0 * r.w, r.y + p0.1 * r.h, r.x + p1.0 * r.w, r.y + p1.1 * r.h);
                let (dx, dy) = (x1 - x0, y1 - y0); let l = (dx * dx + dy * dy).max(1e-6); (s, Kind::Linear(dx / l, dy / l, -(x0 * dx + y0 * dy) / l))
            }
            Paint::Radial(c, q, s) => (s, Kind::Radial(r.x + c.0 * r.w, r.y + c.1 * r.h, 1.0 / (q * r.w).max(0.01), 1.0 / (q * r.h).max(0.01))),
            Paint::Oval(c, q, s) => (s, Kind::Radial(r.x + c.0 * r.w, r.y + c.1 * r.h, 1.0 / (q.0 * r.w).max(0.01), 1.0 / (q.1 * r.h).max(0.01))),
            Paint::Conic(c, t, s) => (s, Kind::Conic(r.x + c.0 * r.w, r.y + c.1 * r.h, *t)),
        };
        let mut lut = Box::new([[0f32; 4]; 256]); let mut h = H(7);
        for (i, l) in lut.iter_mut().enumerate() {
            let t = i as f32 / 255.0; let mut c = stops.first().map_or(CLEAR, |s| s.1);
            for w in stops.windows(2) { if t >= w[0].0 { c = if t >= w[1].0 { w[1].1 } else { w[0].1.mix(w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6)) }; } }
            let c = c.fade(a).0; let q = c[3].clamp(0.0, 1.0) * 255.0; *l = [c[0].clamp(0.0, 1.0) * q, c[1].clamp(0.0, 1.0) * q, c[2].clamp(0.0, 1.0) * q, q];
        }
        for (t, c) in stops { h.f(*t).c(*c); } h.f(a);
        match kind { Kind::Linear(a, b, c) => h.u(1).f(a).f(b).f(c), Kind::Radial(a, b, c, d) => h.u(2).f(a).f(b).f(c).f(d), Kind::Conic(a, b, c) => h.u(3).f(a).f(b).f(c) };
        Ink::Grad(Arc::new(Grad { opaque: lut.iter().all(|c| c[3] >= 254.99), lut, kind, h: h.0 }))
    }
    pub fn fill(&mut self, r: Rect, rad: f32, p: impl Into<Paint>) { self.fill4(r, [rad; 4], p) }
    pub fn fill4(&mut self, r: Rect, rad: [f32; 4], p: impl Into<Paint>) {
        let p = p.into(); if p.is_clear() || !self.sees(r) { return; }
        let k = self.st.s; let d = self.snap_round(r, rad != [0.0; 4]); let s = Shape::corners(d, rad.map(|q| q * k)); let i = self.ink(&p, &d);
        let h = H(11).s(&s).i(&i).0; self.push(Op::Fill(s, i), d.out(), h);
    }
    /// A line of this width just inside the edge.
    pub fn ring(&mut self, r: Rect, rad: f32, w: f32, p: impl Into<Paint>) { self.ring4(r, [rad; 4], w, p) }
    pub fn ring4(&mut self, r: Rect, rad: [f32; 4], w: f32, p: impl Into<Paint>) {
        let p = p.into(); if p.is_clear() || !self.sees(r) || w <= 0.0 { return; }
        let k = self.st.s; let d = self.snap_round(r, rad != [0.0; 4]); let s = Shape::corners(d, rad.map(|q| q * k)); let i = self.ink(&p, &d);
        let w = (w * k).max(1.0); let w = if self.fluid { w } else { w.round() };
        let h = H(12).s(&s).f(w).i(&i).0; self.push(Op::Ring(s, s.inset(w), i), d.out(), h);
    }
    /// `cut`: nothing is drawn below the thing itself (it can be seen through).
    pub fn shadow(&mut self, r: Rect, rad: f32, blur: f32, dy: f32, c: Color, cut: bool) {
        let k = self.st.s; let sg = ((blur * k) * 2.0).round() / 2.0; let c = c.fade(self.st.a).premul(); if c >> 24 == 0 || sg <= 0.2 { return; }
        let d0 = self.snap_round(r, rad > 0.0); let d = rect(d0.x.round(), (d0.y + dy * k).round(), d0.w.round(), d0.h.round()); let q = (rad * k).min(d.w.min(d.h) / 2.0).round();
        let pad = (sg * 3.0).ceil() as i32; let b = d.out().grow(pad); if !b.meets(&self.st.clip) || d.w < 1.0 || d.h < 1.0 { return; }
        let s = Shape::round(d, q); let cut = cut.then(|| Shape::round(d0, rad * k));
        let mut h = H(13); h.s(&s).f(sg).u(c as u64); if let Some(x) = &cut { h.s(x); } let h = h.0;
        self.push(Op::Shadow { s, sg, pad, c, cut }, b, h);
    }
    /// A picture, stretched over `r`; `src`: only this part of it.
    pub fn image(&mut self, i: &Arc<Image>, src: Option<Rect>, r: Rect, rad: f32, tint: Option<Color>) { self.image4(i, src, r, [rad; 4], tint) }
    pub fn image4(&mut self, i: &Arc<Image>, src: Option<Rect>, r: Rect, rad: [f32; 4], tint: Option<Color>) {
        if !self.sees(r) || i.w == 0 || i.h == 0 { return; }
        let k = self.st.s; let d = self.snap_round(r, true);
        // (what stands still is made in exactly this size)
        let own = if self.fluid || src.is_some_and(|s| s != rect(0.0, 0.0, i.w as f32, i.h as f32)) { None } else { i.exact(d.w as i32, d.h as i32) }; let (i, src) = match &own { Some(o) => (o, None), None => (i, src) };
        let src = src.unwrap_or(rect(0.0, 0.0, i.w as f32, i.h as f32));
        let s = Shape::corners(d, rad.map(|q| q * k)); let (kx, ky) = (src.w / d.w, src.h / d.h);
        let m = [kx, src.x - d.x * kx, ky, src.y - d.y * ky]; let near = |a: f32, b: f32| (a - b).abs() < 0.0005;
        let whole = near(kx, 1.0) && near(ky, 1.0) && near(m[1], m[1].round()) && near(m[3], m[3].round());
        let a = (self.st.a * 255.0 + 0.5) as u32; let tint = tint.map(|c| c.premul());
        let mut h = H(14); h.u(i.tag()).s(&s).u(a as u64).u(tint.map_or(0, |t| t as u64 | 1 << 40)); for v in m { h.f(v); } let h = h.0;
        self.push(Op::Pic { i: i.clone(), s, m, k: 1.0 / kx.max(ky), a, tint, whole }, d.out(), h);
    }
    pub fn text(&mut self, t: &Arc<Text>, x: f32, y: f32, c: Color) { self.text_inks(t, x, y, &[c]) }
    /// With several colours: those that the parts of the text name.
    pub fn text_inks(&mut self, t: &Arc<Text>, x: f32, y: f32, inks: &[Color]) {
        if inks.iter().all(|c| c.a() * self.st.a < 0.004) || !self.sees(rect(x - 4.0, y - 4.0, t.w + 8.0, t.h + 8.0)) { return; }
        let d = self.dev(rect(x, y, 0.0, 0.0)); let home = self.home(); let (run, px, py) = match home { Some(h) => t.run(h, 0.0, 0.0, false), None => t.run(self.st.s, d.x, d.y, self.fluid) };
        if run.glyphs.is_empty() { return; } let free = home.map(|h| [d.x, d.y, self.st.s / h]);
        let a = self.st.a; let inks: Arc<[u32]> = inks.iter().map(|c| c.fade(a).premul()).collect();
        let mut h = H(15); h.u(run.id).u(px as u64).u(py as u64); for i in inks.iter() { h.u(*i as u64); } if let Some(f) = free { h.f(f[0]).f(f[1]).f(f[2]); } let h = h.0;
        let b = match free { Some(f) => wide(&run.b, f), None => run.b.shift(px, py) }; self.push(Op::Text { run, x: px, y: py, inks, free }, b, h);
    }
    /// An outline, given in points, moved by `m`.
    pub fn path(&mut self, p: &Path, m: &Xf, c: impl Into<Paint>) {
        let c = c.into(); if c.is_clear() || self.st.a < 0.003 { return; }
        let s = &self.st; let m = Xf::new(s.s, s.x, s.y).then(m); let p = p.map(&m); let b = p.bounds(); if !b.out().meets(&s.clip) { return; }
        let i = self.ink(&c, &b); let mask = p.fill_in(Some(s.clip.grow(1))); if mask.w == 0 { return; }
        let mut h = H(16); h.i(&i); for g in &p.0 { use crate::path::Seg::*; match *g { M(x, y) => h.u(1).f(x).f(y), L(x, y) => h.u(2).f(x).f(y), Q(a, b, x, y) => h.u(3).f(a).f(b).f(x).f(y), C(a, b, c, d, x, y) => h.u(4).f(a).f(b).f(c).f(d).f(x).f(y), Z => h.u(5) }; } let h = h.0;
        let r = mask.rect(); let free = self.st.bend.is_some().then_some([0.0, 0.0, 1.0]); self.push(Op::Mask { m: Arc::new(mask), x: 0, y: 0, ink: i, free, sign: false }, r, h);
    }
    pub fn stroke(&mut self, p: &Path, w: f32, c: impl Into<Paint>) { self.path(&p.stroke(w, 1.0), &Xf::ONE, c) }
    /// A symbol, centred in `r`.
    pub fn symbol(&mut self, name: &str, r: Rect, c: impl Into<Paint>) {
        let c = c.into(); if c.is_clear() || !self.sees(r) { return; }
        let d = self.dev(r); let px = d.w.min(d.h);
        if let Some(home) = self.home() {
            let z = self.st.s / home; let Some(m) = crate::symbol::mask(name, px / z, (0, 0)) else { return }; let z = px / m.0; let f = [d.cx() - px / 2.0, d.cy() - px / 2.0, z]; let i = self.ink(&c, &d); let h = H(17).u(m.2).f(f[0]).f(f[1]).f(z).i(&i).0; let b = wide(&m.1.rect(), f);
            return self.push(Op::Mask { m: m.1.clone(), x: 0, y: 0, ink: i, free: Some(f), sign: true }, b, h);
        }
        // (to half a pixel: what is centred is in the middle)
        let q = crate::symbol::fit(px); let half = |v: f32| { let t = ((v - q / 2.0) * 2.0).round() as i32; (t >> 1, (t & 1) as u8) }; let ((x, u), (y, v)) = (half(d.cx()), half(d.cy()));
        let Some(m) = crate::symbol::mask(name, px, (u, v)) else { return };
        let i = self.ink(&c, &d); let h = H(17).u(m.2).u(x as u64).u(y as u64).i(&i).0; let b = m.1.rect().shift(x, y);
        self.push(Op::Mask { m: m.1.clone(), x, y, ink: i, free: None, sign: true }, b, h);
    }
    /// A plate with a word, and a symbol behind it, cut out: the number in the battery.
    pub fn hollow(&mut self, word: &str, sign: &str, size: f32, r: Rect, rad: f32, c: impl Into<Paint>) {
        let c = c.into(); if c.is_clear() || !self.sees(r) { return; } let d = self.dev(r); let z = self.home().map_or(1.0, |h| self.st.s / h); let k = self.st.s / z; let (w, h) = ((r.w * k).round() as i32, (r.h * k).round() as i32); if w < 1 || h < 1 { return; }
        let (m, n) = crate::symbol::hollow(word, sign, size * k, w, h, rad * k); let i = self.ink(&c, &d);
        if self.home().is_some() { let f = [d.x, d.y, z]; let h = H(37).u(n).f(f[0]).f(f[1]).f(z).i(&i).0; let b = wide(&m.rect(), f); self.push(Op::Mask { m, x: 0, y: 0, ink: i, free: Some(f), sign: true }, b, h); }
        else { let (x, y) = (d.x.round() as i32, d.y.round() as i32); let h = H(37).u(n).u(x as u64).u(y as u64).i(&i).0; let b = m.rect().shift(x, y); self.push(Op::Mask { m, x, y, ink: i, free: None, sign: true }, b, h); }
    }
    /// What was drawn so far fades away towards the upper edge of `r` (`k` = 1: completely).
    pub fn soft_top(&mut self, r: Rect, k: f32) {
        if !self.sees(r) || k < 0.004 { return; } let d = self.snap(r); let keep = self.st.a; self.st.a = 1.0; let i = self.ink(&Paint::Linear((0.0, 0.0), (0.0, 1.0), (0..=8).map(|n| { let t = n as f32 / 8.0; (t, white(1.0 - k * (1.0 - t * t * (3.0 - 2.0 * t)))) }).collect()), &d); self.st.a = keep;
        let s = Shape::rect(d); let h = H(19).s(&s).i(&i).0; self.push(Op::Keep(s, i), d.out(), h);
    }
    /// Glass: what is behind it, blurred and in a better light.
    pub fn glass(&mut self, r: Rect, rad: [f32; 4], l: Look) {
        if !self.sees(r) { return; }
        let k = self.st.s; let d = self.snap_round(r, rad != [0.0; 4]); let s = Shape::corners(d, rad.map(|q| q * k)); let look = Look { blur: (l.blur * k).round(), ..l };
        self.glasses += 1; let a = (self.st.a * 255.0 + 0.5) as u32;
        let id = H(18).u(self.glasses).f(look.blur).f(look.sat).f(look.gain).c(look.tint).0;
        let h = H(id).s(&s).u(a as u64).0; self.push(Op::Glass { s, look, id, a, cut: None }, d.out(), h);
    }
    /// The digits of a clock, their upper left corner at x, y: of glass (`l`), or only of `p`. `rim`: how bright their edges are, 0 to 1.
    pub fn digits(&mut self, t: &crate::tall::Tall, x: f32, y: f32, l: Option<Look>, p: &Paint, rim: f32) {
        let k = self.st.s; if self.st.a < 0.003 || t.body.w == 0 || !self.sees(rect(x - 20.0, y - 20.0, t.w + 40.0, t.h + 40.0)) { return; } let d = self.dev(rect(x, y, t.w, t.h)); let same = (k / t.scale - 1.0).abs() < 0.0005 && self.home().is_none(); let z = k / t.scale; let (px, py) = if same { (d.x.round(), d.y.round()) } else { (d.x, d.y) }; let (ix, iy) = (px as i32, py as i32);
        let put = |s: &mut Rec, m: &Arc<Mask>, n: u64, p: &Paint, more: f32, dy: f32| { let i = s.ink(p, &d); let mut h = H(29); h.u(t.id).u(n).i(&i); let (free, b) = if same && more == 1.0 { (None, m.rect().shift(ix, iy)) } else { let f = [px, py + dy, z * more]; (Some(f), wide(&m.rect(), f)) }; let h = match free { Some(f) => h.f(f[0]).f(f[1]).f(f[2]).0, None => h.u(ix as u64).u(iy as u64).0 }; let (x, y) = if free.is_some() { (0, 0) } else { (ix, iy) }; s.push(Op::Mask { m: m.clone(), x, y, ink: i, free, sign: false }, b, h); };
        let one = |c: Color| Paint::One(c); if let Some(l) = l { put(self, &t.shade, 0, &one(crate::geom::black(0.26 * rim)), t.part(), 2.5 * k);
            if same { let at = t.body.rect().shift(ix, iy); let s = Shape::rect(rect(at.x0 as f32, at.y0 as f32, at.w() as f32, at.h() as f32)); let look = Look { blur: (l.blur * k).round(), ..l }; self.glasses += 1; let a = (self.st.a * 255.0 + 0.5) as u32; let id = H(18).u(self.glasses).f(look.blur).f(look.sat).f(look.gain).c(look.tint).0; self.push(Op::Glass { s, look, id, a, cut: Some((t.body.clone(), ix, iy, 9.0 * k)) }, at, H(id).u(t.id).u(ix as u64).u(iy as u64).u(a as u64).0); } else { put(self, &t.body, 1, &one(white(0.2)), 1.0, 0.0); } }
        put(self, &t.body, 2, p, 1.0, 0.0); if rim > 0.004 { put(self, &t.deep, 3, &one(white(0.5 * rim)), 1.0, 0.0); put(self, &t.lit, 4, &one(white(0.95 * rim)), 1.0, 0.0); }
    }
    /// Something that is written or drawn in glass: `r` is the place it may take (it stays the
    /// same while the line grows), `rim` the light on its edges, 0 to 1.
    pub fn glass_path(&mut self, p: &Path, r: Rect, l: Look, rim: f32) {
        if !self.sees(r) || self.st.a < 0.003 { return; } let k = self.st.s; let p = p.map(&Xf::new(k, self.st.x, self.st.y)); let m = p.fill_in(Some(self.st.clip.grow(2))); if m.w == 0 { return; } let at = m.rect();
        let mut h = H(23); h.r(&rect(at.x0 as f32, at.y0 as f32, at.w() as f32, at.h() as f32)); for c in m.a.chunks(8) { let mut b = [0u8; 8]; b[..c.len()].copy_from_slice(c); h.u(u64::from_le_bytes(b)); } let h = h.0;
        // a soft shadow (worked out small: it has no edges)
        let sg = 9.0 * k; let f = (sg / 3.0).floor().max(1.0) as i32; let pad = (sg * 2.6).ceil() as i32; let (w, hh) = ((m.w + 2 * pad) / f + 2, (m.h + 2 * pad) / f + 2); let mut a = vec![0f32; (w * hh) as usize];
        for y in 0..m.h { let cy = (y + pad) / f; for x in 0..m.w { a[(cy * w + (x + pad) / f) as usize] += m.a[(y * m.w + x) as usize] as f32; } } let q = 1.0 / (255.0 * (f * f) as f32); for v in &mut a { *v *= q; } let a = gauss(&a, w as usize, hh as usize, sg / f as f32, false);
        let (sw, sh) = (m.w + 2 * pad, m.h + 2 * pad); let mut o = Vec::with_capacity((sw * sh) as usize); for y in 0..sh { let v = ((y as f32 + 0.5) / f as f32 - 0.5).max(0.0); let (r0, fy) = (v as usize, v.fract()); let r1 = (r0 + 1).min(hh as usize - 1); for x in 0..sw { let u = ((x as f32 + 0.5) / f as f32 - 0.5).max(0.0); let (c0, fx) = (u as usize, u.fract()); let c1 = (c0 + 1).min(w as usize - 1); let g = |r: usize, c: usize| a[r * w as usize + c]; let v = (g(r0, c0) * (1.0 - fx) + g(r0, c1) * fx) * (1.0 - fy) + (g(r1, c0) * (1.0 - fx) + g(r1, c1) * fx) * fy; o.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } }
        let one = |s: &Rec, c: Color| s.ink(&Paint::One(c), &rect(0.0, 0.0, 1.0, 1.0)); let sm = Mask { x: at.x0 - pad, y: at.y0 - pad + (5.0 * k) as i32, w: sw, h: sh, a: o }; let i = one(self, crate::geom::black(0.30)); let sb = sm.rect(); self.push(Op::Mask { m: Arc::new(sm), x: 0, y: 0, ink: i, free: None, sign: false }, sb, H(h).u(1).f(self.st.a).0);
        // the edges: light from above, and a little that comes back from below
        let e = (1.25 * k).max(1.0); let edge = |dy: f32| { let mut o = vec![0u8; m.a.len()]; let (n, t) = (dy.abs().floor() as i32, dy.abs().fract()); let s = if dy > 0.0 { -1 } else { 1 }; let g = |x: i32, y: i32| if y < 0 || y >= m.h { 0.0 } else { m.a[(y * m.w + x) as usize] as f32 / 255.0 }; for y in 0..m.h { for x in 0..m.w { let c = m.a[(y * m.w + x) as usize]; if c == 0 { continue; } let b = g(x, y + s * n) * (1.0 - t) + g(x, y + s * (n + 1)) * t; o[(y * m.w + x) as usize] = (c as f32 * (1.0 - b) + 0.5) as u8; } } Mask { a: o, ..m.clone() } }; let (up, low) = (edge(e), edge(-e));
        let d = self.snap(r); let s = Shape::rect(d); let look = Look { blur: (l.blur * k).round(), ..l }; self.glasses += 1; let a = (self.st.a * 255.0 + 0.5) as u32; let id = H(18).u(self.glasses).f(look.blur).f(look.sat).f(look.gain).c(look.tint).0;
        self.push(Op::Glass { s, look, id, a, cut: Some((Arc::new(m), 0, 0, 0.0)) }, at, H(id).u(h).u(a as u64).0);
        for (n, (m, c)) in [(up, white(0.85 * rim)), (low, white(0.30 * rim))].into_iter().enumerate() { let i = one(self, c); self.push(Op::Mask { m: Arc::new(m), x: 0, y: 0, ink: i, free: None, sign: false }, at, H(h).u(2 + n as u64).f(self.st.a).0); }
    }
}

fn wide(b: &IRect, f: [f32; 3]) -> IRect { rect(f[0] + b.x0 as f32 * f[2], f[1] + b.y0 as f32 * f[2], b.w() as f32 * f[2], b.h() as f32 * f[2]).out().grow(1) }

/// The shadow of a rectangle: its corner, and beyond it only repeats itself.
pub fn tile(w: i32, h: i32, rad: f32, sg: f32) -> Arc<Tile> {
    static T: OnceLock<Mutex<HashMap<(i32, i32, i32, i32), (Arc<Tile>, u32)>>> = OnceLock::new();
    let pad = (sg * 3.0).ceil() as i32; let edge = pad * 2 + (rad * 1.4).ceil() as i32 + 1;
    let full = w + 2 * pad <= 2 * edge || h + 2 * pad <= 2 * edge;
    let key = if full { (w, h, rad as i32, (sg * 2.0) as i32) } else { (-1, -1, rad as i32, (sg * 2.0) as i32) };
    let mut g = T.get_or_init(Default::default).lock().unwrap();
    if let Some(t) = g.get_mut(&key) { t.1 = 0; return t.0.clone(); }
    let (bw, bh) = if full { (w + 2 * pad, h + 2 * pad) } else { (edge, edge) };
    // (the corner is made with a margin, so that the far side does not reach in)
    let (mw, mh) = if full { (bw, bh) } else { (edge + pad, edge + pad) };
    let s = Shape::round(if full { rect(pad as f32, pad as f32, w as f32, h as f32) } else { rect(pad as f32, pad as f32, (mw * 4) as f32, (mh * 4) as f32) }, rad);
    let mut a = vec![0f32; (mw * mh) as usize];
    for y in 0..mh { if let Some(p) = s.span(y) { for x in p.a.max(0)..p.d.min(mw) { a[(y * mw + x) as usize] = p.cov(x); } } }
    let a = gauss(&a, mw as usize, mh as usize, sg, !full);
    let mut o = Vec::with_capacity((bw * bh) as usize); for y in 0..bh { for x in 0..bw { o.push((a[(y * mw + x) as usize].clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } }
    let t = Arc::new(Tile { full, edge, w: bw, h: bh, a: o });
    if g.len() > 160 { for v in g.values_mut() { v.1 += 1; } g.retain(|_, v| v.1 < 40); }
    g.insert(key, (t.clone(), 0)); t
}
/// Blur of a mask of numbers. `far`: beyond the right and lower edge it goes on.
fn gauss(a: &[f32], w: usize, h: usize, sg: f32, far: bool) -> Vec<f32> {
    let mut a = a.to_vec(); let bx = boxes(sg);
    for turn in 0..2 {
        let (n, m) = if turn == 0 { (w, h) } else { (h, w) }; // rows of n, m of them
        let mut o = vec![0f32; a.len()];
        let mut line = vec![0f32; n];
        for r in 0..m {
            for (i, l) in line.iter_mut().enumerate() { *l = a[r * n + i]; }
            for q in bx {
                let k = 1.0 / (2 * q + 1) as f32; let end = if far { line[n - 1] } else { 0.0 }; let g = |i: isize, l: &Vec<f32>| if i < 0 { 0.0 } else if i as usize >= n { end } else { l[i as usize] };
                let mut s: f32 = (-(q as isize)..=q as isize).map(|i| g(i, &line)).sum(); let src = line.clone();
                for i in 0..n { line[i] = s * k; s += g((i + q + 1) as isize, &src) - g(i as isize - q as isize, &src); }
            }
            for i in 0..n { o[i * m + r] = line[i]; }
        }
        a = o;
    }
    a
}
/// Three boxes that together are nearly a bell.
pub fn boxes(sg: f32) -> [usize; 3] {
    let ideal = (4.0 * sg * sg + 1.0).sqrt(); let mut l = ideal.floor() as i32; if l % 2 == 0 { l -= 1; } let l = l.max(1); let u = l + 2;
    let m = ((12.0 * sg * sg - (3 * l * l + 12 * l + 9) as f32) / (-4 * l - 4) as f32).round() as i32;
    std::array::from_fn(|i| ((if (i as i32) < m { l } else { u }) as usize - 1) / 2)
}
