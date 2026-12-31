//! The parts that are there, with their movement; and how they share the room.
use crate::edit::Edit;
use crate::view::*;
use gfx::text::{rich, Align, Lay, Part, Style, Text};
use gfx::{rect, Rect};
use std::sync::Arc;
use sysanim::{Gel, Anim, Motion, Scroller, Speed, Spring};

pub struct Scr { pub s: Scroller, pub sp: Speed, pub bar: Anim, pub content: f32, pub page: f32, pub to: u64, pub fresh: bool, pub ended: bool, /// the row of a drum that was told of last
    pub line: i32, /// a finger turned it last, and not the app
    pub own: bool }
pub struct Tx { pub t: Option<Arc<Text>>, pub old: Option<(String, f32)> }
pub enum Ex { None, Scroll(Box<Scr>), Edit(Box<Edit>), Text(Box<Tx>) }

/// A part that may fly: what it is called, where it is, how round.
#[derive(Clone, Copy)] pub struct Flyer { pub name: Act, pub id: u32, pub r: Rect, pub rad: f32 }
pub struct Node {
    pub id: u32, pub kind: Kind, pub m: Mods, pub kids: Vec<Node>,
    memo: Vec<([f32; 2], [f32; 2])>, pub fills: [bool; 2], soft: bool, /// somebody in it wants to know when it is seen; and whether it is
    pub shows: bool, pub inside: bool,
    /// where it belongs, in its parent; and where it is now
    pub r: Rect, pub at: Motion<4>, pub tr: Anim, pub trans: Trans, pub gone: bool, fresh: bool,
    pub alpha: Anim, pub zoom: Anim, pub shift: Motion<2>, pub bg: Option<Motion<4>>, pub fg: Option<Motion<4>>, pub hover: Anim, pub press: Anim, pub gel: Gel, pub pulled: Option<[f32; 2]>, pub val: Anim, pub sel: Option<(Motion<4>, Anim, u32)>, pub ex: Ex, /// how long it has been there (only for what happens once)
    pub age: f32, /// pages that made room for one that lies deeper, as they were left: a list is found again where it was
    aside: Vec<Node>,
}

pub fn style(t: &TextView) -> Style { Style { size: t.size, weight: t.weight, mono: t.mono, italic: t.italic, track: t.track, lead: t.lead, digits: t.digits, round: gfx::Letters::now(), face: t.face } }
pub fn parts(t: &TextView) -> Vec<Part> { t.parts.iter().enumerate().map(|(i, p)| Part { end: p.end as usize, ink: if p.col.is_some() { (i + 1).min(255) as u8 } else { 0 }, weight: p.weight, italic: p.italic, mono: p.mono }).collect() }
/// How the letters of an editor are.
pub fn editor_style(size: f32, mono: bool, grow: bool) -> Style { Style { mono, lead: if mono { 1.55 } else if grow { 1.4 } else { 1.5 }, ..Style::new(size, 400) } }
/// The room around them, at the sides and above.
pub fn editor_edge(grow: u16) -> (f32, f32) { if grow > 0 { (0.0, 0.0) } else { (10.0, 6.0) } }
pub fn field_style(size: f32, weight: u16) -> Style { Style::new(size, weight) }
fn value(k: &Kind) -> f32 { match k { Kind::Toggle { on, .. } | Kind::Check { on, .. } => *on as u8 as f32, Kind::Slider { v, .. } => v.clamp(0.0, 1.0), Kind::Segment { sel, .. } => *sel as f32, Kind::Ink { open, .. } => *open as u8 as f32, Kind::Progress { v, .. } => v.unwrap_or(0.0).clamp(0.0, 1.0), _ => 1.0 } }

impl Node {
    pub fn new(v: View, ids: &mut u32, inserted: bool) -> Node { Node::make(v, ids, inserted, inserted, 0.0, false) }
    /// `inserted`: it comes by itself; `part`: it is in something that comes; `wait`: after so long
    fn make(v: View, ids: &mut u32, inserted: bool, part: bool, wait: f32, born: bool) -> Node {
        *ids += 1; let id = *ids; let View { kind, m, mut kids } = v;
        /* (a page that is there from the beginning does not come from the side) */ let trans = if m.rigid || born && matches!(m.enter, Some(Trans::Next | Trans::Prev)) { Trans::None } else { m.enter.unwrap_or(if inserted { Trans::Zoom } else { Trans::None }) };
        let mut tr = Anim::at(if trans == Trans::None { 1.0 } else { 0.0 }).with(if trans == Trans::Sheet && m.keys.iter().any(|k| k.0 == "falls:") { Spring::new(0.44, 1.0) } else { trans_spring(trans) }); if trans != Trans::None { tr.later([1.0], m.wait.max(wait)); }
        if m.rigid { for k in &mut kids { k.m.rigid = true; } }
        // (what stands in a grid comes one after the other, the first ones at least)
        let cascade = part && !m.rigid && !m.still && matches!(kind, Kind::Grid { .. }) && sysanim::soft() > 0.0;
        let val = value(&kind); let dust = matches!(kind, Kind::Ink { .. }); let check = matches!(kind, Kind::Check { .. });
        let ex = match &kind {
            Kind::Scroll { to, .. } => Ex::Scroll(Box::new(Scr { s: Scroller::default(), sp: Speed::default(), bar: Anim::at(0.0).with(Spring::SMOOTH), content: 0.0, page: 0.0, to: 0 & *to, fresh: true, ended: true, line: -1, own: false })),
            Kind::Field { v, .. } => { let mut e = Edit::new(v, false, ""); e.go_to(v.len(), false); Ex::Edit(Box::new(e)) } Kind::Editor { v, lang, names, grow, .. } => { let mut e = Edit::new(v, true, lang); e.near = names.clone(); if *grow > 0 { e.go_to(v.len(), false); /* (one goes on writing where the draft ends) */ } Ex::Edit(Box::new(e)) },
            Kind::Text(_) => Ex::Text(Box::new(Tx { t: None, old: None })), _ => Ex::None,
        };
        let mut n = Node { id, alpha: Anim::at(m.alpha.unwrap_or(1.0)).with(Spring::SMOOTH), zoom: Anim::at(m.zoom.unwrap_or(1.0)).with(Spring::BOUNCY), shift: Motion::new(m.shift).eps(0.05), kids: kids.into_iter().enumerate().map(|(i, k)| { let c = cascade && i < 40; Node::make(k, ids, c, part, if c { i as f32 * 0.013 } else { 0.0 }, true) }).collect(), kind, m, memo: vec![], fills: [false; 2], soft: false, shows: false, inside: false, r: Rect::default(), at: Motion::new([0.0; 4]).eps(0.05), tr, trans, gone: false, fresh: true, bg: None, fg: None, hover: Anim::at(0.0).with(Spring::QUICK), press: Anim::at(0.0).with(Gel::DOWN), gel: Gel::default(), pulled: None, val: Anim::at(val).with(if check { Spring::new(0.4, 0.5) } else if dust { Spring::new(0.95, 1.0) } else { Spring::new(0.32, 0.78) }), sel: None, ex, age: 0.0, aside: vec![] };
        n.sum(); n
    }
    /// Take over what the view says now. true: something is different.
    pub fn update(&mut self, v: View, ids: &mut u32) -> bool {
        let View { kind, m, mut kids } = v; let mut ch = false; if m.rigid { for k in &mut kids { k.m.rigid = true; } }
        // (somebody wrote and pressed Enter so fast that the app never drew the words: that it is empty now is still news)
        if let (Ex::Edit(e), Kind::Field { v, .. } | Kind::Editor { v, grow: 1.., .. }) = (&mut self.ex, &kind) { if e.sent && v.is_empty() && !e.s.is_empty() { e.told.clear(); e.set(""); ch = true; } if e.s == *v { e.sent = false; } }
        if kind != self.kind {
            ch = true; let nv = value(&kind);
            // (the words are those of the view before: the app has not heard the last letters yet, they stay)
            let still = match (&kind, &self.kind) { (Kind::Field { v, .. }, Kind::Field { v: o, .. }) | (Kind::Editor { v, .. }, Kind::Editor { v: o, .. }) => v == o, _ => false };
            match (&mut self.ex, &kind, &self.kind) {
                (Ex::Text(x), Kind::Text(n), Kind::Text(o)) if n.roll && n.s != o.s => { x.old = Some((o.s.clone(), if o.s.len() > n.s.len() || o.s.len() == n.s.len() && o.s > n.s { -1.0 } else { 1.0 })); self.val.snap(0.0); self.val.set_with(1.0, Spring::new(0.4, 0.72)); }
                (Ex::Edit(_), Kind::Field { .. } | Kind::Editor { grow: 1.., .. }, _) if still => {} (Ex::Edit(e), Kind::Field { v, .. }, _) => e.set(v), (Ex::Edit(e), Kind::Editor { v, grow: 1.., .. }, _) => { let last = e.at == e.s.len(); if e.s != *v { e.set(v); if last && e.at != e.s.len() { let n = e.s.len(); e.go_to(n, false); } } else { e.set(v); } } (Ex::Edit(e), Kind::Editor { v, lang, go, names, .. }, _) => { e.near.clone_from(names); if e.lang != *lang { e.lang = lang.clone(); e.lines.clear(); } if !still { e.set(v); } if *go != e.go { e.go = *go; let at = e.s.split_inclusive('\n').take((*go as usize).saturating_sub(1)).map(|l| l.len()).sum(); e.go_to(at, false); } }
                (Ex::None, ..) => self.val.set(nv), _ => {}
            }
            self.kind = kind;
        }
        if m.held { ch = true; self.alpha.snap(m.alpha.unwrap_or(1.0)); self.zoom.snap(m.zoom.unwrap_or(1.0)); self.shift.jump(m.shift); self.m = m; } else if m != self.m { ch = true; self.alpha.set(m.alpha.unwrap_or(1.0)); self.zoom.set(m.zoom.unwrap_or(1.0)); self.shift.go(m.shift); self.m = m; }
        if self.gone { self.gone = false; self.tr.set(1.0); ch = true; }
        let (mut old, mut fresh): (Vec<Option<Node>>, Vec<Node>) = (std::mem::take(&mut self.kids).into_iter().map(Some).collect(), Vec::with_capacity(kids.len()));
        let by_key: std::collections::HashMap<u64, usize> = old.iter().enumerate().rev().filter_map(|(i, o)| o.as_ref().filter(|o| o.m.key != 0).map(|o| (o.m.key, i))).collect();
        let (mut cur, mut from): (usize, Vec<Option<usize>>) = (0, vec![]);
        // (a page goes the other way than the one that comes)
        let mut way = None; for k in kids {
            let enter = match k.m.enter { Some(Trans::Next) => Some(Trans::Prev), Some(Trans::Prev) => Some(Trans::Next), _ => None };
            let same = |o: &Option<Node>| o.as_ref().is_some_and(|o| std::mem::discriminant(&o.kind) == std::mem::discriminant(&k.kind));
            let hit = if k.m.key != 0 { by_key.get(&k.m.key).copied().filter(|i| same(&old[*i])) } else { let h = (cur..old.len()).find(|i| same(&old[*i]) && old[*i].as_ref().unwrap().m.key == 0 && !old[*i].as_ref().unwrap().gone); if let Some(h) = h { cur = h + 1; } h };
            match hit { Some(i) => { let mut n = old[i].take().unwrap(); if n.gone { way = way.or(enter); } ch |= n.update(k, ids); fresh.push(n); from.push(Some(i)); } None => { ch = true; way = way.or(enter);
                let was = if k.m.key != 0 { self.aside.iter().position(|a| a.m.key == k.m.key).map(|i| self.aside.remove(i)).filter(|a| k.m.enter == Some(Trans::Prev) && std::mem::discriminant(&a.kind) == std::mem::discriminant(&k.kind)) } else { None };
                fresh.push(match was { Some(mut n) => { n.gone = false; n.trans = Trans::Prev; n.tr = Anim::at(0.0).with(trans_spring(Trans::Prev)); n.tr.set(1.0); n.update(k, ids); n } None => Node::new(k, ids, !self.m.still && !self.m.rigid) }); from.push(None); } }
        }
        // those that are not named any more go, from where they are
        for i in (0..old.len()).rev() {
            let Some(mut o) = old[i].take() else { continue };
            if !o.gone { ch = true; o.gone = true; o.trans = if o.m.rigid { Trans::None } else { o.m.exit.or(way.filter(|_| matches!(o.m.enter, Some(Trans::Next | Trans::Prev | Trans::Fade)))).or(o.m.enter).unwrap_or(if self.m.still { Trans::None } else { Trans::Zoom }) }; if o.trans == Trans::None { continue; } o.tr.set_with(0.0, if matches!(o.trans, Trans::Next | Trans::Prev) && way.is_some() { trans_spring(o.trans) } else if o.trans == Trans::Sheet { Spring::new(0.38, 1.0) } else { Spring::new(0.26, 1.0) }); if o.m.key == key_of("sheet") && o.kids.iter().any(|k| k.m.key == key_of("hold")) { o.tr.set_with(0.0, Spring::new(0.4, 1.0)); falls(&mut o); } }
            let p = from.iter().rposition(|f| f.is_some_and(|f| f < i)).map_or(0, |p| p + 1); fresh.insert(p, o); from.insert(p, Some(i));
        }
        self.kids = fresh; if ch { self.memo.clear(); self.sum(); } ch
    }
    /// What the parts together want.
    fn sum(&mut self) {
        self.shows = self.m.show != 0 || matches!(self.kind, Kind::Scroll { tells: 1.., .. }) || self.kids.iter().any(|k| k.shows);
        let own = match &self.kind { Kind::Gap | Kind::Party { .. } | Kind::Ink { .. } => [true, true], Kind::Editor { grow: 1.., .. } | Kind::Field { .. } | Kind::Waves { .. } | Kind::Drift { .. } | Kind::Grid { .. } | Kind::Progress { ring: false, .. } => [true, false], Kind::Slider { up, .. } => [!up, *up], /* (one that is as high as what is in it, as long as there is room) */ Kind::Scroll { .. } if self.m.keys.iter().any(|k| k.0 == "hugs:") => [true, false], Kind::Scroll { .. } | Kind::Editor { .. } | Kind::Term { .. } => [true, true], Kind::Row { .. } | Kind::Column { .. } | Kind::Pile => {
            let any = |ax: usize| self.kids.iter().any(|k| !k.gone && k.fills[ax] && !(matches!(k.kind, Kind::Gap | Kind::Party { .. } | Kind::Ink { .. }) && match self.kind { Kind::Row { .. } => ax == 1, Kind::Column { .. } => ax == 0, _ => true })); [any(0), any(1)] } _ => [false; 2] };
        let f = |l: &Option<Len>, d: bool| match l { Some(Len::Fill(_)) => true, Some(_) => false, None => d };
        self.fills = [f(&self.m.w, own[0]), f(&self.m.h, own[1])];
        self.soft = matches!(self.kind, Kind::Text(_)) || !matches!(self.kind, Kind::Scroll { .. }) && self.kids.iter().any(|k| k.soft);
        if matches!(self.m.w, Some(Len::Px(_))) { self.soft = false; }
    }
    pub fn forget(&mut self) { self.memo.clear(); }
    /// One part has another size now: those around it have to ask it anew.
    pub fn grown(&mut self, id: u32) -> bool { let y = self.id == id || self.kids.iter_mut().any(|k| k.grown(id)); if y { self.memo.clear(); } y }
    /// The first part with a name that is seen, when so much lies above the edge
    /// (not the one that waits to be seen: that is the sign that more comes above).
    fn first_seen(&self, at: f32) -> Option<u64> { self.kids.iter().filter(|k| !k.gone && !k.fresh && k.m.show == 0).find_map(|k| if k.r.bottom() <= at { None } else { k.first_seen(at - k.r.y).or((k.m.key != 0).then_some(k.m.key)) }) }
    fn live(&mut self) -> impl Iterator<Item = &mut Node> { self.kids.iter_mut().filter(|k| !k.gone) }

    pub fn measure(&mut self, a: [f32; 2]) -> [f32; 2] {
        if let Some(m) = self.memo.iter().find(|m| m.0 == a) { return m.1; }
        let m = &self.m; let (min, max, pad) = (m.min, m.max, m.pad); let px = [m.w, m.h].map(|l| match l { Some(Len::Px(v)) => Some(v), _ => None });
        let mut lim = a; for i in 0..2 { if let Some(v) = px[i] { lim[i] = v; } if max[i] > 0.0 { lim[i] = lim[i].min(max[i]); } }
        let (ph, pv) = (pad[0] + pad[2], pad[1] + pad[3]);
        // (a picture that is told how large to be need not be looked at for that)
        let c = if px[0].is_some() && px[1].is_some() && matches!(self.kind, Kind::Image { .. }) { [0.0; 2] } else { self.content([(lim[0] - ph).max(0.0), (lim[1] - pv).max(0.0)]) }; let mut s = [c[0] + ph, c[1] + pv];
        for i in 0..2 { if let Some(v) = px[i] { s[i] = v; } if max[i] > 0.0 { s[i] = s[i].min(max[i]); } s[i] = s[i].max(min[i]); }
        if self.memo.len() > 5 { self.memo.remove(0); } self.memo.push((a, s)); s
    }
    /// Only how high it is: what is told its height need not look at all that is in it.
    fn tall(&mut self, a: [f32; 2]) -> f32 { let (min, max) = (self.m.min[1], self.m.max[1]); if let Some(Len::Px(v)) = self.m.h { return if max > 0.0 { v.min(max) } else { v }.max(min); } self.measure(a)[1] }
    fn content(&mut self, a: [f32; 2]) -> [f32; 2] {
        let whole = self.fills;
        if let (Kind::Editor { size, mono, grow: g @ 1.., .. }, Ex::Edit(e)) = (&self.kind, &mut self.ex) { let st = editor_style(*size, *mono, true); let one = (st.size * st.lead).round(); if a[0].is_finite() { e.layout(&st, a[0].max(20.0), true); } return [200.0f32.min(a[0]), e.height.clamp(one, one * *g as f32)]; }
        match &self.kind {
            Kind::Row { gap, .. } => { let gap = *gap; let n = self.live().count(); if n == 0 { return [0.0; 2]; } let gaps = gap * (n - 1) as f32;
                let nat: f32 = self.live().map(|k| k.measure([a[0], a[1]])[0]).sum::<f32>() + gaps; let ws = self.flex(0, [a[0], a[1]]); let h = self.live().zip(ws).map(|(k, w)| k.measure([w, a[1]])[1]).fold(0.0, f32::max); [nat.min(a[0]), h] }
            Kind::Column { gap, align, .. } => { let (gap, al) = (*gap, *align); let n = self.live().count(); if n == 0 { return [0.0; 2]; }
                let nat = self.live().map(|k| k.measure([a[0], f32::INFINITY])[0]).fold(0.0, f32::max).min(a[0]); let w = if whole[0] && a[0].is_finite() { a[0] } else { nat };
                let h: f32 = self.live().map(|k| { let kw = if k.fills[0] || al == Side::Fill { w } else { k.measure([w, f32::INFINITY])[0].min(w) }; k.tall([kw, f32::INFINITY]) }).sum(); [nat, h + gap * (n - 1) as f32] }
            Kind::Pile => self.live().map(|k| k.measure(a)).fold([0.0f32; 2], |s, k| [s[0].max(k[0]), s[1].max(k[1])]),
            Kind::Grid { gap, .. } => { let gap = *gap; let (n, w) = self.cells(if a[0].is_finite() { a[0] } else { 600.0 }); let hs: Vec<f32> = self.live().map(|k| k.tall([w, f32::INFINITY])).collect(); let rows: Vec<f32> = hs.chunks(n).map(|c| c.iter().copied().fold(0.0, f32::max)).collect(); [w * n as f32 + gap[0] * (n - 1) as f32, rows.iter().sum::<f32>() + gap[1] * rows.len().saturating_sub(1) as f32] }
            Kind::Scroll { across, .. } => { let x = *across; let c = self.live().map(|k| k.measure(if x { [f32::INFINITY, a[1]] } else { [a[0], f32::INFINITY] })).fold([0.0f32; 2], |s, k| [s[0].max(k[0]), s[1].max(k[1])]); [c[0].min(a[0]), c[1].min(a[1])] }
            Kind::Text(t) => { let l = rich(&t.s, &style(t), &Lay { width: if a[0].is_finite() { a[0].max(1.0) } else { 0.0 }, align: Align::Start, lines: t.lines }, &parts(t)); [l.w.ceil(), l.h] }
            Kind::Symbol { size, .. } => [*size, *size], Kind::Gap => [0.0; 2], Kind::Rule => [1.0, 1.0],
            Kind::Image { src, .. } => { let (w, h) = gfx::assets::size(src, a[0].min(2000.0)).unwrap_or((64.0, 64.0)); let k = (a[0] / w).min(a[1] / h).min(2000.0 / w.max(h)).min(1.0); [w * k, h * k] }
            Kind::Toggle { .. } => [46.0, 26.0], Kind::Check { .. } => [20.0, 20.0], Kind::Slider { fat, up, .. } => if *up { [54.0, 150.0] } else if *fat { [200.0, 34.0] } else { [160.0, 24.0] },
            Kind::Segment { items, .. } => { let w = items.iter().map(|i| segment_w(i)).fold(0.0, f32::max); [w * items.len() as f32 + 6.0, crate::kit::HIGH] }
            Kind::Field { size, bare, weight, .. } => [200.0, field_style(*size, *weight).size * 1.4 + if *bare { 0.0 } else if old() { 16.0 } else { 10.0 }], Kind::Editor { .. } => [300.0, 200.0], Kind::Term { .. } => [600.0, 380.0],
            Kind::Progress { ring, .. } => if *ring { [28.0, 28.0] } else { [140.0, 6.0] }, Kind::Canvas { size, .. } => *size, Kind::Waves { .. } => [120.0, 36.0], Kind::Dots { .. } => [36.0, 11.0], Kind::Party { .. } | Kind::Ink { .. } => [0.0, 0.0], Kind::Drift { size, rows, .. } => [size * 4.0, *rows as f32 * size * 1.19 - size * 0.19],
        }
    }
    fn cells(&mut self, w: f32) -> (usize, f32) { let live = self.live().count().max(1); let Kind::Grid { min, cols, gap } = &self.kind else { return (1, w) }; let n = if *cols > 0 { *cols as usize } else { (((w + gap[0]) / (min + gap[0])) as usize).clamp(1, live.max(1).max(((w + gap[0]) / (min + gap[0])) as usize)) }.max(1); (n, ((w - gap[0] * (n - 1) as f32) / n as f32).max(0.0)) }
    /// Room along one axis for each part.
    fn flex(&mut self, ax: usize, a: [f32; 2]) -> Vec<f32> {
        let (gap, al) = match &self.kind { Kind::Row { gap, align, .. } | Kind::Column { gap, align, .. } => (*gap, *align), _ => (0.0, Side::Start) };
        let n = self.live().count(); let room = a[ax] - gap * n.saturating_sub(1) as f32; let hug = !room.is_finite();
        let mut v: Vec<(f32, f32, bool, [f32; 2])> = self.live().map(|k| {
            let share = if k.fills[ax] && !hug { match [k.m.w, k.m.h][ax] { Some(Len::Fill(s)) => s, _ => 1.0 } } else { 0.0 }; let lim = [k.m.min[ax], if k.m.max[ax] > 0.0 { k.m.max[ax] } else { f32::INFINITY }];
            let base = if share > 0.0 { lim[0] } else if ax == 0 { k.measure([room.max(0.0), a[1]])[0] } else { let w = if k.fills[0] || al == Side::Fill { a[0] } else { k.measure([a[0], f32::INFINITY])[0].min(a[0]) }; k.tall([w, f32::INFINITY]) };
            (base, share, k.soft, lim)
        }).collect();
        if hug { return v.iter().map(|v| v.0).collect(); }
        // too much: texts give way, the longest first
        if ax == 0 { let mut over = v.iter().map(|v| v.0).sum::<f32>() - room; let mut turns = 0; while over > 0.5 && turns < 8 { turns += 1;
            let soft: Vec<usize> = (0..v.len()).filter(|i| v[*i].2 && v[*i].1 == 0.0 && v[*i].0 > 24.0).collect(); if soft.is_empty() { break; }
            let top = soft.iter().map(|i| v[*i].0).fold(0.0, f32::max); let big: Vec<usize> = soft.iter().copied().filter(|i| v[*i].0 > top - 1.0).collect(); let below = soft.iter().map(|i| v[*i].0).filter(|w| *w <= top - 1.0).fold(24.0, f32::max);
            let cut = (over / big.len() as f32).min(top - below).max(0.5); for i in big { v[i].0 -= cut; over -= cut; } } }
        let mut left = room - v.iter().filter(|v| v.1 == 0.0).map(|v| v.0).sum::<f32>(); let mut open: Vec<usize> = (0..v.len()).filter(|i| v[*i].1 > 0.0).collect();
        loop { let k: f32 = open.iter().map(|i| v[*i].1).sum(); if open.is_empty() { break; } let each = left.max(0.0) / k; let bad: Vec<usize> = open.iter().copied().filter(|i| { let w = each * v[*i].1; w < v[*i].3[0] || w > v[*i].3[1] }).collect();
            if bad.is_empty() { for i in &open { v[*i].0 = each * v[*i].1; } break; } for i in &bad { let w = (each * v[*i].1).clamp(v[*i].3[0], v[*i].3[1].max(v[*i].3[0])); v[*i].0 = w; left -= w; } open.retain(|i| !bad.contains(i)); }
        v.iter().map(|v| v.0).collect()
    }

    pub fn place(&mut self, r: Rect, anim: bool) {
        self.r = r; let to = r.arr(); let anim = anim && !self.m.still && !self.m.rigid;
        if self.fresh || !anim { self.at.jump(to); } else { let s = self.m.spring.as_deref().and_then(Spring::named).unwrap_or(Spring::SNAPPY); self.at.go_with(to, s); }
        let fresh = self.fresh; self.fresh = false; let p = self.m.pad; let i = rect(p[0], p[1], (r.w - p[0] - p[2]).max(0.0), (r.h - p[1] - p[3]).max(0.0));
        match &self.kind {
            Kind::Row { gap, align, spread } | Kind::Column { gap, align, spread } => {
                let (gap, align, spread) = (*gap, *align, *spread); let ax = matches!(self.kind, Kind::Column { .. }) as usize; let size = [i.w, i.h];
                let s = self.flex(ax, size); let n = s.len(); let used = s.iter().sum::<f32>() + gap * n.saturating_sub(1) as f32; let left = (size[ax] - used).max(0.0);
                let (mut at, step) = match spread { Spread::Start => (0.0, gap), Spread::Center => (left / 2.0, gap), Spread::End => (left, gap), Spread::Between => (0.0, gap + if n > 1 { left / (n - 1) as f32 } else { 0.0 }) };
                let cx = 1 - ax; let room = size[cx];
                for (k, s) in self.live().zip(s) {
                    let c = if k.fills[cx] && !matches!(k.kind, Kind::Gap) || align == Side::Fill || matches!(k.kind, Kind::Rule) { let m = k.m.max[cx]; if m > 0.0 { room.min(m) } else { room } } else { k.measure(if ax == 0 { [s, room] } else { [room, f32::INFINITY] })[cx].min(room.max(k.m.min[cx])) };
                    let o = match align { Side::Center => (room - c) / 2.0, Side::End => room - c, _ => 0.0 };
                    k.place(if ax == 0 { rect(i.x + at, i.y + o, s, c) } else { rect(i.x + o, i.y + at, c, s) }, anim); at += s + step;
                }
            }
            Kind::Pile => for k in self.live() { let m = if k.fills == [true; 2] { [0.0; 2] } else { k.measure([i.w, i.h]) }; let f = |ax: usize, room: f32| if k.fills[ax] { let q = k.m.max[ax]; if q > 0.0 { room.min(q) } else { room } } else { m[ax] }; let (w, h) = (f(0, i.w), f(1, i.h)); let a = k.m.at.unwrap_or([0.5, 0.5]); k.place(rect(i.x + (i.w - w) * a[0], i.y + (i.h - h) * a[1], w, h), anim); },
            Kind::Grid { gap, .. } => { let gap = *gap; let (n, w) = self.cells(i.w); let hs: Vec<f32> = self.live().map(|k| k.tall([w, f32::INFINITY])).collect(); let mut y = i.y; let mut c = 0; for (j, k) in self.live().enumerate() { let h = hs[j / n * n..(j / n * n + n).min(hs.len())].iter().copied().fold(0.0, f32::max); k.place(rect(i.x + c as f32 * (w + gap[0]), y, w, h), anim); c += 1; if c == n { c = 0; y += h + gap[1]; } } }
            Kind::Scroll { across, end, to, .. } => {
                let (x, end, to) = (*across, *end, *to); let mut c = 0.0f32;
                // (somebody reads further up: what they see stays where it is when something comes above it)
                let hold = match &self.ex { Ex::Scroll(s) if end && !x && !s.fresh && s.s.aim() < s.s.max - 4.0 => self.first_seen(s.s.at).and_then(|k| Some((k, self.find_key(k)?.y))), _ => None };
                for k in self.live() { let m = k.measure(if x { [f32::INFINITY, i.h] } else { [i.w, f32::INFINITY] }); let q = if x { rect(i.x, i.y, m[0].max(i.w), i.h) } else { rect(i.x, i.y, i.w, m[1].max(i.h)) }; c = c.max(if x { m[0] } else { m[1] }); k.place(q, anim); }
                let moved = hold.and_then(|(k, y)| Some(self.find_key(k)?.y - y)).filter(|d| d.abs() > 0.5); if moved.is_some() { for k in self.live() { let q = k.r; k.place(q, false); } }
                /* (a drum that was just turned knows better than the app, which hears of it a little later) */ let turns = self.drum().is_some(); let page = if x { i.w } else { i.h }; let mut goal = None; let want = match &self.ex { Ex::Scroll(s) if to != 0 && s.to != to && !(turns && s.own && s.s.idle < 0.6) => to, _ => 0 };
                if want != 0 { for k in self.kids.iter() { if let Some(r) = k.find_key(want) { goal = Some(if x { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 }); } } }
                if let Ex::Scroll(s) = &mut self.ex { let was = s.s.aim() >= s.s.max - 4.0; s.content = c + if x { p[0] + p[2] } else { p[1] + p[3] } - if x { p[0] + p[2] } else { p[1] + p[3] }; s.page = page; if let Some(d) = moved { s.s.shift(d); } s.s.bounds(c, page); if !anim && s.s.at > s.s.max { let m = s.s.max; s.s.jump(m); } if let Some(g) = goal { s.own = false; let g = g - page / 2.0; if s.fresh { s.s.jump(g); } else { s.s.to(g); } } s.to = to; if goal.is_none() && end && (was || s.fresh) { let m = s.s.max; if s.fresh || !anim { s.s.jump(m) } else { s.s.to(m) } } s.fresh = false; }
            }
            Kind::Text(t) => { let lay = Lay { width: i.w.max(1.0) + 0.6, align: match t.align { Side::Center => Align::Center, Side::End => Align::End, _ => Align::Start }, lines: t.lines }; let st = style(t); let mut l = rich(&t.s, &st, &lay, &parts(t)); if t.fit && (l.cut || broken(&l, &t.s)) { for k in [0.94, 0.88, 0.82, 0.76] { let m = rich(&t.s, &Style { size: st.size * k, ..st }, &lay, &parts(t)); if !m.cut && !broken(&m, &t.s) { l = m; break; } } } if let Ex::Text(x) = &mut self.ex { x.t = Some(l); } }
            Kind::Editor { size, mono, numbers, grow, .. } => { let st = editor_style(*size, *mono, *grow > 0); let w = i.w - 2.0 * editor_edge(*grow).0 - if *numbers { 44.0 } else { 0.0 }; let wrap = !*mono; if let Ex::Edit(e) = &mut self.ex { e.layout(&st, w.max(20.0), wrap); } }
            Kind::Field { size, weight, .. } => { let st = field_style(*size, *weight); if let Ex::Edit(e) = &mut self.ex { e.layout(&st, 0.0, false); } }
            _ => {}
        }
        let _ = fresh;
        // the mark behind the chosen part glides from one to the other
        if let Some(k) = self.kids.iter().find(|k| k.m.sel && !k.gone) { let (r, id) = (k.r.arr(), k.id); match &mut self.sel { Some(s) if !self.m.rigid && s.1.goal() == 1.0 && s.2 != id || s.2 == id && anim => { s.0.go_with(r, Spring::new(0.38, 0.74)); s.2 = id; s.1.set(1.0); } _ => self.sel = Some((Motion::new(r).eps(0.05), { let mut a = Anim::at(if self.sel.is_some() { 0.0 } else { 1.0 }).with(Spring::SMOOTH); a.set(1.0); a }, id)) } } else if let Some(s) = &mut self.sel { s.1.set(0.0); }
    }
    /// The place of a part inside this one.
    pub fn find_key(&self, key: u64) -> Option<Rect> { if self.m.key == key { return Some(rect(0.0, 0.0, self.r.w, self.r.h)); } self.kids.iter().filter(|k| !k.gone).find_map(|k| k.find_key(key).map(|r| r.shift(k.r.x + k.m.shift[0], k.r.y + k.m.shift[1]))) }
    /// The parts that may fly, each with its place in the window and how round it is there: those above come later.
    pub fn flyers(&self, org: [f32; 2], out: &mut Vec<Flyer>) {
        if self.gone { return; } let a = Rect::from(self.at.x).shift(self.shift.x[0] + org[0], self.shift.x[1] + org[1]).zoom(self.zoom.val()); if let Some(k) = self.m.keys.iter().find(|k| k.0 == "flies:") { out.push(Flyer { name: k.1, id: self.id, r: self.framed(a), rad: self.m.rad[0].min(self.r.w.min(self.r.h) / 2.0) * self.zoom.val() }); return; }
        let o = self.origin(); let z = self.zoom.val(); let n = out.len(); for k in &self.kids { k.flyers([org[0] + self.at.x[0] + self.shift.x[0] + o[0], org[1] + self.at.x[1] + self.shift.x[1] + o[1]], out); }
        if (z - 1.0).abs() > 0.001 { let (cx, cy) = (a.cx(), a.cy()); for f in &mut out[n..] { let r = f.r; f.r = rect(cx + (r.x - cx) * z, cy + (r.y - cy) * z, r.w * z, r.h * z); f.rad *= z; } }
    }
    /// It is there as it will be: nothing in it comes any more.
    pub fn settle(&mut self) { self.tr.snap(1.0); for k in &mut self.kids { if !k.gone { k.settle(); } } }
    /// It is drawn in another place than its own, larger or smaller, and as round as is said.
    pub fn draw_at(&mut self, c: &mut crate::draw::Cx, to: Rect, rad: f32) {
        let a = Rect::from(self.at.x).shift(self.shift.x[0], self.shift.x[1]).zoom(self.zoom.val()); let s = to.w / a.w.max(1.0); let own = self.m.rad; self.m.rad = [rad / (s * self.zoom.val()).max(1e-3); 4]; c.rec.save(); c.rec.shift(to.x, to.y); c.rec.zoom(s, 0.0, 0.0); c.rec.shift(-a.x, -a.y); self.draw(c); c.rec.restore(); self.m.rad = own;
    }
    /// What of this place the picture itself takes.
    fn framed(&self, a: Rect) -> Rect { match &self.kind { Kind::Image { src, fit: Fit::Contain, .. } => match gfx::assets::size(src, a.w.max(a.h)) { Some((w, h)) if w > 0.0 && h > 0.0 => { let k = (a.w / w).min(a.h / h); a.mid(w * k, h * k) } _ => a }, _ => a } }
    /// How high the rows of a drum are.
    pub fn drum(&self) -> Option<f32> { self.m.keys.iter().find(|k| k.0 == "drum:").map(|k| k.1 as f32) }
    fn scrolled(&self) -> bool { matches!(&self.ex, Ex::Scroll(s) if s.s.at > 1.0) || self.kids.iter().any(|k| !k.gone && k.scrolled()) }
    pub fn find(&mut self, id: u32) -> Option<&mut Node> { if self.id == id { return Some(self); } self.kids.iter_mut().find_map(|k| k.find(id)) }
    /// Its place in the window, as it is seen now.
    pub fn where_is(&self, id: u32) -> Option<Rect> { let o = self.origin(); let a = Rect::from(self.at.x).shift(self.shift.x[0], self.shift.x[1]); if self.id == id { return Some(a); } self.kids.iter().find_map(|k| k.where_is(id)).map(|r| r.shift(a.x + o[0], a.y + o[1])) }
    /// What was pressed gives those beside it a push, the nearer the stronger.
    pub fn ripple(&mut self, id: u32) -> bool {
        if self.m.rigid { return false; } let Some(i) = self.kids.iter().position(|k| k.id == id) else { return self.kids.iter_mut().any(|k| k.ripple(id)) };
        if !matches!(self.kind, Kind::Row { .. } | Kind::Grid { .. }) { return true; } let r = self.kids[i].r;
        for (_, k) in self.kids.iter_mut().enumerate().filter(|(j, k)| *j != i && !k.gone && k.m.tap != 0) {
            let far = [(k.r.x - r.right()).max(r.x - k.r.right()).max(0.0), (k.r.y - r.bottom()).max(r.y - k.r.bottom()).max(0.0)]; let far = far[0].hypot(far[1]); if far > 90.0 { continue; }
            let d = [k.r.cx() - r.cx(), k.r.cy() - r.cy()]; let l = d[0].hypot(d[1]).max(1.0); let q = 1.0 - far / 90.0; k.gel.push([d[0] / l * q, d[1] / l * q]);
        } true
    }
    /// How far the parts are moved by scrolling.
    pub fn origin(&self) -> [f32; 2] { match (&self.ex, &self.kind) { (Ex::Scroll(s), Kind::Scroll { across, .. }) => if *across { [-s.s.at, 0.0] } else { [0.0, -s.s.at] }, _ => [0.0; 2] } }

    pub fn tick(&mut self, dt: f32) -> bool {
        let mut go = self.at.tick(dt) | self.tr.tick(dt) | self.alpha.tick(dt) | self.zoom.tick(dt) | self.shift.tick(dt) | self.hover.tick(dt) | self.press.tick(dt) | self.gel.tick(dt) | self.val.tick(dt);
        if let Some(b) = &mut self.bg { go |= b.tick(dt); } if let Some(b) = &mut self.fg { go |= b.tick(dt); } if let Some(s) = &mut self.sel { go |= s.0.tick(dt) | s.1.tick(dt); }
        match &mut self.ex {
            Ex::Scroll(s) => { if let Some(h) = self.m.keys.iter().find(|k| k.0 == "drum:").map(|k| k.1 as f32) { s.s.row(h); } go |= s.s.tick(dt); s.bar.set(if s.s.idle < 0.9 { 1.0 } else { 0.0 }); go |= s.bar.tick(dt); }
            Ex::Edit(e) => { go |= e.caret.tick(dt) | e.scroll.tick(dt); e.blink += dt; e.quiet += dt; go |= e.changed; }
            Ex::Text(x) => if !self.val.moving { x.old = None; }, Ex::None => {}
        }
        if matches!(self.kind, Kind::Progress { v: None, .. } | Kind::Drift { .. } | Kind::Dots { .. } | Kind::Ink { open: false, .. }) { go = true; } if let Kind::Party { what, .. } = &self.kind { if self.age <= crate::party::secs(what) { self.age += dt.min(0.05); go = true; } }
        let mut lost = false; for k in &mut self.kids { go |= k.tick(dt); lost |= k.gone && !k.tr.moving; } if lost {
            let mut i = 0; while i < self.kids.len() { if !(self.kids[i].gone && !self.kids[i].tr.moving) { i += 1; continue; } let k = self.kids.remove(i); if k.m.key != 0 && k.trans == Trans::Prev && k.scrolled() { self.aside.retain(|a| a.m.key != k.m.key); if self.aside.len() > 5 { self.aside.remove(0); } self.aside.push(k); } }
        }
        go
    }
}
/// The sheet of a phone goes: down, and its veil fades.
fn falls(n: &mut Node) { for k in &mut n.kids { if k.m.key == key_of("hold") { falls(k); } else if !k.gone && k.m.key == key_of("veil") { k.gone = true; k.trans = Trans::Fade; k.tr.set_with(0.0, Spring::new(0.34, 1.0)); } else if !k.gone && k.m.key == key_of("body") { k.gone = true; k.trans = Trans::Sheet; k.tr.set_with(0.0, Spring::new(0.4, 1.0)); } } }
pub fn trans_spring(t: Trans) -> Spring { match t { Trans::Pop => Spring::new(0.5, 0.52), Trans::Fade => Spring::SMOOTH, Trans::Next | Trans::Prev => Spring::new(0.44, 0.92), Trans::Sheet => Spring::new(0.48, 0.74), Trans::Up | Trans::Down | Trans::Left | Trans::Right => Spring::new(0.46, 0.76), Trans::Slam => Spring::new(0.42, 0.62), Trans::Loud => Spring::new(1.25, 1.0), Trans::Soft => Spring::new(1.5, 1.0), _ => Spring::new(0.38, 0.74) } }
/// A word goes on in the next line.
pub fn broken(t: &gfx::Text, s: &str) -> bool { t.lines.windows(2).any(|l| s.get(..l[0].end).unwrap_or("").ends_with(char::is_alphanumeric) && s.get(l[1].start..).unwrap_or("").starts_with(char::is_alphanumeric)) }
/// Where the parts of a segment lie: all as wide as the widest, or, when there is no room for that, each as its word needs.
pub fn cells(items: &[String], w: f32) -> Vec<[f32; 2]> {
    let v: Vec<f32> = items.iter().map(|i| segment_w(i)).collect(); let n = v.len().max(1) as f32; let even = w / n; let sum: f32 = v.iter().sum(); let same = v.iter().all(|x| *x <= even + 1.0) || sum <= 0.0;
    let mut x = 0.0; v.iter().map(|k| { let k = if same { even } else { k * w / sum }; let r = [x, k]; x += k; r }).collect()
}
pub fn segment_w(i: &str) -> f32 { if i.starts_with("symbol:") { 44.0 } else { gfx::text(i, &Style::new(13.0, 500), &Lay::default()).w + 30.0 } }
/// Whether this is a part of the desktop itself, whose fields are rounder and larger than those in windows.
pub fn old() -> bool { gfx::Letters::now() }
