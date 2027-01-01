//! The words of a language, for the keyboard: what was meant with the letters that were hit, how a word goes on, and which word a
//! finger drew that slid over the keys. The lists are in `assets/words` (tools/wordlists.py); what someone writes on top of them is
//! learned on this phone and stays there.
use std::collections::HashMap;

/// A letter in the tree: the first one that can follow it, the next one beside it, how often the word that ends here is used (0: none
/// does) and the most frequent one from here on.
#[derive(Clone, Copy, Default)] struct Node { c: char, kid: u32, next: u32, f: u8, top: u8 }
/// Of a language: all its words.
#[derive(Clone)] pub struct Words { n: Vec<Node>, /// how often one came after another, as this person writes
    pairs: HashMap<String, Vec<(String, u32)>>, own: HashMap<String, u32>, pub lang: String }
/// A letter that was hit, and how far (in keys) the finger was from other ones.
pub struct Hit<'a> { pub c: char, pub far: &'a dyn Fn(char) -> f32 }
#[derive(Clone, Debug, PartialEq)] pub struct Guess { pub word: String, /// smaller is better
    pub score: f32, /// it is longer than what was written: the rest of it is a guess
    pub more: bool, pub f: u8, pub cost: f32 }

const W: f32 = 7.4; const F: f32 = 0.14; const PAIR: f32 = 4.0;
/// Without its accent: what the key says.
pub fn bare(c: char) -> char { match c { 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a', 'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', 'ÿ' | 'ý' => 'y', 'ё' => 'е', 'ґ' => 'г', 'ъ' => 'ь', c => c } }
fn low(c: char) -> char { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(a), None) => a, _ => c } }

impl Words {
    pub fn empty(lang: &str) -> Words { Words { n: vec![Node::default()], pairs: HashMap::new(), own: HashMap::new(), lang: lang.into() } }
    /// From a list as `tools/wordlists.py` makes it.
    pub fn read(lang: &str, list: &str) -> Words { let mut w = Words::empty(lang); w.n.reserve(list.len() / 3); for l in list.lines() { if let Some((a, f)) = l.split_once('\t') { w.put(a, f.parse().unwrap_or(1)); } } w }
    pub fn load(lang: &str) -> Words { gfx::assets::read(&format!("words/{lang}.z")).and_then(|b| miniz_oxide::inflate::decompress_to_vec_zlib(b).ok()).and_then(|b| String::from_utf8(b).ok()).map_or_else(|| Words::empty(lang), |s| Words::read(lang, &s)) }
    pub fn any(&self) -> bool { self.n.len() > 1 }
    fn put(&mut self, w: &str, f: u8) {
        let mut at = 0usize; self.n[0].top = self.n[0].top.max(f);
        for c in w.chars() {
            // (a list that is sorted finds its place at the end, one from this phone anywhere)
            let (mut i, mut last) = (self.n[at].kid, 0u32); while i != 0 && self.n[i as usize].c != c { last = i; i = self.n[i as usize].next; }
            if i == 0 { i = self.n.len() as u32; self.n.push(Node { c, ..Default::default() }); if last == 0 { self.n[at].kid = i; } else { self.n[last as usize].next = i; } }
            at = i as usize; self.n[at].top = self.n[at].top.max(f);
        } if at != 0 { self.n[at].f = self.n[at].f.max(f); }
    }
    fn at(&self, w: &str) -> Option<usize> { let mut at = 0usize; for c in w.chars() { let mut i = self.n[at].kid; while i != 0 && self.n[i as usize].c != c { i = self.n[i as usize].next; } if i == 0 { return None; } at = i as usize; } Some(at) }
    /// How often it is used; 0 if it is no word. A word at the beginning of a sentence is one without its capital, too.
    pub fn knows(&self, w: &str) -> u8 { let f = |w: &str| self.at(w).map_or(0, |i| self.n[i].f); let l: String = w.chars().map(low).collect(); f(w).max(f(&l)) }

    /// What may have been meant, the best first. `before`: the word in front of it.
    pub fn guess(&self, hits: &[Hit], before: &str, most: usize) -> Vec<Guess> {
        if hits.is_empty() || !self.any() { return vec![]; } let n = hits.len(); let limit = if n < 3 { 0.95 } else if n < 5 { 1.3 } else if n < 9 { 1.9 } else { 2.4 };
        let mut s = Search { w: self, hits, most: most + 4, limit, best: vec![], word: String::new(), pair: self.pairs.get(&before.to_lowercase()), far: HashMap::new() }; let row: Vec<f32> = (0..=n).map(|i| i as f32 * 0.8).collect();
        s.down(0, &row, None, '\0', f32::MAX); let mut v = s.best; v.sort_by(|a, b| a.score.total_cmp(&b.score)); v.truncate(most); v
    }
    /// What this person usually writes after this word.
    pub fn after(&self, before: &str, most: usize) -> Vec<String> { let Some(l) = self.pairs.get(&before.to_lowercase()) else { return vec![] }; let mut l: Vec<_> = l.iter().filter(|p| p.1 > 1).collect(); l.sort_by_key(|p| std::cmp::Reverse(p.1)); l.into_iter().take(most).map(|p| p.0.clone()).collect() }

    /// A word was written. Unknown ones become words when they come a second time, or at once if they were insisted on.
    pub fn learn(&mut self, before: &str, w: &str, sure: bool) {
        if w.chars().count() > 24 || w.chars().any(|c| c.is_ascii_digit()) { return; } if self.knows(w) == 0 || self.own.contains_key(w) { if w.chars().count() < 2 { return; } let k = self.own.entry(w.into()).or_default(); *k += if sure { 2 } else { 1 }; let k = *k; if k > 1 { self.put(w, (96 + 10 * k.min(8)) as u8); } }
        if !before.is_empty() { let l = self.pairs.entry(before.to_lowercase()).or_default(); if let Some(p) = l.iter_mut().find(|p| p.0 == w) { p.1 += 1; } else { l.push((w.into(), 1)); if l.len() > 24 { if let Some(i) = l.iter().enumerate().take(23).min_by_key(|p| p.1 .1).map(|p| p.0) { l.remove(i); } } } }
        if self.pairs.len() > 6000 { self.pairs.retain(|_, l| l.iter().any(|p| p.1 > 1)); }
    }
    /// What was learned, to be kept; and as it was kept.
    pub fn learned(&self) -> serde_json::Value { serde_json::json!({ "own": self.own, "pairs": self.pairs }) }
    pub fn remember(&mut self, v: &serde_json::Value) {
        self.own = serde_json::from_value(v["own"].clone()).unwrap_or_default(); self.pairs = serde_json::from_value(v["pairs"].clone()).unwrap_or_default(); let l: Vec<(String, u32)> = self.own.iter().filter(|x| *x.1 > 1).map(|x| (x.0.clone(), *x.1)).collect(); for (w, k) in l { self.put(&w, (96 + 10 * k.min(8)) as u8); }
    }

    /// The word that a finger drew: its way over the keys (in keys), and where the letters are.
    pub fn drawn(&self, path: &[[f32; 2]], place: &dyn Fn(char) -> Option<[f32; 2]>, before: &str, most: usize) -> Vec<Guess> {
        if path.len() < 2 || !self.any() { return vec![]; } let way = even(path, 40); let mut had: HashMap<char, Option<[f32; 2]>> = HashMap::new();
        let mut s = Drawn { w: self, way: &way, most: most + 2, best: vec![], word: String::new(), spots: vec![], place, had: &mut had, pair: self.pairs.get(&before.to_lowercase()) }; s.down(0, 0, '\0'); let mut v = s.best; v.sort_by(|a, b| a.score.total_cmp(&b.score)); v.truncate(most); v
    }
}

type Pair<'a> = Option<&'a Vec<(String, u32)>>;
fn liked(p: Pair, w: &str) -> f32 { p.and_then(|l| l.iter().find(|x| x.0 == w)).map_or(0.0, |x| PAIR * (x.1 as f32).ln_1p()) }
fn keep(best: &mut Vec<Guess>, most: usize, g: Guess) { if let Some(b) = best.iter_mut().find(|b| b.word == g.word) { if g.score < b.score { *b = g; } return; } best.push(g); if best.len() > most { let i = best.iter().enumerate().max_by(|a, b| a.1.score.total_cmp(&b.1.score)).map_or(0, |x| x.0); best.swap_remove(i); } }
fn worst(best: &[Guess], most: usize) -> f32 { if best.len() < most { f32::MAX } else { best.iter().map(|b| b.score).fold(f32::MIN, f32::max) } }

struct Search<'a> { w: &'a Words, hits: &'a [Hit<'a>], most: usize, limit: f32, best: Vec<Guess>, word: String, pair: Pair<'a>, far: HashMap<(usize, char), f32> }
impl Search<'_> {
    /// The same letters, but for accents and apostrophes.
    fn same(&self) -> bool { let mut h = self.hits.iter().map(|h| h.c).filter(|c| c.is_alphabetic()); for c in self.word.chars().filter(|c| c.is_alphabetic()) { if h.next().map(|x| bare(low(x))) != Some(bare(low(c))) { return false; } } h.next().is_none() }
    /// What it costs to have hit this instead of that.
    fn sub(&mut self, i: usize, c: char) -> f32 {
        let h = &self.hits[i]; if h.c == c { return 0.0; } let l = low(c); let g = low(h.c); if g == l { return 0.02; } let (b, d) = (bare(l), bare(g)); if b == d { return if g == d { 0.08 } else { 0.5 }; }
        if !c.is_alphabetic() { return 1.6; } *self.far.entry((i, b)).or_insert_with(|| (0.22 + 0.5 * (h.far)(b)).min(1.15))
    }
    fn down(&mut self, at: usize, row: &[f32], old: Option<&[f32]>, last: char, tail: f32) {
        let n = self.hits.len(); let mut i = self.w.n[at].kid;
        while i != 0 {
            let k = self.w.n[i as usize]; let c = k.c; let mut new = vec![0.0f32; n + 1];
            // (a letter that is left out: cheap if it is the second of two, or an apostrophe)
            let miss = if c == '\'' || c == '-' { 0.1 } else if c == last { 0.45 } else { 0.85 }; new[0] = row[0] + miss + 0.35;
            for j in 1..=n {
                let mut v = (row[j - 1] + self.sub(j - 1, c)).min(row[j] + miss); let too = if j > 1 && self.hits[j - 1].c == self.hits[j - 2].c { 0.45 } else { 0.85 }; v = v.min(new[j - 1] + too);
                if let Some(o) = old { if j > 1 && bare(low(self.hits[j - 1].c)) == bare(low(last)) && bare(low(self.hits[j - 2].c)) == bare(low(c)) && low(last) != low(c) { v = v.min(o[j - 2] + 0.6); } }
                new[j] = v;
            }
            let least = new.iter().copied().fold(f32::MAX, f32::min); let t = (tail + 0.07).min(new[n]); let bound = least.min(t);
            if (least <= self.limit || t < 0.75) && bound * W - k.top as f32 * F - 2.0 * PAIR < worst(&self.best, self.most) {
                self.word.push(c);
                if k.f > 1 { let more = t < new[n] - 0.001; let cost = if more { t } else { new[n] }; if cost <= self.limit { let same = !more && cost < 0.8 && self.same(); let score = cost * W - k.f as f32 * F - liked(self.pair, &self.word) - if same { 8.0 } else { 0.0 }; keep(&mut self.best, self.most, Guess { word: self.word.clone(), score, more, f: k.f, cost }); } }
                self.down(i as usize, &new, Some(row), c, t); self.word.pop();
            } i = k.next;
        }
    }
}

/// So many points, as far from each other as they can be.
fn even(p: &[[f32; 2]], n: usize) -> Vec<[f32; 2]> {
    let d = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]); let all: f32 = p.windows(2).map(|w| d(w[0], w[1])).sum(); if all < 0.001 { return vec![p[0]; n]; } let step = all / (n - 1) as f32; let mut o = vec![p[0]]; let (mut left, mut at) = (step, p[0]);
    for q in &p[1..] { loop { let l = d(at, *q); if l < left || o.len() == n { left -= l; at = *q; break; } let k = left / l; at = [at[0] + (q[0] - at[0]) * k, at[1] + (q[1] - at[1]) * k]; o.push(at); left = step; } } while o.len() < n { o.push(p[p.len() - 1]); } o
}
struct Drawn<'a> { w: &'a Words, way: &'a [[f32; 2]], most: usize, best: Vec<Guess>, word: String, spots: Vec<[f32; 2]>, place: &'a dyn Fn(char) -> Option<[f32; 2]>, had: &'a mut HashMap<char, Option<[f32; 2]>>, pair: Pair<'a> }
impl Drawn<'_> {
    fn down(&mut self, at: usize, from: usize, last: char) {
        const NEAR: f32 = 1.15; let mut i = self.w.n[at].kid; let end = self.way[self.way.len() - 1];
        while i != 0 {
            let k = self.w.n[i as usize]; let c = bare(low(k.c)); let place = self.place; let spot = if k.c == '\'' || k.c == '-' { None } else { match *self.had.entry(c).or_insert_with(|| place(c)) { Some(s) => Some(s), None => { i = k.next; continue; } } };
            // (the next letter lies on the way, after the one before it; twice the same is one place)
            let to = match spot { None => Some(from), Some(_) if c == last => Some(from), Some(s) => if self.spots.is_empty() { ((self.way[0][0] - s[0]).hypot(self.way[0][1] - s[1]) < NEAR).then_some(0) } else {
                let mut b = (f32::MAX, 0); for (j, p) in self.way.iter().enumerate().skip(from) { let d = (p[0] - s[0]).hypot(p[1] - s[1]); if d < b.0 { b = (d, j); } else if b.0 < 0.5 && d > b.0 + 1.0 { break; } } (b.0 < NEAR).then_some(b.1) } };
            if let Some(to) = to {
                self.word.push(k.c); let new = spot.is_some() && c != last; if new { self.spots.push(spot.unwrap()); }
                if k.f > 1 && self.spots.len() > 1 { let l = self.spots[self.spots.len() - 1]; if (l[0] - end[0]).hypot(l[1] - end[1]) < NEAR {
                    let ideal = even(&self.spots, self.way.len()); let m = ideal.iter().zip(self.way).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).sum::<f32>() / ideal.len() as f32; let score = m * 26.0 - k.f as f32 * F * 0.8 - liked(self.pair, &self.word);
                    keep(&mut self.best, self.most, Guess { word: self.word.clone(), score, more: false, f: k.f, cost: m }); } }
                self.down(i as usize, to, if spot.is_some() { c } else { last }); if new { self.spots.pop(); } self.word.pop();
            } i = k.next;
        }
    }
}

/// How a word is written when the letters were these: a capital in front, or everything in capitals.
pub fn cased(w: &str, like: &str) -> String { let up = like.chars().filter(|c| c.is_uppercase()).count(); let all = like.chars().filter(|c| c.is_alphabetic()).count(); if all > 1 && up == all { w.to_uppercase() } else if like.chars().next().is_some_and(char::is_uppercase) { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } else { w.into() } }

#[cfg(test)]
mod tests { use super::*;
    /// The keys of an ordinary keyboard: where a letter is, in keys.
    pub fn spot(c: char) -> Option<[f32; 2]> { for (y, (l, x)) in [("qwertyuiop", 0.0), ("asdfghjkl", 0.5), ("zxcvbnm", 1.5)].iter().enumerate() { if let Some(i) = l.find(c) { return Some([x + i as f32, y as f32 * 1.3]); } } None }
    fn try_(w: &Words, s: &str) -> Vec<Guess> { let f: Vec<(char, Box<dyn Fn(char) -> f32>)> = s.chars().map(|c| { let a = spot(bare(low(c))); (c, Box::new(move |o: char| match (a, spot(o)) { (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]), _ => 9.0 }) as Box<dyn Fn(char) -> f32>) }).collect(); let h: Vec<Hit> = f.iter().map(|x| Hit { c: x.0, far: &*x.1 }).collect(); w.guess(&h, "", 6) }
    fn assets() -> bool { let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"); std::env::set_var("ASTRA_ASSETS", d); std::path::Path::new(d).join("words/it.z").is_file() }
    #[test] fn what_was_meant() {
        assert!(assets()); let t = std::time::Instant::now(); let w = Words::load("it"); println!("{} letters, {:?}", w.n.len(), t.elapsed()); let mut slow = std::time::Duration::ZERO;
        for (a, b) in [("perche", "perché"), ("cisa", "cosa"), ("grazir", "grazie"), ("doamni", "domani"), ("quetso", "questo"), ("belissimo", "bellissimo"), ("lho", "l'ho"), ("citta", "città"), ("italia", "Italia"), ("buongirono", "buongiorno"), ("speriano", "speriamo"), ("piu", "più")] { let t = std::time::Instant::now(); let g = try_(&w, a); slow = slow.max(t.elapsed()); let s: Vec<_> = g.iter().map(|g| format!("{} {:.1} {}{}", g.word, g.score, g.cost, if g.more { "+" } else { "" })).collect(); println!("{a}: {s:?}"); assert!(g.iter().take(3).any(|g| g.word == b), "{a}: {s:?}"); } println!("{slow:?} at most");
        let g = try_(&w, "buon"); assert!(g.iter().any(|g| g.more), "{g:?}"); let e = Words::load("en"); assert_eq!(try_(&e, "teh")[0].word, "the"); assert!(try_(&e, "dont").iter().take(2).any(|g| g.word == "don't"));
    }
    #[test] fn a_finger_draws_words() {
        assert!(assets()); let w = Words::load("it"); let mut slow = std::time::Duration::ZERO; for a in ["ciao", "domani", "grazie", "casa", "quando", "bellissimo", "perché", "sono"] {
            let p: Vec<[f32; 2]> = a.chars().filter_map(|c| spot(bare(c))).collect(); let mut way = vec![]; for x in p.windows(2) { for k in 0..12 { let k = k as f32 / 12.0; way.push([x[0][0] + (x[1][0] - x[0][0]) * k + 0.14 * (k * 6.0).sin(), x[0][1] + (x[1][1] - x[0][1]) * k + 0.1]); } } way.push(p[p.len() - 1]);
            let t = std::time::Instant::now(); let g = w.drawn(&way, &spot, "", 4); slow = slow.max(t.elapsed()); println!("{a}: {:?}", g.iter().map(|g| format!("{} {:.1}", g.word, g.score)).collect::<Vec<_>>()); assert!(g.iter().take(3).any(|g| g.word == a), "{a}");
        } println!("{slow:?} at most");
    }
    #[test] fn it_learns() {
        let mut w = Words::read("en", "hello\t150\nhelp\t120\n"); assert_eq!(w.knows("Hello"), 150); assert_eq!(w.knows("ryzen"), 0); w.learn("hello", "ryzen", false); assert_eq!(w.knows("ryzen"), 0); w.learn("hello", "ryzen", false); assert!(w.knows("ryzen") > 90); assert_eq!(w.after("Hello", 3), vec!["ryzen".to_string()]);
        let v = w.learned(); let mut n = Words::read("en", "hello\t150\n"); n.remember(&v); assert!(n.knows("ryzen") > 90); assert_eq!(cased("ciao", "Cia"), "Ciao"); assert_eq!(cased("ciao", "CIA"), "CIAO");
    }
}
