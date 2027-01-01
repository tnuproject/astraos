//! Who turns keys into the signs of languages that have more of them than a
//! keyboard: Korean is put together here; Japanese and Chinese are asked of
//! the programs that know the words (Mozc, libpinyin, libchewing) by a second
//! process of ours, `sysboard --write ja`. If one of them falls, only that
//! process does. It is spoken to in lines: a key goes in, a `Say` comes out.
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Say { /// the key was for the writer
    pub took: bool, /// this is written now
    pub text: String, /// this is not decided yet
    pub pre: String, /// what it could be, which of these is marked, and whether there are others before and after them
    pub list: Vec<String>, pub on: Option<usize>, pub more: [bool; 2] }
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask { pub k: String, pub t: String, pub shift: bool, /// one of the list was pressed; what is begun is written as it is
    pub pick: Option<usize>, pub stop: bool }
pub trait Writer { fn key(&mut self, a: &Ask) -> Say; fn pick(&mut self, _: usize) -> Say { Say::default() } fn stop(&mut self) -> Say;
    fn ask(&mut self, a: &Ask) -> Say { if a.stop { self.stop() } else if let Some(i) = a.pick { self.pick(i) } else { self.key(a) } } }

// Korean: a sign is a consonant, a vowel and perhaps consonants below them.
const CHO: &str = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ"; const JUNG: &str = "ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ"; const JONG: &str = "ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ";
const TWO: [&str; 18] = ["ㅗㅏㅘ", "ㅗㅐㅙ", "ㅗㅣㅚ", "ㅜㅓㅝ", "ㅜㅔㅞ", "ㅜㅣㅟ", "ㅡㅣㅢ", "ㄱㅅㄳ", "ㄴㅈㄵ", "ㄴㅎㄶ", "ㄹㄱㄺ", "ㄹㅁㄻ", "ㄹㅂㄼ", "ㄹㅅㄽ", "ㄹㅌㄾ", "ㄹㅍㄿ", "ㄹㅎㅀ", "ㅂㅅㅄ"];
fn jamo(c: char, shift: bool) -> Option<char> {
    let c = c.to_ascii_lowercase(); if shift { if let Some(i) = "qwertop".find(c) { return "ㅃㅉㄸㄲㅆㅒㅖ".chars().nth(i); } }
    "qwertyuiopasdfghjklzxcvbnm".find(c).and_then(|i| "ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔㅁㄴㅇㄹㅎㅗㅓㅏㅣㅋㅌㅊㅍㅠㅜㅡ".chars().nth(i))
}
fn at(s: &str, c: char) -> Option<u32> { s.chars().position(|x| x == c).map(|i| i as u32) }
fn two(v: &[char]) -> Option<char> { match v { [a] => Some(*a), [a, b] => TWO.iter().find_map(|t| { let mut c = t.chars(); (c.next() == Some(*a) && c.next() == Some(*b)).then(|| c.next().unwrap()) }), _ => None } }
/// The one sign that these keys make, if they do.
fn sign(v: &[char]) -> Option<char> {
    let vowel = |c: &char| at(JUNG, *c).is_some(); let a = v.iter().take_while(|c| !vowel(c)).count(); if a == v.len() { return if a == 1 { Some(v[0]) } else { None }; } if a > 1 { return None; }
    let b = a + v[a..].iter().take_while(|c| vowel(c)).count(); let mid = two(&v[a..b])?; if a == 0 { return (b == v.len()).then_some(mid); }
    let low = if b == v.len() { 0 } else { at(JONG, two(&v[b..])?)? + 1 }; char::from_u32(0xac00 + (at(CHO, v[0])? * 21 + at(JUNG, mid)?) * 28 + low)
}
/// `whole`: a word is given when it is over, not each of its signs (for programs that only take what is pasted).
#[derive(Default)]
pub struct Korean { now: Vec<char>, done: String, pub whole: bool }
impl Korean {
    fn say(&mut self, took: bool, more: &str) -> Say { let mut text = String::new(); if !self.whole || self.now.is_empty() { text = std::mem::take(&mut self.done); } text += more; Say { took, text, pre: self.done.clone() + &sign(&self.now).map(String::from).unwrap_or_default(), ..Default::default() } }
    fn end(&mut self) { if let Some(c) = sign(&self.now) { self.done.push(c); } self.now.clear(); }
}
impl Writer for Korean {
    fn key(&mut self, a: &Ask) -> Say {
        if a.k == "backspace" { if self.now.pop().is_some() { if self.now.is_empty() && self.whole && !self.done.is_empty() { return Say { took: true, pre: self.done.clone(), ..Default::default() }; } return self.say(true, ""); } if self.done.pop().is_some() { return Say { took: true, pre: self.done.clone(), ..Default::default() }; } return Say::default(); }
        let mut c = a.t.chars(); let j = match (c.next(), c.next()) { (Some(c), None) if c.is_ascii_alphabetic() => jamo(c, a.shift), _ => None };
        let Some(j) = j else { if self.now.is_empty() && self.done.is_empty() { return Say::default(); } self.end(); let one = a.t.chars().all(|c| !c.is_control()); return if one && !a.t.is_empty() { self.say(true, &a.t) } else { self.say(false, "") }; };
        self.now.push(j); if sign(&self.now).is_some() { return self.say(true, ""); } self.now.pop();
        // (a vowel takes the consonant before it along)
        let mut next = vec![]; if at(JUNG, j).is_some() && self.now.len() > 1 && self.now.last().is_some_and(|c| at(CHO, *c).is_some()) { next.push(self.now.pop().unwrap()); } self.end(); next.push(j); self.now = next; self.say(true, "")
    }
    fn stop(&mut self) -> Say { self.end(); self.say(false, "") }
}

#[cfg(target_os = "linux")]
pub use far::serve;
#[cfg(target_os = "linux")]
mod far {
    use super::*; use std::ffi::{c_char, c_int, c_void, CStr, CString}; use std::io::{BufRead, BufReader, Write};
    type P = *mut c_void;
    /// `sysboard --write WHO`: answers until nobody asks any more.
    pub fn serve(who: &str) -> i32 {
        let w: Option<Box<dyn Writer>> = match who { "ja" => Mozc::new().map(|w| Box::new(w) as _), "zh" => Pinyin::new().map(|w| Box::new(w) as _), "tw" => Chewing::new().map(|w| Box::new(w) as _), _ => None }; let Some(mut w) = w else { eprintln!("nobody writes {who} here"); return 1 }; println!("{{}}"); let _ = std::io::stdout().flush();
        for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; let a: Ask = serde_json::from_str(&l).unwrap_or_default(); let s = w.ask(&a); println!("{}", serde_json::to_string(&s).unwrap_or("{}".into())); let _ = std::io::stdout().flush(); } 0
    }
    fn home(what: &str) -> CString { let d = std::env::var_os("HOME").map_or("/tmp".into(), std::path::PathBuf::from).join(".local/share/astra/write").join(what); let _ = std::fs::create_dir_all(&d); CString::new(d.to_string_lossy().as_bytes()).unwrap_or_default() }
    fn open(n: &CStr) -> Option<P> { let l = unsafe { libc::dlopen(n.as_ptr(), libc::RTLD_NOW) }; (!l.is_null()).then_some(l) }
    fn sym(l: P, n: &str) -> Option<P> { let n = CString::new(n).ok()?; let p = unsafe { libc::dlsym(l, n.as_ptr()) }; (!p.is_null()).then_some(p) }
    fn text(p: *const c_char) -> String { if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() } }

    // ---- Japanese: Mozc speaks through the helper that was made for Emacs, in lists in brackets
    pub enum L { A(String), V(Vec<L>) }
    pub fn read(s: &str) -> L {
        let b = s.as_bytes(); let mut i = 0; let mut up: Vec<Vec<L>> = vec![vec![]];
        while i < b.len() { match b[i] { b'(' => { up.push(vec![]); i += 1; } b')' => { if up.len() > 1 { let v = up.pop().unwrap(); up.last_mut().unwrap().push(L::V(v)); } i += 1; } b' ' | b'\n' | b'\r' => i += 1,
            b'"' => { let mut o = vec![]; i += 1; while i < b.len() && b[i] != b'"' { if b[i] == b'\\' && i + 1 < b.len() { i += 1; o.push(match b[i] { b'n' => b'\n', c => c }); } else { o.push(b[i]); } i += 1; } i += 1; up.last_mut().unwrap().push(L::A(String::from_utf8_lossy(&o).into_owned())); }
            _ => { let a = i; while i < b.len() && !matches!(b[i], b'(' | b')' | b' ' | b'"') { i += 1; } up.last_mut().unwrap().push(L::A(s[a..i].into())); } } }
        up.swap_remove(0).into_iter().next().unwrap_or(L::V(vec![]))
    }
    impl L {
        fn list(&self) -> &[L] { if let L::V(v) = self { v } else { &[] } }
        /// What stands under a name: "(name . it)", or all that follows it in "(name it it …)".
        pub fn get(&self, k: &str) -> &[L] { for x in self.list() { let v = x.list(); if matches!(v.first(), Some(L::A(n)) if n == k) { return if matches!(v.get(1), Some(L::A(d)) if d == ".") { &v[2..] } else { &v[1..] }; } } &[] }
        pub fn at(&self, k: &str) -> &L { static NO: L = L::V(vec![]); self.get(k).first().unwrap_or(&NO) }
        pub fn text(&self, k: &str) -> &str { if let L::A(s) = self.at(k) { s } else { "" } }
        pub fn num(&self, k: &str) -> Option<usize> { self.text(k).parse().ok() }
    }
    pub fn heard(l: &L) -> Say {
        let o = l.at("output"); let c = o.at("candidates"); let conv = c.text("category") == "conversion"; let all: Vec<&L> = c.get("candidate").iter().collect();
        let ix: Vec<usize> = all.iter().filter_map(|x| x.num("index")).collect(); let size = c.num("size").unwrap_or(all.len()); let on = c.num("focused-index").and_then(|f| ix.iter().position(|i| *i == f));
        Say { took: o.text("consumed") == "t", text: if o.at("result").text("type") == "string" { o.at("result").text("value").into() } else { String::new() }, pre: o.at("preedit").get("segment").iter().map(|s| s.text("value")).collect(), list: all.iter().map(|x| x.text("value").to_string()).collect(), on: if conv { on } else { on.filter(|_| c.num("focused-index").is_some()) }, more: [ix.first().is_some_and(|i| *i > 0), ix.last().is_some_and(|i| i + 1 < size)] }
    }
    pub struct Mozc { p: std::process::Child, out: BufReader<std::process::ChildStdout>, id: String, n: u32, last: Say }
    impl Mozc {
        fn new() -> Option<Mozc> { let mut p = std::process::Command::new("mozc_emacs_helper").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?; let mut out = BufReader::new(p.stdout.take()?); let mut l = String::new(); out.read_line(&mut l).ok()?; let mut m = Mozc { p, out, id: String::new(), n: 0, last: Say::default() }; let r = m.say("CreateSession"); m.id = r.text("emacs-session-id").into(); (!m.id.is_empty()).then_some(m) }
        fn say(&mut self, s: &str) -> L { let n = self.n; self.n += 1; let Some(i) = self.p.stdin.as_mut() else { std::process::exit(1) }; if writeln!(i, "({n} {s})").and_then(|_| i.flush()).is_err() { std::process::exit(1); } let mut l = String::new(); if self.out.read_line(&mut l).unwrap_or(0) == 0 { std::process::exit(1); } read(&l) }
        fn send(&mut self, k: &str) -> Say { let id = self.id.clone(); let s = heard(&self.say(&format!("SendKey {id} {k}"))); self.last = s.clone(); s }
    }
    impl Writer for Mozc {
        fn key(&mut self, a: &Ask) -> Say {
            let mut c = a.t.chars(); let k = match (a.k.as_str(), c.next(), c.next()) { ("space" | " ", ..) => "space".into(), (_, Some(c), None) if c.is_ascii_graphic() => (c as u32).to_string(), (k @ ("enter" | "backspace" | "delete" | "escape" | "left" | "right" | "up" | "down" | "home" | "end" | "tab" | "pageup" | "pagedown"), ..) => k.to_string(), ("henkan_mode", ..) => "henkan".into(), ("muhenkan", ..) => "muhenkan".into(), _ => return Say { pre: self.last.pre.clone(), list: self.last.list.clone(), on: self.last.on, more: self.last.more, ..Default::default() } };
            // (nothing is begun: these are for the program)
            if self.last.pre.is_empty() && a.t.is_empty() { return Say::default(); } self.send(&if a.shift && a.t.is_empty() { format!("shift {k}") } else { k })
        }
        fn pick(&mut self, i: usize) -> Say { if self.last.on.is_some() { return self.send(&(b'1' as usize + i).to_string()); } self.send("tab"); for _ in 0..i { self.send("down"); } self.send("enter") }
        fn stop(&mut self) -> Say { if self.last.pre.is_empty() { return Say::default(); } let mut s = self.send("enter"); if s.text.is_empty() { s.text = s.pre.clone(); } s.pre.clear(); s.list.clear(); self.last = Say::default(); s }
    }
    impl Drop for Mozc { fn drop(&mut self) { let _ = self.p.kill(); let _ = self.p.wait(); } }

    // ---- Chinese, by how it sounds: libpinyin
    /// Signs between the words, as they are written in Chinese.
    fn marks(c: char, open: &mut [bool; 2]) -> Option<&'static str> { Some(match c { ',' => "，", '.' => "。", '?' => "？", '!' => "！", ':' => "：", ';' => "；", '(' => "（", ')' => "）", '[' => "【", ']' => "】", '<' => "《", '>' => "》", '\\' => "、", '^' => "……", '_' => "——", '$' => "￥", '~' => "～", '"' => { open[0] = !open[0]; if open[0] { "“" } else { "”" } } '\'' => { open[1] = !open[1]; if open[1] { "‘" } else { "’" } } _ => return None }) }
    const PAGE: usize = 7;
    macro_rules! fns { ($s:ident { $($n:ident: $f:ty = $y:literal),* $(,)? }) => { struct $s { $($n: $f),* } impl $s { fn load(l: P) -> Option<$s> { unsafe { Some($s { $($n: std::mem::transmute::<P, $f>(sym(l, $y)?)),* }) } } } } }
    fns!(Pin { init: unsafe extern "C" fn(*const c_char, *const c_char) -> P = "pinyin_init", load_lib: unsafe extern "C" fn(P, u8) -> bool = "pinyin_load_phrase_library", options: unsafe extern "C" fn(P, u32) -> bool = "pinyin_set_options", alloc: unsafe extern "C" fn(P) -> P = "pinyin_alloc_instance",
        parse: unsafe extern "C" fn(P, *const c_char) -> usize = "pinyin_parse_more_full_pinyins", sentence: unsafe extern "C" fn(P) -> bool = "pinyin_guess_sentence", guess: unsafe extern "C" fn(P, usize, u32) -> bool = "pinyin_guess_candidates", count: unsafe extern "C" fn(P, *mut u32) -> bool = "pinyin_get_n_candidate", one: unsafe extern "C" fn(P, u32, *mut P) -> bool = "pinyin_get_candidate", name: unsafe extern "C" fn(P, P, *mut *const c_char) -> bool = "pinyin_get_candidate_string",
        choose: unsafe extern "C" fn(P, usize, P) -> c_int = "pinyin_choose_candidate", train: unsafe extern "C" fn(P, u8) -> bool = "pinyin_train", save: unsafe extern "C" fn(P) -> bool = "pinyin_save", reset: unsafe extern "C" fn(P) -> bool = "pinyin_reset" });
    /// `raw`: the letters; `said`: what was chosen for the first `at` of them; `len`: how many of them can be read.
    struct Pinyin { f: Pin, ctx: P, x: P, raw: String, said: String, at: usize, len: usize, n: usize, on: usize, open: [bool; 2], saved: u32 }
    impl Pinyin {
        fn new() -> Option<Pinyin> {
            let f = Pin::load(open(c"libpinyin.so.15")?)?; let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" }; let deb = format!("/usr/lib/{arch}-linux-gnu/libpinyin/data"); let sys = CString::new(if std::path::Path::new(&deb).exists() { deb } else { "/usr/lib/libpinyin/data".into() }).ok()?; let own = home("zh"); unsafe {
                let ctx = (f.init)(sys.as_ptr(), own.as_ptr()); if ctx.is_null() { return None; } for i in [2, 3, 4] { (f.load_lib)(ctx, i); }
                // (letters may be left out, and what is often written wrong is understood)
                (f.options)(ctx, 1 << 1 | 1 << 3 | 1 << 7 | 1 << 8 | 1 << 9 | 0xff << 21); let x = (f.alloc)(ctx); if x.is_null() { return None; } Some(Pinyin { f, ctx, x, raw: String::new(), said: String::new(), at: 0, len: 0, n: 0, on: 0, open: [false; 2], saved: 0 }) }
        }
        fn clear(&mut self) { unsafe { (self.f.reset)(self.x); } self.raw.clear(); self.said.clear(); (self.at, self.len, self.n, self.on) = (0, 0, 0, 0); }
        fn look(&mut self) { let Ok(s) = CString::new(self.raw.as_str()) else { return }; unsafe { (self.f.reset)(self.x); self.len = (self.f.parse)(self.x, s.as_ptr()); (self.f.sentence)(self.x); } self.said.clear(); self.at = 0; self.guess(); }
        fn guess(&mut self) { let mut n = 0u32; unsafe { (self.f.guess)(self.x, self.at, 0x2 | 0x4 | 0x10); (self.f.count)(self.x, &mut n); } self.n = n as usize; self.on = 0; }
        fn name(&self, i: usize) -> (P, String) { let mut c: P = std::ptr::null_mut(); let mut s: *const c_char = std::ptr::null(); unsafe { if !(self.f.one)(self.x, i as u32, &mut c) || c.is_null() { return (std::ptr::null_mut(), String::new()); } (self.f.name)(self.x, c, &mut s); } (c, text(s)) }
        fn say(&self, text: String) -> Say { let p = self.on / PAGE * PAGE; if self.raw.is_empty() { return Say { took: true, text, ..Default::default() }; } Say { took: true, text, pre: self.said.clone() + &self.raw[self.at.min(self.raw.len())..], list: (p..self.n.min(p + PAGE)).map(|i| self.name(i).1).collect(), on: (self.n > 0).then_some(self.on - p), more: [p > 0, p + PAGE < self.n] } }
        fn take(&mut self, i: usize) -> Say {
            let (c, s) = self.name(i); if c.is_null() { let t = std::mem::take(&mut self.said) + &self.raw[self.at.min(self.raw.len())..]; self.clear(); return self.say(t); }
            let to = unsafe { (self.f.choose)(self.x, self.at, c) }; self.said += &s; let to = if to <= self.at as c_int { self.len } else { to as usize };
            if to >= self.len || to >= self.raw.len() { unsafe { (self.f.sentence)(self.x); (self.f.train)(self.x, 0); self.saved += 1; if self.saved % 12 == 1 { (self.f.save)(self.ctx); } } let t = std::mem::take(&mut self.said) + self.raw.get(self.len.max(to)..).unwrap_or(""); self.clear(); return self.say(t); }
            self.at = to; unsafe { (self.f.sentence)(self.x); } self.guess(); self.say(String::new())
        }
    }
    impl Writer for Pinyin {
        fn key(&mut self, a: &Ask) -> Say {
            let mut c = a.t.chars(); let c = match (c.next(), c.next()) { (Some(c), None) => Some(c), _ => None }; let busy = !self.raw.is_empty();
            match (a.k.as_str(), c) {
                (_, Some(c)) if c.is_ascii_lowercase() || busy && c == '\'' => { if self.raw.len() < 80 { self.raw.push(c); self.look(); } self.say(String::new()) }
                ("backspace", _) if busy => { if self.at > 0 { self.look(); } else { self.raw.pop(); if self.raw.is_empty() { self.clear(); } else { self.look(); } } self.say(String::new()) }
                ("escape", _) if busy => { self.clear(); self.say(String::new()) } ("enter", _) if busy => self.stop_(true),
                ("space" | " ", _) if busy => self.take(self.on), (_, Some(c @ '1'..='7')) if busy => { let i = self.on / PAGE * PAGE + (c as usize - '1' as usize); if i < self.n { self.take(i) } else { self.say(String::new()) } }
                ("down" | "pagedown", _) | (_, Some('=' | '.')) if busy && self.on / PAGE * PAGE + PAGE < self.n => { self.on = self.on / PAGE * PAGE + PAGE; self.say(String::new()) } ("up" | "pageup", _) | (_, Some('-' | ',')) if busy && self.on >= PAGE => { self.on = self.on / PAGE * PAGE - PAGE; self.say(String::new()) }
                ("right" | "tab", _) if busy => { self.on = (self.on + 1).min(self.n.max(1) - 1); self.say(String::new()) } ("left", _) if busy => { self.on = self.on.saturating_sub(1); self.say(String::new()) }
                (_, Some(c)) if marks(c, &mut [false; 2]).is_some() => { let mut t = if busy { self.whole() } else { String::new() }; t += marks(c, &mut self.open).unwrap(); self.say(t) }
                (_, Some(c)) if busy && !c.is_control() => { let mut t = self.whole(); t.push(c); self.say(t) }
                _ if busy => self.say(String::new()), _ => Say::default(),
            }
        }
        fn pick(&mut self, i: usize) -> Say { let i = self.on / PAGE * PAGE + i; if self.raw.is_empty() || i >= self.n { return self.say(String::new()); } self.take(i) }
        fn stop(&mut self) -> Say { if self.raw.is_empty() { return Say::default(); } let mut s = self.stop_(true); s.took = false; s }
    }
    impl Pinyin { /// The best there is for all of it.
        fn whole(&mut self) -> String { for _ in 0..40 { let s = self.take(0); if !s.text.is_empty() || self.raw.is_empty() { return s.text; } } String::new() }
        fn stop_(&mut self, _raw: bool) -> Say { let t = self.said.clone() + &self.raw[self.at.min(self.raw.len())..]; self.clear(); self.say(t) } }
    impl Drop for Pinyin { fn drop(&mut self) { unsafe { (self.f.save)(self.ctx); } } }

    // ---- Chinese as in Taiwan, with the signs for sounds: libchewing
    fns!(Chew { new: unsafe extern "C" fn() -> P = "chewing_new", key: unsafe extern "C" fn(P, c_int) -> c_int = "chewing_handle_Default", space: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Space", enter: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Enter", back: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Backspace", del: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Del", esc: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Esc",
        up: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Up", down: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Down", left: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Left", right: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Right", pup: unsafe extern "C" fn(P) -> c_int = "chewing_handle_PageUp", pdn: unsafe extern "C" fn(P) -> c_int = "chewing_handle_PageDown", home: unsafe extern "C" fn(P) -> c_int = "chewing_handle_Home", end: unsafe extern "C" fn(P) -> c_int = "chewing_handle_End",
        ignore: unsafe extern "C" fn(P) -> c_int = "chewing_keystroke_CheckIgnore", done: unsafe extern "C" fn(P) -> c_int = "chewing_commit_Check", said: unsafe extern "C" fn(P) -> *const c_char = "chewing_commit_String_static", buf: unsafe extern "C" fn(P) -> *const c_char = "chewing_buffer_String_static", sound: unsafe extern "C" fn(P) -> *const c_char = "chewing_bopomofo_String_static", cur: unsafe extern "C" fn(P) -> c_int = "chewing_cursor_Current",
        total: unsafe extern "C" fn(P) -> c_int = "chewing_cand_TotalChoice", pages: unsafe extern "C" fn(P) -> c_int = "chewing_cand_TotalPage", page: unsafe extern "C" fn(P) -> c_int = "chewing_cand_CurrentPage", each: unsafe extern "C" fn(P) = "chewing_cand_Enumerate", more: unsafe extern "C" fn(P) -> c_int = "chewing_cand_hasNext", next: unsafe extern "C" fn(P) -> *const c_char = "chewing_cand_String_static",
        per: unsafe extern "C" fn(P, c_int) = "chewing_set_candPerPage", long: unsafe extern "C" fn(P, c_int) = "chewing_set_maxChiSymbolLen", sel: unsafe extern "C" fn(P, *const c_int, c_int) = "chewing_set_selKey", pick: unsafe extern "C" fn(P, c_int) = "chewing_set_spaceAsSelection" });
    struct Chewing { f: Chew, x: P, busy: bool }
    impl Chewing {
        fn new() -> Option<Chewing> { let f = Chew::load(open(c"libchewing.so.3")?)?; unsafe { let x = (f.new)(); if x.is_null() { return None; } let mut k = [0 as c_int; 10]; for (i, c) in b"1234567890".iter().enumerate() { k[i] = *c as c_int; } (f.sel)(x, k.as_ptr(), 10); (f.per)(x, 9); (f.long)(x, 20); (f.pick)(x, 1); Some(Chewing { f, x, busy: false }) } }
        fn say(&mut self) -> Say { let (f, x) = (&self.f, self.x); unsafe {
            let took = (f.ignore)(x) == 0; let t = if (f.done)(x) == 1 { text((f.said)(x)) } else { String::new() }; let b = text((f.buf)(x)); let at = b.char_indices().nth((f.cur)(x).max(0) as usize).map_or(b.len(), |c| c.0); let pre = format!("{}{}{}", &b[..at], text((f.sound)(x)), &b[at..]);
            let mut list = vec![]; let n = (f.total)(x); let (p, all) = ((f.page)(x), (f.pages)(x)); if n > 0 { (f.each)(x); while (f.more)(x) == 1 && list.len() < 9 { list.push(text((f.next)(x))); } } self.busy = !pre.is_empty() || !list.is_empty(); Say { took: took || self.busy, text: t, pre, on: None, more: [n > 0 && p > 0, n > 0 && p + 1 < all], list } } }
    }
    impl Writer for Chewing {
        fn key(&mut self, a: &Ask) -> Say {
            let (f, x) = (&self.f, self.x); let mut c = a.t.chars(); let c = match (c.next(), c.next()) { (Some(c), None) if c.is_ascii_graphic() => Some(c), _ => None };
            unsafe { match (a.k.as_str(), c) { (_, Some(c)) => { (f.key)(x, c as c_int); } _ if !self.busy => return Say::default(), ("space" | " ", _) => { (f.space)(x); } ("enter", _) => { (f.enter)(x); } ("backspace", _) => { (f.back)(x); } ("delete", _) => { (f.del)(x); } ("escape", _) => { (f.esc)(x); } ("up", _) => { (f.up)(x); } ("down", _) => { (f.down)(x); } ("left", _) => { (f.left)(x); } ("right", _) => { (f.right)(x); } ("pageup", _) => { (f.pup)(x); } ("pagedown", _) => { (f.pdn)(x); } ("home", _) => { (f.home)(x); } ("end", _) => { (f.end)(x); } _ => return Say { took: true, ..self.say() } } }
            self.say()
        }
        fn pick(&mut self, i: usize) -> Say { unsafe { (self.f.key)(self.x, b"1234567890"[i.min(9)] as c_int); } self.say() }
        fn stop(&mut self) -> Say { if !self.busy { return Say::default(); } unsafe { (self.f.esc)(self.x); (self.f.enter)(self.x); } let mut s = self.say(); unsafe { (self.f.esc)(self.x); (self.f.esc)(self.x); } s.pre.clear(); s.list.clear(); self.busy = false; s.took = false; s }
    }
    #[cfg(test)]
    mod tests { use super::*;
        #[test] fn what_mozc_says() { let l = read(r#"((emacs-event-id . 6)(emacs-session-id . 1)(output . ((id . "59")(mode . hiragana)(consumed . t)(preedit . ((cursor . 3)(segment ((annotation . highlight)(value . "きょう")(key . "きょう"))((value . "は")))(highlighted-position . 0)))(candidates . ((focused-index . 1)(size . 136)(candidate ((index . 0)(value . "今日")(id . 0))((index . 1)(value . "きょう")(id . 1)))(position . 0)(category . conversion)))(result . ((type . string)(value . "a\"b")(key . "x"))))))"#); let s = heard(&l); assert_eq!((s.took, s.pre.as_str(), s.on, s.text.as_str(), s.more), (true, "きょうは", Some(1), "a\"b", [false, true])); assert_eq!(s.list, ["今日", "きょう"]); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn go(k: &mut Korean, s: &str) -> (String, String) { let mut o = String::new(); let mut pre = String::new(); for c in s.chars() { let a = match c { '<' => Ask { k: "backspace".into(), ..Default::default() }, c => Ask { k: c.to_lowercase().to_string(), t: c.into(), shift: c.is_uppercase(), ..Default::default() } }; let r = k.key(&a); o += &r.text; if !r.took && !a.t.is_empty() { o += &a.t; } pre = r.pre; } (o, pre) }
    #[test] fn korean() {
        let w = |s: &str| { let mut k = Korean::default(); let (o, p) = go(&mut k, s); let e = k.stop().text; assert_eq!(e, p); (o + &e, p) };
        assert_eq!(w("dkssudgktpdy").0, "안녕하세요"); assert_eq!(w("gksrnrdj").0, "한국어"); assert_eq!(w("RhcqkE").0, "꽃바ㄸ"); assert_eq!(w("dkfrek").0, "앍다"); assert_eq!(w("dlfrdj").0, "읽어"); assert_eq!(w("dksgdk").0, "않아"); assert_eq!(w("rkqtdl").0, "값이"); assert_eq!(w("dhkTdj").0, "왔어"); assert_eq!(w("gksrmf 1").0, "한글 1");
        assert_eq!(w("gks<").1, "하"); assert_eq!(w("ghk<<").1, "ㅎ"); assert_eq!(w("rr").0, "ㄱㄱ"); assert_eq!(w("kk").0, "ㅏㅏ");
        let mut k = Korean { whole: true, ..Default::default() }; assert_eq!(go(&mut k, "gksrmf"), (String::new(), "한글".into())); assert_eq!(go(&mut k, "<<<"), (String::new(), "한".into())); assert_eq!(go(&mut k, " "), ("한 ".into(), String::new()));
    }
}
