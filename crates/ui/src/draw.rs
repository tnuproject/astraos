//! How the parts look.
use crate::node::*;
use crate::theme::Theme;
use crate::view::*;
use gfx::text::{rich, text, Align, Lay, Style};
use gfx::{black, rect, white, Color, Look, Paint, Path, Rec, Rect, Xf, CLEAR};
use sysanim::{curve, Motion, Spring};

/// Glass that shows what is behind the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behind { pub r: Rect, pub rad: [f32; 4], pub look: Look, pub alpha: f32 }
pub struct Cx<'a> { pub t: Theme, pub rec: &'a mut Rec, pub behind: Option<&'a mut Vec<Behind>>, pub mouse: Option<[f32; 2]>, pub org: [f32; 2], pub focus: u32, pub ring: bool, pub now: f32, pub waits: bool, pub live: bool, /// how what one holds is pulled, for the first thing with a shape
    pub gel: Option<[f32; 2]>, /// a list is pulled over its end, so far (more than 0: the upper one), in a window so high
    pub apart: Option<(f32, f32)>, /// where the text cursor was drawn: left, top, height
    pub pen: Option<[f32; 3]>, /// how much of the text cursor is seen
    pub lit: f32, /// something of the same window lies below what is drawn now
    pub over: bool, /// see `Ui::open`
    pub open: Option<(f32, [f32; 2])>, pub rises: bool, pub slow: bool, /// where the screen of a phone begins, and how wide it is
    pub screen: [f32; 3], /// the rows are on a drum: which place of theirs is in front, and how high one is
    pub drum: Option<[f32; 2]>, /// these are not drawn where they are: they are on their way
    pub hid: [u32; 2], /// see `Ui::lent`
    pub lent: Option<(Rect, f32)>, /// what is pressed just now (see `Ui::warm`)
    pub hot: &'a [Hot] }

/// Something under a finger: where it is in the window, how far it is pressed (a little less than nothing while it swings back), and where the finger is.
#[derive(Clone, Copy, Debug)]
pub struct Hot { pub id: u32, pub r: Rect, pub k: f32, pub at: [f32; 2] }
impl Hot {
    /// How much of it something at this place feels, and which way it is pushed. (Neither what it lies in nor what lies in it, and nothing as wide as a list.)
    pub fn felt(&self, r: Rect) -> Option<([f32; 2], f32)> {
        if self.r.w.max(self.r.h) > 260.0 || r.w.max(r.h) > 260.0 || r.has(self.r.cx(), self.r.cy()) || self.r.has(r.cx(), r.cy()) { return None; }
        let gap = [(r.x - self.r.right()).max(self.r.x - r.right()).max(0.0), (r.y - self.r.bottom()).max(self.r.y - r.bottom()).max(0.0)]; let gap = gap[0].hypot(gap[1]); if gap > 96.0 { return None; }
        let d = [r.cx() - self.r.cx(), r.cy() - self.r.cy()]; let l = d[0].hypot(d[1]).max(1.0); let q = (-gap / 34.0).exp(); Some(([d[0] / l * q, d[1] / l * q], q))
    }
}
/// Light in glass, from where the finger is: `k` how strong, `z` how far it reaches.
pub fn glow(c: &mut Rec, b: Rect, rad: [f32; 4], at: [f32; 2], z: f32, k: f32) { if k < 0.004 { return; } let (w, h) = (b.w.max(1.0), b.h.max(1.0)); c.fill4(b, rad, Paint::Radial(((at[0] - b.x) / w, (at[1] - b.y) / h), 1.0, vec![(0.0, white(k)), (0.35, white(k * 0.56)), (0.7, white(k * 0.16)), (1.0, white(0.0))]).scale(z / w, z / h)); }

/// The light of an app on the ground of its page: its own colour, from above, a little from the left.
pub fn shine(c: &mut Rec, r: Rect, g: Color, dark: bool) { let k = if dark { 0.34 } else { 0.18 }; c.fill(r, 0.0, Paint::Oval((0.30, -0.08), (1.05, 0.86), vec![(0.0, g.with_a(k)), (0.25, g.with_a(k * 0.62)), (0.55, g.with_a(k * 0.22)), (0.8, g.with_a(k * 0.055)), (1.0, g.with_a(0.0))])); }

/// Glass over what is blurred already: light from above, and an edge that catches it at two corners.
fn pane(c: &mut Rec, b: Rect, rad: [f32; 4]) { c.fill4(b, rad, Paint::Linear((0.1, 0.0), (0.4, 1.0), vec![(0.0, white(0.23)), (0.45, white(0.125)), (1.0, white(0.16))])); }
fn edge(c: &mut Rec, b: Rect, rad: [f32; 4]) { c.ring4(b, rad, 1.1, Paint::Linear((0.0, 0.0), (1.0, 1.0), vec![(0.0, white(0.62)), (0.28, white(0.14)), (0.7, white(0.08)), (1.0, white(0.40))])); }

fn glide(m: &mut Option<Motion<4>>, to: Color, live: bool) -> Color {
    match m { Some(m) => { if live { m.go(to.0) } else { m.jump(to.0) } Color(m.x.map(|v| v.clamp(0.0, 1.0))) } None => { *m = Some(Motion::new(to.0).with(Spring::new(0.26, 1.0)).eps(0.004)); to } }
}

impl Node {
    pub fn draw(&mut self, c: &mut Cx) {
        if c.hid[1] != 0 && c.hid.contains(&self.id) { return; }
        let r = Rect::from(self.at.x); let t = self.tr.val(); let rigid = self.m.rigid; let apart = c.apart.take(); let (mut a, mut z, mut sh) = (self.alpha.val(), self.zoom.val(), self.shift.x); let mut page = false; let mut dim = 0.0f32;
        if t != 1.0 || self.gone {
            let k = t.clamp(0.0, 1.0); a *= if matches!(self.trans, Trans::Next | Trans::Prev) { let v = ((k - 0.34) / 0.5).clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) } else { (k * 1.6).min(1.0) }; let q = |from: f32| from + (1.0 - from) * t;
            // (a page of a phone is laid over the one before, which steps aside and darkens; the way back is the same way)
            if c.t.phone.is_some() && matches!(self.trans, Trans::Next | Trans::Prev) { let w = c.screen[2].max(r.w); let k = (1.0 - t).max(0.0); if self.trans == Trans::Next { /* (one that is as high as the screen has its corners while it comes) */ page = r.w > w - 1.0 && r.h > 500.0; a = self.alpha.val(); sh[0] += k * w; } else { a = self.alpha.val(); dim = 0.7 * k.clamp(0.0, 1.0); sh[0] -= k * w * 0.27; } }
            // (a sheet of a phone comes from beyond the lower edge and goes back there; what holds it does not fade as well)
            else if c.t.phone.is_some() && self.trans == Trans::Sheet { a = self.alpha.val(); sh[1] += (1.0 - t) * (r.h + 30.0); } else if self.gone && c.t.phone.is_some() && self.m.key == key_of("sheet") { a = self.alpha.val(); } else {
            match self.trans { Trans::Zoom => z *= q(0.9), Trans::Pop => z *= q(0.35).max(0.01), Trans::Up => sh[1] += (1.0 - t) * 34.0, Trans::Down => sh[1] -= (1.0 - t) * 34.0, Trans::Left => sh[0] += (1.0 - t) * 44.0, Trans::Right => sh[0] -= (1.0 - t) * 44.0, Trans::Sheet => { z *= q(0.94); sh[1] += (1.0 - t) * 60.0 } Trans::Grow => { z *= q(0.6).max(0.01) } Trans::Slam => { z *= 1.0 + (1.0 - t) * 2.6; sh[1] -= (1.0 - t) * 30.0; } Trans::Soft => { z *= 0.42 + 0.58 * t; } Trans::Loud => { let up = (t * 5.0).min(1.0); let hill = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin(); z *= (0.3 + 0.7 * up) * (1.0 + 0.6 * hill); sh[0] += (t * 62.0).sin() * 5.0 * hill; sh[1] += (t * 47.0).cos() * 2.5 * hill; } Trans::Next => sh[0] += (1.0 - t) * r.w * 0.5, Trans::Prev => sh[0] -= (1.0 - t) * r.w * 0.5, Trans::Fade | Trans::None => {} } }
        }
        // (a tile of a page that opens: those near the corner first, and beyond its end they go apart)
        if let Some((k, from)) = c.open.filter(|_| self.m.comes || self.m.glass == Some(Glass::Thin)) { let up = if c.rises { -1.0 } else { 1.0 }; let (x, y) = (c.org[0] + r.cx(), c.org[1] + r.cy()); let d = ((x - from[0]) / 420.0).hypot((y - from[1]) / 760.0).min(1.2); let q = if c.slow { (k.min(1.0) * 2.1 - d * 1.0).clamp(0.0, 1.0) } else { (k.min(1.0) * 1.6 - d * 0.6).clamp(0.0, 1.0) }; /* (slow: it sets out softly, and the far ones come clearly later) */ let q = if c.slow { q * q * (3.0 - 2.0 * q) } else { 1.0 - (1.0 - q) * (1.0 - q) }; let far = k - 1.0; /* (they hang together like rubber: what swings past its place also swings back short of it) */ let (big, wide) = if c.slow { (0.42, 250.0) } else { (0.12, 150.0) }; let far = if c.slow && far < 0.0 { far.max(-0.2) } else { far }; if far > 0.0 || q < 1.0 || c.slow && far < 0.0 { z *= 0.5 + 0.5 * q + far * big; sh[0] += (from[0] - x) * (1.0 - q) * 0.34; sh[1] -= (1.0 - q) * (70.0 + 110.0 * d) * up; if far > 0.0 || c.slow { sh[1] += far * wide * (0.25 + d) * up; } a *= (q * 2.2).min(1.0); } }
        if let Some((q, k)) = c.lent.filter(|_| !self.m.menu.is_empty() || self.m.glass.is_some()) { if (c.org[0] + r.x - q.x).abs() + (c.org[1] + r.y - q.y).abs() < 3.0 && (r.w - q.w).abs() < 2.0 { a *= 1.0 - k; } }
        if a < 0.004 { return; } if self.m.off { a *= 0.42; }
        let p = if rigid { 0.0 } else { self.press.val() }; let own = matches!(self.kind, Kind::Toggle { .. } | Kind::Slider { .. } | Kind::Segment { .. } | Kind::Check { .. }); if let Some(k) = self.m.press { /* (on a phone a small one is a bubble: it grows under the finger) */ let k = if k < 1.0 && c.t.phone.is_some() && r.w.max(r.h) <= 110.0 && (self.m.bg.is_some() || self.m.glass.is_some()) { 1.0 + (1.0 - k) * 0.75 } else { k }; z *= 1.0 + (k - 1.0) * p; } let mut lent = false;
        // (what is pressed is a bubble that grows: those beside it are pushed aside, and swing back with it)
        let mut g = self.gel.0.x; if !c.hot.is_empty() && (!c.t.quiet || c.t.phone.is_some()) && !rigid && self.m.tap != 0 && self.m.press.is_some() && !sysanim::reduce_motion() { let me = r.shift(c.org[0], c.org[1]); for h in c.hot.iter().filter(|h| h.id != self.id) { if let Some((d, _)) = h.felt(me) { g[0] += d[0] * 7.5 * h.k; g[1] += d[1] * 7.5 * h.k; } } }
        if !own && !rigid && g[0].abs() + g[1].abs() >= 0.03 { let shaped = self.m.bg.is_some() || self.m.glass.is_some() || self.m.line.is_some() || self.hover.val() > 0.01 && self.m.hover.is_some() || matches!(self.kind, Kind::Image { .. }); let l = [g[0] * 0.55, g[1] * 0.55]; if shaped { self.pulled = Some(g); } else { c.gel = Some(g); lent = true; } sh[0] += l[0] * if shaped { 0.0 } else { 0.4 }; sh[1] += l[1] * if shaped { 0.0 } else { 0.4 }; } else if !own && !rigid && c.gel.is_some() && (matches!(self.kind, Kind::Image { .. }) || self.m.bg.is_some() || self.m.glass.is_some()) { self.pulled = c.gel.take(); }
        // (a page that goes down with the finger is round at its upper end then, and what lies behind it gets light again)
        let falls = sh[1] > 0.5 && c.t.phone.is_some() && self.m.keys.iter().any(|k| k.0 == "falls:"); if falls { c.rec.fill(r, 0.0, gfx::black(0.55 * (1.0 - sh[1] / r.h.max(1.0)).clamp(0.0, 1.0))); }
        c.rec.save(); c.rec.shift(r.x + sh[0], r.y + sh[1]); if falls { let k = sh[1].min(40.0); c.rec.clip_round(rect(0.0, 0.0, r.w, r.h), [k, k, 0.0, 0.0]); } let edge = if page && c.org[1] + r.y - c.screen[1] < 1.0 { 44.0 * (sh[0] / r.w.max(1.0) / 0.10).clamp(0.0, 1.0) } else { 0.0 }; if edge > 0.5 { c.rec.fill(rect(-26.0, 0.0, 26.0, r.h), 0.0, gfx::Paint::Linear((0.0, 0.0), (1.0, 0.0), vec![(0.0, gfx::black(0.0)), (1.0, gfx::black(0.34))])); c.rec.clip_round(rect(0.0, 0.0, r.w + 60.0, r.h), [edge, 0.0, 0.0, edge]); } if (z - 1.0).abs() > 0.0005 { let (x, y) = match self.m.tail { 0 => (r.w / 2.0, r.h / 2.0), 1 => (0.0, r.h), _ => (r.w, r.h) }; c.rec.zoom(z, x, y); } c.rec.fade(a);
        if (r.w - r.h).abs() < 0.01 && self.m.rad != [0.0; 4] { c.rec.settle(rect(0.0, 0.0, r.w, r.h)); }
        let keep = c.org; c.org = [c.org[0] + r.x + sh[0], c.org[1] + r.y + sh[1]];
        if c.rec.sees(rect(-60.0, -60.0, r.w + 120.0, r.h + 120.0)) { let was = c.t; if let Some(d) = self.m.dark { c.t.dark = d; } if let Some(k) = self.m.keys.iter().find(|k| k.0 == "phone:") { c.t.phone = Some(gfx::hex(k.1)); c.screen = [c.org[0], c.org[1], r.w]; } self.body(rect(0.0, 0.0, r.w, r.h), c, apart);
            // (as a whole, so that nothing in it is seen through anything else; where a page begins below a bar it does so softly)
            if dim > 0.004 { let top = c.org[1] - c.screen[1]; let soft = if top > 8.0 { 26.0 } else { 0.0 }; if soft > 0.0 { c.rec.fill(rect(0.0, 0.0, r.w, soft), 0.0, gfx::Paint::down(gfx::black(0.0), gfx::black(dim))); } c.rec.fill(rect(0.0, soft, r.w, (r.h - soft).max(0.0)), 0.0, gfx::black(dim)); }
            if edge > 0.5 { c.rec.ring(rect(0.5, 0.5, r.w + 60.0, r.h - 1.0), edge, 1.0, if c.t.dark { white(0.13) } else { gfx::black(0.06) }); }
            c.t = was; }
        // (what a finger moves to the right leaves behind the arrow of an answer)
        if c.t.phone.is_some() { let d = sh[0] - self.m.shift[0]; if d > 2.0 && self.m.keys.iter().any(|k| k.0 == "swipe:") { let k = (d / crate::SWIPED).clamp(0.0, 1.0); let s = 32.0 * if k >= 1.0 { 1.12 } else { 0.5 + 0.5 * k }; let b = rect(22.0 - d - s / 2.0, r.h / 2.0 - s / 2.0, s, s); let (g, i) = (c.t.tone(Tone::Press), c.t.tone(Tone::Text)); c.rec.fill(b, s / 2.0, g.fade(k)); c.rec.symbol("arrow-bend-up-left.bold", b.mid(s * 0.5, s * 0.5), i.fade(k)); } }
        if lent { c.gel = None; } self.pulled = None; c.org = keep; c.rec.restore();
    }

    fn body(&mut self, b: Rect, c: &mut Cx, apart: Option<(f32, f32)>) {
        // (what is on its way to another place is a drop; large surfaces hold their shape)
        let flies = self.at.moving && !self.m.rigid && b.w < 640.0 && b.h < 420.0;
        let flat = b; let lean = self.pulled.map(|p| [p[0] * 0.55, p[1] * 0.55]); let b = match self.pulled { Some(p) => Rect::from(sysanim::gel(p, b.w, b.h)), None if flies => Rect::from(sysanim::drop([self.at.v[0], self.at.v[1]], b.w, b.h, 12.0)), None => b }; let mut rad = self.m.rad;
        // (on a phone cards are rounder than in a window, and what is pressed is a capsule)
        if c.t.phone.is_some() && (8.0..22.0).contains(&rad[0]) && rad.iter().all(|q| *q == rad[0]) { match &self.m.bg { Some(Fill::One(Col::T(Tone::Card, _))) => rad = [(rad[0] * 1.75).min(24.0).min(b.h / 2.0); 4], Some(Fill::One(Col::T(Tone::Press | Tone::Field | Tone::Bright, _))) if self.m.press.is_some() && b.h <= 56.0 => rad = [b.h / 2.0; 4], _ => {} } } let r0 = rad.iter().copied().fold(0.0, f32::max);
        // (glass first: what it blurs is what is behind the thing, not the thing's own shadow, which only lies around it)
        let shade = |c: &mut Cx, cut| if let Some((blur, dy, col)) = self.m.shadow { let col = c.t.col(col); c.rec.shadow(b, r0, blur, dy, col, cut); }; if self.m.glass.is_none() { shade(c, false); }
        if let (Some(_), Some(Glass::Thin)) = (c.open, self.m.glass) { if !matches!(self.kind, Kind::Slider { .. }) { pane(c.rec, b, rad); } }
        else if let Some(g) = self.m.glass {
            let l = c.t.look(g);
            match (&mut c.behind, g) { (Some(v), Glass::Side | Glass::Panel | Glass::Menu | Glass::Bar) if !c.over || matches!(g, Glass::Side | Glass::Bar) => { let d = c.rec.dev(b); let k = c.rec.zoomed(); v.push(Behind { r: d, rad: rad.map(|q| q * k), look: Look { blur: l.blur * k, ..l }, alpha: c.rec.alpha() }); } _ => c.rec.glass(b, rad, l) }
            shade(c, true);
        }
        match &self.m.bg {
            Some(Fill::One(Col::T(Tone::Window, a))) if *a == 1.0 && c.t.phone.is_some() && b.w > 280.0 && b.h > 300.0 => { c.rec.fill4(b, rad, c.t.tone(Tone::Window)); }
            Some(Fill::One(col)) if !self.m.sel => { let to = c.t.col(*col); let col = glide(&mut self.bg, to, c.live); c.rec.fill4(b, rad, col); }
            Some(f) if !self.m.sel => { let f = c.t.fill(f); c.rec.fill4(b, rad, f); }
            _ => if let Some(m) = &self.bg { let to = Color(m.to).with_a(0.0); let col = glide(&mut self.bg, to, c.live); if col.a() > 0.004 { c.rec.fill4(b, rad, col); } }
        }
        if self.m.tail > 0 { let q = match &self.m.bg { Some(Fill::One(_)) => self.bg.as_ref().map(|m| Color(m.x.map(|v| v.clamp(0.0, 1.0)))), Some(Fill::Down(_, z) | Fill::Slant(_, z)) => Some(c.t.col(*z)), Some(Fill::Linear(_, l) | Fill::Radial(_, l) | Fill::Conic(_, l)) => l.last().map(|x| c.t.col(x.1)), None => None };
            if let Some(q) = q { let (x, s, y) = if self.m.tail == 1 { (b.x, -1.0, b.bottom()) } else { (b.right(), 1.0, b.bottom()) }; let mut p = Path::new(); p.go(x - 1.0 * s, y - 17.0).cubic(x - 0.5 * s, y - 8.0, x + 1.5 * s, y - 2.6, x + 7.0 * s, y - 0.4).cubic(x + 0.5 * s, y + 1.2, x - 6.5 * s, y - 0.6, x - 11.5 * s, y - 5.5).close(); c.rec.path(&p, &Xf::ONE, q); } }
        if let Some(h) = self.m.hover { let k = self.hover.val().clamp(0.0, 1.0); if k > 0.004 { let col = c.t.col(h).fade(k + self.press.val().max(0.0) * 0.7); c.rec.fill4(b, rad, col); } }
        else if self.m.press.is_some() && (!c.t.quiet || c.t.phone.is_some()) && (self.m.bg.is_some() || self.m.glass.is_some()) {
            // under the finger glass lights up, and its light falls into what is beside it; what is white already gets darker
            let bright = match &self.m.bg { Some(Fill::One(_)) => self.bg.as_ref().is_some_and(|m| m.x[3] > 0.6 && m.x[0].min(m.x[1]).min(m.x[2]) > 0.72), _ => false }; let k = self.press.val().clamp(0.0, 1.0);
            if k > 0.01 { let at = c.hot.iter().find(|h| h.id == self.id).map_or([b.cx(), b.cy()], |h| [h.at[0] - c.org[0], h.at[1] - c.org[1]]); if bright { c.rec.fill4(b, rad, black(0.12 * k)); } else if c.t.phone.is_some() && self.m.glass.is_none() { /* (what is no glass does not light up: it only gets a little brighter) */ c.rec.fill4(b, rad, white(0.13 * k)); } else { let small = b.w.max(b.h) < 120.0; c.rec.fill4(b, rad, white(if small { 0.17 } else { 0.05 } * k)); glow(c.rec, b, rad, at, if small { b.w.max(b.h) * 0.95 } else { b.w.min(b.h).clamp(90.0, 190.0) }, if small { 0.46 } else { 0.24 } * k); c.rec.ring4(b, rad, 1.2, white(0.34 * k)); } }
            else if !bright && (c.t.phone.is_none() || self.m.glass.is_some()) { let me = b.shift(c.org[0], c.org[1]); for h in c.hot.iter().filter(|h| h.id != self.id && h.k > 0.02) { if let Some((_, q)) = h.felt(me) { glow(c.rec, b, rad, [h.r.cx() - c.org[0], h.r.cy() - c.org[1]], h.r.w.max(h.r.h) * 0.5 + 76.0, 0.34 * q.sqrt() * h.k.min(1.0)); } } }
        }
        else if self.m.press.is_some() && self.m.bg.is_some() { let k = self.press.val().clamp(0.0, 1.0); if k > 0.01 { c.rec.fill4(b, rad, black(0.12 * k)); } }
        if self.m.light { let k = self.hover.val().clamp(0.0, 1.0); if let (true, Some(m)) = (k > 0.01, c.mouse) { let (x, y) = ((m[0] - c.org[0]) / b.w.max(1.0), (m[1] - c.org[1]) / b.h.max(1.0)); let q = 90.0f32.max(b.w.min(b.h) * 0.9) / b.w.max(1.0); let l = if c.t.dark { 0.15 } else { 0.5 } * k; c.rec.fill4(b, rad, Paint::Radial((x, y), 1.0, vec![(0.0, white(l)), (0.5, white(l * 0.35)), (1.0, white(0.0))]).scale(q, q * b.w / b.h.max(1.0))); } }
        let clip = self.m.clip || matches!(self.kind, Kind::Scroll { .. }); if clip { c.rec.save(); c.rec.clip_round(b, rad); }
        if let Some((m, a, id)) = &self.sel { let k = a.val().clamp(0.0, 1.0); if k > 0.004 { let o = self.origin(); let d = if m.moving && !self.m.rigid { sysanim::drop([m.v[0], m.v[1]], m.x[2], m.x[3], 26.0) } else { [0.0, 0.0, m.x[2], m.x[3]] }; let r = rect(m.x[0] + d[0], m.x[1] + d[1], d[2], d[3]).shift(o[0], o[1]); let n = self.kids.iter().find(|k| k.id == *id).or(self.kids.first()); if let Some(n) = n { let q = n.m.rad; let f = n.m.bg.clone().unwrap_or(Fill::One(Tone::Press.into())); let f = c.t.fill(&f).fade(k); c.rec.fill4(r, q, f); } } }
        self.inside(if matches!(self.kind, Kind::Image { .. }) { b } else { flat }, c);
        if !self.kids.is_empty() {
            let mut o = self.origin(); if let Some(l) = lean { o[0] += l[0]; o[1] += l[1]; } c.rec.shift(o[0], o[1]); c.org = [c.org[0] + o[0], c.org[1] + o[1]];
            let was = c.over; let pile = matches!(self.kind, Kind::Pile);
            // over its end a list comes apart like beads on a rubber band
            let mut pulled = match (&self.ex, &self.kind) { (Ex::Scroll(s), Kind::Scroll { across: false, .. }) if !self.m.rigid => { let o = if s.s.at < -0.3 { -s.s.at } else if s.s.at > s.s.max + 0.3 { s.s.max - s.s.at } else { 0.0 }; (o != 0.0).then_some((o, s.page)) } _ => None };
            let beads = matches!(self.kind, Kind::Column { .. }).then_some(apart).flatten(); let all = self.r.h;
            // (a page that goes away to the right lies over the one that comes back)
            let late = c.t.phone.is_some() && self.kids.iter().any(|k| k.gone && k.trans == Trans::Next); let n = self.kids.len(); let mut order: Vec<usize> = vec![]; if late { order = (0..n).filter(|i| !(self.kids[*i].gone && self.kids[*i].trans == Trans::Next)).collect(); order.extend((0..n).filter(|i| self.kids[*i].gone && self.kids[*i].trans == Trans::Next)); }
            let (drum, turns) = (c.drum.take(), self.drum()); for i in 0..n { let k = &mut self.kids[if late { order[i] } else { i }];
                c.apart = pulled.take(); let dy = beads.map_or(0.0, |(o, page)| { let far = if o > 0.0 { k.r.y } else { all - k.r.bottom() }; o * 0.42 * sysanim::soft() * (far / page.max(1.0)).clamp(0.0, 1.2) });
                if dy != 0.0 { c.rec.shift(0.0, dy); c.org[1] += dy; } match drum {
                    None => { if let (Some(h), Ex::Scroll(s)) = (turns, &self.ex) { c.drum = Some([s.s.at + b.h / 2.0, h]); } k.draw(c); c.drum = None; }
                    Some([mid, h]) => { const BEND: f32 = 0.36; let d = (k.r.cy() - mid) / h; let w = d * BEND; if w.abs() < 1.45 { c.rec.save(); c.rec.shift(0.0, mid + w.sin() * h / BEND - k.r.cy()); c.rec.zoom(0.55 + 0.45 * w.cos(), k.r.cx(), k.r.cy()); c.rec.fade((1.0 - 0.62 * d.abs().min(1.0)) * w.cos()); k.draw(c); c.rec.restore(); } }
                } if dy != 0.0 { c.rec.shift(0.0, -dy); c.org[1] -= dy; } if pile && !k.gone { c.over = true; } } c.over = was; c.apart = None;
            c.rec.shift(-o[0], -o[1]); c.org = [c.org[0] - o[0], c.org[1] - o[1]];
        }
        // on glass, a list melts away under the upper edge of its window
        if let (Ex::Scroll(s), Kind::Scroll { across: false, .. }, Some(Glass::Side), true) = (&self.ex, &self.kind, self.m.glass, c.behind.is_some()) { c.rec.soft_top(rect(0.0, 0.0, b.w, 58.0), (s.s.at / 22.0).clamp(0.0, 1.0)); }
        if let (Ex::Scroll(s), Kind::Scroll { across, bar, .. }) = (&self.ex, &self.kind) { let k = s.bar.val().clamp(0.0, 1.0); if *bar && k > 0.01 && s.s.max > 1.0 {
            let (len, total) = (s.page, s.page + s.s.max); let over = if s.s.at < 0.0 { -s.s.at } else { (s.s.at - s.s.max).max(0.0) }; let l = (len * len / total - over).max(28.0).min(len - 8.0); let at = 4.0 + (s.s.at.clamp(0.0, s.s.max) / s.s.max) * (len - 8.0 - l); let w = 6.0 + 3.0 * self.hover.val().clamp(0.0, 1.0) * (self.press.val() > 0.1) as u8 as f32;
            let col = c.t.tone(Tone::Text).with_a(0.32 * k); if *across { c.rec.fill(rect(at, b.h - w - 3.0, l, w), w / 2.0, col); } else { c.rec.fill(rect(b.w - w - 3.0, at, w, l), w / 2.0, col); }
        } }
        if clip { c.rec.restore(); }
        // (a card of a phone is a plain surface: no line around it)
        let card = c.t.phone.is_some() && matches!(self.m.bg, Some(Fill::One(Col::T(Tone::Card, a))) if a == 1.0) && !self.m.sel;
        if card { } else if let Some((w, f)) = &self.m.line { let f = c.t.fill(f); c.rec.ring4(b, rad, *w, f); }
        if let (Some(_), Some(Glass::Thin)) = (c.open, self.m.glass) { if !matches!(self.kind, Kind::Slider { .. }) { edge(c.rec, b, rad); } }
        else if matches!(self.m.glass, Some(Glass::Panel | Glass::Menu | Glass::Thin)) { let h = c.t.hair(); c.rec.ring4(b.inset(-1.0), rad.map(|q| q + 1.0), 1.0, h.fade(0.6)); c.rec.ring4(b, rad, 1.0, c.t.rim()); }
        if c.focus == self.id && c.ring && !matches!(self.kind, Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { let f = c.t.calm().fade(0.7);
            // (a line that fills its list has no room around it)
            if self.m.press.is_some_and(|p| p > 0.985) { c.rec.ring4(b.inset(1.0), rad.map(|q| (q - 1.0).max(8.0)), 2.0, f); } else { c.rec.ring4(b.inset(-3.0), rad.map(|q| q + 3.0), 2.5, f); } }
    }

    fn inside(&mut self, b: Rect, c: &mut Cx) {
        let p = self.m.pad; let i = rect(p[0], p[1], (b.w - p[0] - p[2]).max(0.0), (b.h - p[1] - p[3]).max(0.0)); let accent = c.t.calm(); let v = self.val.val();
        match &self.kind {
            Kind::Row { .. } | Kind::Column { .. } | Kind::Pile | Kind::Grid { .. } | Kind::Scroll { .. } | Kind::Gap => {}
            Kind::Rule => { let col = c.t.tone(Tone::Line); if b.w > b.h { c.rec.fill(rect(0.0, b.h / 2.0 - 0.5, b.w, 1.0), 0.0, col) } else { c.rec.fill(rect(b.w / 2.0 - 0.5, 0.0, 1.0, b.h), 0.0, col) } }
            Kind::Text(t) => {
                let to = c.t.col(t.col); let col = glide(&mut self.fg, to, c.live); let Ex::Text(x) = &self.ex else { return }; let Some(l) = &x.t else { return }; let y = i.y + if l.lines.len() <= 1 { (i.h - l.h) / 2.0 } else { 0.0 };
                match &x.old {
                    Some((old, dir)) if self.val.moving => {
                        // letter by letter, those that stay stand still
                        let st = style(t); let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), t.s.chars().collect()); let lh = l.line_height(); let ol = text(old, &st, &Lay { width: i.w.max(1.0) + 0.6, align: if t.align == Side::Center { Align::Center } else if t.align == Side::End { Align::End } else { Align::Start }, lines: t.lines });
                        c.rec.save(); c.rec.clip(rect(-20.0, y - 2.0, b.w + 40.0, l.h + 4.0)); let byte = |v: &[char], k: usize| v[..k].iter().map(|c| c.len_utf8()).sum::<usize>(); let k = v.clamp(0.0, 1.0);
                        for (j, ch) in n.iter().enumerate() { let back = n.len() - j; let was = o.len().checked_sub(back).map(|q| o[q]); let (x1, _, _) = l.caret(byte(&n, j)); let g = text(&ch.to_string(), &st, &Lay::default()); if was == Some(*ch) { let (x0, _, _) = ol.caret(byte(&o, o.len() - back)); c.rec.text(&g, i.x + curve::lerp(x0, x1, v), y, col); } else { c.rec.text(&g, i.x + x1, y + (1.0 - v) * lh * 0.7 * dir, col.fade(k)); } }
                        for (j, ch) in o.iter().enumerate() { let back = o.len() - j; if n.len().checked_sub(back).map(|q| n[q]) != Some(*ch) { let (x0, _, _) = ol.caret(byte(&o, j)); let g = text(&ch.to_string(), &st, &Lay::default()); c.rec.text(&g, i.x + x0, y - v * lh * 0.7 * dir, col.fade(1.0 - k)); } }
                        c.rec.restore();
                    }
                    _ => { let mut inks = vec![col]; inks.extend(t.parts.iter().map(|p| p.col.map_or(col, |q| c.t.col(q)))); c.rec.text_inks(l, i.x, y, &inks);
                        let mut from = 0; for p in &t.parts { if p.strike { for m in l.marks(from, p.end as usize) { let h = (t.size * 0.075).max(1.0); c.rec.fill(rect(i.x + m.x, (y + m.cy() + t.size * 0.03 - h / 2.0).round(), m.w, h), h / 2.0, p.col.map_or(col, |q| c.t.col(q))); } } from = p.end as usize; } }
                }
            }
            Kind::Symbol { name, size, col } => { let r = i.mid(*size, *size); match col { Fill::One(q) => { let to = c.t.col(*q); let q = glide(&mut self.fg, to, c.live); c.rec.symbol(name, r, q) } f => { let f = c.t.fill(f); c.rec.symbol(name, r, f) } } }
            Kind::Image { src, .. } if src.starts_with("live:") => { let rad = self.m.rad; c.rec.fill4(i, rad, black(1.0)); if let Some(l) = gfx::assets::live(&src[5..]) { let k = (i.w / l.w.max(1.0)).min(i.h / l.h.max(1.0)); let o = i.mid(l.w * k, l.h * k); c.rec.save(); c.rec.clip_round(i, rad); for (img, s, d) in &l.layers { c.rec.image4(img, Some(*s), rect(o.x + d.x * k, o.y + d.y * k, d.w * k, d.h * k), [0.0; 4], None); } c.rec.restore(); } }
            Kind::Image { src, fit, tint } => match { let (p, wait) = gfx::assets::view(src, i.w.max(i.h) * c.rec.zoomed(), matches!(fit, Fit::Cover)); c.waits |= wait; p.ok_or(wait) } {
                Ok(img) => { let (w, h) = img.size(); let rad = self.m.rad; let tint = tint.map(|t| c.t.col(t)); match fit {
                    Fit::Stretch => c.rec.image4(&img, None, i, rad, tint), Fit::Contain => { let k = (i.w / w).min(i.h / h); c.rec.image4(&img, None, i.mid(w * k, h * k), rad, tint) }
                    Fit::Cover => { let k = (i.w / w).max(i.h / h).max(1e-6); let (sw, sh) = (i.w / k, i.h / k); c.rec.image4(&img, Some(rect((w - sw) / 2.0, (h - sh) / 2.0, sw, sh)), i, rad, tint) } } }
                Err(wait) => { let col = c.t.tone(Tone::Field); c.rec.fill4(i, self.m.rad, col); if !wait { let q = i.w.min(i.h) * 0.4; let t3 = c.t.tone(Tone::Text3); c.rec.symbol("image", i.mid(q, q), t3); } }
            },
            Kind::Toggle { .. } => { let accent = c.t.accent;
                let k = v.clamp(0.0, 1.0); let g = c.t.tone(Tone::Press); let z = if i.h > 28.0 { i.h / 26.0 } else { 1.0 }; if z > 1.0 { c.rec.save(); c.rec.zoom(z, i.cx(), i.cy()); } let r = i.mid(46.0, 26.0); let p = self.press.val().max(0.0); let g0 = self.gel.0.x; let fast = (self.val.v[0].abs() * 1.1).min(7.0); let kw = 27.0 + 5.0 * p + g0[0].abs() * 0.5 + fast; let x = (curve::lerp(2.0, 44.0 - kw, v) + g0[0] * 0.8).clamp(0.5, 45.5 - kw); let q = sysanim::gel([g0[0] * 0.7, g0[1]], r.w, r.h); let r = rect(r.x + q[0], r.y + q[1], q[2], q[3]);
                c.rec.fill(r, 13.0, g.mix(accent, k)); if k > 0.02 { c.rec.fill(r, 13.0, Paint::down(white(0.16 * k), white(0.0))); }
                let kh = 22.0 - fast * 0.35 - g0[0].abs() * 0.12 + 1.2 * p; let n = rect(r.x + x, r.cy() - kh / 2.0, kw, kh); c.rec.shadow(n, 11.0, 2.5, 1.0, black(0.28), false); c.rec.fill(n, 11.0, white(1.0)); if z > 1.0 { c.rec.restore(); }
            }
            Kind::Check { round, .. } => { let accent = c.t.accent;
                let k = v.clamp(0.0, 1.0); let z = if i.h > 22.0 { i.h / 20.0 } else { 1.0 }; if z > 1.0 { c.rec.save(); c.rec.zoom(z, i.cx(), i.cy()); } let r = i.mid(20.0, 20.0).zoom(1.0 - 0.16 * self.press.val()); let l = self.gel.lean(); let r = r.shift(l[0] * 0.5, l[1] * 0.5); let q = if *round { 10.0 } else { 6.5 }; let l = c.t.tone(Tone::Text3); c.rec.ring(r, q, 1.5, l.fade(1.0 - k));
                if k > 0.01 { c.rec.fill(r.zoom(0.6 + 0.4 * v), q, accent.fade(k)); let mut m = Path::new(); m.go(r.x + 5.6, r.y + 10.4).line(r.x + 8.9, r.y + 13.6).line(r.x + 14.4, r.y + 7.0); let ink = accent.ink(); c.rec.path(&m.stroke(2.1, k), &Xf::ONE, ink); } if z > 1.0 { c.rec.restore(); }
            }
            Kind::Slider { fat, up, symbol, marks, .. } => { let accent = c.t.accent;
                let p = self.press.val(); let e = self.gel.0.x; let fast = self.val.v[0].abs();
                if *fat {
                    let i = { let q = sysanim::gel(e, i.w, i.h); rect(i.x + q[0], i.y + q[1], q[2], q[3]) }; let r = if *up { rect(i.x + 1.5 * p, i.y - 2.0 * p, i.w - 3.0 * p, i.h + 4.0 * p) } else { rect(i.x - 2.0 * p, i.y + 1.0 * p, i.w + 4.0 * p, i.h - 2.0 * p) }; let tile = c.open.is_some() && self.m.glass.is_some(); let q = if tile { self.m.rad[0] } else { r.w.min(r.h) * if *up { 0.38 } else { 0.5 } }; let g = c.t.tone(Tone::Press);
                    if tile { pane(c.rec, r, [q; 4]); } else { c.rec.fill(r, q, g); } c.rec.save(); c.rec.clip_round(r, [q; 4]);
                    let f = if *up { let h = r.h * v; rect(r.x, r.bottom() - h, r.w, h) } else { let w = r.h * 0.0 + r.w * v; rect(r.x, r.y, w, r.h) }; c.rec.fill(f, 0.0, white(if c.t.dark { 0.96 } else { 1.0 })); c.rec.restore(); if tile { edge(c.rec, r, [q; 4]); } else { c.rec.ring(r, q, 1.0, white(0.10)); }
                    if !symbol.is_empty() { let s = if *up { r.w * 0.40 } else { r.h * 0.52 }; let m = if *up { rect(r.cx() - s / 2.0, r.bottom() - s - r.w * 0.26, s, s) } else { rect(r.x + r.h * 0.3, r.cy() - s / 2.0, s, s) }; let over = if *up { v * r.h > s * 0.5 + r.w * 0.26 } else { v * r.w > s * 0.5 + r.h * 0.3 }; let col = if over { gfx::hex(0x55535f) } else { c.t.tone(Tone::Text) }; c.rec.symbol(symbol, m, col); }
                } else {
                    let th = 5.0 + 1.2 * p - (e[0].abs() * 0.08).min(1.6); let r = rect(i.x + 10.0 + e[0].min(0.0), i.cy() - th / 2.0 + e[1] * 0.4, (i.w - 20.0 + e[0].abs()).max(1.0), th); let g = c.t.tone(Tone::Press); c.rec.fill(r, 2.5, g);
                    if *marks > 1 { for m in 0..*marks { let x = r.x + r.w * m as f32 / (*marks - 1) as f32; let l = c.t.tone(Tone::Text3); c.rec.fill(rect(x - 1.0, r.cy() + 7.0, 2.0, 2.0), 1.0, l); } }
                    c.rec.fill(rect(r.x, r.y, r.w * v, th), th / 2.0, accent); let s = 19.0 + 5.0 * p; let l = (fast * i.w * 0.012).min(12.0) + e[0].abs() * 0.4; let (nw, nh) = (s + 4.0 + l, s - 1.0 - l * 0.3); let n = rect(r.x + r.w * v - nw / 2.0, r.cy() - nh / 2.0, nw, nh); c.rec.shadow(n, s / 2.0, 3.5, 1.5, black(0.32), false); c.rec.fill(n, s / 2.0, white(1.0)); c.rec.ring(n, s / 2.0, 1.0, black(0.05));
                }
            }
            Kind::Segment { items, .. } => {
                let q = i.h * 0.34 + 0.0; let q = if c.t.phone.is_some() { i.h / 2.0 } else if i.h <= 34.0 { 10.5 } else { q }; let g = c.t.tone(Tone::Field); c.rec.fill(i, q, g); let cells = crate::node::cells(items, i.w - 6.0); let [at, w] = { let k = v.clamp(0.0, cells.len().saturating_sub(1) as f32); let a = cells.get(k as usize).copied().unwrap_or_default(); let b = cells.get(k as usize + 1).copied().unwrap_or(a); let f = k.fract(); [a[0] + (b[0] - a[0]) * f + (v - k) * a[1], a[1] + (b[1] - a[1]) * f] }; let p = self.press.val(); let e = self.gel.0.x; let l = (self.val.v[0].abs() * w * 0.022).min(w * 0.3);
                let n = rect(i.x + 3.0 + at - l / 2.0, i.y + 3.0 + l * 0.07, w + l, i.h - 6.0 - l * 0.14).zoom(1.0 + 0.045 * p); let n = { let q = sysanim::gel([e[0], e[1] * 0.6], n.w, n.h); rect(n.x + q[0], n.y + q[1], q[2], q[3]) }; c.rec.shadow(n, q - 2.5, 2.5, 1.0, black(0.18), false); let col = if c.t.dark { white(0.2) } else { white(1.0) }; c.rec.fill(n, q - 2.5, col); if c.t.dark { c.rec.ring(n, q - 2.5, 1.0, white(0.09)); }
                for (j, s) in items.iter().enumerate() { let near = (1.0 - (v - j as f32).abs()).clamp(0.0, 1.0); let col = c.t.tone(Tone::Text2).mix(c.t.tone(Tone::Text), near); let r = rect(i.x + 3.0 + cells[j][0], i.y, cells[j][1], i.h); let w = r.w; if let Some(s) = s.strip_prefix("symbol:") { c.rec.symbol(s, r.mid(17.0, 17.0), col); } else { let lay = Lay { width: w - 6.0, align: Align::Center, lines: 1 }; let mut t = text(s, &Style::new(if i.h > 35.0 { 14.5 } else { 13.0 }, 500), &lay); for k in [13.0, 12.2, 11.4, 10.6] { if !t.cut { break; } t = text(s, &Style::new(k, 500), &lay); } c.rec.text(&t, r.x + 3.0, r.cy() - t.h / 2.0, col); } }
            }
            Kind::Field { hint, secret, bare, center, size, weight, .. } => {
                let eye = *secret && crate::eyed(&self.ex, i.w); let shows = matches!(&self.ex, Ex::Edit(e) if e.seen);
                let (secret, bare, center, st, hint) = (*secret && !shows, *bare, *center, { let mut s = field_style(*size, *weight); if *secret && !shows && matches!(&self.ex, Ex::Edit(e) if !e.s.is_empty()) { s.size *= 1.25; s.track = 0.10; } s }, hint.clone()); let on = c.focus == self.id; let rad = self.m.rad;
                if !bare { let old = crate::node::old(); let (z, e, w) = if c.t.phone.is_some() { (15.0, 3.0, 1.5) } else if old { (10.0, 3.0, 1.5) } else { (7.0, 2.5, 1.0) }; let q = if rad == [0.0; 4] { [z; 4] } else { rad }; let g = c.t.tone(Tone::Field); c.rec.fill4(i, q, g); let to = if on { accent.fade(0.9) } else { accent.fade(0.0) }; let l = glide(&mut self.fg, to, c.live); if l.a() > 0.01 { c.rec.ring4(i.inset(-e), q.map(|q| q + e), e, l.fade(0.34)); c.rec.ring4(i, q, w, l); } else { let l = c.t.tone(Tone::Line); c.rec.ring4(i, q, 1.0, l); } }
                let r = if bare { i } else { i.inset2(if crate::node::old() { 11.0 } else { 9.0 }, 0.0) };
                // (an eye at the end of a password: it is shown while it is open)
                let r = if eye { let b = rect(i.right() - crate::EYE, i.y, crate::EYE, i.h); let t2 = c.t.tone(Tone::Text2); c.rec.symbol(if shows { "eye-slash" } else { "eye" }, b.mid(20.0, 20.0), t2); rect(r.x, r.y, (b.x - r.x - 2.0).max(1.0), r.h) } else { r };
                let Ex::Edit(e) = &mut self.ex else { return }; let shown = if secret { "•".repeat(e.s.chars().count()) } else { e.s.clone() }; let tcol = c.t.tone(Tone::Text);
                let map = |at: usize, s: &str| if secret { s[..at].chars().count() * "•".len() } else { at }; let l = rich(&shown, &st, &Lay::default(), &[]); let (cx, _, _) = l.caret(map(e.at, &e.s)); let lh = l.line_height(); let y = r.cy() - lh / 2.0;
                let mut off = if center { ((r.w - l.w) / 2.0).max(0.0) } else { 0.0 }; if off == 0.0 { let s = &mut e.scroll; let mut g = s.to[0]; if cx - g > r.w - 4.0 { g = cx - r.w + 4.0; } if cx - g < 0.0 { g = cx; } g = g.min((l.w + 4.0 - r.w).max(0.0)).max(0.0); if c.live { s.go([g, 0.0]) } else { s.jump([g, 0.0]) } off = -s.x[0]; }
                c.rec.save(); c.rec.clip(rect(r.x - 2.0, i.y, r.w + 4.0, i.h)); if shown.is_empty() { let h = text(&hint, &st, &Lay { width: r.w, align: if center { Align::Center } else { Align::Start }, lines: 1 }); let t3 = c.t.tone(Tone::Text3); let by = if on && !center { 2.5 } else { 0.0 }; c.rec.text(&h, r.x + by, y, t3); }
                if on && e.has_sel() { let (a, z) = e.sel(); for m in l.marks(map(a, &e.s), map(z, &e.s)) { c.rec.fill(m.shift(r.x + off, y).inset2(0.0, 1.0), 4.0, accent.fade(0.32)); } }
                c.rec.text(&l, r.x + off, y, tcol);
                if on && !secret { c.pen = Some([c.org[0] + r.x + off + cx, c.org[1] + y, lh]); }
                if on && !e.has_sel() { let to = [r.x + off + cx, y, lh]; if c.live && e.caret.x != [0.0; 3] { e.caret.go(to) } else { e.caret.jump(to) } let a = c.lit; let k = e.caret.x; c.rec.fill(rect(k[0] - 1.0, k[1] + lh * 0.12, 2.0, lh * 0.76), 1.0, accent.fade(a)); } else { e.caret.jump([0.0; 3]); }
                c.rec.restore();
            }
            Kind::Editor { numbers, size, mono, marks, grow, hint, ink, .. } => {
                let own = ink.map(|k| c.t.col(k)); let accent = own.unwrap_or(accent);
                let marks = marks.clone(); let grow = *grow; let (side, top) = editor_edge(grow); let (low, air) = if grow > 0 { (0.0, 0.0) } else { (40.0, 8.0) };
                if !hint.is_empty() && matches!(&self.ex, Ex::Edit(e) if e.s.is_empty()) { let h = text(hint, &editor_style(*size, *mono, true), &Lay { width: i.w, lines: 1, ..Default::default() }); let t3 = c.t.tone(Tone::Text3); c.rec.text(&h, i.x + side, i.y + top, t3); }
                let (numbers, mono) = (*numbers, *mono); let on = c.focus == self.id; let size = *size; let inks = c.t.code(); let tone = c.t; let Ex::Edit(e) = &mut self.ex else { return }; let gut = if numbers { 44.0 } else { 0.0 }; let r = rect(i.x + gut + side, i.y, i.w - gut - 2.0 * side, i.h);
                let (cx, cy, lh) = e.place(e.at); let mut g = e.scroll.to; let most = if e.height <= r.h + 1.0 { 0.0 } else { e.height + low - r.h }; if e.blink < 0.05 || !c.live { if cy + lh + air - g[1] > r.h { g[1] = cy + lh + air - r.h; } if cy - air < g[1] { g[1] = cy - air; } if mono { if cx - g[0] > r.w - 30.0 { g[0] = cx - r.w + 30.0; } if cx - 10.0 < g[0] { g[0] = cx - 10.0; } } else { g[0] = 0.0; } } g[1] = g[1].clamp(0.0, most); g[0] = g[0].max(0.0); e.scroll.go(g); let s = e.scroll.x;
                c.rec.save(); c.rec.clip(if grow > 0 { rect(i.x - 2.0, i.y - 1.0, i.w + 4.0, i.h + 2.0) } else { i }); let (a, z) = e.sel(); let first = e.lines.partition_point(|l| l.y + l.t.h < s[1]); let here = e.line_of(e.at);
                for (n, l) in e.lines.iter().enumerate().skip(first) { let y = r.y + top + l.y - s[1]; if y > i.bottom() { break; }
                    if numbers { if n == here && on { c.rec.fill(rect(i.x, y, i.w, l.t.h), 0.0, tone.tone(Tone::Hover).fade(0.7)); } let t = text(&(n + 1).to_string(), &Style { mono: true, lead: 1.55, ..Style::new(size - 1.5, 400) }, &Lay { width: gut - 12.0, align: Align::End, lines: 1 }); let q = tone.tone(if n == here && on { Tone::Text2 } else { Tone::Text3 }); c.rec.text(&t, i.x, y + (l.t.line_height() - t.h) / 2.0, q); }
                    let bad = marks.iter().find(|m| m.0 as usize == n + 1); if bad.is_some() { c.rec.fill(rect(i.x, y, i.w, l.t.h), 0.0, tone.tone(Tone::Red).fade(0.13)); c.rec.fill(rect(i.x, y, 3.0, l.t.h), 0.0, tone.tone(Tone::Red)); }
                    c.rec.save(); c.rec.clip(rect(r.x - 4.0, i.y, r.w + 14.0, i.h));
                    if a != z && a <= l.start + l.len && z >= l.start { let (p, q) = (a.max(l.start) - l.start, (z - l.start).min(l.len + 1)); let sel = accent.fade(if on { 0.3 } else { 0.16 }); for m in l.t.marks(p, q) { c.rec.fill(m.shift(r.x - s[0], y), 3.0, sel); } if l.len == 0 && z > l.start { c.rec.fill(rect(r.x - s[0], y, 6.0, lh), 2.0, sel); } }
                    if e.lang.is_empty() { c.rec.text(&l.t, r.x - s[0], y, own.unwrap_or(tone.tone(Tone::Text))); } else { c.rec.text_inks(&l.t, r.x - s[0], y, &inks); } c.rec.restore();
                    if let Some((_, what)) = bad { let room = (i.right() - 14.0 - (r.x + l.t.w - s[0] + 24.0)).max(i.w * 0.3).min(i.w - 40.0); let t = text(what, &Style::new(12.0, 500), &Lay { width: room - 20.0, lines: 1, ..Default::default() }); let b = rect(i.right() - 14.0 - t.w - 20.0, y + 2.0, t.w + 20.0, lh - 4.0); c.rec.fill(b, b.h / 2.0, tone.tone(Tone::Red)); c.rec.text(&t, b.x + 10.0, b.y + (b.h - t.h) / 2.0, gfx::white(1.0)); }
                }
                if on { c.pen = Some([c.org[0] + r.x + cx - s[0], c.org[1] + r.y + top + cy - s[1], lh]); }
                if on && !e.has_sel() { let to = [r.x + cx, cy, lh]; if c.live && e.caret.x != [0.0; 3] { e.caret.go(to) } else { e.caret.jump(to) } let a = c.lit; let k = e.caret.x; c.rec.fill(rect(k[0] - 1.0 - s[0], r.y + top + k[1] - s[1] + lh * 0.1, 2.0, lh * 0.8), 1.0, accent.fade(a)); }
                // what can come next: below the word, or above it where there is no room
                if on { let (px, py, _) = e.hint.as_ref().map_or((0.0, 0.0, 0.0), |h| e.place(h.from)); if let Some(h) = &mut e.hint {
                    let n = h.list.len().min(crate::edit::HINTS); let about = &h.list[h.sel].about; let foot = if about.is_empty() && h.list[h.sel].form == h.list[h.sel].name { 0.0 } else { 48.0 }; let (w, hh) = (430.0f32.min(i.w - 20.0), n as f32 * crate::edit::HINT_H + 10.0 + foot); let y0 = r.y + 6.0 + py - s[1];
                    let b = rect((r.x + px - s[0] - 30.0).clamp(i.x + 6.0, (i.right() - w - 6.0).max(i.x + 6.0)), if y0 + lh + 4.0 + hh > i.bottom() && y0 - hh - 4.0 > i.y { y0 - hh - 4.0 } else { y0 + lh + 4.0 }, w, hh); h.r = b;
                    c.rec.shadow(b, 11.0, 26.0, 8.0, gfx::black(0.4), true); c.rec.fill(b, 11.0, if tone.dark { gfx::hex(0x2a2830) } else { gfx::hex(0xffffff) }); c.rec.ring(b, 11.0, 1.0, tone.tone(Tone::Line));
                    for (k, x) in h.list.iter().enumerate().skip(h.top).take(n) { let q = rect(b.x + 5.0, b.y + 5.0 + (k - h.top) as f32 * crate::edit::HINT_H, b.w - 10.0, crate::edit::HINT_H); let me = k == h.sel; if me { c.rec.fill(q, 7.0, accent); }
                        let ink = if me { tone.tone(Tone::OnAccent) } else { tone.tone(Tone::Text) }; let t = text(&x.name, &Style { mono: true, ..Style::new(13.0, 500) }, &Lay { width: q.w * 0.55, lines: 1, ..Default::default() }); c.rec.text(&t, q.x + 25.0, q.y + (q.h - t.h) / 2.0, ink);
                        let (l, col) = if x.about.is_empty() && !x.form.ends_with('.') { ("n", Tone::Blue) } else if x.name.starts_with('.') { ("m", Tone::Purple) } else if x.form.contains('(') { ("f", Tone::Orange) } else { ("k", Tone::Pink) }; let g = text(l, &Style { mono: true, ..Style::new(11.0, 700) }, &Lay::default()); let d = rect(q.x + 5.0, q.y + (q.h - 15.0) / 2.0, 15.0, 15.0); c.rec.fill(d, 4.0, if me { ink.fade(0.22) } else { tone.tone(col).fade(0.2) }); c.rec.text(&g, d.x + (d.w - g.w) / 2.0, d.y + (d.h - g.h) / 2.0, if me { ink } else { tone.tone(col) }); }
                    if foot > 0.0 { let x = &h.list[h.sel]; let fy = b.bottom() - foot; c.rec.fill(rect(b.x, fy, b.w, 1.0), 0.0, tone.tone(Tone::Line)); let t = text(&x.form, &Style { mono: true, ..Style::new(11.5, 500) }, &Lay { width: b.w - 24.0, lines: 1, ..Default::default() }); c.rec.text(&t, b.x + 12.0, fy + 6.0, tone.tone(Tone::Text)); let t = text(about, &Style::new(12.0, 400), &Lay { width: b.w - 24.0, lines: 1, ..Default::default() }); c.rec.text(&t, b.x + 12.0, fy + 25.0, tone.tone(Tone::Text2)); }
                } }
                if most > 0.0 { let l = (r.h * r.h / (r.h + most)).max(28.0); let q = tone.tone(Tone::Text).with_a(0.22); c.rec.fill(rect(i.right() - 8.0, i.y + 3.0 + s[1] / most * (r.h - l - 6.0), 5.0, l), 2.5, q); }
                c.rec.restore();
            }
            Kind::Progress { v: on, ring, col } => {
                let f = c.t.fill(col); let g = c.t.tone(Tone::Press);
                if *ring { let s = i.w.min(i.h); let w = (s * 0.115).max(2.4); let r = s / 2.0 - w / 2.0; let (cx, cy) = (i.cx(), i.cy()); let top = -std::f32::consts::FRAC_PI_2; if on.is_some() { c.rec.stroke(&Path::circle(cx, cy, r), w, g); if v > 0.002 { let mut p = Path::new(); p.arc(cx, cy, r, top, top + std::f32::consts::TAU * v.min(1.0)); c.rec.stroke(&p, w, f); } } else { let t = c.now; let len = 1.2 + 1.9 * curve::pulse(t, 1.5); let a = t * 5.4 + curve::pulse(t, 1.5) * 1.4; let mut p = Path::new(); p.arc(cx, cy, r, a, a + len); c.rec.stroke(&p, w, f); } }
                else { let h = i.h.min(if crate::node::old() { 8.0 } else { 5.0 }); let r = rect(i.x, i.cy() - h / 2.0, i.w, h); c.rec.fill(r, h / 2.0, g); if on.is_some() { if v > 0.001 { c.rec.fill(rect(r.x, r.y, (r.w * v).max(h), h), h / 2.0, f); } } else { let t = (c.now / 1.25).fract(); let k = curve::both(t); let (a, z) = ((k * 1.5 - 0.5).max(0.0), (k * 1.5).min(1.0)); c.rec.fill(rect(r.x + r.w * a, r.y, r.w * (z - a), h), h / 2.0, f); } }
            }
            Kind::Canvas { ops, size } => { let (kx, ky) = (i.w / size[0].max(0.01), i.h / size[1].max(0.01)); let k = kx.min(ky); c.rec.save(); c.rec.shift(i.x + (i.w - size[0] * k) / 2.0, i.y + (i.h - size[1] * k) / 2.0); if (k - 1.0).abs() > 0.001 { c.rec.zoom(k, 0.0, 0.0); } for o in ops { draw_op(o, c); } c.rec.restore(); }
            Kind::Drift { items, size, rows } => { let n = *rows as usize; let step = size * 1.21; let edge = (i.w * 0.16).max(1.0);
                for y in 0..n { let row: Vec<&String> = items.iter().skip(y).step_by(n).collect(); if row.is_empty() { continue; } let wide = row.len() as f32 * step; let way = (22.0 + y as f32 * 5.0) * size / 78.0; let at = (c.now * way * if y % 2 == 1 { -1.0 } else { 1.0 } + y as f32 * step * 0.6).rem_euclid(wide);
                    let mut x = i.x - at; let mut k = 0; while x < i.right() { if x + size > i.x { let mid = x + size / 2.0; let a = ((mid - i.x).min(i.right() - mid) / edge).clamp(0.0, 1.0); let q = rect(x, i.y + y as f32 * size * 1.19, *size, *size); c.rec.with(|r| { r.fade(a * a * (3.0 - 2.0 * a)); match gfx::assets::fetch(row[k % row.len()], *size * r.zoomed()) { Ok(p) => r.image(&p, None, q, 0.0, None), Err(w) => c.waits |= w } }); } x += step; k += 1; } } }
            Kind::Party { what, seed, words } => { let (what, words) = (what.clone(), words.clone()); c.rec.save(); c.rec.clip(i); c.rec.shift(i.x, i.y); crate::party::draw(&what, *seed, self.age, &words, [i.w, i.h], c); c.rec.restore(); }
            Kind::Ink { seed, col, .. } => { let q = match col { Fill::One(q) => c.t.col(*q), _ => c.t.tone(Tone::Text) }; c.rec.save(); c.rec.shift(i.x, i.y); crate::party::ink(*seed, c.now, v.clamp(0.0, 1.0), [i.w, i.h], q, c); c.rec.restore(); }
            Kind::Dots { col } => { let q = match col { Fill::One(q) => c.t.col(*q), _ => c.t.tone(Tone::Text2) }; c.rec.save(); c.rec.shift(i.x, i.y); crate::party::dots(c.now, [i.w, i.h], q, c); c.rec.restore(); }
            Kind::Waves { v, col } => { let n = v.len().max(1); let step = i.w / n as f32; let w = (step * 0.56).max(2.0); let f = c.t.fill(col); for (j, q) in v.iter().enumerate() { let h = (i.h * q.clamp(0.0, 1.0)).max(w); c.rec.fill(rect(i.x + step * j as f32 + (step - w) / 2.0, i.cy() - h / 2.0, w, h), w / 2.0, f.clone()); } }
            Kind::Term { rows, cur, size, .. } => {
                let st = Style { mono: true, lead: 1.35, ..Style::new(*size, 400) }; let cell = text("0", &st, &Lay::default()); let (w, h) = (cell.w, cell.h); let on = c.focus == self.id; let fg = c.t.tone(Tone::Text); let q = |v: u32| gfx::hex(v & 0xffffff);
                for (y, r) in rows.iter().enumerate() {
                    let yy = i.y + y as f32 * h; let mut at = 0usize; let ch: Vec<(usize, char)> = r.s.char_indices().collect();
                    for (end, f, g, fl) in &r.runs {
                        let end = (*end as usize).min(ch.len()); if end <= at { continue; } if *g != 0 { c.rec.fill(rect(i.x + at as f32 * w, yy, (end - at) as f32 * w + 0.4, h), 0.0, q(*g)); }
                        let s = &r.s[ch[at].0..ch.get(end).map_or(r.s.len(), |c| c.0)]; if !s.trim().is_empty() { let t = text(s.trim_end(), &Style { weight: if fl & 1 != 0 { 700 } else { 400 }, italic: fl & 2 != 0, ..st }, &Lay::default()); let col = if *f == 0 { fg } else { q(*f) }; c.rec.text(&t, i.x + at as f32 * w, yy, col); if fl & 4 != 0 { c.rec.fill(rect(i.x + at as f32 * w, yy + h * 0.86, (end - at) as f32 * w, 1.0), 0.0, col); } } at = end;
                    }
                }
                if let Some([x, y]) = cur { if on { c.pen = Some([c.org[0] + i.x + *x as f32 * w, c.org[1] + i.y + *y as f32 * h, h]); } let r = rect(i.x + *x as f32 * w, i.y + *y as f32 * h + h * 0.08, w, h * 0.84); if on { c.rec.fill(r, 2.5, accent.fade(0.35 + 0.5 * c.lit)); } else { c.rec.ring(r, 2.5, 1.0, accent); } }
            }
        }
    }
}

fn draw_op(o: &Draw, c: &mut Cx) {
    let p = |a: &[f32; 4]| rect(a[0], a[1], a[2], a[3]); let line = |v: &Vec<[f32; 2]>| { let mut l = Path::new(); for (i, q) in v.iter().enumerate() { if i == 0 { l.go(q[0], q[1]); } else { l.line(q[0], q[1]); } } l };
    match o {
        Draw::Rect(r, q, f) => { let f = c.t.fill(f); c.rec.fill(p(r), *q, f) } Draw::Ring(r, q, w, f) => { let f = c.t.fill(f); c.rec.ring(p(r), *q, *w, f) }
        Draw::Line(v, w, f) => { let f = c.t.fill(f); c.rec.stroke(&line(v), *w, f) } Draw::Shape(v, f) => { let f = c.t.fill(f); let mut l = line(v); l.close(); c.rec.path(&l, &Xf::ONE, f) }
        Draw::Arc(a, t, w, f) => { let f = c.t.fill(f); let mut l = Path::new(); l.arc(a[0], a[1], a[2], t[0], t[1]); if *w > 0.0 { c.rec.stroke(&l, *w, f) } else { l.line(a[0], a[1]).close(); c.rec.path(&l, &Xf::ONE, f) } }
        Draw::Svg(d, [s, x, y], f) => { let f = c.t.fill(f); c.rec.path(&Path::svg(d), &Xf::new(*s, *x, *y), f) } Draw::Pen(d, [s, x, y], w, upto, f) => { let f = c.t.fill(f); c.rec.path(&Path::svg(d).stroke(*w, *upto), &Xf::new(*s, *x, *y), f) }
        Draw::Text(s, at, size, weight, al, col) => { let t = text(s, &Style::new(*size, *weight), &Lay::default()); let col = c.t.col(*col); c.rec.text(&t, at[0] - match al { Side::Center => t.w / 2.0, Side::End => t.w, _ => 0.0 }, at[1] - t.h / 2.0, col) }
        Draw::Symbol(n, r, f) => { let f = c.t.fill(f); c.rec.symbol(n, p(r), f) } Draw::Pic(n, r, q) => match gfx::assets::fetch(n, r[2].max(r[3]) * c.rec.zoomed()) { Ok(i) => c.rec.image(&i, None, p(r), *q, None), Err(w) => c.waits |= w },
        Draw::Shadow(r, q, b, dy, col) => { let col = c.t.col(*col); c.rec.shadow(p(r), *q, *b, *dy, col, false) }
    }
}
#[allow(unused)]
const _: Color = CLEAR;
