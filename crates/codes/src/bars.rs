//! The codes made of bars, on goods and on the cards of shops: how each is drawn, and how it is read from a picture.
//! EAN-13 (with UPC-A in it), EAN-8, Code 128, Code 39 and Interleaved 2 of 5.

/// Bar, gap, bar, gap, bar, gap: how many parts wide each is. The last three begin, the very last ends (it has one more bar).
const C128: &str = "212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 122132 122231 113222 123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 321221 312212 322112 322211 212123 212321 232121 111323 131123 131321 112313 132113 132311 211313 231113 231311 112133 112331 132131 113123 113321 133121 313121 211331 231131 213113 213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 111422 121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 241112 134111 111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 412121 111143 111341 131141 114113 114311 411113 411311 113141 114131 311141 411131 211412 211214 211232 2331112";
/// The ten digits of goods, gap first; the other way round for those that are even, and bar first on the right side.
const EAN: [[u8; 4]; 10] = [[3, 2, 1, 1], [2, 2, 2, 1], [2, 1, 2, 2], [1, 4, 1, 1], [1, 1, 3, 2], [1, 2, 3, 1], [1, 1, 1, 4], [1, 3, 1, 2], [1, 2, 1, 3], [3, 1, 1, 2]];
/// Which of the six on the left are turned round: that says the first digit.
const FIRST: [u8; 10] = [0b000000, 0b001011, 0b001101, 0b001110, 0b010011, 0b011001, 0b011100, 0b010101, 0b010110, 0b011010];
const A39: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*";
const C39: [u16; 44] = [0x34, 0x121, 0x61, 0x160, 0x31, 0x130, 0x70, 0x25, 0x124, 0x64, 0x109, 0x49, 0x148, 0x19, 0x118, 0x58, 0x0d, 0x10c, 0x4c, 0x1c, 0x103, 0x43, 0x142, 0x13, 0x112, 0x52, 0x07, 0x106, 0x46, 0x16, 0x181, 0xc1, 0x1c0, 0x91, 0x190, 0xd0, 0x85, 0x184, 0xc4, 0xa8, 0xa2, 0x8a, 0x2a, 0x94];
/// Which two of five are wide.
const ITF: [u8; 10] = [0b00110, 0b10001, 0b01001, 0b11000, 0b00101, 0b10100, 0b01100, 0b00011, 0b10010, 0b01010];

fn c128(n: usize) -> impl Iterator<Item = u8> { C128.split(' ').nth(n).unwrap_or("").bytes().map(|b| b - b'0') }
fn digits(s: &str) -> Option<Vec<u8>> { s.bytes().map(|b| b.is_ascii_digit().then(|| b - b'0')).collect() }
/// The digit that proves the others.
fn proof(d: &[u8]) -> u8 { let s: u32 = d.iter().rev().enumerate().map(|(i, d)| *d as u32 * if i % 2 == 0 { 3 } else { 1 }).sum(); ((10 - s % 10) % 10) as u8 }

/// How wide bars and gaps are, one after the other, a bar first. None: this cannot be said in this code.
pub fn draw(kind: &str, s: &str) -> Option<Vec<u8>> {
    let s = s.trim(); let mut o = vec![];
    match kind {
        "ean13" | "ean8" => {
            let n = if kind == "ean13" { 13 } else { 8 }; let mut d = digits(s)?; if n == 13 && d.len() == 12 && proof(&d[..11]) == d[11] { d.insert(0, 0); } if d.len() == n - 1 { d.push(proof(&d)); } if d.len() != n || proof(&d[..n - 1]) != d[n - 1] { return None; }
            let (turned, left) = if n == 13 { (FIRST[d[0] as usize], &d[1..7]) } else { (0, &d[..4]) }; o.extend([1, 1, 1]);
            for (i, d) in left.iter().enumerate() { let w = EAN[*d as usize]; if turned >> (5 - i) & 1 == 1 { o.extend(w.iter().rev()); } else { o.extend(w); } } o.extend([1; 5]); for d in &d[n - left.len()..] { o.extend(EAN[*d as usize]); } o.extend([1, 1, 1]);
        }
        "code128" => {
            let b = s.as_bytes(); if b.is_empty() || b.len() > 80 || b.iter().any(|b| !(32..127).contains(b)) { return None; } let run = |i: usize| b[i..].iter().take_while(|b| b.is_ascii_digit()).count();
            // (digits go in pairs, two in the room of one, where that is worth the change)
            let mut v = vec![]; let mut pairs = run(0) >= 4 || run(0) == b.len() && b.len() % 2 == 0; v.push(if pairs { 105 } else { 104 }); let mut i = 0;
            while i < b.len() { let r = run(i); if pairs { if r >= 2 { v.push(((b[i] - 48) * 10 + b[i + 1] - 48) as usize); i += 2; } else { v.push(100); pairs = false; } } else if r >= 6 && r % 2 == 0 || r >= 4 && r % 2 == 0 && i + r == b.len() { v.push(99); pairs = true; } else { v.push(b[i] as usize - 32); i += 1; } }
            v.push(v.iter().enumerate().map(|(i, v)| v * i.max(1)).sum::<usize>() % 103); v.push(106); for n in v { o.extend(c128(n)); }
        }
        "code39" => { if s.is_empty() || s.len() > 40 { return None; } for (i, c) in format!("*{}*", s.to_uppercase()).chars().enumerate() { let n = A39.find(c).filter(|n| *n < 43 || i == 0 || i == s.len() + 1)?; if i > 0 { o.push(1); } o.extend((0..9).rev().map(|k| if C39[n] >> k & 1 == 1 { 3 } else { 1 })); } }
        "itf" => { let d = digits(s)?; if d.is_empty() || d.len() % 2 == 1 || d.len() > 40 { return None; } o.extend([1; 4]); for p in d.chunks(2) { for k in (0..5).rev() { for d in p { o.push(if ITF[*d as usize] >> k & 1 == 1 { 3 } else { 1 }); } } } o.extend([3, 1, 1]); }
        _ => return None,
    }
    Some(o)
}
/// In which of them this can be said, the likeliest first. Empty: only as a code of squares.
pub fn kinds(s: &str) -> Vec<&'static str> { let s = s.trim(); let mut o: Vec<&str> = vec![]; if s.len() == 13 || s.len() == 12 { o.push("ean13"); } if s.len() == 8 { o.push("ean8"); } o.extend(["code128", "code39", "itf"]); o.retain(|k| draw(k, s).is_some() && !(*k == "ean13" && s.len() == 12 && digits(s).is_some_and(|d| proof(&d[..11]) != d[11]))); o }

/// How wide bars and gaps are along this line; the first is a gap (what is before the first bar).
fn runs(l: &[u8], o: &mut Vec<f32>) {
    o.clear(); let n = l.len(); let half = (n / 18).max(16); const B: usize = 8; let bl: Vec<(u8, u8)> = l.chunks(B).map(|c| (*c.iter().min().unwrap(), *c.iter().max().unwrap())).collect(); let r = half / B;
    let mid: Vec<Option<f32>> = (0..bl.len()).map(|i| { let s = &bl[i.saturating_sub(r)..(i + r + 1).min(bl.len())]; let (a, b) = s.iter().fold((255u8, 0u8), |k, s| (k.0.min(s.0), k.1.max(s.1))); (b - a >= 28).then_some((a as f32 + b as f32) / 2.0) }).collect();
    let (mut dark, mut from) = (false, 0.0f32); for i in 1..n { let Some(m) = mid[i / B] else { if dark { o.push(i as f32 - from); from = i as f32; dark = false; } continue }; let (a, b) = (l[i - 1] as f32, l[i] as f32); let now = b < m; if now != dark { let k = if (a - b).abs() > 0.5 { ((a - m) / (a - b)).clamp(0.0, 1.0) } else { 0.5 }; let at = i as f32 - 1.0 + k; o.push(at - from); from = at; dark = now; } }
    o.push(n as f32 - from);
}
/// Which of these is the most like what is seen, if one is much like it.
fn like<'a>(v: &[f32], parts: f32, of: impl Iterator<Item = (usize, &'a [u8])>, slack: f32) -> Option<usize> {
    let s: f32 = v.iter().sum(); if s <= 0.0 { return None; } let k = parts / s; let (mut best, mut at, mut next) = (f32::MAX, 0, f32::MAX);
    for (i, w) in of { let d: f32 = v.iter().zip(w).map(|(a, b)| (a * k - *b as f32).abs()).sum(); if d < best { next = best; best = d; at = i; } else if d < next { next = d; } } (best < slack && next - best > 0.12).then_some(at)
}
fn even(v: &[f32], m: f32) -> bool { v.iter().all(|w| (0.45..1.75).contains(&(w / m))) }
fn ean(v: &[f32], i: usize) -> Option<(&'static str, String)> {
    let turned: Vec<[u8; 4]> = EAN.iter().map(|w| [w[3], w[2], w[1], w[0]]).collect();
    for (n, half, parts) in [(59usize, 6usize, 95.0f32), (43, 4, 67.0)] {
        let Some(c) = v.get(i..i + n) else { continue }; let m = c.iter().sum::<f32>() / parts; if v[i - 1] < m * 4.0 || v.get(i + n).is_some_and(|q| *q < m * 4.0) || !even(&c[..3], m) || !even(&c[n - 3..], m) || !even(&c[3 + half * 4..8 + half * 4], m) { continue; }
        let read = |at: usize, both: bool| like(&c[at..at + 4], 7.0, EAN.iter().enumerate().map(|(i, w)| (i, &w[..])).chain(turned.iter().enumerate().take(if both { 10 } else { 0 }).map(|(i, w)| (i + 10, &w[..]))), 1.9);
        let Some(a) = (0..half).map(|k| read(3 + k * 4, half == 6)).collect::<Option<Vec<usize>>>() else { continue }; let Some(b) = (0..half).map(|k| read(8 + half * 4 + k * 4, false)).collect::<Option<Vec<usize>>>() else { continue };
        let mut d: Vec<u8> = vec![]; if half == 6 { let t = a.iter().fold(0u8, |t, x| t << 1 | (*x > 9) as u8); let Some(f) = FIRST.iter().position(|f| *f == t) else { continue }; d.push(f as u8); } d.extend(a.iter().chain(&b).map(|x| (*x % 10) as u8));
        let e = d.len() - 1; if proof(&d[..e]) == d[e] { return Some((if half == 6 { "ean13" } else { "ean8" }, d.iter().map(|d| (d + b'0') as char).collect())); }
    } None
}
fn code128(v: &[f32], i: usize, all: &[Vec<u8>]) -> Option<String> {
    let c = v.get(i..i + 6)?; let m = c.iter().sum::<f32>() / 11.0; if v[i - 1] < m * 5.0 { return None; } let read = |at: usize, from: usize| v.get(at..at + 6).filter(|c| (0.75..1.33).contains(&(c.iter().sum::<f32>() / 11.0 / m))).and_then(|c| like(c, 11.0, all.iter().enumerate().skip(from).take(106 - from).map(|(i, w)| (i, &w[..])), 2.4));
    let start = read(i, 103)?; let mut set = start - 103; let mut n = vec![start]; let mut at = i + 6;
    loop { if let Some(e) = v.get(at..at + 7) { if like(e, 13.0, std::iter::once((106, &all[106][..])), 2.0).is_some() && v.get(at + 7).is_none_or(|q| *q > m * 4.0) { break; } } n.push(read(at, 0).filter(|n| *n < 103)?); at += 6; if n.len() > 90 { return None; } }
    let sum = n.pop()?; if n.len() < 2 || n.iter().enumerate().map(|(i, v)| v * i.max(1)).sum::<usize>() % 103 != sum { return None; }
    let mut o = String::new(); let mut once = None; for x in &n[1..] { let s = once.take().unwrap_or(set); match (s, *x) { (2, x @ 0..=99) => o.push_str(&format!("{x:02}")), (_, 102) => {} (2, 100) | (0, 100) => set = 1, (_, 101) if s != 0 => set = 0, (0 | 1, 99) => set = 2, (0 | 1, 98) => once = Some(1 - s), (0 | 1, 96 | 97) | (0, 101) | (1, 100) => {} (0, x) => o.push(char::from(if x < 64 { x as u8 + 32 } else { x as u8 - 64 })), (_, x) => o.push(char::from(x as u8 + 32)) } }
    let o: String = o.chars().filter(|c| !c.is_control()).collect(); (!o.trim().is_empty()).then_some(o)
}
/// Which of nine (or five) are wide, if just so many are.
fn wide<'a>(v: impl Iterator<Item = &'a f32> + Clone, n: usize) -> Option<u16> { let mut s: Vec<f32> = v.clone().copied().collect(); s.sort_by(f32::total_cmp); let k = s.len() - n; let (thin, fat) = (s[k - 1], s[k]); if fat < thin * 1.45 || fat < s[0] * 1.7 || s[s.len() - 1] > fat * 1.9 { return None; } let m = (thin + fat) / 2.0; Some(v.fold(0, |o, w| o << 1 | (*w > m) as u16)) }
fn code39(v: &[f32], i: usize) -> Option<String> {
    let read = |at: usize| v.get(at..at + 9).and_then(|c| wide(c.iter(), 3)).and_then(|w| C39.iter().position(|c| *c == w)); let whole: f32 = v.get(i..i + 9)?.iter().sum(); if v[i - 1] < whole * 0.35 || read(i)? != 43 { return None; }
    let (mut at, mut o) = (i + 10, String::new()); loop { let n = read(at)?; let w: f32 = v[at..at + 9].iter().sum(); if !(0.7..1.4).contains(&(w / whole)) || v[at - 1] > whole * 0.45 { return None; } if n == 43 { break; } o.push(A39.as_bytes()[n] as char); at += 10; if o.len() > 48 { return None; } }
    (o.len() >= 4 && v.get(at + 9).is_none_or(|q| *q > whole * 0.35)).then_some(o)
}
fn itf(v: &[f32], i: usize) -> Option<String> {
    let c = v.get(i..i + 4)?; let m = c.iter().sum::<f32>() / 4.0; if v[i - 1] < m * 6.0 || !even(c, m) { return None; } let (mut at, mut o) = (i + 4, String::new());
    loop { if let Some(e) = v.get(at..at + 3) { if e[0] > m * 1.6 && e[1] < m * 1.5 && e[2] < m * 1.5 && v.get(at + 3).is_none_or(|q| *q > m * 6.0) { break; } }
        let c = v.get(at..at + 10)?; for k in 0..2 { let w = wide(c[k..].iter().step_by(2), 2)?; o.push((ITF.iter().position(|d| *d as u16 == w)? as u8 + b'0') as char); } at += 10; if o.len() > 40 { return None; } }
    // (it proves nothing by itself, and a piece of another code can look like a short one)
    (o.len() >= 8 && o.len() % 2 == 0).then_some(o)
}
/// What the bars in a grey picture say, and in which code. It has to stand so in two lines: one alone may be wrong.
pub fn read(v: &[u8], w: usize, h: usize) -> Option<(&'static str, String)> {
    if w < 64 || h < 64 || v.len() < w * h { return None; } let all: Vec<Vec<u8>> = (0..107).map(|n| c128(n).collect()).collect(); let mut seen: Vec<(&'static str, String)> = vec![]; let mut r = vec![]; let mut l = vec![];
    // (from the middle outwards, along the rows and along the columns: the phone may be held either way)
    const N: usize = 30; for k in 0..N * 2 { let across = k % 2 == 0; let j = k / 2; let j = if j % 2 == 0 { N / 2 + j / 2 } else { N / 2 - 1 - j / 2 }; let (n, m) = if across { (w, h) } else { (h, w) }; let y = ((j * 2 + 1) * m / (N * 2)).clamp(1, m - 2);
        l.clear(); l.extend((0..n).map(|x| { let g = |y: usize| if across { v[y * w + x] } else { v[x * w + y] } as u32; ((g(y - 1) + g(y) * 2 + g(y + 1)) / 4) as u8 })); runs(&l, &mut r); if r.len() < 27 { continue; }
        for back in [false, true] { if back { r.reverse(); if r.len() % 2 == 0 { r.insert(0, 0.0); } } let mut i = 1; while i + 26 < r.len() + 1 {
            if let Some(f) = ean(&r, i).or_else(|| code128(&r, i, &all).map(|s| ("code128", s))).or_else(|| code39(&r, i).map(|s| ("code39", s))).or_else(|| itf(&r, i).map(|s| ("itf", s))) { if seen.contains(&f) { return Some(f); } seen.push(f); break; } i += 2; } }
    } None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_table_is_right() { let all: Vec<Vec<u8>> = (0..107).map(|n| c128(n).collect()).collect(); assert_eq!(C128.split(' ').count(), 107); for (i, a) in all.iter().enumerate() { assert_eq!(a.iter().sum::<u8>(), if i == 106 { 13 } else { 11 }, "{i}"); if i < 106 { assert_eq!((a[0] + a[2] + a[4]) % 2, 0, "{i}"); } assert!(all[..i].iter().all(|b| b != a), "{i}"); }
        for (i, a) in C39.iter().enumerate() { assert_eq!(a.count_ones(), 3, "{i}"); assert!(!C39[..i].contains(a)); } for (i, a) in ITF.iter().enumerate() { assert_eq!(a.count_ones(), 2); assert!(!ITF[..i].contains(a)); } }
    #[test] fn a_wrong_number_is_not_drawn() { assert!(draw("ean13", "8001234567890").is_none()); assert!(draw("ean13", "800123456789").is_some()); assert!(draw("ean8", "96385074").is_some()); assert!(draw("ean8", "96385075").is_none()); assert!(draw("itf", "123").is_none()); assert!(draw("code128", "perché").is_none()); assert!(draw("code39", "A*B").is_none()); assert_eq!(kinds("4006381333931")[0], "ean13"); assert_eq!(kinds("ABC-1234")[0], "code128"); assert!(kinds("è").is_empty()); }
    /// Such a code as a camera sees it: not quite sharp, a little askew, brighter on one side, with noise.
    fn seen(kind: &str, s: &str, z: f32, turn: f32, soft: usize) -> Vec<u8> {
        let b = draw(kind, s).unwrap(); let sum: u32 = b.iter().map(|b| *b as u32).sum(); let mut on = vec![]; for (i, n) in b.iter().enumerate() { for _ in 0..*n { on.push(i % 2 == 0); } } let (w, h) = (1024usize, 768usize); let (sn, cs) = turn.sin_cos(); let mut r = 7u32;
        let mut v = vec![0f32; w * h]; for y in 0..h { for x in 0..w { let (mut dark, q) = (0.0, 3); for e in 0..q { let (dx, dy) = (x as f32 + e as f32 / q as f32 - 520.0, y as f32 - 380.0); let (a, c) = ((dx * cs + dy * sn) / z + sum as f32 / 2.0, dy * cs - dx * sn); if c.abs() < 130.0 && a >= 0.0 && (a as usize) < on.len() && on[a as usize] { dark += 1.0 / q as f32; } } v[y * w + x] = 205.0 - dark * 160.0 + (x as f32 / w as f32 - 0.5) * 40.0; } }
        let mut o = vec![0u8; w * h]; for y in 0..h { for x in 0..w { let a = x.saturating_sub(soft); let e = (x + soft).min(w - 1); let m: f32 = (a..=e).map(|x| v[y * w + x]).sum::<f32>() / (e - a + 1) as f32; r = r.wrapping_mul(1664525).wrapping_add(1013904223); o[y * w + x] = (m + (r >> 28) as f32 - 8.0).clamp(0.0, 255.0) as u8; } } o
    }
    const WHAT: [(&str, &str); 9] = [("ean13", "8001234567897"), ("ean13", "4006381333931"), ("ean8", "96385074"), ("code128", "29150012345678"), ("code128", "ABC-1234567"), ("code128", "Fedele 0099"), ("code39", "CARD-20391"), ("itf", "3041599012345678"), ("code128", "7")];
    #[test] fn what_a_camera_sees_is_read() { for (k, s) in WHAT { for (z, turn, soft) in [(4.0, 0.0, 1), (3.0, 0.12, 1), (3.4, 3.1, 1), (3.0, 1.62, 0), (2.4, -0.05, 0)] { let b = draw(k, s).unwrap(); if b.iter().map(|b| *b as f32).sum::<f32>() * z > if turn == 1.62 { 640.0 } else { 900.0 } { continue; } assert_eq!(read(&seen(k, s, z, turn, soft), 1024, 768), Some((k, s.to_string())), "{k} {s} {z} {turn}"); } } }
    #[test] fn nothing_is_read_where_there_is_nothing() { assert_eq!(read(&vec![128; 1024 * 768], 1024, 768), None); let mut r = 9u32; for step in [1usize, 3, 7, 13] { let mut v = vec![0u8; 1024 * 768]; for (i, p) in v.iter_mut().enumerate() { if i % step == 0 { r = r.wrapping_mul(1664525).wrapping_add(1013904223); } *p = (r >> 24) as u8; } assert_eq!(read(&v, 1024, 768), None, "{step}"); } }
}
