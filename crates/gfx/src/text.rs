//! Text: which letters from which font, where the lines break, and the
//! pictures of the letters.
use crate::assets;
use crate::geom::*;
use crate::image::{new_id, Image};
use crate::path::{Mask, Path, Xf};
use harfrust::{Buffer, Direction, Feature, ShapeOptions, ShaperFont, Tag};
use skrifa::color::{Brush, ColorPainter, ColorStop, CompositeMode, Extend, Transform};
use skrifa::instance::{Location, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::BoundingBox;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// A large file that stays on the disk: only the parts that are used are in memory.
fn mapped(p: &std::path::Path) -> Option<&'static [u8]> { let f = std::fs::File::open(p).ok()?; let m = unsafe { memmap2::Mmap::map(&f) }.ok()?; Some(&**Box::leak(Box::new(m))) }
pub struct Face { font: FontRef<'static>, shaper: harfrust::Font, loc: Location, upem: f32, color: bool, slant: bool, /// how much is drawn around each letter, as a share of the size: for fonts that have one weight only
    fat: f32 }

fn face(file: &str, set: &[(&str, f32)], slant: bool) -> Option<Face> { face_at(file, 0, set, slant) }
fn face_at(file: &str, at: u32, set: &[(&str, f32)], slant: bool) -> Option<Face> {
    static F: OnceLock<Mutex<HashMap<String, Option<&'static [u8]>>>> = OnceLock::new();
    let data = (*F.get_or_init(Default::default).lock().unwrap().entry(file.into()).or_insert_with(|| if file.contains(['/', '\\']) { mapped(&assets::dir().join("fonts").join(file)) } else { assets::read(&format!("fonts/{file}")) }))?;
    let font = FontRef::from_index(data, at).ok()?; let mut shaper = harfrust::Font::new(data, at)?;
    let loc = if set.is_empty() { Location::default() } else { shaper = shaper.instance_builder().variations(set.iter().copied()).build(); font.axes().location(set.iter().copied()) };
    let upem = font.metrics(Size::unscaled(), &loc).units_per_em as f32;
    let color = font.color_palettes().get(0).is_some(); Some(Face { font, shaper, loc, upem, color, slant, fat: 0.0 })
}
/// Numbers of faces: family * 16 + weight step. Loaded when first needed.
const UI: u16 = 0; const MONO: u16 = 1; const SANS: u16 = 2; const EMOJI: u16 = 3; const LARGE: u16 = 4; const ROUND: u16 = 7; const MORE: u16 = 8;
/// The letters of the system are drawn differently for each size: open and
/// calm when small, narrow and fine when large. From which size on, and which
/// of the font's drawings (`opsz`) it is.
const CUTS: [(f32, u16, f32); 4] = [(0.0, UI, 14.0), (17.5, LARGE, 20.0), (23.5, LARGE + 1, 27.0), (31.0, LARGE + 2, 32.0)];
fn cut(size: f32) -> u16 { CUTS.iter().rev().find(|c| size >= c.0).map_or(UI, |c| c.1) }
/// Whether it is the font of the system, in whatever drawing.
fn ours(n: u16) -> bool { matches!(n >> 5, UI | LARGE..ROUND) }
/// Letters that can be chosen for the clock of the lock: what they are called, their file, and the
/// lightest and the heaviest they can be. In between there are 32 steps (Poppins has nine).
pub const CLOCKS: [(&str, &str, u16, u16); 12] = [("Poppins", "Poppins", 100, 900), ("Inter", "Inter", 100, 900), ("Outfit", "Outfit", 100, 900), ("Quicksand", "Quicksand", 300, 700), ("Nunito", "Nunito", 200, 900), ("Space Grotesk", "SpaceGrotesk", 300, 700), ("Oswald", "Oswald", 200, 700), ("Unbounded", "Unbounded", 200, 900), ("Orbitron", "Orbitron", 400, 900), ("JetBrains Mono", "JetBrainsMono", 100, 800), ("Playfair Display", "PlayfairDisplay", 400, 900), ("Bitter", "Bitter", 100, 900)];
/// The number of such letters, for `Style::face` (0: there are none of that name).
pub fn clock_face(name: &str) -> u8 { CLOCKS.iter().position(|c| c.0 == name).map_or(0, |i| i as u8 + 1) }
const CLOCK: u16 = 512;
/// The same sign is written a little differently in Japan, Korea and China:
/// our font has all of them, one after the other. Which one is used.
const HAN: u16 = 256; static WAY: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
/// Draws the signs as those who speak this language write them.
pub fn signs_of(lang: &str) { WAY.store(match lang { "ko" => 1, "zh" => 2, _ => 0 }, std::sync::atomic::Ordering::Relaxed); }
fn all_signs(f: &str) -> bool { f.ends_with("NotoSansCJK-Regular.ttc") }
fn clock(i: usize, step: u16) -> Option<Face> { let c = CLOCKS.get(i)?; let w = (100.0 + step as f32 * 800.0 / 31.0).clamp(c.2 as f32, c.3 as f32); if i == 0 { return face(&format!("Poppins-{}.ttf", ["Thin", "ExtraLight", "Light", "Regular", "Medium", "SemiBold", "Bold", "ExtraBold", "Black"][((w / 100.0).round() as usize).clamp(1, 9) - 1]), &[], false); } face(&format!("{}.ttf", c.1), &[("wght", w), ("opsz", 32.0)][..if i == 1 { 2 } else { 1 }], false) }
/// The fonts for all other letters. They are looked at in this order, the one
/// for Chinese, Japanese and Korean (which is large) last.
fn more() -> &'static Vec<String> {
    static M: OnceLock<Vec<String>> = OnceLock::new();
    M.get_or_init(|| { let mut v: Vec<String> = [assets::dir().join("fonts/more"), "/usr/share/fonts/astra/more".into()].iter().find_map(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter_map(|e| Some(e.path().to_str()?.to_string())).filter(|f| f.ends_with(".ttf") || f.ends_with(".ttc")).collect(); v.sort_by_key(|f| (f.ends_with(".ttc"), f.clone()));
        // (where ours is not: the ones of the system around)
        if !v.iter().any(|f| f.ends_with(".ttc")) { v.extend(["/system/fonts/NotoSansCJK-Regular.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/AppleSDGothicNeo.ttc", "C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\malgun.ttf", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc"].into_iter().filter(|f| std::path::Path::new(f).exists()).map(String::from)); } v })
}
fn get(n: u16) -> Option<&'static Face> {
    static F: OnceLock<Mutex<HashMap<u16, Option<&'static Face>>>> = OnceLock::new();
    let m = F.get_or_init(Default::default); if let Some(f) = m.lock().unwrap().get(&n) { return *f; }
    let (fam, w, it) = (n >> 5, ((n & 15) + 1) as f32 * 100.0, n & 16 != 0);
    let f = match fam {
        // (a little lighter than asked for: a name is told from what belongs to it by its colour, not by being fat)
        k if k == UI || (LARGE..ROUND).contains(&k) => face(if it { "Inter-Italic.ttf" } else { "Inter.ttf" }, &[("opsz", CUTS.iter().find(|c| c.1 == k).map_or(14.0, |c| c.2)), ("wght", match (n & 15) + 1 { 5 => 490.0, 6 => 580.0, 7 => 660.0, _ => w })], false),
        ROUND => face(match (n & 15) + 1 { 0..=2 => "Poppins-ExtraLight.ttf", 3 => "Poppins-Light.ttf", 4 if it => "Poppins-Italic.ttf", 4 => "Poppins-Regular.ttf", 5 => "Poppins-Medium.ttf", 6 => "Poppins-SemiBold.ttf", _ => "Poppins-Bold.ttf" }, &[], it && w != 400.0),
        MONO => face("JetBrainsMono.ttf", &[("wght", w.min(800.0))], it), SANS => face("NotoSans.ttf", &[("wght", w)], it), EMOJI => face("NotoColorEmoji.ttf", &[], false),
        k if k >= CLOCK => clock((k - CLOCK) as usize, n & 31),
        k if k >= HAN => more().iter().find(|f| all_signs(f)).and_then(|f| face_at(f, (k - HAN) as u32, &[], it)),
        k => more().get((k - MORE) as usize).and_then(|f| face(f, &[("wght", w)], it)),
    };
    // (titles in Japanese, Korean or Chinese are as strong as the others: their font has one weight only)
    let f = f.map(|mut f| { if (MORE..CLOCK).contains(&fam) && !f.color && !f.font.axes().iter().any(|a| a.tag() == skrifa::Tag::new(b"wght")) { f.fat = match (n & 15) + 1 { 0..=4 => 0.0, 5 => 0.012, 6 => 0.028, 7 => 0.042, _ => 0.056 }; } &*Box::leak(Box::new(f)) });
    m.lock().unwrap().insert(n, f); f
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style { pub size: f32, pub weight: u16, pub mono: bool, pub italic: bool, /// extra room between letters, as a share of the size
    pub track: f32, /// height of a line, as a share of the size
    pub lead: f32, /// all digits equally wide
    pub digits: bool, /// in the letters of the desktop itself (see `Letters`)
    pub round: bool, /// one of `CLOCKS`, counted from 1
    pub face: u8 }
thread_local! { static ROUNDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Which letters are used from here on: the round ones of the desktop itself
/// (the bar, what is made of glass, the widgets, the clock of the lock), or the
/// plain ones of windows and apps, where one reads. It is as before when this ends.
pub struct Letters(bool);
impl Letters { pub fn round(on: bool) -> Letters { Letters(ROUNDED.replace(on)) } pub fn now() -> bool { ROUNDED.get() } }
impl Drop for Letters { fn drop(&mut self) { ROUNDED.set(self.0); } }
/// Large letters stand closer together, small ones a little further apart, as
/// a share of the size.
fn close(size: f32, round: bool) -> f32 {
    const R: [(f32, f32); 7] = [(9.0, 0.010), (11.0, 0.006), (13.0, 0.0), (17.0, -0.005), (22.0, -0.011), (28.0, -0.016), (44.0, -0.024)];
    const P: [(f32, f32); 7] = [(9.0, 0.014), (11.0, 0.005), (13.0, -0.002), (17.0, -0.010), (22.0, -0.012), (28.0, -0.012), (44.0, -0.018)]; let t = if round { &R } else { &P };
    if size <= t[0].0 { return t[0].1; } for w in t.windows(2) { if size <= w[1].0 { return w[0].1 + (w[1].1 - w[0].1) * (size - w[0].0) / (w[1].0 - w[0].0); } } t[6].1
}
impl Style {
    /// The extra room between letters, in points.
    fn room(&self) -> f32 { self.size * if self.track != 0.0 { self.track } else if self.mono || self.digits { 0.0 } else { close(self.size, self.round) } }
    pub fn new(size: f32, weight: u16) -> Style { Style { size, weight, mono: false, italic: false, track: 0.0, lead: 1.4, digits: false, round: Letters::now(), face: 0 } }
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Align { #[default] Start, Center, End }
/// `width`: where lines break (0: they do not); `lines`: at most so many, the
/// rest becomes "…" (0: all).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Lay { pub width: f32, pub align: Align, pub lines: u16 }
/// From the end of the part before up to `end` (bytes).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Part { pub end: usize, pub ink: u8, pub weight: Option<u16>, pub italic: bool, pub mono: bool }

#[derive(Clone, Copy, Debug)]
struct Glyph { face: u16, id: u32, x: f32, y: f32, ink: u8 }
#[derive(Clone, Debug)]
pub struct Line { pub start: usize, pub end: usize, pub x: f32, pub y: f32, pub w: f32, /// place of the letters' foot
    pub base: f32, stops: Vec<(u32, f32)>, /// where something in it goes from right to left: each letter in the order of reading, from where to where it stands
    mixed: Vec<(u32, f32, f32)>, right: bool }
pub struct Text { pub w: f32, pub h: f32, pub lines: Vec<Line>, glyphs: Vec<Glyph>, st: Style, lh: f32, pub cut: bool, runs: Mutex<Vec<([u32; 3], Arc<Run>)>>, src: (String, Lay, Vec<Part>) }

pub struct G { pub x: i32, pub y: i32, pub m: Arc<Mask>, pub pic: Option<Arc<Image>>, pub ink: u8 }
/// The letters as pictures, relative to one pixel.
pub struct Run { pub id: u64, pub glyphs: Vec<G>, pub b: IRect }

/// Little boxes to tick, drawn from the symbols.
const SIGN: u16 = 2000; const SIGNS: [(char, &str); 2] = [('☐', "square"), ('☑', "check-square.fill")];
fn emoji(c: char, next: Option<char>) -> bool {
    if next == Some('\u{fe0f}') { return true; } if next == Some('\u{fe0e}') { return false; }
    matches!(c as u32, 0x1f000..=0x1faff | 0x231a..=0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd..=0x25fe | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab | 0x26bd..=0x26be | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55)
}
fn sticks(c: char) -> bool { matches!(c as u32, 0x200d | 0xfe0e | 0xfe0f | 0x1f3fb..=0x1f3ff | 0x300..=0x36f | 0x20e3 | 0xe0020..=0xe007f) }
fn has(n: u16, c: char) -> bool { get(n).is_some_and(|f| f.font.charmap().map(c).is_some()) }
fn pick(c: char, next: Option<char>, main: u16) -> u16 {
    let w = if main >> 5 >= CLOCK { 3 } else { main & 31 };
    if emoji(c, next) && has(EMOJI << 5, c) { return EMOJI << 5; }
    if c.is_ascii_graphic() || c == ' ' || has(main, c) { return main; }
    if has(SANS << 5 | w, c) { return SANS << 5 | w; }
    for (i, f) in more().iter().enumerate() { let n = if all_signs(f) { HAN + WAY.load(std::sync::atomic::Ordering::Relaxed) } else { MORE + i as u16 } << 5 | (w & 15); if has(n, c) { return n; } }
    // (arrows and other signs: those who write code have them)
    if has(MONO << 5 | w, c) { return MONO << 5 | w; }
    if has(EMOJI << 5, c) { EMOJI << 5 } else { main }
}

/// Whether there is a letter for each sign of a text.
pub fn known(s: &str) -> bool { let mut it = s.chars().peekable(); while let Some(c) = it.next() { if !sticks(c) && !has(pick(c, it.peek().copied(), UI << 5 | 3), c) { return false; } } true }
/// (`lev`: odd ones go from right to left)
struct Shaped { face: u16, id: u32, adv: f32, dx: f32, dy: f32, at: usize, ink: u8, lev: u8 }
/// Whether something in it is written from right to left.
fn leftward(s: &str) -> bool { !s.is_ascii() && s.chars().any(|c| matches!(c as u32, 0x590..=0x8ff | 0x200f | 0x202b | 0x202e | 0x2067 | 0xfb1d..=0xfdff | 0xfe70..=0xfeff | 0x10800..=0x10fff | 0x1e800..=0x1efff)) }
/// Letters in the order of reading, whatever way they go.
fn shape_part(s: &str, off: usize, face_n: u16, ink: u8, lev: u8, st: &Style, out: &mut Vec<Shaped>) {
    let Some(f) = get(face_n) else { return }; let k = st.size / f.upem; let own = ours(face_n); let round = face_n >> 5 == ROUND; let room = if st.track != 0.0 || own || round { st.room() } else { 0.0 };
    let mut b = Buffer::new(); b.push_str(s); b.guess_segment_properties(); b.set_direction(if lev & 1 == 1 { Direction::RightToLeft } else { Direction::LeftToRight }); let first = out.len();
    // (no two signs become one: "->" stays what was written)
    let feats = [Feature::new(Tag::new(b"calt"), 0, ..), Feature::new(Tag::new(b"liga"), 0, ..), Feature::new(Tag::new(b"tnum"), (st.digits && own) as u32, ..)];
    let o = ShapeOptions::new(); let o = if st.mono || st.track != 0.0 || own { o.features(&feats) } else { o };
    if harfrust::shape(&ShaperFont::new(&f.shaper), &mut b, o).is_err() { return; }
    let wide = if st.digits && !own { let v: Vec<f32> = "0123456789".chars().filter_map(|c| f.font.charmap().map(c)).filter_map(|g| f.font.glyph_metrics(Size::unscaled(), &f.loc).advance_width(g)).collect(); v.iter().sum::<f32>() / v.len().max(1) as f32 * 1.03 } else { 0.0 };
    // (the two dots of a time stand in the middle of the digits, not on the line)
    let raise = if (own || round) && s.contains(':') { let m = f.font.glyph_metrics(Size::unscaled(), &f.loc); let mid = |c: char| f.font.charmap().map(c).and_then(|g| m.bounds(g)).map_or(0.0, |b| (b.y_min + b.y_max) / 2.0); (mid('0') - mid(':')).max(0.0) } else { 0.0 }; let digit = |i: usize| s.as_bytes().get(i).is_some_and(u8::is_ascii_digit);
    for (i, p) in b.glyph_infos().iter().zip(b.glyph_positions()) {
        let at = i.cluster as usize; let c = s.as_bytes().get(at).copied().unwrap_or(0);
        let (mut adv, mut dx) = (p.x_advance as f32, p.x_offset as f32);
        if wide > 0.0 && c.is_ascii_digit() { dx += (wide - adv) / 2.0; adv = wide; }
        out.push(Shaped { face: face_n, id: i.glyph_id, adv: adv * k + room, dx: dx * k, dy: (p.y_offset as f32 + if c == b':' && at > 0 && digit(at - 1) && digit(at + 1) { raise } else { 0.0 }) * k, at: off + at, ink, lev });
    }
    if lev & 1 == 1 { let mut v: Vec<Shaped> = out.drain(first..).collect(); while let Some(l) = v.last() { let at = l.at; let k = v.iter().rposition(|x| x.at != at).map_or(0, |k| k + 1); out.extend(v.drain(k..)); } }
}
fn shape(s: &str, off: usize, st: &Style, parts: &[Part], levels: &[unicode_bidi::Level]) -> Vec<Shaped> {
    let mut out = Vec::new(); let main = |w: u16, it: bool, one: bool| if st.face > 0 { (CLOCK + st.face as u16 - 1) << 5 | ((w.clamp(100, 900) - 100) as f32 * 31.0 / 800.0).round() as u16 } else { (if st.mono || one { MONO } else if st.round { ROUND } else { cut(st.size) }) << 5 | ((it as u16) << 4) | (w / 100).clamp(1, 9) - 1 };
    let part = |at: usize| parts.iter().find(|p| at < p.end).map_or((0, main(st.weight, st.italic, false)), |p| (p.ink, main(p.weight.unwrap_or(st.weight), p.italic || st.italic, p.mono)));
    let mut cur: Option<(usize, u8, u16, u8)> = None; let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let (ink, m) = part(off + i); let next = it.peek().map(|n| n.1); let l = levels.get(i).map_or(0, |l| l.number());
        if let Some(k) = SIGNS.iter().position(|s| s.0 == c) { if let Some(k) = cur.take() { shape_part(&s[k.0..i], off + k.0, k.2, k.1, k.3, st, &mut out); } out.push(Shaped { face: SIGN << 5, id: k as u32, adv: st.size * 1.36, dx: 0.0, dy: 0.0, at: off + i, ink, lev: l }); continue; }
        let f = match cur { Some(k) if sticks(c) || (c == ' ' && k.2 >> 5 != EMOJI) && k.2 & 31 == m & 31 => k.2, _ => pick(c, next, m) };
        match cur { Some(k) if (k.1, k.2) == (ink, f) && (k.3 == l || sticks(c)) => {} Some(k) => { shape_part(&s[k.0..i], off + k.0, k.2, k.1, k.3, st, &mut out); cur = Some((i, ink, f, l)); } None => cur = Some((i, ink, f, l)) }
    }
    if let Some(k) = cur { shape_part(&s[k.0..], off + k.0, k.2, k.1, k.3, st, &mut out); }
    out
}

/// Text ready to be drawn; asked for again, it is there already.
pub fn text(s: &str, st: &Style, lay: &Lay) -> Arc<Text> { rich(s, st, lay, &[]) }
pub fn rich(s: &str, st: &Style, lay: &Lay, parts: &[Part]) -> Arc<Text> {
    type Cache = HashMap<u64, (Arc<Text>, u32)>;
    static C: OnceLock<Mutex<(Cache, u32)>> = OnceLock::new();
    let mut h = crate::list::H(s.len() as u64); for c in s.as_bytes().chunks(8) { let mut b = [0u8; 8]; b[..c.len()].copy_from_slice(c); h.u(u64::from_le_bytes(b)); }
    h.f(st.size).u(st.weight as u64 | (st.mono as u64) << 16 | (st.italic as u64) << 17 | (st.digits as u64) << 18 | (lay.align as u64) << 20 | (lay.lines as u64) << 24).f(st.track).f(st.lead).f(lay.width);
    for p in parts { h.u(p.end as u64 | (p.ink as u64) << 40 | (p.italic as u64) << 48 | (p.mono as u64) << 49).u(p.weight.unwrap_or(0) as u64); }
    let m = C.get_or_init(Default::default);
    { let mut g = m.lock().unwrap(); g.1 += 1; let now = g.1; if let Some(t) = g.0.get_mut(&h.0) { if t.0.src.0 == s && t.0.st == *st && t.0.src.1 == *lay && t.0.src.2 == parts { t.1 = now; return t.0.clone(); } } }
    let t = Arc::new(make(s, st, lay, parts)); let mut g = m.lock().unwrap(); let now = g.1;
    if g.0.len() > 3000 { let mut a: Vec<u32> = g.0.values().map(|v| v.1).collect(); a.sort_unstable(); let mid = a[a.len() / 2]; g.0.retain(|_, v| v.1 > mid); }
    g.0.insert(h.0, (t.clone(), now)); t
}

/// Puts the letters of a line, given in the order of reading, where they stand
/// when some go from right to left. How wide it is comes back.
#[allow(clippy::too_many_arguments)]
fn turned(row: &[Shaped], dots: &[Shaped], s: &str, way: u8, to: usize, glyphs: &mut Vec<Glyph>, stops: &mut Vec<(u32, f32)>, mixed: &mut Vec<(u32, f32, f32)>) -> f32 {
    struct C<'a> { g: &'a [Shaped], lev: u8, w: f32, x: f32, dots: bool }
    let mut c: Vec<C> = vec![]; for (l, dots) in [(row, false), (dots, true)] { for g in l.chunk_by(|a, b| a.at == b.at) { c.push(C { g, lev: g[0].lev, w: g.iter().map(|g| g.adv).sum(), x: 0.0, dots }); } }
    // (blanks at the end belong to the way of the whole, and take no room)
    for c in c.iter_mut().rev() { if c.dots || !s[c.g[0].at..].starts_with([' ', '\t']) { break; } c.lev = way; c.w = 0.0; }
    let mut ord: Vec<usize> = (0..c.len()).collect(); for l in (1..=c.iter().map(|c| c.lev).max().unwrap_or(0)).rev() { for r in ord.chunk_by_mut(|a, b| (c[*a].lev >= l) == (c[*b].lev >= l)) { if c[r[0]].lev >= l { r.reverse(); } } }
    let mut x = 0.0; for i in ord { let c = &mut c[i]; c.x = x; let mut at = x; for q in c.g { glyphs.push(Glyph { face: q.face, id: q.id, x: at + q.dx, y: -q.dy, ink: q.ink }); at += q.adv; } x += c.w; }
    let mut end = 0.0; for c in c.iter().filter(|c| !c.dots) { let odd = c.lev & 1 == 1; stops.push((c.g[0].at as u32, if odd { c.x + c.w } else { c.x })); mixed.push((c.g[0].at as u32, c.x, c.x + c.w)); end = if odd { c.x } else { c.x + c.w }; }
    stops.push((to as u32, end)); x
}
fn make(s: &str, st: &Style, lay: &Lay, parts: &[Part]) -> Text {
    let lh = (st.size * st.lead).round(); let cap = if st.round && !st.mono { 0.70 } else { 0.73 }; let foot = lh / 2.0 + st.size * cap / 2.0;
    let max = if lay.width > 0.0 { lay.width + 0.02 + st.room().max(0.0) } else { f32::INFINITY }; // (the room after the last letter does not count)
    let (mut lines, mut glyphs, mut off, mut cut) = (Vec::<Line>::new(), Vec::new(), 0, false);
    let full = |n: usize| lay.lines != 0 && n >= lay.lines as usize;
    'all: for para in s.split('\n') {
        let bi = leftward(para).then(|| unicode_bidi::BidiInfo::new(para, None)); let way = bi.as_ref().and_then(|b| b.paragraphs.first()).map_or(0, |p| p.level.number());
        let g = shape(para, off, st, parts, bi.as_ref().map_or(&[], |b| &b.levels)); let end = off + para.len(); let mut i = 0;
        loop {
            // as many as fit; back to the last place where a line may break
            let (mut w, mut j, mut brk) = (0.0f32, i, None);
            while j < g.len() {
                let c = s[g[j].at..].chars().next().unwrap_or(' ');
                if w + g[j].adv > max && j > i && c != ' ' { break; }
                w += g[j].adv; j += 1;
                let last = j == g.len() || g[j].at != g[j - 1].at;
                if last && (matches!(c, ' ' | '-' | '/' | '\u{2013}' | '\u{2014}' | '?' | '&') || (c as u32) >= 0x2e80 && (c as u32) < 0xfb00) { brk = Some(j); }
            }
            if j < g.len() { if let Some(b) = brk.filter(|b| *b > i) { j = b; } }
            let last = full(lines.len() + 1); let over = last && (j < g.len() || end < s.len());
            let from = g.get(i).map_or(end, |g| g.at); let (mut to, mut x) = (g.get(j).map_or(end, |g| g.at), 0.0); let mut stops = Vec::with_capacity(j - i + 1);
            let start = glyphs.len(); let mut row = i..j;
            let dots = if over { cut = true; let mut d = shape("…", from, st, &[], &[]); for d in &mut d { d.lev = way; } let dw: f32 = d.iter().map(|d| d.adv).sum(); let mut k = i; let mut w = 0.0; let room = if lay.width > 0.0 { max } else { f32::INFINITY }; while k < g.len() && w + g[k].adv + dw <= room { w += g[k].adv; k += 1; } while k > i && s.as_bytes()[g[k - 1].at] == b' ' { k -= 1; } row = i..k; to = g.get(k).map_or(end, |g| g.at); d } else { vec![] };
            let mut mixed = vec![]; if bi.is_some() { x = turned(&g[row.clone()], &dots, s, way, to, &mut glyphs, &mut stops, &mut mixed); row = 0..0; }
            for q in g[row].iter().chain(dots.iter().filter(|_| bi.is_none())) {
                if stops.last().is_none_or(|l: &(u32, f32)| l.0 != q.at as u32) { stops.push((q.at as u32, x)); }
                glyphs.push(Glyph { face: q.face, id: q.id, x: x + q.dx, y: -q.dy, ink: q.ink }); x += q.adv;
            }
            if bi.is_none() { stops.push((to as u32, x)); }
            // (blanks at the end of a line do not count)
            let ink_w = { let t = s[from..to].trim_end_matches(' ').len() + from; if over || bi.is_some() { x } else { stops.iter().find(|p| p.0 as usize >= t).map_or(x, |p| p.1) } } - if x > 0.0 { st.room() } else { 0.0 };
            let y = lines.len() as f32 * lh; for g in &mut glyphs[start..] { g.y += y + foot; }
            lines.push(Line { start: from, end: to, x: 0.0, y, w: ink_w.max(0.0), base: y + foot, stops, mixed, right: way & 1 == 1 && lay.lines != 1 });
            if over { break 'all; }
            i = j; if i >= g.len() { break; }
        }
        off = end + 1;
        if full(lines.len()) { break; }
    }
    let w = lines.iter().fold(0.0f32, |a, l| a.max(l.w)); let room = if lay.width > 0.0 { lay.width } else { w };
    if lay.align != Align::Start || lines.iter().any(|l| l.right) { let mut n = 0; let mut last = 0.0; let ys: Vec<f32> = lines.iter().map(|l| l.y).collect();
        let shift: Vec<f32> = lines.iter().map(|l| match lay.align { Align::Center => (room - l.w) / 2.0, Align::Start if !l.right => 0.0, _ => room - l.w }).collect();
        for (l, d) in lines.iter_mut().zip(&shift) { l.x = *d; }
        for g in &mut glyphs { let line = ((g.y - foot + lh * 0.5) / lh).max(0.0) as usize; let line = line.min(ys.len() - 1); if line != n { n = line; } last = shift[line]; g.x += last; } let _ = last; }
    Text { w, h: lines.len() as f32 * lh, lines, glyphs, st: *st, lh, cut, runs: Mutex::new(vec![]), src: (s.into(), *lay, parts.to_vec()) }
}

impl Text {
    pub fn line_height(&self) -> f32 { self.lh }
    pub fn str(&self) -> &str { &self.src.0 }
    /// Place of the caret before this byte: x, y of the line, number of the line.
    pub fn caret(&self, at: usize) -> (f32, f32, usize) {
        let n = self.lines.iter().rposition(|l| l.start <= at).unwrap_or(0); let Some(l) = self.lines.get(n) else { return (0.0, 0.0, 0) };
        let x = match l.stops.iter().position(|s| s.0 as usize >= at) { Some(i) => l.stops[i].1, None => l.stops.last().map_or(0.0, |s| s.1) }; (l.x + x, l.y, n)
    }
    /// The byte nearest to this place.
    pub fn hit(&self, x: f32, y: f32) -> usize {
        let n = ((y / self.lh).max(0.0) as usize).min(self.lines.len().saturating_sub(1)); let Some(l) = self.lines.get(n) else { return 0 };
        let x = x - l.x; let mut best = (l.start, f32::MAX); for s in &l.stops { let d = (s.1 - x).abs(); if d < best.1 { best = (s.0 as usize, d); } }
        // (the end of a line that was broken is the start of the next)
        if n + 1 < self.lines.len() && best.0 == self.lines[n + 1].start && self.src.0.as_bytes().get(best.0.wrapping_sub(1)) == Some(&b' ') { best.0 -= 1; }
        best.0
    }
    /// What is marked between two bytes, one area for each line.
    pub fn marks(&self, a: usize, b: usize) -> Vec<Rect> {
        self.lines.iter().filter(|l| l.start <= b && l.end >= a && a < b).flat_map(|l| {
            // (letters that follow each other may stand apart, so each run has its own area)
            if !l.mixed.is_empty() { let mut v: Vec<(f32, f32)> = l.mixed.iter().filter(|m| (a..b).contains(&(m.0 as usize)) && m.2 > m.1).map(|m| (m.1, m.2)).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut o: Vec<(f32, f32)> = vec![]; for m in v { match o.last_mut() { Some(k) if m.0 - k.1 < 0.1 => k.1 = m.1, _ => o.push(m) } } return o.into_iter().map(|m| rect(l.x + m.0, l.y, m.1 - m.0, self.lh)).collect::<Vec<_>>(); }
            let x = |at: usize| l.stops.iter().find(|s| s.0 as usize >= at).or(l.stops.last()).map_or(0.0, |s| s.1);
            let (x0, mut x1) = (x(a.max(l.start)), x(b.min(l.end))); if b > l.end { x1 += self.st.size * 0.3; }
            (x1 > x0).then(|| rect(l.x + x0, l.y, x1 - x0, self.lh)).into_iter().collect()
        }).collect()
    }
    /// The pictures of the letters for this size and place.
    pub fn run(&self, s: f32, x: f32, y: f32, fluid: bool) -> (Arc<Run>, i32, i32) {
        // (always the nearest quarter of a pixel, never just the one before)
        let s = (s * 256.0).round() / 256.0; let four = |v: f32| { let t = (v * 4.0).round(); let p = (t / 4.0).floor(); (p, t - p * 4.0) };
        let (px, fx) = four(x); let (py, fy) = if fluid { four(y) } else { (y.round(), 0.0) };
        let key = [s.to_bits(), fx as u32, fy as u32 | (fluid as u32) << 8]; let mut g = self.runs.lock().unwrap();
        if let Some(r) = g.iter().find(|r| r.0 == key) { return (r.1.clone(), px as i32, py as i32); }
        let mut out = Vec::with_capacity(self.glyphs.len()); let mut b = IRect::default(); let size = self.st.size * s;
        for q in &self.glyphs {
            let (gx, gy) = (q.x * s + fx / 4.0, q.y * s + fy / 4.0); let ((ix, ux), (iy, uy)) = (four(gx), if fluid { four(gy) } else { (gy.round(), 0.0) }); let sub = (ux as u8, uy as u8);
            let Some((m, pic)) = glyph(q.face, q.id, size, sub) else { continue }; if m.w == 0 { continue; }
            b = b.or(&m.rect().shift(ix as i32, iy as i32)); out.push(G { x: ix as i32, y: iy as i32, m, pic, ink: q.ink });
        }
        let r = Arc::new(Run { id: new_id(), glyphs: out, b }); if g.len() >= 6 { g.remove(0); } g.push((key, r.clone())); (r, px as i32, py as i32)
    }
}

type Pic = (Arc<Mask>, Option<Arc<Image>>);
fn glyph(face: u16, id: u32, size: f32, sub: (u8, u8)) -> Option<Pic> {
    static C: OnceLock<Mutex<HashMap<(u16, u32, u32, u8, u8), Pic>>> = OnceLock::new();
    if face == SIGN << 5 { let m = crate::symbol::mask(SIGNS[id as usize].1, size * 1.3, (0, 0))?; let mut a = (*m.1).clone(); a.y -= (size * 1.0).round() as i32; a.x -= (size * 0.06).round() as i32; return Some((Arc::new(a), None)); }
    let size = (size * 16.0).round() / 16.0; let f = get(face)?; let sub = if f.color { (0, 0) } else { sub };
    let key = (face, id, size.to_bits(), sub.0, sub.1); let m = C.get_or_init(Default::default);
    if let Some(p) = m.lock().unwrap().get(&key) { return Some(p.clone()); }
    let p = if f.color { color_glyph(f, id, size) } else {
        let mut p = Pen(Path::new()); let _ = f.font.outline_glyphs().get(GlyphId::new(id))?.draw(DrawSettings::unhinted(Size::new(size), &f.loc), &mut p);
        let x = Xf { a: 1.0, b: 0.0, c: if f.slant { 0.2 } else { 0.0 }, d: -1.0, e: sub.0 as f32 / 4.0, f: sub.1 as f32 / 4.0 }; { let l = p.0.map(&x); let m = l.fill(); (Arc::new(if f.fat > 0.0 { over(m, l.stroke(f.fat * size, 1.0).fill()) } else { m }), None) }
    };
    let mut g = m.lock().unwrap(); if g.len() > 12000 { g.clear(); } g.insert(key, p.clone()); Some(p)
}
/// Both together: where either is, there it is.
fn over(a: Mask, b: Mask) -> Mask {
    if a.w == 0 || b.w == 0 { return if a.w == 0 { b } else { a }; } let r = a.rect().or(&b.rect()); let (w, h) = (r.x1 - r.x0, r.y1 - r.y0); let mut o = vec![0u8; (w * h) as usize];
    for m in [&a, &b] { for y in 0..m.h { let from = (y * m.w) as usize; let to = ((m.y - r.y0 + y) * w + m.x - r.x0) as usize; for (d, s) in o[to..to + m.w as usize].iter_mut().zip(&m.a[from..from + m.w as usize]) { *d = (*d).max(*s); } } }
    Mask { x: r.x0, y: r.y0, w, h, a: o }
}
/// The outlines of a clock's letters, one behind the other, in dots (the top of the digits is 0), and how high a digit is. True: it is the double dot.
pub(crate) fn outlines(s: &str, face: u8, weight: u16, px: f32) -> (f32, Vec<(Path, bool)>) {
    let n = (CLOCK + face.max(1) as u16 - 1) << 5 | ((weight.clamp(100, 900) - 100) as f32 * 31.0 / 800.0).round() as u16; let Some(f) = get(n) else { return (px * 0.7, vec![]) }; let size = Size::new(px); let all = f.font.outline_glyphs(); let map = f.font.charmap(); let wide = f.font.glyph_metrics(size, &f.loc);
    let one = |ch: char| { let g = map.map(ch)?; let mut p = Pen(Path::new()); let _ = all.get(g)?.draw(DrawSettings::unhinted(size, &f.loc), &mut p); Some((p.0, wide.advance_width(g).unwrap_or(px * 0.5))) };
    let cap = one('1').map_or(px * 0.7, |p| -p.0.map(&Xf { a: 1.0, b: 0.0, c: 0.0, d: -1.0, e: 0.0, f: 0.0 }).bounds().y); let mut x = 0.0; let mut o = vec![]; for ch in s.chars() { let Some((p, w)) = one(ch) else { continue }; o.push((p.map(&Xf { a: 1.0, b: 0.0, c: 0.0, d: -1.0, e: x, f: cap }), ch == ':')); x += w - px * 0.015; }
    // (it begins where the first one begins)
    let left = o.iter().map(|p| p.0.bounds()).filter(|b| b.w > 0.0).fold(f32::MAX, |a, b| a.min(b.x)); if left < f32::MAX { for p in &mut o { p.0 = p.0.map(&Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: -left, f: 0.0 }); } } (cap, o)
}
struct Pen(Path);
impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.0.go(x, y); }
    fn line_to(&mut self, x: f32, y: f32) { self.0.line(x, y); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0.quad(a, b, x, y); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.0.cubic(a, b, c, d, x, y); }
    fn close(&mut self) { self.0.close(); }
}

/// Letters with colours of their own: painted in layers, as the font says.
struct Painter<'a> { f: &'a Face, w: i32, h: i32, xf: Vec<Xf>, clip: Vec<Option<Vec<u8>>>, layers: Vec<Vec<[f32; 4]>> }
fn color_glyph(f: &Face, id: u32, size: f32) -> Pic {
    let (w, h) = ((size * 1.4).ceil() as i32 + 2, (size * 1.4).ceil() as i32 + 2); let base = (size * 1.05).ceil(); let k = size / f.upem;
    let mut p = Painter { f, w, h, xf: vec![Xf { a: k, b: 0.0, c: 0.0, d: -k, e: 1.0, f: base }], clip: vec![None], layers: vec![vec![[0.0; 4]; (w * h) as usize]] };
    if let Some(g) = f.font.color_glyphs().get(GlyphId::new(id)) { let _ = g.paint(&f.loc, &mut p); }
    let px: Vec<u32> = p.layers[0].iter().map(|c| { let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; q(c[3]) << 24 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2]) }).collect();
    (Arc::new(Mask { x: -1, y: -base as i32, w, h, a: vec![] }), Some(Image::from(w, h, px)))
}
impl Painter<'_> {
    fn top(&self) -> Xf { *self.xf.last().unwrap() }
    fn clip_path(&mut self, p: Path) {
        let m = p.map(&self.top()).fill_in(Some(irect(0, 0, self.w, self.h))); let mut a = vec![0u8; (self.w * self.h) as usize]; let old = self.clip.last().unwrap();
        for y in 0..m.h { for x in 0..m.w { let (i, v) = (((y + m.y) * self.w + x + m.x) as usize, m.a[(y * m.w + x) as usize]); a[i] = match old { Some(o) => (o[i] as u32 * v as u32 / 255) as u8, None => v }; } }
        self.clip.push(Some(a));
    }
    fn color(&self, i: u16, alpha: f32) -> [f32; 4] {
        if i == 0xffff { return [0.0, 0.0, 0.0, alpha]; }
        let all = self.f.font.color_palettes(); let p = all.get(0); let c = p.as_ref().and_then(|p| p.colors().get(i as usize).copied()); c.map_or([0.0; 4], |c| [c.red as f32 / 255.0, c.green as f32 / 255.0, c.blue as f32 / 255.0, c.alpha as f32 / 255.0 * alpha])
    }
    fn stops(&self, s: &[ColorStop]) -> Vec<(f32, [f32; 4])> { let mut v: Vec<_> = s.iter().map(|s| (s.offset, self.color(s.palette_index, s.alpha))).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); v }
    fn paint(&mut self, f: impl Fn(f32, f32) -> Option<[f32; 4]>) {
        let Some(b) = self.top().back() else { return }; let clip = self.clip.last().unwrap(); let l = self.layers.last_mut().unwrap();
        for y in 0..self.h { for x in 0..self.w {
            let i = (y * self.w + x) as usize; let q = clip.as_ref().map_or(1.0, |c| c[i] as f32 / 255.0); if q == 0.0 { continue; }
            let (u, v) = b.at(x as f32 + 0.5, y as f32 + 0.5); let Some(c) = f(u, v) else { continue }; let a = c[3] * q;
            let d = &mut l[i]; for k in 0..3 { d[k] = c[k] * a + d[k] * (1.0 - a); } d[3] = a + d[3] * (1.0 - a);
        } }
    }
}
fn along(s: &[(f32, [f32; 4])], t: f32, e: Extend) -> [f32; 4] {
    let (a, b) = (s[0].0, s[s.len() - 1].0); let t = match e { Extend::Repeat if b > a => a + (t - a).rem_euclid(b - a), Extend::Reflect if b > a => { let q = (t - a).rem_euclid(2.0 * (b - a)); a + if q > b - a { 2.0 * (b - a) - q } else { q } } _ => t };
    if t <= a { return s[0].1; }
    for w in s.windows(2) { if t <= w[1].0 { let k = (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6); return std::array::from_fn(|i| w[0].1[i] + (w[1].1[i] - w[0].1[i]) * k); } }
    s[s.len() - 1].1
}
impl ColorPainter for Painter<'_> {
    fn push_transform(&mut self, t: Transform) { let m = self.top().then(&Xf { a: t.xx, b: t.yx, c: t.xy, d: t.yy, e: t.dx, f: t.dy }); self.xf.push(m); }
    fn pop_transform(&mut self) { self.xf.pop(); }
    fn push_clip_glyph(&mut self, g: GlyphId) { let mut p = Pen(Path::new()); if let Some(o) = self.f.font.outline_glyphs().get(g) { let _ = o.draw(DrawSettings::unhinted(Size::unscaled(), &self.f.loc), &mut p); } self.clip_path(p.0); }
    fn push_clip_box(&mut self, b: BoundingBox<f32>) { let mut p = Path::new(); p.go(b.x_min, b.y_min).line(b.x_max, b.y_min).line(b.x_max, b.y_max).line(b.x_min, b.y_max).close(); self.clip_path(p); }
    fn pop_clip(&mut self) { self.clip.pop(); }
    fn fill(&mut self, b: Brush<'_>) {
        match b {
            Brush::Solid { palette_index, alpha } => { let c = self.color(palette_index, alpha); self.paint(|_, _| Some(c)); }
            Brush::LinearGradient { p0, p1, color_stops, extend } => { let s = self.stops(color_stops); if s.is_empty() { return; } let (dx, dy) = (p1.x - p0.x, p1.y - p0.y); let l = (dx * dx + dy * dy).max(1e-9); self.paint(|x, y| Some(along(&s, ((x - p0.x) * dx + (y - p0.y) * dy) / l, extend))); }
            Brush::RadialGradient { c0, r0, c1, r1, color_stops, extend } => {
                let s = self.stops(color_stops); if s.is_empty() { return; } let (cx, cy, dr) = (c1.x - c0.x, c1.y - c0.y, r1 - r0); let a = cx * cx + cy * cy - dr * dr;
                self.paint(|x, y| {
                    // the largest circle between the two that goes through the point
                    let (px, py) = (x - c0.x, y - c0.y); let b = px * cx + py * cy + r0 * dr; let c = px * px + py * py - r0 * r0;
                    let t = if a.abs() < 1e-6 { if b.abs() < 1e-9 { return None; } c / (2.0 * b) } else { let q = b * b - a * c; if q < 0.0 { return None; } let q = q.sqrt(); let (t0, t1) = ((b + q) / a, (b - q) / a); let (hi, lo) = (t0.max(t1), t0.min(t1)); if r0 + hi * dr >= 0.0 { hi } else { lo } };
                    if r0 + t * dr < 0.0 { return None; } Some(along(&s, t, extend))
                });
            }
            Brush::SweepGradient { c0, start_angle, end_angle, color_stops, extend } => { let s = self.stops(color_stops); if s.is_empty() { return; } self.paint(|x, y| { let a = (y - c0.y).atan2(x - c0.x).to_degrees().rem_euclid(360.0); Some(along(&s, (a - start_angle) / (end_angle - start_angle), extend)) }); }
        }
    }
    fn push_layer(&mut self, _: CompositeMode) { self.layers.push(vec![[0.0; 4]; (self.w * self.h) as usize]); }
    fn pop_layer_with_mode(&mut self, m: CompositeMode) {
        let s = self.layers.pop().unwrap(); let d = self.layers.last_mut().unwrap();
        for (d, s) in d.iter_mut().zip(&s) { for k in 0..4 { d[k] = match m { CompositeMode::SrcIn => s[k] * d[3], CompositeMode::DestIn => d[k] * s[3], CompositeMode::SrcOut => s[k] * (1.0 - d[3]), CompositeMode::DestOut => d[k] * (1.0 - s[3]), CompositeMode::Src => s[k], CompositeMode::Plus => (d[k] + s[k]).min(1.0), CompositeMode::Multiply => s[k] * d[k] + s[k] * (1.0 - d[3]) + d[k] * (1.0 - s[3]), CompositeMode::Screen => s[k] + d[k] - s[k] * d[k], _ => s[k] + d[k] * (1.0 - s[3]) }; } }
    }
}
#[cfg(test)]
mod tests { use super::*;
    /// A text that gets exactly the room it asked for stays as it is: one line, no dots.
    #[test] fn a_text_fits_in_its_own_width() { for w in ["15", "Partly cloudy", "Favourites", "W", "Everyone nearby"] { for z in 16..90 { for (weight, track) in [(400, 0.0), (600, 0.0), (500, 0.03), (700, -0.02)] {
        let st = Style { track, ..Style::new(z as f32 / 2.0, weight) }; let a = text(w, &st, &Lay::default()); for lines in [0, 1] { let b = text(w, &st, &Lay { width: a.w, lines, ..Default::default() }); assert_eq!((b.lines.len(), b.cut), (1, false), "{w} at {}", st.size); }
    } } } }
    /// The same sign is drawn otherwise for those who read Japanese, Korean or Chinese.
    #[test] fn signs_by_their_language() { if !more().iter().any(|f| all_signs(f)) { return; } let of = |l: &str| { signs_of(l); pick('直', None, UI << 5 | 3) }; let v = [of("ja"), of("ko"), of("zh"), of("it")]; signs_of(""); assert_eq!(v[0], v[3]); assert!(v[0] != v[1] && v[1] != v[2] && v[0] != v[2]);
        let id = |n: u16| get(n).unwrap().font.charmap().map('直').unwrap(); assert!(id(v[0]) != id(v[2])); assert_eq!(pick('a', None, UI << 5 | 3), UI << 5 | 3); }
}
