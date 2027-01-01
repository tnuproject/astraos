//! The keyboard of the phone: letters, signs, emoji, what was copied, and what words were meant (`words`). It is drawn like the rest
//! of the system and knows nothing of Android: `Keys.kt` says what is being written in and does what comes out of `out`.
use crate::hand::{Hangul, Table};
use crate::pic::*;
use crate::words::{Guess, bare, cased, Hit, Words};
use gfx::{black, hex, rect, white, Align, Color, Rec, Rect};
use serde_json::{json, Value};
use std::collections::HashSet;
use sysanim::{Anim, Scroller, Speed, Spring};
use tongue::t;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Page { Letters, Signs, More, Number, Phone, Emoji, Copied }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Shift { Off, Once, Lock }
#[derive(Clone, PartialEq, Debug)] enum What { Text(String), Shift, Del, Enter, Space, Go(Page), Emoji, Globe, Away, Tab(usize) }
struct Key { what: What, label: String, sym: &'static str, /// where it is drawn, and all of the place that is meant for it
    r: Rect, area: Rect, /// 0: a letter, 1: one of the others, 2: with colour, 3: without a ground
    kind: u8, down: Anim, more: Vec<String>, hint: String }
/// What is being written in.
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Kind { #[default] Text, Mail, Web, Secret, Number, Phone }
#[derive(Clone, Default, Debug)] pub struct Field { pub kind: Kind, /// what the enter key does: "", go, search, send, next, done, before
    pub enter: String, /// 1: a capital begins a sentence, 2: every word, 3: everything
    pub caps: u8, pub lines: bool, pub guess: bool, pub learn: bool }
/// How this person wants it.
#[derive(Clone, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Conf { pub langs: Vec<String>, pub fix: bool, pub tips: bool, pub caps: bool, pub dot: bool, pub draw: bool, pub digits: bool }
impl Default for Conf { fn default() -> Conf { Conf { langs: vec![], fix: true, tips: true, caps: true, dot: true, draw: true, digits: false } } }
#[derive(PartialEq, Debug, Clone, Copy)] enum Mode { Key, /// other signs of the same key; which one
    More(usize), /// the caret goes with the finger; how far it is already
    Caret(i32), Draw, Bar, Scroll, /// from 123 to a sign and back
    Slide, Lang, Over }
struct Tap { id: i32, from: [f32; 2], at: [f32; 2], key: Option<usize>, began: f32, mode: Mode, path: Vec<[f32; 2]>, again: f32, times: u32 }
#[derive(Clone, PartialEq, Debug)] struct Tip { word: String, /// it takes the place of what was written with the next space
    fix: bool, /// as it was written
    raw: bool }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Ear { Off, Hears(f32), Thinks }

pub const LANGS: [(&str, &str); 11] = [("en", "English"), ("it", "Italiano"), ("es", "Español"), ("fr", "Français"), ("de", "Deutsch"), ("pt", "Português"), ("ru", "Русский"), ("uk", "Українська"), ("ja", "日本語"), ("ko", "한국어"), ("zh", "中文")];
fn letters(l: &str) -> [&'static str; 3] { match l { "fr" => ["azertyuiop", "qsdfghjklm", "wxcvbn'"], "de" => ["qwertzuiopü", "asdfghjklöä", "yxcvbnm"], "es" => ["qwertyuiop", "asdfghjklñ", "zxcvbnm"], "ru" => ["йцукенгшщзх", "фывапролджэ", "ячсмитьбю"], "uk" => ["йцукенгшщзхї", "фівапролджє", "ячсмитьбю"], "ko" => ["ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔ", "ㅁㄴㅇㄹㅎㅗㅓㅏㅣ", "ㅋㅌㅊㅍㅠㅜㅡ"], "ja" => ["qwertyuiop", "asdfghjklー", "zxcvbnm"], _ => ["qwertyuiop", "asdfghjkl", "zxcvbnm"] } }
fn money(l: &str) -> &'static str { match l { "en" => "$", "ru" => "₽", "uk" => "₴", "ko" => "₩", "ja" | "zh" => "¥", _ => "€" } }
fn more(c: char, l: &str) -> &'static str { match c { 'a' => if l == "de" { "äàáâæãåā" } else if l == "fr" { "àâæáäãåā" } else if l == "es" || l == "pt" { "áàâãäæåā" } else { "àáâäæãåā" }, 'e' => if matches!(l, "fr" | "es" | "pt") { "éèêëē" } else { "èéêëē" }, 'i' => if matches!(l, "es" | "pt") { "íìîïī" } else { "ìíîïī" }, 'o' => if matches!(l, "es" | "pt") { "óòôõöøœ" } else { "òóôöõøœ" }, 'u' => if matches!(l, "es" | "pt") { "úùûüū" } else { "ùúûüū" }, 'c' => "çćč", 'n' => "ñń", 's' => "ßśš", 'y' => "ÿý", 'z' => "žźż", 'l' => "ł", 'е' => "ё", 'ь' => "ъ", 'г' => "ґ", 'ㅂ' => "ㅃ", 'ㅈ' => "ㅉ", 'ㄷ' => "ㄸ", 'ㄱ' => "ㄲ", 'ㅅ' => "ㅆ", 'ㅐ' => "ㅒ", 'ㅔ' => "ㅖ", '-' => "–—·", '/' => "\\", '€' | '$' | '₽' | '₴' | '₩' | '¥' => "€$£¥₽₴₩", '?' => "¿", '!' => "¡", '\'' => "’‘`", '"' => "“”„«»", '.' => "…", '&' => "§", '0' => "°", '%' => "‰", '=' => "≠≈", _ => "" } }
/// How a sentence often begins.
fn first(l: &str) -> [&'static str; 3] { match l { "it" => ["Ciao", "Io", "Grazie"], "es" => ["Hola", "Yo", "Gracias"], "fr" => ["Bonjour", "Je", "Merci"], "de" => ["Hallo", "Ich", "Danke"], "pt" => ["Olá", "Eu", "Obrigado"], "ru" => ["Привет", "Я", "Спасибо"], "uk" => ["Привіт", "Я", "Дякую"], "en" => ["Hi", "I", "Thanks"], _ => ["", "", ""] } }

struct Sign { group: usize, sign: &'static str, words: String }
const TABS: [(&str, &str, &str); 11] = [("recent", "clock.bold", "Used lately"), ("smile", "smiley.bold", "Smileys"), ("hand", "hand-waving.bold", "People"), ("paw", "paw-print.bold", "Animals & Nature"), ("food", "fork-knife.bold", "Food & Drink"), ("ball", "soccer-ball.bold", "Activities"), ("car", "car.bold", "Travel & Places"), ("bulb", "lightbulb.bold", "Objects"), ("heart", "heart.bold", "Symbols"), ("flag", "flag.bold", "Flags"), ("sign", "function.bold", "Letters & Signs")];
fn signs() -> &'static Vec<Sign> { static A: std::sync::OnceLock<Vec<Sign>> = std::sync::OnceLock::new(); A.get_or_init(|| include_str!("../../../assets/signs.txt").lines().filter_map(|l| { let mut p = l.split('\t'); let g = p.next()?; Some(Sign { group: TABS.iter().position(|t| t.0 == g)?, sign: p.next()?, words: wits::plain(p.next()?) }) }).collect()) }

const BAR: f32 = 46.0; const FOOT: f32 = 44.0; const CELL: f32 = 46.0; const TINT: u32 = 0xff0084;

pub struct Keys {
    pub w: f32, wide: bool, pub scale: f32, pub dark: bool, /// the system does not blur: without glass
    pub flat: bool, /// drawn over a picture of ours, for a look at it
    pub over: bool, pub conf: Conf, lang: usize, pub words: Words, coming: Option<std::sync::mpsc::Receiver<(String, Words, Option<Table>)>>, table: Option<Table>, hangul: Hangul,
    pub field: Field, page: Page, pub shift: Shift, shifted: f32, keys: Vec<Key>, taps: Vec<Tap>, tips: Vec<Tip>, pick: Option<usize>, think: bool,
    /// what is in front of the caret, as far as it is known; the word that is being written, with the places that were touched
    before: String, word: String, hits: Vec<[f32; 2]>, /// what was put instead of what: the next step back undoes it
    undo: Option<(String, String)>, kept: HashSet<String>, /// the space came from us
    spaced: bool, drawn: bool, last_space: f32, /// for writing with signs: what they are made of
    pre: String, shown: Scroller, /// emoji: how far down, those used last, and what is looked for
    list: Scroller, recent: Vec<String>, seek: Option<String>, sides: Speed, pub copied: Vec<String>, fresh: f32,
    pub ear: Ear, /// what is kept for this field: what it is called in the phone, a name, and a word below it
    pub offers: Vec<[String; 3]>, /// the languages to choose from lie over the keys
    langs: Anim, named: f32, turn: Anim, /// it comes up, row after row; whether it is there
    rise: Anim, here: bool, now: f32, pub out: Vec<Value>, store: Option<std::path::PathBuf>, unsaved: f32, /// which page lies there, and how many keys it has
    laid: (Page, usize), pub dirty: bool, /// who looks for words beside the one who draws (`aside`), and whether an answer is still to come
    mind: Option<Mind>, waits: bool }

/// Looking for a word takes longer than a picture may: it has a thread of its own, with the words once more.
struct Mind { to: std::sync::mpsc::Sender<Ask>, from: std::sync::mpsc::Receiver<(u32, Vec<Guess>)>, n: u32 }
type Hits = Vec<(char, [f32; 2])>;
enum Ask { Words(Words), Learn(String, String, bool), /// number, what was touched, where the letters are, and the word before
    Guess(u32, Hits, Hits, String) }
/// All that is known for it: in keys, not in points.
fn look(w: &Words, hits: &Hits, at: &Hits, prev: &str) -> Vec<Guess> {
    let at: std::collections::HashMap<char, [f32; 2]> = at.iter().copied().collect(); let far: Vec<_> = hits.iter().map(|(_, a)| { let (a, at) = (*a, &at); move |o: char| at.get(&o).map_or(3.0, |p| (p[0] - a[0]).hypot(p[1] - a[1])) }).collect();
    let hits: Vec<Hit> = hits.iter().zip(&far).map(|(x, d)| Hit { c: x.0, far: d }).collect(); w.guess(&hits, prev, 5)
}
impl Mind {
    fn new(w: Words) -> Mind { let (to, asked) = std::sync::mpsc::channel(); let (tell, from) = std::sync::mpsc::channel(); let _ = to.send(Ask::Words(w)); std::thread::spawn(move || { let mut w = Words::empty("");
        // (who writes quickly has written on before there is an answer: only the last question counts)
        while let Ok(a) = asked.recv() { let mut last = None; for a in std::iter::once(a).chain(asked.try_iter()) { match a { Ask::Words(x) => w = x, Ask::Learn(p, x, s) => w.learn(&p, &x, s), Ask::Guess(n, h, at, p) => last = Some((n, h, at, p)) } } if let Some((n, h, at, p)) = last { if tell.send((n, look(&w, &h, &at, &p))).is_err() { return; } } } }); Mind { to, from, n: 0 } }
}

impl Keys {
    pub fn new(w: f32, scale: f32) -> Keys {
        let mut k = Keys { mind: None, waits: false, w, wide: w > 560.0, scale, dark: true, flat: false, over: false, conf: Conf::default(), lang: 0, words: Words::empty(""), coming: None, table: None, hangul: Hangul::default(), field: Field { guess: true, learn: true, caps: 1, ..Default::default() }, page: Page::Letters, laid: (Page::Letters, 0), shift: Shift::Off, shifted: -9.0, keys: vec![], taps: vec![], tips: vec![], pick: None, think: true, before: String::new(), word: String::new(), hits: vec![], undo: None, kept: HashSet::new(), spaced: false, drawn: false, last_space: -9.0, pre: String::new(), shown: Scroller::default(), list: Scroller::default(), recent: vec![], seek: None, sides: Speed::default(), copied: vec![], fresh: -99.0, ear: Ear::Off, offers: vec![], langs: Anim::at(0.0).with(Spring::new(0.34, 0.8)), named: -9.0, turn: Anim::at(1.0).with(Spring::new(0.3, 0.86)), rise: Anim::at(1.0).with(Spring::new(0.5, 0.62)), here: false, now: 0.0, out: vec![], store: None, unsaved: 0.0, dirty: true };
        k.conf.langs = vec![tongue::which().split('-').next().unwrap_or("en").into()]; if k.conf.langs[0] != "en" { k.conf.langs.push("en".into()); } k.lay(); k
    }
    /// Where what was learned is kept (nothing of it leaves the phone).
    pub fn keep(&mut self, dir: &str) { let d = std::path::PathBuf::from(dir); let _ = std::fs::create_dir_all(&d); if let Some(v) = std::fs::read(d.join("used.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) { self.recent = serde_json::from_value(v["recent"].clone()).unwrap_or_default(); if let Some(i) = v["lang"].as_str().and_then(|l| self.conf.langs.iter().position(|x| x == l)) { self.lang = i; } } self.store = Some(d); self.load(); }
    pub fn lang(&self) -> &str { self.conf.langs.get(self.lang).map_or("en", |s| s) }
    pub fn high(&self) -> f32 { self.top() + self.pitch() * 4.0 + self.foot() + if self.conf.digits { self.pitch() * 0.86 } else { 0.0 } }
    fn top(&self) -> f32 { if self.wide { 40.0 } else { BAR } } fn foot(&self) -> f32 { if self.wide { 30.0 } else { FOOT } } fn pitch(&self) -> f32 { if self.wide { 42.0 } else { 55.0 } }
    pub fn size(&mut self, w: f32, scale: f32) { if w != self.w || scale != self.scale { self.w = w; self.scale = scale; self.wide = w > 560.0; self.lay(); } }
    pub fn set(&mut self, c: Conf) { let l = self.lang().to_string(); self.conf = c; self.conf.langs.retain(|l| LANGS.iter().any(|x| x.0 == l)); if self.conf.langs.is_empty() { self.conf.langs.push("en".into()); } self.lang = if self.store.is_none() { 0 } else { self.conf.langs.iter().position(|x| *x == l).unwrap_or(0) }; self.load(); self.lay(); }
    /// The words of the language come from the disk, on a thread of their own.
    fn load(&mut self) {
        let l = self.lang().to_string(); if self.words.lang == l { return; } self.save(); let own = self.store.as_ref().map(|d| d.join(format!("{l}.json"))); let (tx, rx) = std::sync::mpsc::channel(); self.words = Words::empty(&l); self.table = None; self.coming = Some(rx); let secret = self.field.kind == Kind::Secret; let _ = secret;
        std::thread::spawn(move || { let mut w = Words::load(&l); if let Some(v) = own.and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()) { w.remember(&v); } let t = Table::load(&l); let _ = tx.send((l, w, t)); });
    }
    /// From now on words are looked for on a thread of its own.
    pub fn aside(&mut self) { self.mind = Some(Mind::new(self.words.clone())); }
    /// Until the words are there (for tests, and to look at).
    pub fn wait(&mut self) { if let Some(r) = self.coming.take() { if let Ok((_, w, t)) = r.recv() { self.words = w; self.table = t; self.think = true; self.lay(); } } }
    fn save(&mut self) { self.unsaved = 0.0; let Some(d) = &self.store else { return }; let put = |n: String, v: Value| { let t = d.join(format!("{n}.new")); if std::fs::write(&t, v.to_string()).is_ok() { let _ = std::fs::rename(t, d.join(n)); } }; if !self.words.lang.is_empty() && self.coming.is_none() { put(format!("{}.json", self.words.lang), self.words.learned()); } put("used.json".into(), json!({ "recent": self.recent, "lang": self.lang() })); }
    /// Everything it has learned is forgotten.
    pub fn forget(&mut self) { if let Some(d) = &self.store { if let Ok(l) = std::fs::read_dir(d) { for f in l.flatten() { let _ = std::fs::remove_file(f.path()); } } } self.recent.clear(); self.kept.clear(); let l = self.lang().to_string(); self.words = Words::empty(""); self.store = self.store.take(); self.words.lang.clear(); let _ = l; self.load(); }

    // ---- where the keys are
    fn lay(&mut self) {
        let w = self.w; let (top, p) = (self.top(), self.pitch()); let old: Vec<(What, Anim)> = self.keys.drain(..).map(|k| (k.what, k.down)).collect(); let (gap, side) = (6.0, if self.wide { 60.0 } else { 4.0 }); let kh = p - if self.wide { 7.0 } else { 10.0 }; let lang = self.lang().to_string(); let up = self.shift != Shift::Off; let mut v: Vec<Key> = vec![];
        let mut add = |what: What, label: &str, sym: &'static str, r: Rect, area: Rect, kind: u8, more: Vec<String>, hint: &str| { let down = old.iter().find(|o| o.0 == what).map_or_else(|| Anim::at(0.0).with(Spring::new(0.16, 0.78)), |o| o.1); v.push(Key { what, label: label.into(), sym, r, area, kind, down, more, hint: hint.into() }); };
        let inner = w - 2.0 * side; let mut y = top; let ph = p; let page = self.page;
        let row = |y: f32, i0: f32, unit: f32, i: usize, h: f32, ph: f32| { let x = i0 + unit * i as f32; (rect(x + gap / 2.0, y + (ph - h) / 2.0, unit - gap, h), rect(x, y, unit, ph)) };
        let one = |c: char| -> String { if up { if c == 'ß' { "ẞ".into() } else { c.to_uppercase().collect() } } else { c.to_string() } };
        if matches!(page, Page::Letters | Page::Signs | Page::More) {
            if self.conf.digits { let q = p * 0.86; let u = inner / 10.0; if page == Page::Letters { for (i, c) in "1234567890".chars().enumerate() { let (r, a) = row(y, side, u, i, q - 8.0, q); add(What::Text(c.into()), &c.to_string(), "", r, a, 0, vec![], ""); } } y += q; }
            let rows: [String; 3] = match page { Page::Letters => letters(&lang).map(String::from), Page::Signs => ["1234567890".into(), format!("-/:;(){}&@\"", money(&lang)), ".,?!'".into()], _ => ["[]{}#%^*+=".into(), format!("_\\|~<>{}£¥•", if money(&lang) == "€" { "$" } else { "€" }), ".,?!'".into()] };
            let most = rows[0].chars().count().max(rows[1].chars().count()); let unit = inner / most as f32;
            for (ri, l) in rows.iter().enumerate() {
                let n = l.chars().count() as f32; let edge = unit * if most > 10 { 1.0 } else { 1.3 }; let (u, x0) = if ri < 2 { (unit, side + (inner - n * unit) / 2.0) } else if page == Page::Letters { let u = unit.min((inner - 2.0 * edge - 8.0) / n); (u, side + (inner - n * u) / 2.0) } else { let u = (inner - 2.0 * edge - 16.0) / n; (u, side + edge + 8.0) };
                if ri == 2 { let r = |x: f32| (rect(x + gap / 2.0, y + (ph - kh) / 2.0, edge - gap, kh), rect(x - 2.0, y, edge + 4.0, ph)); let (a, b) = r(side); match page { Page::Letters => if lang != "zh" && lang != "ja" { add(What::Shift, "", match self.shift { Shift::Off => "arrow-fat-up.bold", Shift::Once => "arrow-fat-up.fill", Shift::Lock => "arrow-fat-line-up.fill" }, a, b, if self.shift == Shift::Off { 1 } else { 4 }, vec![], "") }, Page::Signs => add(What::Go(Page::More), "#+=", "", a, b, 1, vec![], ""), _ => add(What::Go(Page::Signs), "123", "", a, b, 1, vec![], "") } let (a, b) = r(side + inner - edge); add(What::Del, "", "backspace.bold", a, b, 1, vec![], ""); }
                for (i, c) in l.chars().enumerate() {
                    let (r, mut a) = row(y, x0, u, i, kh, ph); if i == 0 && ri < 2 { a = a.or(&rect(0.0, a.y, 1.0, a.h)); } if i + 1 == n as usize && ri < 2 { a = a.or(&rect(w - 1.0, a.y, 1.0, a.h)); }
                    let hint = if page == Page::Letters && ri == 0 && i < 10 && !self.conf.digits { "1234567890"[i..=i].to_string() } else { String::new() }; let mut m: Vec<String> = more(c, &lang).chars().filter(|x| *x != c && (page != Page::Letters || lang != "uk" || *x != 'ъ')).map(one).collect(); if !hint.is_empty() { m.push(hint.clone()); }
                    let s = if page == Page::Letters && lang == "ko" { if up { more(c, "ko").chars().next().unwrap_or(c).to_string() } else { c.to_string() } } else if page == Page::Letters && lang != "zh" && lang != "ja" { one(c) } else { c.to_string() }; add(What::Text(s.clone()), &s, "", r, a, 0, m, &hint);
                } y += p;
            }
            let many = |v: &[(What, &str, &'static str, f32, u8, Vec<String>)], add: &mut dyn FnMut(What, &str, &'static str, Rect, Rect, u8, Vec<String>, &str)| { let all: f32 = v.iter().map(|k| k.3).sum(); let mut x = side; for (what, label, sym, k, kind, m) in v { let u = inner * k / all; add(what.clone(), label, sym, rect(x + gap / 2.0, y + (ph - kh) / 2.0, u - gap, kh), rect(x, y, u, ph), *kind, m.clone(), ""); x += u; } };
            let enter = match self.field.enter.as_str() { _ if self.field.lines => "arrow-elbow-down-left.bold", "go" => "arrow-right.bold", "search" => "magnifying-glass.bold", "send" => "arrow-up.bold", "next" => "arrow-right.bold", "done" => "check.bold", "before" => "arrow-left.bold", _ => "arrow-elbow-down-left.bold" }; let blue = if enter == "arrow-elbow-down-left.bold" { 1 } else { 2 };
            let back = if page == Page::Letters { (What::Go(Page::Signs), "123", "", 1.3, 1, vec![]) } else { (What::Go(Page::Letters), match lang.as_str() { "ru" | "uk" => "АБВ", "ko" => "가", "ja" => "あ", "zh" => "拼", _ => "ABC" }, "", 1.3, 1, vec![]) }; let text = |s: &str| What::Text(s.into()); let space = match lang.as_str() { "zh" | "ja" if !self.pre.is_empty() => t("Choose"), _ => String::new() };
            let mut l = vec![back, (What::Emoji, "", "smiley.bold", 1.15, 1, vec![])]; match self.field.kind { Kind::Mail => { l.push((What::Space, &space, "", 3.3, 0, vec![])); l.push((text("@"), "@", "", 1.0, 0, vec![])); l.push((text("."), ".", "", 1.0, 0, vec![".com".into(), ".it".into(), "-".into(), "_".into()])); } Kind::Web => { l.push((text("/"), "/", "", 1.0, 0, vec![])); l.push((What::Space, &space, "", 2.5, 0, vec![])); l.push((text("."), ".", "", 1.0, 0, vec!["-".into(), "_".into(), ":".into()])); l.push((text(".com"), ".com", "", 1.4, 0, [".it", ".org", ".net", ".eu", ".io"].map(String::from).to_vec())); } _ => { l.push((What::Space, &space, "", 4.9, 0, vec![])); l.push((text(match lang.as_str() { "zh" | "ja" => "。", _ => "." }), match lang.as_str() { "zh" | "ja" => "。", _ => "." }, "", 1.0, 0, match lang.as_str() { "zh" => "，？！、：；".chars().map(String::from).collect(), "ja" => "、？！「」・".chars().map(String::from).collect(), _ => ",?!:;'".chars().map(String::from).collect() })); } } l.push((What::Enter, "", enter, 1.65, blue, vec![])); many(&l, &mut add);
        } else if matches!(page, Page::Number | Page::Phone) {
            let u = inner / 4.0; let all = self.pitch() * 4.0; let q = all / 4.0; let l: [(&str, &str); 12] = if page == Page::Phone { [("1", ""), ("2", "ABC"), ("3", "DEF"), ("4", "GHI"), ("5", "JKL"), ("6", "MNO"), ("7", "PQRS"), ("8", "TUV"), ("9", "WXYZ"), ("*", ""), ("0", "+"), ("#", "")] } else { [("1", ""), ("2", ""), ("3", ""), ("4", ""), ("5", ""), ("6", ""), ("7", ""), ("8", ""), ("9", ""), (if matches!(lang.as_str(), "en" | "ja" | "ko" | "zh") { "." } else { "," }, ""), ("0", ""), ("-", "")] };
            for (i, (a, b)) in l.iter().enumerate() { let (x, y) = (side + u * (i % 3) as f32, top + q * (i / 3) as f32); let m = match *a { "0" if page == Page::Phone => vec!["+".to_string()], "," => vec![".".into()], "." => vec![",".into()], "-" => vec!["+".into(), "/".into(), "*".into(), "=".into(), "(".into(), ")".into()], _ => vec![] }; add(What::Text(a.to_string()), a, "", rect(x + 3.0, y + 4.0, u - 6.0, q - 8.0), rect(x, y, u, q), 0, m, b); }
            for (i, (what, label, sym, kind)) in [(What::Del, "", "backspace.bold", 1), (What::Text(if page == Page::Phone { "+" } else { " " }.into()), if page == Page::Phone { "+" } else { "␣" }, "", 1), (What::Go(Page::Letters), "ABC", "", 1), (What::Enter, "", match self.field.enter.as_str() { "go" | "next" => "arrow-right.bold", "search" => "magnifying-glass.bold", "send" => "arrow-up.bold", "" => "arrow-elbow-down-left.bold", _ => "check.bold" }, 2)].into_iter().enumerate() { let (x, y) = (side + u * 3.0, top + q * i as f32); add(what, label, sym, rect(x + 3.0, y + 4.0, u - 6.0, q - 8.0), rect(x, y, u, q), kind, vec![], ""); }
        } else {
            // the row below the emoji: back to the letters, their parts, and the step back
            let y = self.high() - self.foot() - p + 4.0; let e = 50.0; add(What::Go(Page::Letters), "ABC", "", rect(side + 3.0, y + 5.0, e - 4.0, 40.0), rect(0.0, y, side + e, p), 1, vec![], ""); add(What::Del, "", "backspace.bold", rect(w - side - e + 1.0, y + 5.0, e - 4.0, 40.0), rect(w - side - e, y, side + e, p), 1, vec![], "");
            if page == Page::Emoji { let u = (inner - 2.0 * e) / TABS.len() as f32; for (i, t) in TABS.iter().enumerate() { let x = side + e + u * i as f32; add(What::Tab(i), "", t.1, rect(x, y + 9.0, u, 32.0), rect(x, y, u, p), 3, vec![], ""); } }
        }
        let f = self.foot(); let y = self.high() - f; let z = 44.0; if self.conf.langs.len() > 1 || true { add(What::Globe, "", "globe.bold", rect(side + 6.0, y, z, f.min(38.0)), rect(0.0, y, side + 74.0, f), 3, vec![], ""); } add(What::Away, "", "caret-down.bold", rect(w - side - 6.0 - z, y, z, f.min(38.0)), rect(w - side - 74.0, y, side + 74.0, f), 3, vec![], "");
        // a finger that lies on a key of the page that is gone writes nothing any more
        let same = self.laid == (page, v.len()); self.laid = (page, v.len()); if !same { for t in &mut self.taps { if t.key.take().is_some() { t.mode = Mode::Over; } } }
        self.keys = v; self.dirty = true;
    }
    fn hit(&self, x: f32, y: f32) -> Option<usize> { if let Some(i) = self.keys.iter().position(|k| k.area.has(x, y)) { return Some(i); } if y < self.top() { return None; } let d = |r: &Rect| (r.x - x).max(x - r.right()).max(0.0).hypot((r.y - y).max(y - r.bottom()).max(0.0)); let i = (0..self.keys.len()).min_by(|a, b| d(&self.keys[*a].r).total_cmp(&d(&self.keys[*b].r)))?; (d(&self.keys[i].r) < 40.0).then_some(i) }
    /// The middle of a letter, in keys.
    fn place(&self, c: char) -> Option<[f32; 2]> { let u = self.unit(); self.keys.iter().find(|k| k.kind == 0 && matches!(&k.what, What::Text(s) if { let mut i = s.chars(); i.next().map(|x| bare(x.to_lowercase().next().unwrap_or(x))) == Some(c) && i.next().is_none() })).map(|k| [k.r.cx() / u, k.r.cy() / u]) }
    fn unit(&self) -> f32 { self.keys.iter().find(|k| k.kind == 0).map_or(38.0, |k| k.area.w.clamp(20.0, 90.0)) }

    // ---- what the phone says
    /// Something wants to be written in.
    pub fn begin(&mut self, f: Field, before: &str) {
        if !self.here { self.here = true; self.rise.snap(0.0); self.rise.set(1.0); } self.field = f; self.offers.clear(); self.taps.clear(); self.word.clear(); self.pre.clear(); self.undo = None; self.spaced = false; self.drawn = false; self.seek = None; self.langs.snap(0.0); self.ear = Ear::Off; self.page = match self.field.kind { Kind::Number => Page::Number, Kind::Phone => Page::Phone, _ => Page::Letters }; self.shift = Shift::Off; self.hangul.end(); self.named = self.now; self.before.clear(); self.text(before, true); self.shift_auto(); self.lay(); self.load();
    }
    pub fn end(&mut self) { self.here = false; self.finish(); self.offers.clear(); self.taps.clear(); self.word.clear(); self.before.clear(); self.pre.clear(); self.tips.clear(); if self.unsaved > 0.0 { self.save(); } if self.ear != Ear::Off { self.ear = Ear::Off; self.say("ear", json!("off")); } }
    /// What really lies in front of the caret. Mostly that is what we thought.
    pub fn text(&mut self, before: &str, sure: bool) { if !sure && (before == self.before || self.before.ends_with(before) && before.chars().count() > 20 || before.ends_with(&self.before) && !self.before.is_empty()) { return; } self.before = before.into(); self.undo = None; self.spaced = false; self.drawn = false; self.hangul.end(); self.again(); self.shift_auto(); self.lay(); }
    /// The word at the caret, read from what is there.
    fn again(&mut self) { let w: String = self.before.chars().rev().take_while(|c| wordy(*c)).collect::<Vec<_>>().into_iter().rev().collect(); let u = self.unit(); self.hits = w.chars().map(|c| self.place(bare(c.to_lowercase().next().unwrap_or(c))).map_or([-99.0, -99.0], |p| [p[0] * u, p[1] * u])).collect(); self.word = w; self.think = true; }
    /// Something was copied: it is offered for a while, and stays in the list until the phone restarts.
    pub fn copy(&mut self, s: &str) { let s = s.trim(); if s.is_empty() || s.len() > 20000 { return; } self.copied.retain(|x| x != s); self.copied.insert(0, s.into()); self.copied.truncate(24); self.fresh = self.now; self.dirty = true; }
    /// What the microphone heard.
    pub fn heard(&mut self, s: &str) { self.ear = Ear::Off; self.dirty = true; let s = s.trim(); if s.is_empty() { return; } self.finish(); let gap = if self.before.is_empty() || self.before.ends_with([' ', '\n', '(']) { "" } else { " " }; self.put(0, &format!("{gap}{s} ")); self.spaced = true; self.again(); self.shift_auto(); self.lay(); }

    // ---- what comes out
    fn say(&mut self, what: &str, v: Value) { self.out.push(json!([what, v])); }
    fn feel(&mut self, what: &str) { self.say("feel", json!(what)); }
    /// So many characters in front of the caret go, and this comes.
    fn put(&mut self, gone: usize, s: &str) { let mut n = 0; for _ in 0..gone { match self.before.pop() { Some(c) => n += c.len_utf16(), None => n += 1 } } self.before.push_str(s); if self.before.len() > 400 { let mut i = self.before.len() - 200; while !self.before.is_char_boundary(i) { i += 1; } self.before.drain(..i); } self.say("put", json!([n, s])); self.dirty = true; }
    fn guesses(&self) -> bool { self.field.guess && self.conf.tips && !matches!(self.field.kind, Kind::Secret | Kind::Number | Kind::Phone | Kind::Mail | Kind::Web) && self.seek.is_none() }
    fn prev(&self) -> String { let b = self.before.strip_suffix(self.word.as_str()).unwrap_or(&self.before); let b = b.trim_end_matches(' '); if b.ends_with(['.', '!', '?', '\n', ',', ':', ';']) { return String::new(); } b.chars().rev().take_while(|c| wordy(*c)).collect::<Vec<_>>().into_iter().rev().collect() }
    /// What is offered now.
    fn think(&mut self) { self.waits = false; if let Some((h, at, prev)) = self.ponder() { let g = look(&self.words, &h, &at, &prev); self.settle(g); } }
    /// The same beside everything else: what was offered stays until there is something new.
    fn wonder(&mut self) { self.waits = false; let Some((h, at, prev)) = self.ponder() else { return }; if let Some(m) = &mut self.mind { m.n = m.n.wrapping_add(1); self.waits = m.to.send(Ask::Guess(m.n, h, at, prev)).is_ok(); } }
    /// What has to be looked for: what was touched, where the letters are, and the word before. None: what is offered is known without that.
    fn ponder(&mut self) -> Option<(Hits, Hits, String)> {
        self.think = false; self.dirty = true; if !self.guesses() || self.drawn { self.tips.clear(); return None; } let prev = self.prev();
        if self.word.is_empty() { self.tips.clear(); if !self.before.is_empty() && !self.before.ends_with([' ', '\n']) { return None; } let mut l = self.words.after(&prev, 3); if prev.is_empty() { for w in first(self.lang()) { if l.len() < 3 && !w.is_empty() && !l.iter().any(|x| x.to_lowercase() == w.to_lowercase()) { l.push(w.into()); } } } let up = self.shift != Shift::Off; self.tips = l.into_iter().map(|w| Tip { word: if up { cased(&w, "Aa") } else { w }, fix: false, raw: false }).collect(); return None; }
        let u = self.unit(); let f: Hits = self.word.chars().zip(self.hits.iter().map(|a| [a[0] / u, a[1] / u])).collect(); if f.len() > 24 { self.tips.clear(); return None; }
        // (the first key of a letter counts, as for `place`)
        let mut at: Hits = vec![]; for k in self.keys.iter().filter(|k| k.kind == 0) { if let What::Text(s) = &k.what { let mut i = s.chars(); if let (Some(c), None) = (i.next(), i.next()) { let c = bare(c.to_lowercase().next().unwrap_or(c)); if !at.iter().any(|a| a.0 == c) { at.push((c, [k.r.cx() / u, k.r.cy() / u])); } } } } Some((f, at, prev))
    }
    /// What was found is offered.
    fn settle(&mut self, g: Vec<Guess>) {
        self.tips.clear(); self.dirty = true; let w = self.word.clone(); let f = self.words.knows(&w); let up = w.chars().skip(1).any(char::is_uppercase) && w.chars().any(char::is_lowercase); let odd = up || w.chars().count() < 2 && !matches!(w.as_str(), "e" | "i" | "E") || self.kept.contains(&w.to_lowercase());
        // (what is a word is only changed for one that is written the same but for an accent and far more frequent)
        let mine = if f > 0 { -(f as f32) * 0.14 - 8.0 } else { 2.0 }; let same = |x: &str| x == w || cased(x, &w) == w; let best = g.iter().find(|g| !g.more && !same(&g.word)); let first_ok = g.first().is_none_or(|g| !same(&g.word)); let fix = self.conf.fix && !odd && first_ok && best.is_some_and(|b| b.score + if f > 0 { 5.0 } else { 1.0 } < mine && (f == 0 || b.cost < 0.3));
        let mut l: Vec<Tip> = vec![]; if f == 0 || fix { l.push(Tip { word: w.clone(), fix: false, raw: true }); } if fix { l.push(Tip { word: cased(&best.unwrap().word, &w), fix: true, raw: false }); }
        for g in &g { let x = cased(&g.word, &w); if l.len() < 3 && x != w && !l.iter().any(|t| t.word == x) { l.push(Tip { word: x, fix: false, raw: false }); } } if l.len() == 3 && !fix && l[0].raw { } self.tips = l;
    }
    /// The word is over: it is put right if it has to be, and learned.
    fn finish(&mut self) { if self.word.is_empty() { return; } if self.think || self.waits { self.think(); } let (typed, prev) = (std::mem::take(&mut self.word), self.prev_of()); self.hits.clear(); let fix = self.tips.iter().find(|t| t.fix).map(|t| t.word.clone()); let w = if let Some(f) = fix.filter(|_| !self.drawn) { self.put(typed.chars().count(), &f); self.undo = Some((typed, f.clone())); f } else { typed }; self.learn(&prev, &w, false); self.drawn = false; self.think = true; }
    fn prev_of(&self) -> String { let w: String = self.before.chars().rev().take_while(|c| wordy(*c)).collect(); let b = &self.before[..self.before.len() - w.len()]; let b = b.trim_end_matches(' '); if b.ends_with(['.', '!', '?', '\n', ',', ':', ';']) { return String::new(); } b.chars().rev().take_while(|c| wordy(*c)).collect::<Vec<_>>().into_iter().rev().collect() }
    fn learn(&mut self, prev: &str, w: &str, sure: bool) { if self.field.learn && self.guesses() && !w.is_empty() && self.coming.is_none() { self.words.learn(prev, w, sure); if let Some(m) = &self.mind { let _ = m.to.send(Ask::Learn(prev.into(), w.into(), sure)); } if self.unsaved == 0.0 { self.unsaved = self.now.max(0.01); } } }
    fn shift_auto(&mut self) { if self.shift == Shift::Lock { return; } let b = self.before.trim_end_matches([' ', '"', '(', '«', '“', '\'']); let start = b.is_empty() || b.ends_with('\n') || self.before.len() > b.len() && b.ends_with(['.', '!', '?', '…']); let on = self.conf.caps && !matches!(self.lang(), "ko" | "zh" | "ja") && matches!(self.field.kind, Kind::Text) && self.seek.is_none() && match self.field.caps { 0 => false, 1 => start, 2 => self.before.is_empty() || self.before.ends_with([' ', '\n', '-']), _ => true }; let to = if on { Shift::Once } else { Shift::Off }; if to != self.shift { self.shift = to; self.lay(); } }

    /// A sign was pressed, at this place.
    fn write(&mut self, s: &str, at: [f32; 2]) {
        if let Some(q) = &mut self.seek { q.push_str(&s.to_lowercase()); self.shown.jump(0.0); self.dirty = true; return; } let c = s.chars().next().unwrap_or(' '); let one = s.chars().count() == 1;
        if self.table.is_some() && one && (c.is_ascii_lowercase() || c == '\'' && !self.pre.is_empty() || c == 'ー' && !self.pre.is_empty()) && self.page == Page::Letters { self.pre.push(c); self.shown.jump(0.0); self.lay(); return; } if !self.pre.is_empty() { self.choose(0); }
        if self.lang() == "ko" && one && self.page == Page::Letters { if let Some((gone, n)) = self.hangul.add(c) { self.put(gone, &n); self.undo = None; self.off(); return; } } self.hangul.end();
        if one && wordy(c) && !(c == '\'' || c == '-') || one && matches!(c, '\'' | '-') && !self.word.is_empty() { if self.drawn { self.finish(); self.put(0, " "); } self.undo = None; self.spaced = false; self.word.push(c); self.hits.push(at); self.put(0, s); self.think = true; }
        else { self.finish(); let undo = self.undo.take(); let close = one && matches!(c, '.' | ',' | '!' | '?' | ':' | ';' | ')'); if close && self.spaced && self.before.ends_with(' ') { self.put(1, s); } else { self.put(0, s); } self.spaced = false; if let Some((a, b)) = undo { if self.before.ends_with(&format!("{b}{s}")) { self.undo = Some((format!("{a}{s}"), format!("{b}{s}"))); } } self.think = true; }
        self.off();
    }
    /// After a sign the capitals are over, and after one of these the letters are back.
    fn off(&mut self) { if self.shift == Shift::Once { self.shift = Shift::Off; self.lay(); } self.shift_auto(); }
    fn space(&mut self) {
        if let Some(q) = &mut self.seek { q.push(' '); return; } if !self.pre.is_empty() { self.choose(0); return; } self.hangul.end(); let quick = self.now - self.last_space < 0.6; self.last_space = self.now;
        if quick && self.conf.dot && matches!(self.field.kind, Kind::Text) && self.word.is_empty() && self.before.ends_with(' ') && self.before.trim_end().ends_with(|c: char| c.is_alphanumeric() || c == ')') && !self.before.ends_with("  ") { self.last_space = -9.0; self.undo = None; self.put(1, match self.lang() { "zh" | "ja" => "。", _ => ". " }); self.spaced = false; self.think = true; self.off(); return; }
        self.finish(); let undo = self.undo.take(); if self.spaced && self.before.ends_with(' ') { self.spaced = false; } else { self.put(0, if self.lang() == "ja" && self.page == Page::Letters { "　" } else { " " }); } if let Some((a, b)) = undo { if self.before.ends_with(&format!("{b} ")) { self.undo = Some((format!("{a} "), format!("{b} "))); } } self.think = true; self.off();
        // (a sign from the second page, and then a space: one goes on with letters)
        if matches!(self.page, Page::Signs | Page::More) { self.page = Page::Letters; self.lay(); }
    }
    fn delete(&mut self, whole: bool) {
        self.last_space = -9.0; if let Some(q) = &mut self.seek { q.pop(); self.dirty = true; return; } if self.pre.pop().is_some() { self.shown.jump(0.0); self.lay(); return; }
        if let Some((a, b)) = self.undo.take() { if self.before.ends_with(&b) { let n = b.chars().count(); let w = a.trim_end().to_string(); self.kept.insert(w.to_lowercase()); self.put(n, w.as_str()); self.again(); self.off(); return; } }
        if let Some((gone, n)) = self.hangul.back() { self.put(gone, &n); return; } self.spaced = false;
        let n = if whole || self.drawn && !self.word.is_empty() { let t = self.before.trim_end(); let s = self.before.chars().count() - t.chars().count(); (s + t.chars().rev().take_while(|c| !c.is_whitespace()).count()).max(1) } else { last_sign(&self.before) }; self.drawn = false;
        if self.before.is_empty() { self.say("erase", Value::Null); } else { self.put(n, ""); } self.again(); self.shift_auto();
    }
    fn enter(&mut self) { if !self.pre.is_empty() { let p = std::mem::take(&mut self.pre); let p = self.table.as_ref().map_or(p.clone(), |t| t.plain(&p)); self.put(0, &p); self.lay(); return; } if self.seek.take().is_some() { self.lay(); return; } self.hangul.end(); self.finish(); self.undo = None; self.say("enter", json!(self.field.enter)); if self.field.lines { self.before.push('\n'); } self.think = true; self.off(); }
    /// One of the words that are offered.
    fn take(&mut self, i: usize) {
        if self.offering() { if let Some(o) = self.offers.get(i) { let id = o[0].clone(); self.say("key", json!(id)); self.offers.clear(); self.dirty = true; } return; }
        if let Some(q) = self.seek.clone() { if let Some(e) = found(&q).get(i) { self.emoji(e); } return; } if !self.pre.is_empty() { self.choose(i); return; }
        let Some(t) = self.tips.get(i).cloned() else { return }; let prev = self.prev(); let n = self.word.chars().count(); if t.raw { self.kept.insert(t.word.to_lowercase()); } self.put(n, &format!("{} ", t.word)); self.word.clear(); self.hits.clear(); self.drawn = false; self.undo = None; self.spaced = true; self.learn(&prev, &t.word, t.raw); self.think = true; self.shift = if self.shift == Shift::Once { Shift::Off } else { self.shift }; self.shift_auto(); self.lay();
    }
    /// One of the readings of what was typed.
    fn choose(&mut self, i: usize) { let Some(t) = &self.table else { return }; let l = t.find(&self.pre, 40); let Some((w, n)) = l.get(i).cloned() else { let p = std::mem::take(&mut self.pre); self.put(0, &p); self.lay(); return }; let rest: String = self.pre.chars().skip(n).collect(); self.pre = rest.trim_start_matches('\'').into(); self.put(0, &w); self.shown.jump(0.0); self.lay(); }
    fn emoji(&mut self, s: &str) { self.finish(); self.undo = None; self.put(0, s); self.recent.retain(|x| x != s); self.recent.insert(0, s.into()); self.recent.truncate(32); if self.unsaved == 0.0 { self.unsaved = self.now.max(0.01); } self.think = true; }
    fn turn_to(&mut self, i: usize) { self.finish(); self.pre.clear(); self.hangul.end(); self.lang = i % self.conf.langs.len().max(1); self.page = Page::Letters; self.shift = Shift::Off; self.named = self.now; self.turn.snap(0.0); self.turn.set(1.0); self.load(); self.unsaved = self.now.max(0.01); self.shift_auto(); self.lay(); self.again(); }

    // ---- fingers
    pub fn down(&mut self, id: i32, x: f32, y: f32) {
        // (whoever writes quickly puts the next finger down before the last one is up)
        let l: Vec<i32> = self.taps.iter().filter(|t| t.mode == Mode::Key && t.key.is_some_and(|k| matches!(self.keys[k].what, What::Text(_) | What::Space))).map(|t| t.id).collect(); for i in l { let a = self.taps.iter().find(|t| t.id == i).map(|t| t.at).unwrap_or([x, y]); self.up(i, a[0], a[1]); }
        let mut tap = Tap { id, from: [x, y], at: [x, y], key: None, began: self.now, mode: Mode::Key, path: vec![[x, y]], again: 0.0, times: 0 }; self.dirty = true; self.sides.reset();
        if self.langs.goal() > 0.5 { tap.mode = Mode::Lang; self.pick = self.lang_at(x, y); self.taps.push(tap); return; }
        if self.ear != Ear::Off && y < self.high() - self.foot() { tap.mode = Mode::Over; self.taps.push(tap); return; }
        if y < self.top() && !matches!(self.page, Page::Emoji | Page::Copied) || matches!(self.page, Page::Emoji | Page::Copied) && y < self.high() - self.foot() - self.pitch() + 4.0 { tap.mode = Mode::Bar; self.pick = self.bar_at(x, y); if self.pick.is_some() { self.feel("light"); } self.shown.drag(0.0); self.list.drag(0.0); self.taps.push(tap); return; }
        if let Some(i) = self.hit(x, y) { tap.key = Some(i); self.keys[i].down.set(1.0); let w = self.keys[i].what.clone(); self.feel(match w { What::Del => "delete", What::Enter => "return", What::Space => "space", _ => "key" });
            match w { What::Del => { self.delete(false); tap.again = self.now + 0.42; }
                What::Shift => { let quick = self.now - self.shifted < 0.32; self.shifted = self.now; self.shift = match self.shift { _ if quick => Shift::Lock, Shift::Off => Shift::Once, _ => Shift::Off }; self.lay(); }
                What::Go(p) => { if matches!(self.page, Page::Letters) && p == Page::Signs { tap.mode = Mode::Slide; } self.seek = None; self.page = p; self.turn.snap(0.0); self.turn.set(1.0); self.lay(); tap.key = self.hit(x, y); if self.page == Page::Letters { self.shift_auto(); } }
                What::Emoji => { self.finish(); self.page = Page::Emoji; self.turn.snap(0.0); self.turn.set(1.0); let from = if self.recent.is_empty() { self.tab_y(1) } else { 0.0 }; self.lay(); self.list = Scroller::default(); let (all, see) = self.list_size(); self.list.bounds(all, see); self.list.jump(from); tap.key = None; tap.mode = Mode::Over; }
                What::Tab(g) => { let y = self.tab_y(g); self.list.to(y); } _ => {} } }
        self.taps.push(tap);
    }
    pub fn moved(&mut self, id: i32, x: f32, y: f32) {
        let Some(k) = self.taps.iter().position(|t| t.id == id) else { return }; if self.taps[k].key.is_some_and(|i| i >= self.keys.len()) { self.taps[k].key = None; self.taps[k].mode = Mode::Over; } let u = self.unit(); let mut t = std::mem::replace(&mut self.taps[k], Tap { id: i32::MIN, from: [0.0; 2], at: [0.0; 2], key: None, began: 0.0, mode: Mode::Over, path: vec![], again: 0.0, times: 0 }); let old = t.at; t.at = [x, y]; self.dirty = true;
        match t.mode {
            Mode::Key => if let Some(i) = t.key { match self.keys[i].what.clone() {
                What::Space => if (x - t.from[0]).abs() > 16.0 { t.mode = Mode::Caret(0); t.from[0] = x; self.finish(); self.undo = None; self.keys[i].down.set(0.0); self.feel("light"); }
                What::Text(_) if self.page == Page::Letters && self.conf.draw && self.guesses() && self.words.any() && self.taps.len() == 1 && self.keys[i].kind == 0 => { let l = t.path[t.path.len() - 1]; if (l[0] - x).hypot(l[1] - y) > 2.0 { t.path.push([x, y]); } if (x - t.from[0]).hypot(y - t.from[1]) > u * 0.9 && !self.keys[i].area.inset(-3.0).has(x, y) { t.mode = Mode::Draw; self.keys[i].down.set(0.0); t.key = None; } }
                What::Text(_) => if let Some(n) = self.hit(x, y).filter(|n| *n != i && matches!(self.keys[*n].what, What::Text(_))) { self.keys[i].down.set(0.0); self.keys[n].down.set(1.0); t.key = Some(n); t.began = self.now; }
                _ => {} } }
            Mode::Slide => { let n = self.hit(x, y).filter(|n| matches!(self.keys[*n].what, What::Text(_))); if n != t.key { if let Some(i) = t.key { self.keys[i].down.set(0.0); } if let Some(n) = n { self.keys[n].down.set(1.0); self.feel("light"); } t.key = n; } }
            Mode::More(_) => if let Some(i) = t.key { let (r, w) = self.bubble(i); let n = self.keys[i].more.len(); let back = self.backwards(i); let j = (((x - r.x - 5.0) / w).floor().max(0.0) as usize).min(n - 1); let j = if back { n - 1 - j } else { j }; if t.mode != Mode::More(j) { t.mode = Mode::More(j); self.feel("light"); } }
            Mode::Caret(n) => { let to = ((x - t.from[0]) / 9.0).round() as i32; if to != n { self.say("move", json!(to - n)); self.feel("light"); t.mode = Mode::Caret(to); } }
            Mode::Draw => { let l = t.path[t.path.len() - 1]; if (l[0] - x).hypot(l[1] - y) > 2.0 { t.path.push([x, y]); } }
            Mode::Bar | Mode::Scroll => { if t.mode == Mode::Bar && (x - t.from[0]).hypot(y - t.from[1]) > 8.0 { t.mode = Mode::Scroll; self.pick = None; } if t.mode == Mode::Scroll { self.sides.add(self.now, x, y); if matches!(self.page, Page::Emoji | Page::Copied) && self.seek.is_none() { self.list.drag(old[1] - y); } else { self.shown.drag(old[0] - x); } } }
            Mode::Lang => { let p = self.lang_at(x, y); if p != self.pick { self.pick = p; if p.is_some() { self.feel("light"); } } } Mode::Over => {}
        } self.taps[k] = t;
    }
    pub fn up(&mut self, id: i32, x: f32, y: f32) {
        let Some(k) = self.taps.iter().position(|t| t.id == id) else { return }; let t = self.taps.remove(k); self.dirty = true; if let Some(i) = t.key { if i >= self.keys.len() { return; } self.keys[i].down.set(0.0); }
        match t.mode {
            Mode::Key => if let Some(i) = t.key { let w = self.keys[i].what.clone(); match w { What::Text(s) => { let was = self.page; self.write(&s, t.at); if s == "'" && was == Page::Signs { self.page = Page::Letters; self.lay(); } } What::Space => self.space(), What::Enter => self.enter(), What::Globe => { let n = self.conf.langs.len(); if n > 1 { self.turn_to(self.lang + 1); } else { self.langs.set(1.0); } } What::Away => if self.ear == Ear::Off { self.say("hide", Value::Null); } else { self.say("ear", json!("enough")); }, _ => {} } }
            Mode::Slide => if let Some(What::Text(s)) = t.key.map(|i| self.keys[i].what.clone()) { self.write(&s, t.at); self.page = Page::Letters; self.lay(); self.shift_auto(); }
            Mode::More(j) => if let Some(s) = t.key.and_then(|i| self.keys[i].more.get(j).cloned()) { let u = t.key.map(|i| self.keys[i].r).unwrap_or_default(); self.write(&s, [u.cx(), u.cy()]); }
            Mode::Draw => self.drew(&t.path),
            Mode::Bar => { let p = self.pick.take(); if p.is_some() && p == self.bar_at(x, y) { self.press(p.unwrap()); } }
            Mode::Scroll => { let v = self.sides.get(self.now); if matches!(self.page, Page::Emoji | Page::Copied) && self.seek.is_none() { self.list.release(-v[1]); } else { self.shown.release(-v[0]); } }
            Mode::Lang => { let p = self.pick.take(); self.langs.set(0.0); if let Some(i) = p { if i < LANGS.len() + 9 { if i < self.conf.langs.len() { self.turn_to(i); } else { self.say("settings", Value::Null); } } } }
            Mode::Caret(_) | Mode::Over => {}
        }
    }
    pub fn cancel(&mut self) { for t in std::mem::take(&mut self.taps) { if let Some(i) = t.key.filter(|i| *i < self.keys.len()) { self.keys[i].down.set(0.0); } } self.pick = None; self.dirty = true; }
    fn drew(&mut self, path: &[[f32; 2]]) {
        let u = self.unit(); let p: Vec<[f32; 2]> = path.iter().map(|p| [p[0] / u, p[1] / u]).collect(); if !self.word.is_empty() { self.finish(); } let prev = self.prev_of_end(); let g = self.words.drawn(&p, &|c| self.place(c), &prev, 4); if g.is_empty() { self.feel("error"); return; }
        let like = match self.shift { Shift::Lock => "AA", Shift::Once => "Aa", _ => "aa" }; let l: Vec<String> = g.iter().map(|g| cased(&g.word, like)).collect(); if !(self.before.is_empty() || self.before.ends_with([' ', '\n', '(', '"', '\''])) { self.put(0, " "); } self.put(0, &l[0]); self.word = l[0].clone(); self.hits = vec![[-99.0; 2]; self.word.chars().count()]; self.drawn = true; self.undo = None; self.spaced = false; self.think = false; self.tips = l.into_iter().skip(1).take(3).map(|w| Tip { word: w, fix: false, raw: false }).collect(); self.off();
    }
    fn prev_of_end(&self) -> String { let b = self.before.trim_end_matches(' '); b.chars().rev().take_while(|c| wordy(*c)).collect::<Vec<_>>().into_iter().rev().collect() }

    // ---- the bar over the keys, and the lists
    /// What lies in the bar: the place, and what it is. 0..: words, 100: emoji looked for, 101: what was copied, 102: put it, 103: say it instead, 104: away with the search; 1000..: a sign of the list.
    fn bar_at(&self, x: f32, y: f32) -> Option<usize> {
        if self.page == Page::Copied { return self.cards().into_iter().find(|c| c.1.shift(0.0, -self.list.at).has(x, y) && y > self.top()).map(|c| 1000 + c.0).or((y < self.top() && x > self.w - 60.0).then_some(105)); }
        if self.page == Page::Emoji && self.seek.is_none() { if y < self.top() { return Some(100); } return self.cells(y - 1.0, y + 1.0).into_iter().find(|c| c.1.has(x, y)).map(|c| 1000 + c.0); }
        self.spots().into_iter().find(|s| s.1.has(x, y)).map(|s| s.0)
    }
    fn spots(&self) -> Vec<(usize, Rect)> {
        let (w, h) = (self.w, self.top()); if self.seek.is_some() || !self.pre.is_empty() { let mut x = if self.seek.is_some() { 128.0 } else { 12.0 } - self.shown.at; let mut v = vec![]; if self.seek.is_some() { v.push((104, rect(0.0, 0.0, 120.0, h))); } for (i, s) in self.row().iter().enumerate() { let u = (word_w(s, 21.0) + 22.0).max(42.0); if x + u > if self.seek.is_some() { 124.0 } else { 0.0 } && x < w { v.push((i, rect(x, 0.0, u, h))); } x += u; } return v; }
        if self.offering() { let n = self.offers.len().min(2); let u = w / n as f32; return (0..n).map(|i| (i, rect(u * i as f32, 0.0, u, h))).collect(); }
        let n = self.tips.len(); if n > 0 { let u = w / n.max(3) as f32; let x0 = (w - u * n as f32) / 2.0; return (0..n).map(|i| (i, rect(x0 + u * i as f32, 0.0, u, h))).collect(); }
        let mut v = vec![(100, rect(6.0, 0.0, 48.0, h)), (101, rect(56.0, 0.0, 48.0, h)), (103, rect(w - 54.0, 0.0, 48.0, h))]; if self.chip() { v.push((102, rect(110.0, 5.0, w - 172.0, h - 10.0))); } v
    }
    /// A name or a password that is kept: as long as nothing is written yet.
    fn offering(&self) -> bool { !self.offers.is_empty() && self.word.is_empty() && self.before.is_empty() && self.seek.is_none() && self.pre.is_empty() }
    /// What was copied a moment ago is offered.
    fn chip(&self) -> bool { self.now - self.fresh < 60.0 && !self.copied.is_empty() && self.field.kind != Kind::Secret }
    fn row(&self) -> Vec<String> { if let Some(q) = &self.seek { return found(q); } self.table.as_ref().map(|t| t.find(&self.pre, 40).into_iter().map(|x| x.0).collect()).unwrap_or_default() }
    fn press(&mut self, i: usize) { match i {
        100 => { self.finish(); self.seek = Some(String::new()); self.page = Page::Letters; self.shift = Shift::Off; self.shown = Scroller::default(); self.lay(); }
        101 => { self.finish(); self.page = Page::Copied; self.list = Scroller::default(); self.turn.snap(0.0); self.turn.set(1.0); self.lay(); } 102 => if let Some(s) = self.copied.first().cloned() { self.finish(); self.put(0, &s); self.fresh = -99.0; self.again(); },
        103 => { self.finish(); self.say("ear", json!("on")); } 104 => { self.seek = None; self.page = Page::Emoji; self.lay(); } 105 => { self.copied.clear(); self.dirty = true; }
        i if i >= 1000 => if self.page == Page::Copied { if let Some(s) = self.copied.get(i - 1000).cloned() { self.finish(); self.put(0, &s); self.page = Page::Letters; self.lay(); self.again(); } } else if let Some(s) = self.all().get(i - 1000).map(|s| s.1.clone()) { self.emoji(&s); }, i => self.take(i) } }
    /// The signs of the list one after the other: their part, and themselves.
    fn all(&self) -> Vec<(usize, String)> { self.recent.iter().map(|r| (0, r.clone())).chain(signs().iter().map(|s| (s.group, s.sign.to_string()))).collect() }
    fn per(&self) -> usize { ((self.w - 12.0) / CELL).floor() as usize }
    fn many(&self, g: usize) -> usize { if g == 0 { self.recent.len() } else { signs().iter().filter(|s| s.group == g).count() } }
    fn tab_y(&self, g: usize) -> f32 { let per = self.per(); (0..g).map(|i| match self.many(i) { 0 => 0.0, n => n.div_ceil(per) as f32 * CELL + 28.0 }).sum() }
    /// The cells that are seen between these heights of the screen.
    fn cells(&self, a: f32, b: f32) -> Vec<(usize, Rect)> { let per = self.per(); let u = (self.w - 12.0) / per as f32; let mut v = vec![]; let mut n = 0; for g in 0..TABS.len() { let m = self.many(g); let y0 = self.top() + self.tab_y(g) - self.list.at + 24.0; if m > 0 && y0 < b && y0 + m.div_ceil(per) as f32 * CELL > a { for i in 0..m { let y = y0 + (i / per) as f32 * CELL; if y + CELL > a && y < b { v.push((n + i, rect(6.0 + u * (i % per) as f32, y, u, CELL))); } } } n += m; } v }
    fn list_size(&self) -> (f32, f32) { let see = self.high() - self.foot() - self.pitch() + 4.0 - self.top(); if self.page == Page::Copied { (self.cards().last().map_or(0.0, |c| c.1.bottom() - self.top() + 8.0), see) } else { (self.tab_y(TABS.len()), see) } }
    fn cards(&self) -> Vec<(usize, Rect)> { let u = (self.w - 32.0) / 2.0; let mut y = [self.top() + 4.0; 2]; self.copied.iter().enumerate().map(|(i, s)| { let k = (y[1] < y[0]) as usize; let h = words_h(s, 14.0, u - 24.0, 4) + 22.0; let r = rect(12.0 + (u + 8.0) * k as f32, y[k], u, h); y[k] += h + 8.0; (i, r) }).collect() }
    fn lang_box(&self) -> Rect { let n = self.conf.langs.len() + 1; let h = 46.0 * n as f32 + 12.0; rect(12.0, (self.high() - self.foot() - h - 2.0).max(6.0), 230.0, h.min(self.high() - self.foot() - 8.0)) }
    fn lang_at(&self, x: f32, y: f32) -> Option<usize> { let r = self.lang_box(); if !r.has(x, y) { return None; } Some((((y - r.y - 6.0) / 46.0).max(0.0) as usize).min(self.conf.langs.len())) }
    fn backwards(&self, i: usize) -> bool { self.keys[i].r.cx() > self.w * 0.55 }
    /// Where the other signs of a key are, and how wide one is.
    fn bubble(&self, i: usize) -> (Rect, f32) { let k = &self.keys[i]; let n = k.more.len() as f32; let u = k.more.iter().map(|s| word_w(s, 22.0) + 18.0).fold(38.0, f32::max).min((self.w - 18.0) / n); let w = u * n + 10.0; let x = if self.backwards(i) { k.r.cx() + u / 2.0 + 5.0 - w } else { k.r.cx() - u / 2.0 - 5.0 }; (rect(x.clamp(4.0, (self.w - w - 4.0).max(4.0)), (k.r.y - 56.0).max(1.0), w, 50.0), u) }

    /// Time passes: what is held repeats itself, springs move. Whether something is still to be drawn.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.now += dt; if let Some(r) = &self.coming { match r.try_recv() { Ok((l, w, t)) => { self.coming = None; if l == self.lang() { if let Some(m) = &self.mind { let _ = m.to.send(Ask::Words(w.clone())); } self.words = w; self.table = t; self.think = true; self.lay(); } } Err(std::sync::mpsc::TryRecvError::Disconnected) => self.coming = None, _ => {} } }
        if self.think { if self.mind.is_some() { self.wonder(); } else { self.think(); } } if self.waits { let new = self.mind.as_ref().and_then(|m| m.from.try_iter().filter(|a| a.0 == m.n).last()); if let Some((_, g)) = new { self.waits = false; self.settle(g); } } let mut m = self.coming.is_some() || self.waits;
        for k in 0..self.taps.len() { let (id, mode, began, again, times, key) = { let t = &self.taps[k]; (t.id, t.mode, t.began, t.again, t.times, t.key) }; let _ = id; let Some(i) = key.filter(|i| *i < self.keys.len()) else { m |= mode == Mode::Draw; continue }; m = true; if mode != Mode::Key { continue; }
            match self.keys[i].what { What::Del if again > 0.0 && self.now >= again => { let whole = times > 14; self.delete(whole); self.feel("delete"); let t = &mut self.taps[k]; t.times += 1; t.again = self.now + if whole { 0.16 } else { 0.055 }; }
                What::Text(_) if self.now - began > 0.36 && !self.keys[i].more.is_empty() => { let j = 0; self.taps[k].mode = Mode::More(j); self.feel("heavy"); }
                What::Space if self.now - began > 0.34 => { self.finish(); self.undo = None; let t = &mut self.taps[k]; t.mode = Mode::Caret(0); t.from[0] = t.at[0]; self.keys[i].down.set(0.0); self.feel("heavy"); }
                What::Globe if self.now - began > 0.34 => { self.taps[k].mode = Mode::Lang; self.langs.set(1.0); self.feel("heavy"); } _ => {} } }
        // (a key goes down with the finger at once, and comes back softly)
        for k in &mut self.keys { k.down.spring = if k.down.goal() > 0.5 { Spring::new(0.07, 1.0) } else { Spring::new(0.30, 0.66) }; m |= k.down.tick(dt); } m |= self.langs.tick(dt) | self.turn.tick(dt) | self.rise.tick(dt); let (a, b) = self.list_size(); if matches!(self.page, Page::Emoji | Page::Copied) { self.list.bounds(a, b); m |= self.list.tick(dt); }
        if self.seek.is_some() || !self.pre.is_empty() { let w: f32 = self.row().iter().map(|s| (word_w(s, 21.0) + 22.0).max(42.0)).sum(); let x = if self.seek.is_some() { 128.0 } else { 12.0 }; self.shown.bounds(w + 12.0, self.w - x); m |= self.shown.tick(dt); }
        if self.unsaved > 0.0 && self.now - self.unsaved > 8.0 { self.save(); } m |= self.ear != Ear::Off || self.now - self.named < 1.6; let d = m || self.dirty; self.dirty = false; d
    }

    // ---- how it looks
    /// It comes up, or goes.
    pub fn rising(&self) -> bool { self.rise.moving }
    /// How much of it is there as it comes up.
    pub fn there(&self) -> f32 { self.rise.val().clamp(0.0, 1.0) }
    fn ink(&self) -> Color { if self.dark { white(0.96) } else { hex(0x101014) } }
    /// What a key is made of: one plain colour over the glass; those that write are the brightest.
    fn ground(&self, kind: u8) -> Color { match (kind, self.dark) { (0, true) => white(0.24), (0, false) => white(1.0), (1, true) => white(0.11), (1, false) => hex(0x858da0).with_a(0.32), (2, _) => hex(TINT), (4, _) => white(0.94), _ => white(0.0) } }
    pub fn draw(&mut self, c: &mut Rec) {
        let (w, h) = (self.w, self.high()); let all = rect(0.0, 0.0, w, h + 30.0); let rad = 30.0; let rise = 1.0 - self.rise.val(); let ink = self.ink(); let dark = self.dark;
        // the ground: what is behind it is blurred by the system, here is only its colour
        if self.over { c.glass(all, [rad, rad, 0.0, 0.0], gfx::Look { blur: 34.0, sat: 1.7, gain: 1.0, tint: white(0.0) }); } { let (g, a) = if dark { (hex(0x26262a), 0.60) } else { (hex(0xd1d3d9), 0.66) }; c.fill4(all, [rad, rad, 0.0, 0.0], g.with_a(if self.flat { 1.0 } else { a })); }
        c.ring4(rect(-1.0, 0.0, w + 2.0, h + 40.0), [rad, rad, 0.0, 0.0], 0.7, white(if dark { 0.14 } else { 0.5 }));
        let turn = self.turn.val(); let list = matches!(self.page, Page::Emoji | Page::Copied) && self.seek.is_none();
        c.with(|c| { c.clip_round(rect(0.0, 0.0, w, h), [rad, rad, 0.0, 0.0]); c.shift(0.0, rise * 14.0); if list { self.list_draw(c, ink); } else { self.bar_draw(c, ink); } });
        let hears = self.ear != Ear::Off; let caret = self.taps.iter().any(|t| matches!(t.mode, Mode::Caret(_))); let dim = if caret { 0.0 } else { 1.0 };
        // the keys: those beside the one that is pressed make room
        let hot: Vec<[f32; 3]> = self.keys.iter().filter(|k| k.down.val().abs() > 0.02 && !matches!(k.what, What::Globe | What::Away)).map(|k| [k.r.cx(), k.r.cy(), k.down.val().clamp(-0.4, 1.2)]).collect();
        for k in &self.keys {
            let d = k.down.val().clamp(-0.3, 1.2); let foot = matches!(k.what, What::Globe | What::Away); let r = k.r; let on = matches!(&k.what, What::Tab(g) if self.tab_now() == *g);
            if hears && !foot { continue; } c.with(|c| { let mut by = [0.0f32, rise * (22.0 + 15.0 * ((r.y - self.top()) / self.pitch()).max(0.0))]; for [x, y, d] in &hot { let (dx, dy) = (r.cx() - x, r.cy() - y); let l = dx.hypot(dy); if l > 3.0 && !foot { let q = 3.4 * d * (-l / 44.0).exp() / l; by[0] += dx * q; by[1] += dy * q; } } c.shift(by[0], by[1]); if !foot && turn < 0.999 { c.fade(0.35 + 0.65 * turn.clamp(0.0, 1.0)); c.zoom(0.985 + 0.015 * turn, w / 2.0, h / 2.0); } c.zoom(1.0 - 0.075 * d, r.cx(), r.cy()); let rad = if k.kind == 3 { r.h / 2.0 } else if self.wide { 9.0 } else { 12.5 };
                if k.kind != 3 { if !dark && k.kind == 0 { c.shadow(r, rad, 1.5, 1.0, black(0.28), false); } c.fill(r, rad, self.ground(k.kind)); if d > 0.01 { c.fill(r, rad, if dark { white(0.24 * d) } else { black(0.10 * d) }); } } else if d > 0.01 || on { c.fill(r.mid(r.w.min(34.0), 32.0), 12.0, ink.with_a(0.14 * d.max(on as u8 as f32))); }
                if !foot { c.fade(dim); } let col = match k.kind { 2 => white(1.0), 4 => hex(0x101014), 3 => ink.with_a(if on { 1.0 } else { 0.62 }), _ => ink };
                if !k.sym.is_empty() { let z = if k.kind == 3 && !foot { 18.0 } else { 23.0 }; let s = if matches!(k.what, What::Away) && hears { "stop.fill" } else { k.sym }; c.symbol(s, r.mid(z, z), if matches!(k.what, What::Away) && hears { hex(0xff453a) } else { col }); }
                else if k.what == What::Space { let s = if !k.label.is_empty() { k.label.clone() } else { LANGS.iter().find(|l| l.0 == self.lang()).map_or("", |l| l.1).to_string() }; let a = 0.42 + 0.5 * ramp(1.4 - (self.now - self.named), 0.0, 0.5); word(c, &s, 14.0, 500, Align::Center, rect(r.x, r.cy() - 9.5, r.w, 20.0), ink.with_a(a)); }
                else { let long = k.label.chars().count() > 1; let pad = matches!(self.page, Page::Number | Page::Phone); let z = if long { 16.0 } else if pad { 26.0 } else if self.wide { 20.0 } else { 24.0 }; let lift = if pad && !k.hint.is_empty() { 7.0 } else { 0.0 }; word(c, &k.label, z, if long { 500 } else { 400 }, Align::Center, rect(r.x - 8.0, r.cy() - z * 0.7 - lift, r.w + 16.0, z * 1.4), col); if !k.hint.is_empty() { if pad { word(c, &k.hint, 10.5, 600, Align::Center, rect(r.x, r.cy() + 9.0, r.w, 14.0), ink.with_a(0.5)); } else { word(c, &k.hint, 9.5, 500, Align::End, rect(r.x, r.y + 2.0, r.w - 4.5, 12.0), ink.with_a(0.42)); } } }
            });
        }
        // what a finger draws
        for t in self.taps.iter().filter(|t| t.mode == Mode::Draw) { let n = t.path.len(); let from = n.saturating_sub(60); for (i, p) in t.path[from..].windows(2).enumerate() { let k = (i + 1) as f32 / (n - from) as f32; let (a, b) = (p[0], p[1]); let steps = ((a[0] - b[0]).hypot(a[1] - b[1]) / 2.5).ceil().max(1.0) as usize; for s in 0..steps { let q = s as f32 / steps as f32; let z = 2.0 + 7.0 * k; c.fill(rect(a[0] + (b[0] - a[0]) * q - z / 2.0, a[1] + (b[1] - a[1]) * q - z / 2.0, z, z), z / 2.0, hex(TINT).with_a(0.25 + 0.55 * k)); } } }
        // the letter over the finger, larger; or all that the key has
        for t in &self.taps { let Some(i) = t.key.filter(|i| *i < self.keys.len()) else { continue }; let k = &self.keys[i]; let ground = if dark { hex(0x5c5c61) } else { white(1.0) };
            match t.mode { Mode::Key | Mode::Slide if k.kind == 0 && k.what != What::Space && k.label.chars().count() < 2 && !matches!(self.page, Page::Number | Page::Phone) && self.field.kind != Kind::Secret => { let d = k.down.val().clamp(0.0, 1.15); if d > 0.05 { let z = (k.r.w + 16.0).max(48.0); let r = rect((k.r.cx() - z / 2.0).clamp(3.0, w - z - 3.0), (k.r.y - 58.0).max(1.0), z, 54.0); c.with(|c| { c.zoom(0.5 + 0.5 * d, r.cx(), r.bottom() + 10.0); c.fade(ramp(d, 0.05, 0.4)); c.shadow(r, 20.0, 18.0, 6.0, black(0.42), false); let neck = k.r.w * 0.62; c.fill(rect(k.r.cx() - neck / 2.0, r.bottom() - 16.0, neck, 24.0), 9.0, ground); c.fill(r, 20.0, ground); word(c, &k.label, 31.0, 400, Align::Center, rect(r.x, r.cy() - 21.0, r.w, 44.0), ink); }); } }
                Mode::More(j) => { let (r, u) = self.bubble(i); let back = self.backwards(i); let n = k.more.len(); c.shadow(r, 20.0, 20.0, 7.0, black(0.42), false); c.fill(r, 20.0, ground); for (m, s) in k.more.iter().enumerate() { let x = if back { n - 1 - m } else { m }; let q = rect(r.x + 5.0 + u * x as f32, r.y + 5.0, u, r.h - 10.0); if m == j { c.fill(q, 15.0, self.ground(2)); } word(c, s, 23.0, 400, Align::Center, rect(q.x, q.cy() - 16.0, q.w, 32.0), if m == j { white(1.0) } else { ink }); } } _ => {} }
        }
        if hears { self.ear_draw(c, ink); } let k = self.langs.val(); if k > 0.01 { self.langs_draw(c, k.clamp(0.0, 1.1), ink); }
    }
    fn tab_now(&self) -> usize { (0..TABS.len()).rev().find(|g| self.many(*g) > 0 && self.tab_y(*g) <= self.list.at + 30.0).unwrap_or(1) }
    fn bar_draw(&self, c: &mut Rec, ink: Color) {
        let h = self.top(); let spots = self.spots(); let at = |n: usize| spots.iter().find(|s| s.0 == n).map(|s| s.1); let y = h / 2.0 + 2.0; let pressed = |c: &mut Rec, n: usize, r: Rect| if self.pick == Some(n) { c.fill(r.inset2(3.0, 6.0), 12.0, ink.with_a(0.13)); };
        if self.seek.is_some() || !self.pre.is_empty() { let row = self.row(); let x0 = if let Some(q) = &self.seek { 124.0_f32.min(124.0 + 0.0 * q.len() as f32) } else { 0.0 }; c.with(|c| { c.clip(rect(x0, 0.0, self.w - x0, h)); for (i, r) in spots.iter().filter(|s| s.0 < 100) { pressed(c, *i, *r); if self.seek.is_none() && *i == 0 && self.pick.is_none() { c.fill(rect(r.x + 3.0, 17.0, r.w - 6.0, h - 19.0), 9.0, ink.with_a(0.1)); } word(c, &row[*i], if self.seek.is_some() { 25.0 } else { 20.0 }, 400, Align::Center, rect(r.x, y - if self.seek.is_some() { 18.0 } else { 9.5 }, r.w, 34.0), ink); } });
            if let Some(q) = &self.seek { let r = rect(8.0, 7.0, 112.0, h - 12.0); c.fill(r, r.h / 2.0, ink.with_a(0.1)); c.symbol("x.bold", rect(r.x + 10.0, r.cy() - 6.5, 13.0, 13.0), ink.with_a(0.6)); let s = if q.is_empty() { t("Search") } else { q.clone() }; word(c, &s, 14.5, 500, Align::Start, rect(r.x + 30.0, r.cy() - 10.0, r.w - 38.0, 20.0), ink.with_a(if q.is_empty() { 0.45 } else { 1.0 })); if row.is_empty() && !q.is_empty() { word(c, &t("Nothing found"), 14.0, 400, Align::Start, rect(136.0, y - 10.0, 200.0, 20.0), ink.with_a(0.5)); } }
            else if let Some(p) = &self.table { word(c, &p.plain(&self.pre), 11.5, 600, Align::Start, rect(18.0, 3.0, self.w - 36.0, 14.0), hex(TINT)); } return; }
        if self.offering() { for (i, o) in self.offers.iter().take(2).enumerate() { let Some(r) = at(i) else { continue }; let r = r.inset2(4.0, 5.0); c.fill(r, 14.0, ink.with_a(if self.pick == Some(i) { 0.2 } else { 0.1 })); c.symbol(if o[0] == "new" { "sparkle.fill" } else { "key.fill" }, rect(r.x + 11.0, r.cy() - 9.0, 18.0, 18.0), hex(TINT)); let two = !o[2].is_empty(); word(c, &o[1], if two { 14.0 } else { 15.0 }, 600, Align::Start, rect(r.x + 37.0, r.cy() - if two { 16.5 } else { 10.0 }, r.w - 45.0, 20.0), ink); if two { word(c, &o[2], 11.5, 450, Align::Start, rect(r.x + 37.0, r.cy() + 1.0, r.w - 45.0, 16.0), ink.with_a(0.6)); } } if let Some(r) = at(103) { pressed(c, 103, r); c.symbol("caret-down.bold", rect(r.cx() - 11.0, y - 11.0, 22.0, 22.0), ink.with_a(0.62)); } return; }
        let n = self.tips.len(); for (i, t) in self.tips.iter().enumerate() { let Some(r) = at(i) else { continue }; pressed(c, i, r); if t.fix { let q = r.inset2(5.0, 7.0); c.fill(q, q.h / 2.0, self.ground(1)); } let s = if t.raw { format!("“{}”", t.word) } else { t.word.clone() }; let mut z = 17.0; while word_w(&s, z) > r.w - 14.0 && z > 11.0 { z -= 1.0; } word(c, &s, z, if t.fix { 600 } else { 450 }, Align::Center, rect(r.x + 4.0, y - z * 0.72, r.w - 8.0, z * 1.5), ink.with_a(if t.raw { 0.75 } else { 1.0 })); if i + 1 < n { c.fill(rect(r.right() - 0.5, y - 10.0, 1.0, 20.0), 0.5, ink.with_a(0.14)); } }
        if n == 0 { for (k, s) in [(100, "smiley.bold"), (101, "clipboard-text.bold"), (103, "microphone.bold")] { if let Some(r) = at(k) { pressed(c, k, r); c.symbol(s, rect(r.cx() - 11.0, y - 11.0, 22.0, 22.0), ink.with_a(0.62)); } } if let Some(r) = at(102) { c.fill(r, r.h / 2.0, ink.with_a(if self.pick == Some(102) { 0.2 } else { 0.1 })); c.symbol("clipboard-text.bold", rect(r.x + 12.0, r.cy() - 8.0, 16.0, 16.0), ink.with_a(0.7)); let s = self.copied[0].split_whitespace().collect::<Vec<_>>().join(" "); word(c, &s, 14.0, 500, Align::Start, rect(r.x + 36.0, r.cy() - 9.5, r.w - 50.0, 20.0), ink); } }
    }
    fn list_draw(&mut self, c: &mut Rec, ink: Color) {
        let (w, top) = (self.w, self.top()); let low = self.high() - self.foot() - self.pitch() + 4.0; let see = rect(0.0, top, w, low - top);
        if self.page == Page::Copied { word(c, &t("Copied before"), 16.0, 600, Align::Start, rect(18.0, top / 2.0 - 9.0, w - 90.0, 22.0), ink); if self.copied.is_empty() { word(c, &t("What you copy is kept here until the phone restarts."), 14.0, 400, Align::Center, rect(30.0, see.cy() - 10.0, w - 60.0, 20.0), ink.with_a(0.5)); return; } c.symbol("trash.bold", rect(w - 38.0, top / 2.0 - 9.0, 20.0, 20.0), ink.with_a(0.65)); c.with(|c| { c.clip(see); for (i, r) in self.cards() { let r = r.shift(0.0, -self.list.at); if r.bottom() < see.y || r.y > see.bottom() { continue; } c.fill(r, 14.0, ink.with_a(if self.pick == Some(1000 + i) { 0.2 } else { 0.09 })); words(c, &self.copied[i], 14.0, 400, Align::Start, rect(r.x + 12.0, r.y + 11.0, r.w - 24.0, r.h - 22.0), 4, ink); } }); return; }
        let r = rect(12.0, 7.0, w - 24.0, top - 12.0); c.fill(r, r.h / 2.0, ink.with_a(if self.pick == Some(100) { 0.18 } else { 0.09 })); c.symbol("magnifying-glass.bold", rect(r.x + 13.0, r.cy() - 7.5, 15.0, 15.0), ink.with_a(0.5)); word(c, &t("Search emoji"), 14.5, 400, Align::Start, rect(r.x + 38.0, r.cy() - 10.0, r.w - 50.0, 20.0), ink.with_a(0.5));
        let all = self.all(); c.with(|c| { c.clip(see); for g in 0..TABS.len() { if self.many(g) == 0 { continue; } let y = top + self.tab_y(g) - self.list.at; if y > see.bottom() || y < see.y - 30.0 { continue; } word(c, &t(TABS[g].2), 12.0, 600, Align::Start, rect(14.0, y + 5.0, w - 28.0, 16.0), ink.with_a(0.5)); } for (i, r) in self.cells(see.y, see.bottom()) { if self.pick == Some(1000 + i) { c.fill(r.inset(2.0), 12.0, ink.with_a(0.16)); } let s = &all[i].1; let z = if all[i].0 == 10 { 22.0 } else { 30.0 }; word(c, s, z, 400, Align::Center, rect(r.x - 6.0, r.cy() - z * 0.7, r.w + 12.0, z * 1.4), ink); } });
    }
    fn ear_draw(&self, c: &mut Rec, ink: Color) {
        let y = self.top() + self.pitch() * 2.0; let w = self.w; match self.ear { Ear::Hears(l) => { let n = 27; for i in 0..n { let a = (i as f32 - 13.0) / 13.0; let k = 0.12 + (l * (1.0 - a * a) * (0.62 + 0.38 * (self.now * 7.0 + i as f32 * 1.7).sin())).clamp(0.0, 1.0); let h = 8.0 + 92.0 * k; c.fill(rect(w / 2.0 - 2.5 + (i as f32 - 13.0) * 10.0, y - h / 2.0, 5.0, h), 2.5, hex(TINT).mix(hex(0xbf5af2), (a + 1.0) / 2.0)); } word(c, &t("I am listening"), 15.0, 500, Align::Center, rect(0.0, y + 62.0, w, 22.0), ink.with_a(0.7)); }
            _ => { for i in 0..3 { let k = 0.5 + 0.5 * (self.now * 5.0 - i as f32 * 0.8).sin(); let z = 9.0 + 4.0 * k; c.fill(rect(w / 2.0 - 24.0 + 24.0 * i as f32 - z / 2.0, y - z / 2.0, z, z), z / 2.0, ink.with_a(0.4 + 0.5 * k)); } word(c, &t("One moment"), 15.0, 500, Align::Center, rect(0.0, y + 30.0, w, 22.0), ink.with_a(0.7)); } }
    }
    fn langs_draw(&self, c: &mut Rec, k: f32, ink: Color) { let r = self.lang_box(); c.with(|c| { c.zoom(0.6 + 0.4 * k, r.x + 20.0, r.bottom()); c.fade(ramp(k, 0.0, 0.6)); c.shadow(r, 20.0, 24.0, 8.0, black(0.4), false); c.fill(r, 20.0, if self.dark { hex(0x2c2c33) } else { hex(0xffffff) }); c.ring(r, 20.0, 1.0, white(if self.dark { 0.14 } else { 0.0 })); for i in 0..=self.conf.langs.len() { let q = rect(r.x + 6.0, r.y + 6.0 + 46.0 * i as f32, r.w - 12.0, 46.0); if self.pick == Some(i) { c.fill(q, 14.0, hex(TINT)); } let col = if self.pick == Some(i) { white(1.0) } else { ink }; let (s, sym) = match self.conf.langs.get(i) { Some(l) => (LANGS.iter().find(|x| x.0 == l).map_or(l.clone(), |x| x.1.to_string()), if i == self.lang { "check.bold" } else { "" }), None => (t("Keyboard settings"), "gear-six.bold") }; word(c, &s, 16.0, 500, Align::Start, rect(q.x + 14.0, q.cy() - 11.0, q.w - 50.0, 22.0), col); if !sym.is_empty() { c.symbol(sym, rect(q.right() - 32.0, q.cy() - 9.0, 18.0, 18.0), col); } } }); }
}

/// Part of a word: letters, and what is written in the middle of one.
fn wordy(c: char) -> bool { c.is_alphabetic() || c == '\'' || c == '’' || c == '-' }
/// So many characters are one sign: an emoji is often made of several.
fn last_sign(s: &str) -> usize { let v: Vec<char> = s.chars().rev().take(16).collect(); let flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c); let joins = |c: char| matches!(c, '\u{FE0F}' | '\u{200D}' | '\u{20E3}') || ('\u{1F3FB}'..='\u{1F3FF}').contains(&c) || ('\u{E0020}'..='\u{E007F}').contains(&c) || ('\u{300}'..='\u{36F}').contains(&c); let mut n = 0; loop { while n < v.len() && joins(v[n]) { n += 1; } if n < v.len() { n += 1; if flag(v[n - 1]) && n < v.len() && flag(v[n]) { n += 1; } } if n < v.len() && v[n] == '\u{200D}' { continue; } return n.max(1); } }
/// Emoji for these words, the best first.
fn found(q: &str) -> Vec<String> { let q = wits::plain(q.trim()); if q.is_empty() { return ["😂", "❤️", "👍", "😊", "🔥", "🎉", "🙏", "😍"].map(String::from).to_vec(); } let mut l: Vec<(i32, &Sign)> = signs().iter().filter(|s| s.group != 10).filter_map(|s| { let k = s.words.split_whitespace().map(|w| if w == q { 3 } else if w.starts_with(&q) { 2 } else { 0 }).max().unwrap_or(0).max(if q.contains(' ') && s.words.contains(&q) { 3 } else { 0 }); (k > 0).then_some((k, s)) }).collect(); l.sort_by_key(|x| -x.0); l.into_iter().take(40).map(|x| x.1.sign.to_string()).collect() }

impl Keys {
    /// Presses the key with this on it, for tests and scripts: a letter, or shift, del, space, enter, 123, abc, emoji, globe.
    pub fn hit_key(&mut self, s: &str) -> bool { let i = self.keys.iter().position(|k| match &k.what { What::Text(x) => x == s || x.to_lowercase() == s, What::Shift => s == "shift", What::Del => s == "del", What::Space => s == "space" || s == " ", What::Enter => s == "enter", What::Go(Page::Signs) => s == "123", What::Go(Page::More) => s == "#+=", What::Go(Page::Letters) => s == "abc", What::Emoji => s == "emoji", What::Globe => s == "globe", What::Away => s == "away", _ => false }); let Some(i) = i else { return false }; let r = self.keys[i].r; self.down(1, r.cx(), r.cy()); self.tick(0.03); self.up(1, r.cx(), r.cy()); self.tick(0.03); true }
    pub fn key_at(&self, s: &str) -> Option<[f32; 2]> { self.keys.iter().find(|k| matches!(&k.what, What::Text(x) if x.to_lowercase() == s) || s == "space" && k.what == What::Space).map(|k| [k.r.cx(), k.r.cy()]) }
    pub fn tip(&mut self, i: usize) { self.take(i); }
    pub fn seen(&self) -> Vec<String> { self.tips.iter().map(|t| format!("{}{}", t.word, if t.fix { "!" } else { "" })).collect() }
}

#[cfg(test)]
mod tests { use super::*;
    /// A field that does what it is told, as an app does.
    fn after(k: &mut Keys, s: &mut String) { for o in std::mem::take(&mut k.out) { if o[0] == "put" { let mut n = o[1][0].as_u64().unwrap(); while n > 0 { match s.pop() { Some(c) => n -= (c.len_utf16() as u64).min(n), None => break } } s.push_str(o[1][1].as_str().unwrap()); } } }
    fn new(lang: &str) -> Keys { std::env::set_var("ASTRA_ASSETS", concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")); let mut k = Keys::new(384.0, 3.0); k.set(Conf { langs: vec![lang.into(), "en".into()], ..Default::default() }); k.begin(Field { caps: 1, guess: true, learn: true, ..Default::default() }, ""); k.wait(); k }
    fn kind(k: &mut Keys, w: &str) -> String { let mut s = String::new(); for c in w.chars() { assert!(k.hit_key(&c.to_string()), "no key {c}"); after(k, &mut s); } s }
    /// Fingers of every kind, two of them at once, in every language and field: it goes on, what it takes away was there, and it comes to rest.
    #[test] fn after_everything_it_comes_to_rest() {
        let long = if std::env::var("LONG").is_ok() { 40 } else { 2 }; let mut l: Vec<String> = vec![]; for (i, lang) in ["it", "en", "de", "fr", "es", "pt", "ru", "uk", "ja", "ko", "zh"].iter().enumerate() { let mut k = new(lang); k.set(Conf { langs: vec![lang.to_string(), "en".into(), "ko".into(), "ja".into()], digits: i % 2 == 0, ..Default::default() }); k.wait(); for seed in 1..=long * 6u64 {
            let mut r = (seed + 100 * i as u64).wrapping_mul(0x9e3779b97f4a7c15); let mut n = |m: u32| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; ((r >> 33) as u32) % m }; let mut s = String::new();
            k.begin(Field { kind: [Kind::Text, Kind::Text, Kind::Mail, Kind::Web, Kind::Secret, Kind::Number, Kind::Phone][n(7) as usize], caps: n(4) as u8, lines: n(2) == 0, guess: n(4) > 0, learn: n(2) == 0, enter: ["", "send", "search"][n(3) as usize].into() }, "");
            for _ in 0..150 { let (w, h) = (384.0, k.high()); let (x, y) = (n(384) as f32, n(h as u32) as f32); match n(12) {
                0 => { k.down(0, x, y); let m = n(50); for _ in 0..n(20) { k.tick(0.02); k.moved(0, x + n(m + 1) as f32 * 3.0 - m as f32, y + n(m + 1) as f32 - m as f32 / 2.0); } k.up(0, x, y); } 1 => { k.down(0, x, y); k.tick(0.03); k.down(1, w - x, y); k.up(0, x, y); k.tick(0.03); if n(3) == 0 { k.cancel(); } else { k.up(1, w - x, y); } }
                2 => { k.down(0, x, y); for _ in 0..60 { k.tick(0.01); } k.up(0, x + 30.0, y); } 3 => { k.size([320.0, 384.0, 780.0][n(3) as usize], 3.0); k.size(384.0, 3.0); } 4 => k.copy("ciao\n\u{1f600} a"), 5 => k.heard("domani"), 6 if n(4) == 0 => { s.clear(); k.text("", false); } _ => { k.down(0, x, y); k.tick(0.02); k.up(0, x, y); } }
                let was = s.clone(); for o in std::mem::take(&mut k.out) { if o[0] == "put" { let mut m = o[1][0].as_u64().unwrap(); while m > 0 { let Some(c) = s.pop() else { /* (a step back in an empty field is no harm) */ assert!(o[1][1].as_str() == Some(""), "{lang} {seed}: it takes away more than there was: {o:?}, {:?} before {was:?}, {:?}", k.word, k.before); break }; m -= (c.len_utf16() as u64).min(m); } s.push_str(o[1][1].as_str().unwrap()); } } k.tick(0.01); if n(9) == 0 { k.draw(&mut Rec::new(384, 330, 1.0)); }
            } k.cancel(); k.wait(); for i in 0..800 { k.tick(0.01); if i % 40 == 0 { k.draw(&mut Rec::new(384, 330, 1.0)); } } if (0..20).all(|_| { let m = k.tick(0.01); k.draw(&mut Rec::new(384, 330, 1.0)); m }) { l.push(format!("{lang} {seed}")); }
        } } assert!(l.is_empty(), "never at rest: {l:?}");
    }
    #[test] fn it_writes_what_was_meant() {
        let mut k = new("it"); assert_eq!(k.shift, Shift::Once); assert_eq!(kind(&mut k, "ciao cisa fai "), "Ciao cosa fai "); assert_eq!(k.shift, Shift::Off);
        // a step back right after it gives back what was written, and it is left alone from then on
        let mut k = new("it"); let mut s = kind(&mut k, "ciao cisa "); k.hit_key("del"); after(&mut k, &mut s); assert_eq!(s, "Ciao cisa"); k.hit_key(" "); after(&mut k, &mut s); assert_eq!(s, "Ciao cisa ");
        // two spaces are a full stop, and a capital follows
        let mut k = new("it"); assert_eq!(kind(&mut k, "perche no  ora"), "Perché no. Ora"); let mut k = new("it"); assert_eq!(kind(&mut k, "piu"), "Piu"); assert!(k.seen().contains(&"Più!".to_string()), "{:?}", k.seen());
        // a word that is offered brings its space, and the full stop takes it away again
        let mut k = new("it"); let mut s = kind(&mut k, "buongio"); let t = k.seen(); let i = t.iter().position(|w| w.starts_with("Buongiorno")).unwrap_or_else(|| panic!("{t:?}")); k.tip(i); after(&mut k, &mut s); assert_eq!(s, "Buongiorno "); k.hit_key("."); after(&mut k, &mut s); assert_eq!(s, "Buongiorno.");
    }
    #[test] fn fields_that_are_left_alone() { let mut k = new("it"); k.begin(Field { kind: Kind::Secret, ..Default::default() }, ""); assert_eq!(kind(&mut k, "cisa cisa"), "cisa cisa"); assert!(k.seen().is_empty()); assert_eq!(k.words.learned()["pairs"], json!({})); k.begin(Field { kind: Kind::Phone, ..Default::default() }, ""); assert_eq!(kind(&mut k, "3331"), "3331"); }
    #[test] fn emoji_go_in_one_step() { assert_eq!(last_sign("ciao"), 1); assert_eq!(last_sign("a👍🏽"), 2); assert_eq!(last_sign("🇮🇹🇫🇷"), 2); assert_eq!(last_sign("x👨‍👩‍👧"), 5); assert_eq!(last_sign("❤️"), 2); assert!(found("cuore").iter().any(|e| e.contains('❤')), "{:?}", found("cuore")); assert!(found("pizza").contains(&"🍕".to_string())); }
    #[test] fn other_scripts() {
        let mut k = new("ko"); assert_eq!(kind(&mut k, "ㅎㅏㄴㄱㅡㄹ"), "한글"); let mut k = new("zh"); assert_eq!(kind(&mut k, "nihao "), "你好"); let mut k = new("ja"); assert_eq!(kind(&mut k, "nihon "), "日本"); let mut k = new("ru"); assert_eq!(kind(&mut k, "привет"), "Привет");
    }
    #[test] fn a_finger_that_slides() { let mut k = new("it"); let mut s = String::new(); let p: Vec<[f32; 2]> = "domani".chars().map(|c| k.key_at(&c.to_string()).unwrap()).collect(); k.down(1, p[0][0], p[0][1]); for w in p.windows(2) { for i in 1..=10 { let q = i as f32 / 10.0; k.moved(1, w[0][0] + (w[1][0] - w[0][0]) * q, w[0][1] + (w[1][1] - w[0][1]) * q); k.tick(0.008); } } let l = p[p.len() - 1]; k.up(1, l[0], l[1]); after(&mut k, &mut s); assert_eq!(s, "Domani"); }
    #[test] fn what_is_kept_is_offered() { let mut k = new("it"); k.begin(Field { kind: Kind::Secret, ..Default::default() }, ""); k.offers = vec![["a1".into(), "anna@example.org".into(), "example.org".into()], ["b2".into(), "lavoro".into(), "example.org".into()]]; k.out.clear();
        let r = k.spots()[1].1; k.down(1, r.cx(), r.cy()); k.up(1, r.cx(), r.cy()); assert_eq!(k.out.iter().find(|o| o[0] == "key").map(|o| o[1].clone()), Some(json!("b2"))); assert!(k.offers.is_empty());
        // whoever writes a word of their own is not disturbed any more, and the next field knows nothing of it
        k.offers = vec![["a1".into(), "x".into(), "".into()]]; let p = k.key_at("a").unwrap(); k.down(1, p[0], p[1]); k.up(1, p[0], p[1]); assert!(!k.offering()); k.begin(Field::default(), ""); assert!(k.offers.is_empty()); }
    #[test] fn held_keys() {
        // the other signs of a letter; the caret goes with a finger on the space bar
        let mut k = new("it"); let mut s = String::new(); k.shift = Shift::Off; k.lay(); let p = k.key_at("e").unwrap(); k.down(1, p[0], p[1]); for _ in 0..50 { k.tick(0.01); } k.up(1, p[0], p[1]); after(&mut k, &mut s); assert_eq!(s, "è");
        let p = k.key_at("space").unwrap(); k.down(1, p[0], p[1]); k.moved(1, p[0] - 60.0, p[1]); k.moved(1, p[0] - 100.0, p[1]); k.up(1, p[0] - 100.0, p[1]); let m: i64 = k.out.iter().filter(|o| o[0] == "move").map(|o| o[1].as_i64().unwrap()).sum(); assert_eq!(m, -4);
        // two fingers at once: the first letter comes first
        let mut k = new("it"); let mut s = String::new(); let (a, b) = (k.key_at("c").unwrap(), k.key_at("i").unwrap()); k.down(1, a[0], a[1]); k.down(2, b[0], b[1]); k.up(1, a[0], a[1]); k.up(2, b[0], b[1]); after(&mut k, &mut s); assert_eq!(s, "Ci");
    }
}
