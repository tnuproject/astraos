//! QR codes (ISO 18004): bytes, correction level M, as large as it needs.
//! The same as on our web pages.
const ECC: [usize; 41] = [0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28];
const BLK: [usize; 41] = [0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49];
fn mul(a: u8, b: u8) -> u8 { let (mut a, mut b, mut r) = (a as u16, b, 0u16); while b != 0 { if b & 1 != 0 { r ^= a; } a <<= 1; if a & 256 != 0 { a ^= 0x11d; } b >>= 1; } r as u8 }
fn raw(v: usize) -> usize { let mut r = (16 * v + 128) * v + 64; if v > 1 { let n = v / 7 + 2; r -= (25 * n - 10) * n - 55; if v > 6 { r -= 36; } } r }
fn spots(v: usize) -> Vec<usize> { if v < 2 { return vec![]; } let n = v / 7 + 2; let st = if v == 32 { 26 } else { (v * 4 + 4).div_ceil(n * 2 - 2) * 2 }; let mut o: Vec<usize> = (0..n - 1).map(|i| v * 4 + 10 - i * st).collect(); o.push(6); o.reverse(); o }
fn rest(d: &[u8], n: usize) -> Vec<u8> { let mut g = vec![1u8]; let mut e = 1u8; for _ in 0..n { let mut o = vec![0; g.len() + 1]; for (j, c) in g.iter().enumerate() { o[j] ^= c; o[j + 1] ^= mul(*c, e); } g = o; e = mul(e, 2); } let mut r = vec![0u8; n]; for b in d { let f = b ^ r.remove(0); r.push(0); for i in 0..n { r[i] ^= mul(g[i + 1], f); } } r }
struct M { n: usize, m: Vec<bool>, f: Vec<bool> }
impl M {
    fn set(&mut self, x: isize, y: isize, on: bool) { let n = self.n as isize; if x >= 0 && y >= 0 && x < n && y < n { let i = (y * n + x) as usize; self.m[i] = on; self.f[i] = true; } }
    fn at(&self, x: usize, y: usize) -> bool { self.m[y * self.n + x] }
    fn format(&mut self, k: u32) { let mut r = k; for _ in 0..10 { r = r << 1 ^ (r >> 9) * 0x537; } let b = (k << 10 | r) ^ 0x5412; let g = |i: isize| b >> i & 1 == 1; let n = self.n as isize; for i in 0..6 { self.set(8, i, g(i)); } self.set(8, 7, g(6)); self.set(8, 8, g(7)); self.set(7, 8, g(8)); for i in 9..15 { self.set(14 - i, 8, g(i)); } for i in 0..8 { self.set(n - 1 - i, 8, g(i)); } for i in 8..15 { self.set(8, n - 15 + i, g(i)); } self.set(8, n - 8, true); }
    fn flip(&mut self, k: u32) { for y in 0..self.n { for x in 0..self.n { let i = y * self.n + x; let q = match k { 0 => (x + y) % 2, 1 => y % 2, 2 => x % 3, 3 => (x + y) % 3, 4 => (x / 3 + y / 2) % 2, 5 => x * y % 2 + x * y % 3, 6 => (x * y % 2 + x * y % 3) % 2, _ => ((x + y) % 2 + x * y % 3) % 2 }; if !self.f[i] && q == 0 { self.m[i] = !self.m[i]; } } } }
    fn cost(&self) -> usize {
        let n = self.n; let (mut c, mut dark) = (0, 0usize); const P: [u32; 2] = [0b10111010000, 0b00001011101];
        for down in [false, true] { for a in 0..n { let (mut run, mut was, mut line) = (0, None, 0u32); for b in 0..n { let o = if down { self.at(a, b) } else { self.at(b, a) }; line = (line << 1 | o as u32) & 0x7ff; if b >= 10 && P.contains(&line) { c += 40; } if was == Some(o) { run += 1; if run == 5 { c += 3; } else if run > 5 { c += 1; } } else { was = Some(o); run = 1; } } } }
        for y in 0..n { for x in 0..n { let o = self.at(x, y); dark += o as usize; if x > 0 && y > 0 && o == self.at(x, y - 1) && o == self.at(x - 1, y) && o == self.at(x - 1, y - 1) { c += 3; } } } c + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
    }
}
/// The modules, line by line, and how many there are in a line. None: too long.
pub fn modules(text: &str) -> Option<(usize, Vec<bool>)> {
    let d = text.as_bytes(); let cap = |v: usize| raw(v) / 8 - ECC[v] * BLK[v]; let v = (1..=40).find(|v| cap(*v) >= d.len() + if *v < 10 { 2 } else { 3 })?; let cap = cap(v);
    let mut bits: Vec<bool> = vec![]; let mut put = |n: usize, l: usize| for i in (0..l).rev() { bits.push(n >> i & 1 == 1) }; put(4, 4); put(d.len(), if v < 10 { 8 } else { 16 }); for b in d { put(*b as usize, 8); }
    let l = (bits.len() + 4).min(cap * 8).next_multiple_of(8); bits.resize(l, false); let mut w: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |a, b| a << 1 | *b as u8)).collect(); let mut i = 0; while w.len() < cap { w.push(if i & 1 == 1 { 17 } else { 236 }); i += 1; }
    let (all, nb) = (raw(v) / 8, BLK[v]); let (short, sl) = (nb - all % nb, all / nb - ECC[v]); let mut k = 0; let bl: Vec<(Vec<u8>, Vec<u8>)> = (0..nb).map(|i| { let e = k + sl + (i >= short) as usize; let c = w[k..e].to_vec(); k = e; let r = rest(&c, ECC[v]); (c, r) }).collect();
    let mut out = vec![]; for i in 0..=sl { for b in &bl { if let Some(x) = b.0.get(i) { out.push(*x); } } } for i in 0..ECC[v] { for b in &bl { out.push(b.1[i]); } }
    let n = v * 4 + 17; let mut m = M { n, m: vec![false; n * n], f: vec![false; n * n] }; let s = n as isize; for i in 0..s { m.set(6, i, i % 2 == 0); m.set(i, 6, i % 2 == 0); }
    for (cx, cy) in [(3, 3), (s - 4, 3), (3, s - 4)] { for y in -4..5isize { for x in -4..5isize { let k = x.abs().max(y.abs()); m.set(cx + x, cy + y, k != 2 && k != 4); } } } let sp = spots(v); for (i, a) in sp.iter().enumerate() { for (j, b) in sp.iter().enumerate() { let e = sp.len() - 1; if i + j == 0 || i == 0 && j == e || j == 0 && i == e { continue; } for y in -2..3isize { for x in -2..3isize { m.set(*a as isize + x, *b as isize + y, x.abs().max(y.abs()) != 1); } } } } m.format(0);
    if v > 6 { let mut r = v; for _ in 0..12 { r = r << 1 ^ (r >> 11) * 0x1f25; } let b = v << 12 | r; for i in 0..18 { let (a, c, g) = ((n - 11 + i % 3) as isize, (i / 3) as isize, b >> i & 1 == 1); m.set(a, c, g); m.set(c, a, g); } }
    let mut i = 0; let mut r = s - 1; while r > 0 { if r == 6 { r = 5; } for k in 0..s { for j in 0..2 { let (x, y) = (r - j, if (r + 1) & 2 == 0 { s - 1 - k } else { k }); let p = (y * s + x) as usize; if !m.f[p] && i < out.len() * 8 { m.m[p] = out[i >> 3] >> (7 - (i & 7)) & 1 == 1; i += 1; } } } r -= 2; }
    let (mut best, mut low) = (0, usize::MAX); for k in 0..8 { m.flip(k); m.format(k); let c = m.cost(); if c < low { low = c; best = k; } m.flip(k); } m.flip(best); m.format(best); Some((n, m.m))
}
/// As a picture on a white card, `z` wide.
pub fn view(text: &str, z: f32) -> crate::View {
    use crate::Draw; let ink = gfx::hex(0x16131f); let mut o = vec![Draw::Rect([0.0, 0.0, z, z], z * 0.09, gfx::white(1.0).into())]; if let Some((n, m)) = modules(text) { let q = (z * 0.86 / n as f32 * 2.0).floor().max(1.0) / 2.0; let a = ((z - q * n as f32) / 2.0).round(); let mut runs = |down: bool| for y in 0..n { let on = |x: usize| if down { m[x * n + y] } else { m[y * n + x] }; let mut x = 0; while x < n { let b = x; while x < n && on(x) { x += 1; } if x > b + down as usize { let (u, v, l) = (a + b as f32 * q, a + y as f32 * q, (x - b) as f32 * q); o.push(Draw::Rect(if down { [v, u, q, l] } else { [u, v, l, q] }, 0.0, ink.into())); } x += 1; } };
        // (along the rows and along the columns, so that no light line stays where two of them meet)
        runs(false); runs(true); } crate::canvas(z, z, o)
}
/// A code of bars, black on nothing, as large as fits in here with bars that are sharp. None: this cannot be said in this code.
pub fn bars(kind: &str, text: &str, w: f32, h: f32) -> Option<crate::View> {
    use crate::Draw; let v = codes::bars::draw(kind, text)?; let sum: f32 = v.iter().map(|n| *n as f32).sum(); let q = ((w / sum * 3.0).floor() / 3.0).max(w / sum * 0.8).min(w / sum); let mut x = (w - q * sum) / 2.0; let mut o = vec![];
    for (i, n) in v.iter().enumerate() { let z = *n as f32 * q; if i % 2 == 0 { o.push(Draw::Rect([x, 0.0, z, h], 0.0, gfx::hex(0x000000).into())); } x += z; } Some(crate::canvas(w, h, o))
}
/// The codes of bars that can say this, the likeliest first.
pub fn kinds(text: &str) -> Vec<&'static str> { codes::bars::kinds(text) }
#[test]
fn dump() { for t in ["https://astraos.it/phone", "a", "https://petal.astraos.it/#x7Kq2P-0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"] { let (n, m) = modules(t).unwrap(); println!("{n} {}", m.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>()); } }
