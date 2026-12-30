//! Writing that is not one key for one letter: Korean syllables are put together, Chinese and Japanese words are chosen by their sound.
use std::collections::HashMap;

const L: &str = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ"; const V: &str = "ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ"; const T: &str = " ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ";
const VV: [(char, char, char); 7] = [('ㅗ', 'ㅏ', 'ㅘ'), ('ㅗ', 'ㅐ', 'ㅙ'), ('ㅗ', 'ㅣ', 'ㅚ'), ('ㅜ', 'ㅓ', 'ㅝ'), ('ㅜ', 'ㅔ', 'ㅞ'), ('ㅜ', 'ㅣ', 'ㅟ'), ('ㅡ', 'ㅣ', 'ㅢ')];
const TT: [(char, char, char); 11] = [('ㄱ', 'ㅅ', 'ㄳ'), ('ㄴ', 'ㅈ', 'ㄵ'), ('ㄴ', 'ㅎ', 'ㄶ'), ('ㄹ', 'ㄱ', 'ㄺ'), ('ㄹ', 'ㅁ', 'ㄻ'), ('ㄹ', 'ㅂ', 'ㄼ'), ('ㄹ', 'ㅅ', 'ㄽ'), ('ㄹ', 'ㅌ', 'ㄾ'), ('ㄹ', 'ㅍ', 'ㄿ'), ('ㄹ', 'ㅎ', 'ㅀ'), ('ㅂ', 'ㅅ', 'ㅄ')];
fn at(s: &str, c: char) -> Option<u32> { s.chars().position(|x| x == c).map(|i| i as u32) }
fn both(l: &[(char, char, char)], a: char, b: char) -> Option<char> { l.iter().find(|x| x.0 == a && x.1 == b).map(|x| x.2) }
/// The syllable that is being written: its beginning, its vowel and its end.
#[derive(Default, Clone, Copy, PartialEq, Debug)] pub struct Hangul { l: Option<char>, v: Option<char>, t: Option<char> }
impl Hangul {
    fn seen(&self) -> String { match (self.l, self.v) { (Some(l), Some(v)) => { let t = self.t.and_then(|t| at(T, t)).unwrap_or(0); char::from_u32(0xAC00 + (at(L, l).unwrap_or(0) * 21 + at(V, v).unwrap_or(0)) * 28 + t).map(String::from).unwrap_or_default() } (Some(c), None) | (None, Some(c)) => c.into(), _ => String::new() } }
    fn on(&self) -> usize { (self.l.is_some() || self.v.is_some()) as usize }
    pub fn end(&mut self) { *self = Hangul::default(); }
    /// One more letter: so many signs in front of the caret go, and this comes.
    pub fn add(&mut self, c: char) -> Option<(usize, String)> {
        let on = self.on();
        if at(V, c).is_some() {
            if let Some(t) = self.t { // (the end of the last one is the beginning of this one)
                let (keep, go) = match TT.iter().find(|x| x.2 == t) { Some(x) => (Some(x.0), x.1), None => (None, t) }; if at(L, go).is_some() { self.t = keep; let a = self.seen(); *self = Hangul { l: Some(go), v: Some(c), t: None }; return Some((on, a + &self.seen())); } }
            match self.v { None => { self.v = Some(c); return Some((on, self.seen())); } Some(v) if self.t.is_none() => if let Some(x) = both(&VV, v, c) { self.v = Some(x); return Some((on, self.seen())); }, _ => {} } *self = Hangul { v: Some(c), ..Default::default() }; return Some((0, self.seen()));
        }
        at(L, c)?; if self.l.is_some() && self.v.is_some() { match self.t { None if at(T, c).is_some() => { self.t = Some(c); return Some((on, self.seen())); } Some(t) => if let Some(x) = both(&TT, t, c) { self.t = Some(x); return Some((on, self.seen())); }, _ => {} } } *self = Hangul { l: Some(c), ..Default::default() }; Some((0, self.seen()))
    }
    /// One letter less. Nothing if no syllable is being written.
    pub fn back(&mut self) -> Option<(usize, String)> { if self.on() == 0 { return None; } if let Some(t) = self.t { self.t = TT.iter().find(|x| x.2 == t).map(|x| x.0); } else if let Some(v) = self.v { self.v = VV.iter().find(|x| x.2 == v).map(|x| x.0); } else { self.l = None; } Some((1, self.seen())) }
}

/// Words by their sound.
pub struct Table { ja: bool, l: Vec<(String, String, u32)>, /// by the first letters of their syllables: 你好 is "nh"
    short: HashMap<String, Vec<u32>> }
const KANA: &str = "a あ i い u う e え o お ka か ki き ku く ke け ko こ sa さ shi し si し su す se せ so そ ta た chi ち ti ち tsu つ tu つ te て to と na な ni に nu ぬ ne ね no の ha は hi ひ fu ふ hu ふ he へ ho ほ ma ま mi み mu む me め mo も ya や yu ゆ yo よ ra ら ri り ru る re れ ro ろ wa わ wo を nn ん n' ん ga が gi ぎ gu ぐ ge げ go ご za ざ ji じ zi じ zu ず ze ぜ zo ぞ da だ di ぢ du づ de で do ど ba ば bi び bu ぶ be べ bo ぼ pa ぱ pi ぴ pu ぷ pe ぺ po ぽ kya きゃ kyu きゅ kyo きょ sha しゃ shu しゅ sho しょ sya しゃ syu しゅ syo しょ she しぇ cha ちゃ chu ちゅ cho ちょ tya ちゃ tyu ちゅ tyo ちょ che ちぇ nya にゃ nyu にゅ nyo にょ hya ひゃ hyu ひゅ hyo ひょ mya みゃ myu みゅ myo みょ rya りゃ ryu りゅ ryo りょ gya ぎゃ gyu ぎゅ gyo ぎょ ja じゃ ju じゅ jo じょ je じぇ zya じゃ zyu じゅ zyo じょ jya じゃ jyu じゅ jyo じょ bya びゃ byu びゅ byo びょ pya ぴゃ pyu ぴゅ pyo ぴょ fa ふぁ fi ふぃ fe ふぇ fo ふぉ va ゔぁ vi ゔぃ vu ゔ ve ゔぇ vo ゔぉ thi てぃ dhi でぃ twu とぅ wi うぃ we うぇ xa ぁ xi ぃ xu ぅ xe ぇ xo ぉ xtu っ xya ゃ xyu ゅ xyo ょ ー ー";
fn kana() -> &'static HashMap<&'static str, &'static str> { static K: std::sync::OnceLock<HashMap<&'static str, &'static str>> = std::sync::OnceLock::new(); K.get_or_init(|| { let v: Vec<&str> = KANA.split(' ').collect(); v.chunks(2).map(|c| (c[0], c[1])).collect() }) }
/// Japanese as it is spelled with our letters: the kana, and how many letters each of them took. What is not finished stays.
fn spell(s: &str) -> Vec<(String, usize)> {
    let c: Vec<char> = s.chars().collect(); let mut i = 0; let mut o = vec![]; 'a: while i < c.len() {
        for n in (1..=3.min(c.len() - i)).rev() { let p: String = c[i..i + n].iter().collect(); if let Some(k) = kana().get(p.as_str()) { o.push((k.to_string(), n)); i += n; continue 'a; } }
        if c[i] == 'n' && i + 1 < c.len() && !"aiueoyn'".contains(c[i + 1]) { o.push(("ん".into(), 1)); } else if i + 1 < c.len() && c[i] == c[i + 1] && c[i].is_ascii_lowercase() { o.push(("っ".into(), 1)); } else { o.push((c[i].into(), 1)); } i += 1;
    } o
}
fn katakana(s: &str) -> String { s.chars().map(|c| if ('ぁ'..='ゖ').contains(&c) { char::from_u32(c as u32 + 0x60).unwrap_or(c) } else { c }).collect() }

impl Table {
    pub fn load(lang: &str) -> Option<Table> { if !matches!(lang, "zh" | "ja") { return None; } let b = miniz_oxide::inflate::decompress_to_vec_zlib(gfx::assets::read(&format!("words/{lang}.z"))?).ok()?; Some(Table::read(lang, &String::from_utf8(b).ok()?)) }
    pub fn read(lang: &str, s: &str) -> Table {
        let mut l: Vec<(String, String, u32)> = s.lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.into(), p.next()?.into(), p.next()?.parse().ok()?)) }).collect(); l.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2))); let ja = lang == "ja"; let mut short: HashMap<String, Vec<u32>> = HashMap::new();
        if !ja { for (i, x) in l.iter().enumerate() { let n = x.1.chars().count(); if (2..5).contains(&n) { let k = initials(&x.0, n); if k.len() == n { short.entry(k).or_default().push(i as u32); } } } for v in short.values_mut() { v.sort_by_key(|i| l[*i as usize].2); v.truncate(12); } } Table { ja, l, short }
    }
    fn exact(&self, k: &str) -> &[(String, String, u32)] { let a = self.l.partition_point(|x| x.0.as_str() < k); let n = self.l[a..].partition_point(|x| x.0 == k); &self.l[a..a + n] }
    fn starts(&self, k: &str) -> &[(String, String, u32)] { let a = self.l.partition_point(|x| x.0.as_str() < k); let n = self.l[a..].partition_point(|x| x.0.starts_with(k)); &self.l[a..a + n] }
    /// How what was typed is read.
    pub fn plain(&self, pre: &str) -> String { if self.ja { spell(pre).into_iter().map(|x| x.0).collect() } else { pre.into() } }
    /// What it may be, the best first, and how many of the letters each one takes.
    pub fn find(&self, pre: &str, most: usize) -> Vec<(String, usize)> {
        let units: Vec<(String, usize)> = if self.ja { let mut v = spell(pre); if let Some(x) = v.last_mut().filter(|x| x.0 == "n") { x.0 = "ん".into(); } v } else { pre.chars().map(|c| (c.to_string(), 1)).collect() }; let n = units.len(); if n == 0 { return vec![]; } let part = |a: usize, b: usize| -> String { units[a..b].iter().map(|u| u.0.as_str()).filter(|s| *s != "'").collect() }; let took = |b: usize| units[..b].iter().map(|u| u.1).sum::<usize>(); let mut o: Vec<(String, usize)> = vec![];
        let add = |o: &mut Vec<(String, usize)>, w: String, k: usize| if o.len() < most && !w.is_empty() && !o.iter().any(|x| x.0 == w) { o.push((w, k)); };
        // the whole of it as words one after the other, for the least cost
        let mut best: Vec<Option<(u32, usize, String)>> = vec![None; n + 1]; best[0] = Some((0, 0, String::new())); for i in 0..n { let Some((c, _, _)) = best[i].clone() else { continue }; for j in i + 1..=(i + if self.ja { 12 } else { 24 }).min(n) { if let Some(x) = self.exact(&part(i, j)).iter().min_by_key(|x| x.2 + dull(x)) { let k = c + x.2 + dull(x) + 1800; if best[j].as_ref().is_none_or(|b| k < b.0) { best[j] = Some((k, i, x.1.clone())); } } } }
        let all = part(0, n); let whole = self.exact(&all); let line = best[n].is_some().then(|| { let (mut j, mut v) = (n, vec![]); while j > 0 { let b = best[j].as_ref().unwrap(); v.push(b.2.clone()); j = b.1; } v.reverse(); v.concat() });
        if let (Some(l), Some(b)) = (&line, &best[n]) { if whole.first().is_none_or(|w| b.0 < w.2 + 1800) { add(&mut o, l.clone(), took(n)); } } for x in whole.iter().take(14) { add(&mut o, x.1.clone(), took(n)); } if let Some(l) = line { add(&mut o, l, took(n)); }
        if let Some(v) = self.short.get(&all) { for i in v { add(&mut o, self.l[*i as usize].1.clone(), took(n)); } } if self.ja { add(&mut o, all.clone(), took(n)); add(&mut o, katakana(&all), took(n)); }
        // longer ones that begin like this, then those that take only the beginning
        if n > 1 { let mut v: Vec<_> = self.starts(&all).iter().filter(|x| x.0.len() > all.len()).collect(); v.sort_by_key(|x| x.2); for x in v.into_iter().take(6) { add(&mut o, x.1.clone(), took(n)); } }
        for j in (1..n).rev() { for x in self.exact(&part(0, j)).iter().take(if o.len() < 12 { 12 } else { 8 }) { add(&mut o, x.1.clone(), took(j)); } } o
    }
}
/// The sound only spelled in the other letters is seldom what is meant in a sentence.
fn dull(x: &(String, String, u32)) -> u32 { if x.1 != x.0 && katakana(&x.0) == x.1 { 2500 } else if x.1 == x.0 && x.0.chars().count() > 3 { 1500 } else { 0 } }
/// The first letters of so many syllables of pinyin, or fewer if it cannot be told where they begin.
fn initials(s: &str, n: usize) -> String {
    let b = s.as_bytes(); let vowel = |c: u8| b"aeiouv".contains(&c); let mut o = String::new(); let mut i = 0; while i < b.len() && o.len() < n { o.push(b[i] as char); while i < b.len() && !vowel(b[i]) { i += 1; } while i < b.len() && vowel(b[i]) { i += 1; }
        // (n, ng and r may end it, if no vowel follows)
        if i < b.len() && b[i] == b'n' && !(i + 1 < b.len() && vowel(b[i + 1])) { i += 1; if i < b.len() && b[i] == b'g' && !(i + 1 < b.len() && vowel(b[i + 1])) { i += 1; } } else if i < b.len() && b[i] == b'r' && !(i + 1 < b.len() && vowel(b[i + 1])) { i += 1; } } if i < b.len() { o.push('?'); } o
}

#[cfg(test)]
mod tests { use super::*;
    fn ko(s: &str) -> String { let mut h = Hangul::default(); let mut o: Vec<char> = vec![]; for c in s.chars() { if c == '<' { if let Some((n, x)) = h.back() { o.truncate(o.len() - n); o.extend(x.chars()); } else { o.pop(); } continue; } let (n, x) = h.add(c).unwrap(); o.truncate(o.len() - n); o.extend(x.chars()); } o.into_iter().collect() }
    #[test] fn korean() { assert_eq!(ko("ㅎㅏㄴㄱㅡㄹ"), "한글"); assert_eq!(ko("ㅇㅏㄴㄴㅕㅇㅎㅏㅅㅔㅇㅛ"), "안녕하세요"); assert_eq!(ko("ㄱㅏㅂㅅㅣ"), "갑시"); assert_eq!(ko("ㅇㅗㅐ"), "왜"); assert_eq!(ko("ㄷㅏㄹㄱ"), "닭"); assert_eq!(ko("ㄷㅏㄹㄱ<"), "달"); assert_eq!(ko("ㅎㅏㄴ<<<"), ""); }
    #[test] fn chinese_and_japanese() {
        std::env::set_var("ASTRA_ASSETS", concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")); let t = std::time::Instant::now(); let z = Table::load("zh").expect("the words"); let j = Table::load("ja").expect("the words"); println!("{:?}", t.elapsed());
        for (a, b) in [("nihao", "你好"), ("zhongguo", "中国"), ("xiexie", "谢谢"), ("nh", "你好"), ("woaini", "我爱你"), ("jintiantianqihenhao", "今天天气很好")] { let t = std::time::Instant::now(); let f = z.find(a, 30); println!("{a} {:?} {:?}", t.elapsed(), &f[..f.len().min(6)]); assert!(f.iter().take(8).any(|x| x.0 == b), "{a}"); }
        for (a, b) in [("nihon", "日本"), ("arigatou", "ありがとう"), ("konnnichiha", "こんにちは"), ("toukyou", "東京"), ("gakkou", "学校"), ("watashihagakuseidesu", "学生です")] { let t = std::time::Instant::now(); let f = j.find(a, 30); println!("{a} {:?} {} {:?}", t.elapsed(), j.plain(a), &f[..f.len().min(6)]); assert!(f.iter().take(8).any(|x| x.0.ends_with(b)), "{a}"); }
    }
}
