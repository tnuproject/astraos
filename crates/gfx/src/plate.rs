//! One shape for every icon. Programs that were not made for astraOS come with
//! icons of all forms; each is laid on a base with the outline of ours, white
//! or, where the icon itself is light, black. "plate:PICTURE" always does so,
//! "shape:PICTURE" only if the picture does not have the outline already; one that
//! is a full square is cut to it.
use crate::image::{sample, Image};
use std::sync::Arc;

/// The corner of our icons, and how much of the base an icon takes.
const CORNER: f32 = 0.346;
const ROOM: f32 = 0.70;
const WHITE: u32 = 0xffff_ffff;
const BLACK: u32 = 0xff1a_1a1a;

/// How much of the point (0 to 1) lies inside the outline.
fn inside(x: f32, y: f32, n: f32) -> f32 { let r = CORNER * n; let q = |v: f32| ((v - n / 2.0).abs() - (n / 2.0 - r)).max(0.0); let (a, b) = (q(x), q(y)); (r - (a * a + b * b).sqrt() + 0.5).clamp(0.0, 1.0) }
/// Has it our outline already? The corners are empty, the sides reach the edge.
fn fits(i: &Image) -> bool {
    if (i.w - i.h).abs() > i.w / 50 || i.w < 32 { return false; } let a = |x: f32, y: f32| (sample(i.px(), i.w, i.h, x * (i.w - 1) as f32, y * (i.h - 1) as f32) >> 24) as f32 / 255.0;
    [(0.5, 0.012), (0.5, 0.988), (0.012, 0.5), (0.988, 0.5), (0.15, 0.15), (0.85, 0.15), (0.15, 0.85), (0.85, 0.85)].iter().all(|p| a(p.0, p.1) > 0.9) && [(0.05, 0.05), (0.95, 0.05), (0.05, 0.95), (0.95, 0.95)].iter().all(|p| a(p.0, p.1) < 0.1)
}
/// A square that is covered up to its corners, as the icons of shops are: it brings its own ground.
fn full(i: &Image) -> bool { if (i.w - i.h).abs() > i.w / 50 || i.w < 32 { return false; } [0.02, 0.5, 0.98].iter().all(|y| [0.02, 0.5, 0.98].iter().all(|x| sample(i.px(), i.w, i.h, x * (i.w - 1) as f32, y * (i.h - 1) as f32) >> 24 > 250)) }
/// The part of a picture where something is: x, y, width, height.
fn filled(i: &Image) -> Option<(i32, i32, i32, i32)> { let (mut x0, mut y0, mut x1, mut y1) = (i.w, i.h, -1, -1); for (k, p) in i.px().iter().enumerate() { if p >> 24 > 24 { let (x, y) = (k as i32 % i.w, k as i32 / i.w); x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } (x1 >= x0 && y1 >= y0).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1)) }
/// Would it get lost on white? A light outline would; a light tile with
/// something on it would not.
fn light(i: &Image, b: (i32, i32, i32, i32)) -> bool {
    let at = |x: i32, y: i32| if x < b.0 || y < b.1 || x >= b.0 + b.2 || y >= b.1 + b.3 { 0 } else { i.px()[(y * i.w + x) as usize] }; let near = (b.2.max(b.3) / 40).max(1); let (mut all, mut pale, mut rim, mut rim_pale) = (0u32, 0u32, 0u32, 0u32);
    for y in b.1..b.1 + b.3 { for x in b.0..b.0 + b.2 { let p = at(x, y); let a = p >> 24; if a < 128 { continue; } let c = |s: u32| ((p >> s & 255) * 255 / a).min(255) as f32 / 255.0; let (r, g, l) = (c(16), c(8), c(0)); let lum = 0.2126 * r + 0.7152 * g + 0.0722 * l; let white = lum > 0.8 && r.max(g).max(l) - r.min(g).min(l) < 0.22; all += 1; pale += white as u32; if [(near, 0), (-near, 0), (0, near), (0, -near)].iter().any(|d| at(x + d.0, y + d.1) >> 24 < 128) { rim += 1; rim_pale += white as u32; } } }
    if all == 0 { return false; } let tile = all as f32 / (b.2 * b.3) as f32 > 0.9; let left = 1.0 - pale as f32 / all as f32; left < 0.1 || !tile && rim_pale as f32 / rim.max(1) as f32 > 0.6
}
/// "glow:PICTURE": the colours of an icon as soft light, for a large surface behind it. White, black and grey count little.
pub fn glow(i: &Image) -> Arc<Image> {
    const G: usize = 4; const N: i32 = 72; let mut s = [[0.0f32; 4]; G * G]; let px = i.px(); let step = (i.w.max(i.h) / 96).max(1);
    for y in (0..i.h).step_by(step as usize) { for x in (0..i.w).step_by(step as usize) { let p = px[(y * i.w + x) as usize]; let a = (p >> 24) as f32 / 255.0; if a < 0.5 { continue; } let c = [16u32, 8, 0].map(|k| ((p >> k & 255) as f32 / 255.0 / a).min(1.0)); let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let w = 0.015 + (hi - lo) * (hi - lo); let q = &mut s[(y as usize * G / i.h as usize) * G + x as usize * G / i.w as usize]; for k in 0..3 { q[k] += c[k] * w; } q[3] += w; } }
    let all = s.iter().fold([0.0f32; 4], |o, c| [o[0] + c[0], o[1] + c[1], o[2] + c[2], o[3] + c[3]]); let mid = if all[3] > 0.0 { [all[0] / all[3], all[1] / all[3], all[2] / all[3]] } else { [0.3; 3] };
    // (each corner a little like the whole; never so light that white words are lost on it)
    let cell = s.map(|c| { let w = c[3] / (c[3] + all[3] / 24.0 + 1e-6); let mut o = [0.0f32; 3]; for k in 0..3 { o[k] = mid[k] + if c[3] > 0.0 { (c[k] / c[3] - mid[k]) * w * 0.85 } else { 0.0 }; } let l = o[0] * 0.3 + o[1] * 0.59 + o[2] * 0.11; for x in &mut o { *x = (l + (*x - l) * 0.94).clamp(0.0, 1.0); } let l = o[0] * 0.3 + o[1] * 0.59 + o[2] * 0.11; let most = 0.40 + 0.10 * (1.0 - (o[0].max(o[1]).max(o[2]) - o[0].min(o[1]).min(o[2]))); if l > most { for x in &mut o { *x *= most / l; } } o });
    let ease = |t: f32| t * t * (3.0 - 2.0 * t); let mut v = Vec::with_capacity((N * N) as usize); for y in 0..N { for x in 0..N {
        let at = |v: i32| { let f = v as f32 / (N - 1) as f32 * (G - 1) as f32; let i = (f as usize).min(G - 2); (i, ease(f - i as f32)) }; let ((cx, fx), (cy, fy)) = (at(x), at(y)); let fall = 1.12 - 0.42 * y as f32 / N as f32;
        let mut p = 0xff00_0000u32; for k in 0..3 { let m = |a: f32, b: f32, t: f32| a + (b - a) * t; let c = m(m(cell[cy * G + cx][k], cell[cy * G + cx + 1][k], fx), m(cell[(cy + 1) * G + cx][k], cell[(cy + 1) * G + cx + 1][k], fx), fy); p |= ((c * fall).clamp(0.0, 1.0) * 255.0 + 0.5) as u32 >> 0 << (16 - 8 * k); } v.push(p);
    } }
    Image::from(N, N, v)
}
/// `size`: how many dots the sides will have.
pub fn plate(i: &Arc<Image>, always: bool, size: i32) -> Arc<Image> {
    if !always && fits(i) { return i.clone(); } let whole = !always && full(i); let n = size as f32; let Some(b) = filled(i) else { return i.clone() }; let base = if light(i, b) { BLACK } else { WHITE };
    let k = n * if whole { 1.0 } else { ROOM } / b.2.max(b.3) as f32; let (w, h) = (b.2 as f32 * k, b.3 as f32 * k); let (ox, oy) = ((n - w) / 2.0, (n - h) / 2.0); let l = i.level(k); let (sx, sy) = (l.w as f32 / i.w as f32, l.h as f32 / i.h as f32); let mut px = vec![0u32; (size * size) as usize];
    for y in 0..size { for x in 0..size {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5); let m = inside(fx, fy, n); if m <= 0.0 { continue; } let mut c = base;
        if fx > ox - 1.0 && fy > oy - 1.0 && fx < ox + w + 1.0 && fy < oy + h + 1.0 { let (u, v) = ((fx - ox) / k + b.0 as f32, (fy - oy) / k + b.1 as f32); if u >= 0.0 && v >= 0.0 && u <= i.w as f32 && v <= i.h as f32 { let p = sample(l.px(), l.w, l.h, u * sx - 0.5, v * sy - 0.5); let q = 255 - (p >> 24); let mix = |s: u32| ((p >> s & 255) + ((base >> s & 255) * q + 127) / 255).min(255) << s; c = 0xff00_0000 | mix(16) | mix(8) | mix(0); } }
        px[(y * size + x) as usize] = if m >= 1.0 { c } else { let f = |s: u32| (((c >> s & 255) as f32 * m).round() as u32) << s; f(24) | f(16) | f(8) | f(0) };
    } } Image::from(size, size, px)
}

/// What the icons wear: their own colours, dark ones, glass, or one colour for all.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Dress { #[default] Own, Dark, /// glass; true: on a bright desktop
    Clear(bool), /// 0xrrggbb
    Tint(u32) }
type C = [f32; 3];
fn lum(c: C) -> f32 { 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] }
fn mix(a: C, b: C, t: f32) -> C { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }
fn step(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// 1: a grey; 0: a colour.
fn grey(c: C) -> f32 { 1.0 - step(0.10, 0.42, c.iter().fold(0.0f32, |a, b| a.max(*b)) - c.iter().fold(1.0f32, |a, b| a.min(*b))) }
/// The same icon in other clothes. Its ground is what lies along the sides; what
/// differs from it is the sign. Icons without our outline (folders, documents)
/// stay as they are.
pub fn dress(i: &Arc<Image>, d: Dress) -> Arc<Image> {
    if d == Dress::Own || !fits(i) { return i.clone(); } let (w, h) = (i.w as usize, i.h as usize); let n = w as f32; let px = i.px();
    let un = |p: u32| -> C { let a = (p >> 24).max(1) as f32; [16, 8, 0].map(|s| ((p >> s & 255) as f32 / a).min(1.0)) }; let inner = (w / 14).max(1);
    // the ground at the left and at the right of every line
    let sides: Vec<Option<(C, C)>> = (0..h).map(|y| { let r = &px[y * w..(y + 1) * w]; let a = r.iter().position(|p| p >> 24 > 250)?; let b = r.iter().rposition(|p| p >> 24 > 250)?; (b > a + 4 * inner).then(|| (un(r[a + inner]), un(r[b - inner]))) }).collect(); let Some(first) = sides.iter().flatten().next().copied() else { return i.clone() }; let mut last = first; let sides: Vec<(C, C)> = sides.into_iter().map(|s| { if let Some(s) = s { last = s; } last }).collect();
    let far = |a: C, b: C| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max); let plain = sides.iter().map(|s| far(s.0, s.1)).sum::<f32>() / (h as f32) < 0.16 && far(sides[h / 8].0, sides[h * 7 / 8].0) < 0.55;
    let hex = |v: u32| -> C { [16, 8, 0].map(|s| (v >> s & 255) as f32 / 255.0) }; let one = if let Dress::Tint(c) = d { hex(c) } else { [1.0; 3] }; let mut out = vec![0u32; w * h];
    for y in 0..h { let v = y as f32 / h as f32; let (l, r) = sides[y]; for x in 0..w {
        let p = px[y * w + x]; if p >> 24 == 0 { continue; } let a = (p >> 24) as f32 / 255.0; let c = un(p); let g = mix(l, r, x as f32 / n); let gl = lum(g); let (t, sign) = if plain { let q = step(0.05, 0.34, far(c, g)); (q, c) } else { (step(0.12, 0.85, lum(c)), c) };
        let (c, k) = match d {
            Dress::Dark => { let base = mix(hex(0x313136), hex(0x141416), v); let c = if !plain { mix([0.05; 3], c, 0.86) } else if gl < 0.16 { c } else {
                    // a white sign takes the colour of its ground; dark letters on white turn white
                    let s = if gl > 0.8 { mix(sign, [1.0 - lum(sign) * 0.8; 3], grey(sign) * (1.0 - step(0.4, 0.6, lum(sign)))) } else { let q = (0.62 / gl.max(0.12)).clamp(1.0, 1.7); mix(mix(sign, [1.0; 3], 0.06), mix(g.map(|v| (v * q).min(1.0)), [1.0; 3], 0.12 + 0.2 * lum(sign)), grey(sign) * step(gl, gl + 0.12, lum(sign))) }; mix(base, s, t) }; (c, 1.0) }
            Dress::Clear(day) => { let rim = 1.0 - inside(x as f32 + 0.5, y as f32 + 0.5, n).min(edge(x as f32 + 0.5, y as f32 + 0.5, n) / (n * 0.013)).clamp(0.0, 1.0); let s = if plain { t * (0.62 + 0.38 * far(sign, g)) } else { t };
                if day { let k = 0.42 - 0.10 * v + 0.38 * rim * (1.0 - v * 0.5); let s = 0.78 * s; let a = s + k * (1.0 - s); (mix([1.0; 3], [0.13, 0.13, 0.16], s / a), a) } else { ([1.0; 3], (0.20 - 0.09 * v + 0.34 * rim * (1.0 - v * 0.6)).max(0.0).max(0.97 * s)) } }
            _ => { let base = mix(mix([0.10; 3], one, 0.16), mix([0.045; 3], one, 0.07), v); let s = if plain { mix(one, [1.0; 3], 0.10 + 0.28 * (if gl > 0.8 { 1.0 - lum(sign) } else { lum(sign) })) } else { mix(one, [1.0; 3], 0.3 * lum(sign)) }; (mix(base, s, t), 1.0) }
        };
        let k = k * a; let q = |v: f32| (v * k * 255.0).round().clamp(0.0, 255.0) as u32; out[y * w + x] = ((k * 255.0).round() as u32) << 24 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2]);
    } } Image::from(i.w, i.h, out)
}
/// How far inside the outline a point is.
fn edge(x: f32, y: f32, n: f32) -> f32 { let r = CORNER * n; let q = |v: f32| ((v - n / 2.0).abs() - (n / 2.0 - r)).max(0.0); let (a, b) = (q(x), q(y)); let near = (n / 2.0 - (x - n / 2.0).abs()).min(n / 2.0 - (y - n / 2.0).abs()); if a > 0.0 && b > 0.0 { r - (a * a + b * b).sqrt() } else { near } }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn other_clothes() {
        let i = plate(&disc(0xff00_80ff), true, 512); assert!(Arc::ptr_eq(&dress(&i, Dress::Own), &i)); let mid = |i: &Image| i.px()[256 * 512 + 256]; let side = |i: &Image| i.px()[256 * 512 + 30]; let r = |p: u32, s: u32| p >> s & 255;
        let d = dress(&i, Dress::Dark); assert!(r(side(&d), 8) < 60 && r(mid(&d), 0) > 230, "{:x} {:x}", side(&d), mid(&d)); let c = dress(&i, Dress::Clear(false)); assert!(side(&c) >> 24 < 70 && mid(&c) >> 24 > 200); let c = dress(&i, Dress::Clear(true)); assert!(side(&c) >> 24 < 130 && r(mid(&c), 8) < 90 && mid(&c) >> 24 > 180); let t = dress(&i, Dress::Tint(0xff0084)); assert!(r(mid(&t), 16) > 230 && r(mid(&t), 8) < 140 && r(side(&t), 16) < 70); let f = disc(0xff00_80ff); assert!(Arc::ptr_eq(&dress(&f, Dress::Dark), &f));
    }
    fn disc(c: u32) -> Arc<Image> { Image::from(100, 100, (0..10000).map(|k| { let (x, y) = ((k % 100) as f32 - 50.0, (k / 100) as f32 - 50.0); if x * x + y * y < 1600.0 { c } else { 0 } }).collect()) }
    #[test] fn a_dark_icon_lies_on_white() { let p = plate(&disc(0xff20_4060), true, 512); assert_eq!((p.w, p.h), (512, 512)); assert_eq!(p.px()[256 * 512 + 20], WHITE); assert_eq!(p.px()[256 * 512 + 256], 0xff20_4060); }
    #[test] fn a_full_square_is_cut() { let i = Image::from(128, 128, vec![0xff20_4060; 128 * 128]); let p = plate(&i, false, 512); assert!(fits(&p) && p.px()[256 * 512 + 20] == 0xff20_4060); assert_eq!(plate(&i, true, 512).px()[256 * 512 + 20], WHITE); }
    #[test] fn a_light_icon_lies_on_black() { let p = plate(&disc(0xffff_ffff), true, 512); assert_eq!(p.px()[256 * 512 + 20], BLACK); assert_eq!(p.px()[256 * 512 + 256], WHITE); }
    #[test] fn it_has_the_outline_of_ours() { let p = plate(&disc(0xff00_80ff), true, 512); assert_eq!(p.px()[0], 0); assert!(fits(&p)); assert!(!fits(&disc(0xff00_80ff))); assert!(Arc::ptr_eq(&plate(&p, false, 512), &p)); assert!(!Arc::ptr_eq(&plate(&p, true, 512), &p)); }
}
