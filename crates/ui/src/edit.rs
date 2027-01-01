//! Writing: one line or many.
use gfx::text::{rich, Lay, Part, Style, Text};
use std::sync::Arc;
use sysanim::{Motion, Spring};

pub struct Edit {
    /// a password that is shown for now
    pub seen: bool,
    pub s: String, pub at: usize, pub from: usize, undo: Vec<(String, usize)>, redo: Vec<(String, usize)>, typing: bool,
    pub lines: Vec<L>, pub lang: String, pub many: bool, pub scroll: Motion<2>, pub caret: Motion<3>, pub blink: f32, pub goal: Option<f32>,
    /// what was told to the app: an answer that is older than what was typed since is not taken for a change
    pub told: Vec<String>, pub changed: bool, pub quiet: f32, /// Enter was pressed: the app may empty the field, even if it never heard what was in it
    pub sent: bool, st: Style, width: f32, pub height: f32, pub go: u32,
    /// what can come next, while one writes; and where that is seen
    pub hint: Option<Hint>, pub near: Vec<String>,
}
/// What is written in place of a few letters, and what is put right while one writes
/// (in letters, notes and messages; not in code, and not where one line is asked for).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Habits { pub list: Vec<(String, String)>, /// two spaces are a full stop; a sentence begins with a capital letter
    pub dots: bool, pub caps: bool }
static HABITS: std::sync::RwLock<Habits> = std::sync::RwLock::new(Habits { list: vec![], dots: false, caps: false });
fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }
pub fn habits(mut h: Habits) { h.list.retain(|p| !p.0.trim().is_empty() && !p.1.is_empty()); h.list.sort_by_key(|p| std::cmp::Reverse(p.0.len())); *HABITS.write().unwrap() = h; }
pub struct Hint { pub from: usize, pub list: Vec<crate::code::Next>, pub sel: usize, pub top: usize, pub r: gfx::Rect }
/// How many are seen at once, and how high each is.
pub const HINTS: usize = 8;
pub const HINT_H: f32 = 25.0;
pub struct L { pub start: usize, pub len: usize, pub y: f32, pub t: Arc<Text>, state: u8, after: u8 }

fn joined(c: char) -> bool { matches!(c as u32, 0x200d | 0xfe0e | 0xfe0f | 0x1f3fb..=0x1f3ff | 0x300..=0x36f | 0x20e3) }
pub fn next(s: &str, i: usize) -> usize {
    let mut it = s[i..].char_indices().peekable(); let Some((_, first)) = it.next() else { return s.len() }; let mut z = false; let flag = (0x1f1e6..=0x1f1ff).contains(&(first as u32)); let mut n = 0;
    while let Some((k, c)) = it.next() { if !(joined(c) || z || (flag && n == 0 && (0x1f1e6..=0x1f1ff).contains(&(c as u32)))) { return i + k; } z = c as u32 == 0x200d; n += 1; }
    s.len()
}
pub fn prev(s: &str, i: usize) -> usize {
    let from = s[..i].rfind('\n').map_or(0, |n| n + 1); if from == i { return i.saturating_sub(1); }
    // (from the start of the line: only so do parts that belong together stay together)
    let from = s[from..i].char_indices().rev().nth(24).map_or(from, |c| from + c.0); let (mut p, mut q) = (from, from); while q < i { p = q; q = next(s, q); } p
}
fn wordy(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn word_next(s: &str, mut i: usize) -> usize { while let Some(c) = s[i..].chars().next() { if wordy(c) { break; } i += c.len_utf8(); } while let Some(c) = s[i..].chars().next() { if !wordy(c) { break; } i += c.len_utf8(); } i }
fn word_prev(s: &str, mut i: usize) -> usize { while let Some(c) = s[..i].chars().next_back() { if wordy(c) { break; } i -= c.len_utf8(); } while let Some(c) = s[..i].chars().next_back() { if !wordy(c) { break; } i -= c.len_utf8(); } i }

impl Hint { fn see(&mut self) { if self.sel < self.top { self.top = self.sel; } if self.sel >= self.top + HINTS { self.top = self.sel + 1 - HINTS; } } }
impl Edit {
    pub fn new(s: &str, many: bool, lang: &str) -> Edit {
        Edit { seen: false, s: s.into(), at: s.len() * (!many) as usize, from: s.len() * (!many) as usize, undo: vec![], redo: vec![], typing: false, lines: vec![], lang: lang.into(), many, scroll: Motion::new([0.0; 2]).with(Spring::new(0.2, 1.0)).eps(0.1), caret: Motion::new([0.0; 3]).with(Spring::new(0.13, 0.9)).eps(0.1), blink: 0.0, goal: None, told: vec![], changed: false, quiet: 0.0, sent: false, st: Style::new(14.0, 400), width: 0.0, height: 0.0, go: 0, hint: None, near: vec![] }
    }
    /// The app says what the text is.
    pub fn set(&mut self, s: &str) { if s == self.s { self.told.clear(); return; } if self.told.iter().any(|t| t == s) { return; } self.told.clear(); self.s = s.into(); let n = if self.many { self.at.min(s.len()) } else { s.len() }; let n = self.fix(n); self.at = n; self.from = n; self.undo.clear(); self.redo.clear(); self.lines.clear(); }
    fn fix(&self, mut n: usize) -> usize { n = n.min(self.s.len()); while !self.s.is_char_boundary(n) { n -= 1; } n }
    pub fn sel(&self) -> (usize, usize) { (self.at.min(self.from), self.at.max(self.from)) }
    pub fn has_sel(&self) -> bool { self.at != self.from }
    pub fn selected(&self) -> &str { let (a, b) = self.sel(); &self.s[a..b] }
    /// Is there something to undo, and to redo?
    pub fn can(&self) -> (bool, bool) { (!self.undo.is_empty(), !self.redo.is_empty()) }
    fn keep(&mut self, typing: bool) { if !(typing && self.typing) { self.undo.push((self.s.clone(), self.at)); if self.undo.len() > 200 { self.undo.remove(0); } self.redo.clear(); } self.typing = typing; }
    /// What a line of a list begins with ("☐ ", "• ", "- "): where, how long, and
    /// whether there is nothing after it.
    fn lead(&self) -> Option<(usize, usize, bool)> {
        if self.has_sel() { return None; } let a = self.s[..self.at].rfind('\n').map_or(0, |n| n + 1); let l = self.s[a..].split('\n').next()?; let sp = l.len() - l.trim_start().len(); let r = &l[sp..];
        let n = ["☐ ", "☑ ", "• ", "- "].iter().find(|p| r.starts_with(**p))?.len() + sp; (self.at >= a + n).then(|| (a, n, l.len() == n))
    }
    /// A click on a little box at the head of a line ticks it.
    pub fn tick(&mut self, x: f32, y: f32) -> bool {
        let Some(i) = self.lines.iter().position(|l| y >= l.y && y < l.y + l.t.h.max(l.t.line_height())) else { return false }; let l = &self.lines[i]; let s = &self.s[l.start..l.start + l.len]; let sp = s.len() - s.trim_start().len(); let b = &s[sp..];
        let to = if b.starts_with('☐') { "☑" } else if b.starts_with('☑') { "☐" } else { return false }; let (x0, x1) = (l.t.caret(sp).0, l.t.caret(sp + 3).0); if x < x0 - 3.0 || x > x1 + 2.0 { return false; }
        let at = l.start + sp; let (was, from) = (self.at, self.from); self.keep(false); self.s.replace_range(at..at + 3, to); (self.at, self.from) = (was, from); self.touch(); true
    }
    fn touch(&mut self) { self.sent = false; self.changed = true; self.quiet = 0.0; self.blink = 0.0; self.goal = None; }
    pub fn insert(&mut self, t: &str) {
        let t = if self.many { t.replace('\r', "") } else { t.chars().filter(|c| !c.is_control()).collect() }; if t.is_empty() && !self.has_sel() { return; }
        self.keep(t.chars().count() == 1 && t != " " && t != "\n" && !self.has_sel()); let (a, b) = self.sel(); self.s.replace_range(a..b, &t); self.at = a + t.len(); self.from = self.at; self.touch();
    }
    fn prose(&self) -> bool { self.many && (self.lang.is_empty() || self.lang == "md") }
    /// Does a sentence begin here?
    fn begins(&self) -> bool { let b = &self.s[..self.at]; let l = b.rsplit('\n').next().unwrap_or(""); let l = l.trim_start().trim_start_matches(['☐', '☑', '•', '-', '#', '>']); if l.trim().is_empty() { return true; } l.ends_with(' ') && l.trim_end().ends_with(['.', '!', '?']) && !l.trim_end().ends_with("..") }
    /// A few letters stand for more: what ends `back` bytes before the caret is written out.
    pub fn expand(&mut self, back: usize) {
        if !self.prose() || self.has_sel() || self.at < back { return; } let end = self.at - back; let h = HABITS.read().unwrap(); if !self.s.is_char_boundary(end) { return; } let b = &self.s[..end];
        let same = |k: &str| b.ends_with(k) || b.len() >= k.len() && b.is_char_boundary(b.len() - k.len()) && b[b.len() - k.len()..] == cap(k); let Some((k, v)) = h.list.iter().find(|(k, _)| same(k) && { let p = b[..b.len() - k.len()].chars().next_back(); let f = k.chars().next().unwrap(); if wordy(f) { !p.is_some_and(wordy) } else { p != Some(f) } }) else { return };
        let (a, v) = (end - k.len(), if b.ends_with(k.as_str()) { v.clone() } else { cap(v) }); drop(h); self.keep(false); self.s.replace_range(a..end, &v); self.at = a + v.len() + back; self.from = self.at; self.touch();
    }
    /// A letter in a text: it may become a capital one, or the end of a sentence.
    fn write(&mut self, t: &str) {
        if self.prose() && !self.has_sel() { let (dots, caps) = { let h = HABITS.read().unwrap(); (h.dots, h.caps) };
            if dots && t == " " && self.s[..self.at].ends_with(' ') && self.s[..self.at - 1].chars().next_back().is_some_and(|c| c.is_alphanumeric() || matches!(c, ')' | '"' | '”' | '»')) { self.insert(t); self.keep(false); let a = self.at - 2; self.s.replace_range(a..self.at, ". "); self.touch(); return; }
            if caps && t.chars().count() == 1 && t.chars().all(char::is_lowercase) && self.begins() { let u = t.to_uppercase(); self.insert(&u); return; } }
        self.insert(t); if t.chars().count() == 1 && t.chars().all(|c| !wordy(c)) { self.expand(t.len()); }
    }
    fn cut_to(&mut self, to: usize) { if self.has_sel() { self.insert(""); return; } if to == self.at { return; } self.keep(false); let (a, b) = (to.min(self.at), to.max(self.at)); self.s.replace_range(a..b, ""); self.at = a; self.from = a; self.touch(); }
    pub fn go_to(&mut self, to: usize, keep: bool) { self.hint = None; self.at = self.fix(to); if !keep { self.from = self.at; } self.blink = 0.0; self.typing = false; }
    pub fn all(&mut self) { self.from = 0; self.at = self.s.len(); self.blink = 0.0; }
    pub fn word(&mut self, at: usize) { let c = self.s[at..].chars().next(); if c.is_some_and(wordy) { self.from = if self.s[..at].chars().next_back().is_some_and(wordy) { word_prev(&self.s, at) } else { at }; self.at = word_next(&self.s, at); } else { self.from = at; self.at = next(&self.s, at); } }
    pub fn line(&mut self, at: usize) { self.from = self.s[..at].rfind('\n').map_or(0, |n| n + 1); self.at = self.s[at..].find('\n').map_or(self.s.len(), |n| at + n + 1); }
    fn indent(&self) -> String { let a = self.s[..self.at].rfind('\n').map_or(0, |n| n + 1); self.s[a..self.at].chars().take_while(|c| *c == ' ' || *c == '\t').collect() }
    /// One key. true: it was for us.
    pub fn key(&mut self, k: &crate::Key) -> bool {
        if let Some(h) = &mut self.hint { let n = h.list.len(); match k.name.as_str() {
            "up" if !k.cmd => { h.sel = (h.sel + n - 1) % n; h.see(); return true; } "down" if !k.cmd => { h.sel = (h.sel + 1) % n; h.see(); return true; }
            "enter" | "tab" if !k.shift => { self.take_hint(); return true; } "escape" => { self.hint = None; self.blink = 0.0; return true; } _ => {}
        } }
        let took = self.press(k); if took { self.look_ahead(k); } took
    }
    /// After a letter: what can it become?
    fn look_ahead(&mut self, k: &crate::Key) {
        let letter = !k.cmd && !k.ctrl && k.text.chars().count() == 1 && k.text.chars().all(|c| wordy(c) || c == '.'); let back = k.name == "backspace" && self.hint.is_some(); if !self.many || self.lang.is_empty() || self.lang == "md" || self.has_sel() || !(letter || back) { self.hint = None; return; }
        let h = self.home(); let l = &self.s[h..self.at]; let mut from = l.len(); while let Some(c) = l[..from].chars().next_back() { if !wordy(c) && c != '.' { break; } from -= c.len_utf8(); } let mut p = &l[from..];
        // not in a remark or a text, and not in numbers
        let (parts, _) = crate::code::parts(&self.lang, l, self.lines.get(self.line_of(h)).map_or(0, |l| l.state)); let ink = parts.last().map_or(0, |p| p.ink); if matches!(ink, 3 | 5) && !l.ends_with(['"', '\'']) || l.matches('"').count() % 2 == 1 || p.starts_with(|c: char| c.is_ascii_digit()) { self.hint = None; return; }
        // of `a.b.c` only the last two count
        if let Some(i) = p.rfind('.') { if let Some(j) = p[..i].rfind('.') { p = &p[j + 1..]; } } if p.is_empty() || p == "." && l.trim_end_matches('.').ends_with('.') { self.hint = None; return; }
        let mut near = crate::code::names(&format!("{}\n{}", &self.s[..h + from], &self.s[self.at..])); for n in &self.near { if !near.contains(n) { near.push(n.clone()); } } let list = crate::code::next(&self.lang, p, &near);
        let one = list.len() == 1 && list[0].name == p; self.hint = (!list.is_empty() && !one).then(|| { let q = if list[0].name.starts_with('.') { p.len() - p.rfind('.').unwrap_or(0) } else { p.len() }; Hint { from: self.at - q, list, sel: 0, top: 0, r: Default::default() } });
    }
    /// Write what was chosen, with its brackets.
    pub fn take_hint(&mut self) {
        let Some(h) = self.hint.take() else { return }; let n = &h.list[h.sel]; let rest = &n.form[n.name.len().min(n.form.len())..]; let after = self.s[self.at..].starts_with('('); let line = self.s[self.at..].split('\n').next().unwrap_or("").trim().is_empty();
        let (put, back) = if rest.is_empty() || !n.form.starts_with(&n.name) || after { (n.name.clone(), 0) } else if rest == "." { (n.form.clone(), 0) } else if rest.starts_with(" {") { if rest.contains("it") { (format!("{} {{ it }}", n.name), 2) } else { (format!("{} {{  }}", n.name), 2) } }
            else if rest.starts_with("()") { (format!("{}(){}", n.name, if rest.contains('{') && line { " {  }" } else { "" }), if rest.contains('{') && line { 2 } else { 0 }) } else if rest.starts_with('(') { if rest.contains('{') && line { (format!("{}() {{  }}", n.name), 6) } else { (format!("{}()", n.name), 1) } } else { (format!("{} ", n.name), 0) };
        self.keep(false); self.s.replace_range(h.from..self.at, &put); self.at = h.from + put.len() - back; self.from = self.at; self.touch();
    }
    fn press(&mut self, k: &crate::Key) -> bool {
        let code = self.many && !self.lang.is_empty(); let (cmd, sh, alt) = (k.cmd, k.shift, k.alt);
        match k.name.as_str() {
            "left" => { let to = if cmd { self.home() } else if alt { word_prev(&self.s, self.at) } else if self.has_sel() && !sh { self.sel().0 } else { prev(&self.s, self.at) }; self.goal = None; self.go_to(to, sh) }
            "right" => { let to = if cmd { self.end() } else if alt { word_next(&self.s, self.at) } else if self.has_sel() && !sh { self.sel().1 } else { next(&self.s, self.at) }; self.goal = None; self.go_to(to, sh) }
            "up" | "down" => { let up = k.name == "up"; if !self.many { self.go_to(if up { 0 } else { self.s.len() }, sh); return true; } if cmd { self.go_to(if up { 0 } else { self.s.len() }, sh); return true; } self.vertical(if up { -1.0 } else { 1.0 }, sh); }
            "pageup" | "pagedown" if self.many => self.vertical(if k.name == "pageup" { -20.0 } else { 20.0 }, sh),
            "home" => { let h = if cmd { 0 } else { self.home() }; self.go_to(h, sh) } "end" => { let e = if cmd { self.s.len() } else { self.end() }; self.go_to(e, sh) }
            "backspace" => {
                let to = if cmd { self.home() } else if alt { word_prev(&self.s, self.at) } else { let p = prev(&self.s, self.at); if code && self.s[..self.at].ends_with("    ") && (self.at - self.home()) % 4 == 0 { self.at - 4 } else { p } };
                // both halves of an empty pair
                if code && !self.has_sel() && self.at < self.s.len() && self.at > 0 && ["()", "[]", "{}", "\"\""].contains(&self.s.get(self.at - 1..self.at + 1).unwrap_or("")) { self.from = self.at + 1; self.at -= 1; }
                self.cut_to(to);
            }
            "delete" => { let to = if alt { word_next(&self.s, self.at) } else { next(&self.s, self.at) }; self.cut_to(to) }
            "enter" if self.many && !code && self.lead().is_some() => { let (a, n, bare) = self.lead().unwrap(); if bare { self.from = a; self.at = a + n; self.insert(""); } else { let p = self.s[a..a + n].replace('☑', "☐"); self.insert(&format!("\n{p}")); } }
            "enter" if self.many => { self.expand(0); let mut t = String::from("\n"); if code { let i = self.indent(); t += &i; let open = self.s[..self.at].trim_end().ends_with(['{', '(', '[']); if open { let close = self.s[self.at..].starts_with(['}', ')', ']']); self.insert(&format!("{t}    ")); if close { let a = self.at; self.insert(&t); self.go_to(a, false); } return true; } } self.insert(&t) }
            "tab" if self.many && !cmd => { if self.has_sel() && self.selected().contains('\n') { self.shift_lines(!sh) } else if !sh { let n = 4 - (self.at - self.home()) % 4; self.insert(&" ".repeat(if code { n } else { 4 })) } else { self.shift_lines(false) } }
            "a" if cmd => self.all(),
            "z" if cmd && sh => if let Some((s, a)) = self.redo.pop() { self.undo.push((std::mem::replace(&mut self.s, s), self.at)); self.at = a; self.from = a; self.touch(); self.typing = false; },
            "z" if cmd => if let Some((s, a)) = self.undo.pop() { self.redo.push((std::mem::replace(&mut self.s, s), self.at)); self.at = a.min(self.s.len()); self.from = self.at; self.touch(); self.typing = false; },
            "/" if cmd && code => self.remark(),
            _ => {
                if cmd || k.ctrl || k.text.is_empty() || k.text.chars().any(|c| c.is_control()) { return false; }
                if code {
                    let nextc = self.s[self.at..].chars().next();
                    if [")", "]", "}", "\""].contains(&k.text.as_str()) && nextc == k.text.chars().next() && !self.has_sel() { let to = self.at + 1; self.go_to(to, false); return true; }
                    if let Some(p) = match k.text.as_str() { "(" => Some("()"), "[" => Some("[]"), "{" => Some("{}"), "\"" => Some("\"\""), _ => None } { if nextc.is_none_or(|c| c.is_whitespace() || ")]},".contains(c)) { if self.has_sel() { let t = format!("{}{}{}", &p[..1], self.selected(), &p[1..]); self.insert(&t); } else { self.insert(p); let to = self.at - 1; self.go_to(to, false); } return true; } }
                    if k.text == "}" { let h = self.home(); if self.at > h && self.s[h..self.at].trim().is_empty() && self.s[h..self.at].len() >= 4 { self.from = self.at - 4; } }
                }
                self.write(&k.text)
            }
        }
        true
    }
    fn home(&self) -> usize { if !self.many { return 0; } self.s[..self.at].rfind('\n').map_or(0, |n| n + 1) }
    fn end(&self) -> usize { if !self.many { return self.s.len(); } self.s[self.at..].find('\n').map_or(self.s.len(), |n| self.at + n) }
    fn whole_lines(&self) -> (usize, usize) { let (a, b) = self.sel(); (self.s[..a].rfind('\n').map_or(0, |n| n + 1), self.s[b..].find('\n').map_or(self.s.len(), |n| b + n)) }
    fn shift_lines(&mut self, right: bool) { self.keep(false); let (a, b) = self.whole_lines(); let t: Vec<String> = self.s[a..b].split('\n').map(|l| if right { format!("    {l}") } else { let n = l.bytes().take(4).take_while(|c| *c == b' ').count(); l[n..].into() }).collect(); let t = t.join("\n"); let one = !self.has_sel(); self.s.replace_range(a..b, &t); if one { let n = self.fix((self.at as isize + t.len() as isize - (b - a) as isize).max(a as isize) as usize); self.at = n; self.from = n; } else { self.from = a; self.at = a + t.len(); } self.touch(); }
    fn remark(&mut self) { self.keep(false); let (a, b) = self.whole_lines(); let m = if matches!(self.lang.as_str(), "py" | "sh" | "toml" | "yaml") { "# " } else { "// " }; let ls: Vec<&str> = self.s[a..b].split('\n').collect(); let on = ls.iter().all(|l| l.trim().is_empty() || l.trim_start().starts_with(m.trim())); let t: Vec<String> = ls.iter().map(|l| { let i = l.len() - l.trim_start().len(); if l.trim().is_empty() { l.to_string() } else if on { let r = &l[i..][m.trim().len()..]; format!("{}{}", &l[..i], r.strip_prefix(' ').unwrap_or(r)) } else { format!("{}{m}{}", &l[..i], &l[i..]) } }).collect(); let t = t.join("\n"); self.s.replace_range(a..b, &t); self.from = a; self.at = a + t.len(); self.touch(); }
    fn vertical(&mut self, n: f32, keep: bool) { let (x, y, h) = self.place(self.at); let gx = self.goal.unwrap_or(x); let y2 = y + h / 2.0 + n * h; if y2 < 0.0 { self.go_to(0, keep); } else if y2 > self.height { let e = self.s.len(); self.go_to(e, keep); } else { let to = self.hit(gx, y2); self.go_to(to, keep); } self.goal = Some(gx); }

    /// Break into lines and colour them; what did not change is kept.
    pub fn layout(&mut self, st: &Style, width: f32, wrap: bool) {
        let w = if wrap { width } else { 0.0 };
        if self.st != *st || self.width != w { self.lines.clear(); self.st = *st; self.width = w; }
        let old = std::mem::take(&mut self.lines); let (mut y, mut off, mut state) = (0.0, 0, 0u8); let mut new: Vec<L> = Vec::with_capacity(old.len() + 1);
        // the lines before and after the change are the same as before
        let ls: Vec<&str> = if self.many { self.s.split('\n').collect() } else { vec![&self.s] }; let mut old: Vec<Option<L>> = old.into_iter().map(Some).collect();
        let head = old.iter().zip(&ls).take_while(|(o, l)| o.as_ref().unwrap().t.str() == **l).count(); let tail = old[head..].iter().rev().zip(ls[head..].iter().rev()).take_while(|(o, l)| o.as_ref().unwrap().t.str() == **l).count();
        let (n, m) = (ls.len(), old.len());
        for (i, l) in ls.iter().enumerate() {
            let o = if i < head { old[i].take() } else if i >= n - tail { old[m - (n - i)].take() } else { None };
            let e = match o { Some(o) if o.state == state => L { start: off, y, ..o }, _ => { let (parts, after) = crate::code::parts(&self.lang, l, state); L { start: off, len: l.len(), y, t: rich(l, st, &Lay { width: w, ..Default::default() }, &parts), state, after } } };
            state = e.after; y += e.t.h; off += l.len() + 1; new.push(e);
        }
        self.lines = new; self.height = y;
    }
    pub fn line_of(&self, at: usize) -> usize { self.lines.partition_point(|l| l.start <= at).saturating_sub(1) }
    /// x, y, height of the caret before this byte.
    pub fn place(&self, at: usize) -> (f32, f32, f32) { let Some(l) = self.lines.get(self.line_of(at)) else { return (0.0, 0.0, 18.0) }; let c = l.t.caret((at - l.start).min(l.len)); (c.0, l.y + c.1, l.t.line_height()) }
    pub fn hit(&self, x: f32, y: f32) -> usize { let i = self.lines.partition_point(|l| l.y <= y).saturating_sub(1); let Some(l) = self.lines.get(i) else { return 0 }; l.start + l.t.hit(x, (y - l.y).max(0.0)).min(l.len) }
}
#[allow(unused)]
fn unused(_: Part) {}
#[cfg(test)]
mod tests {
    use super::*;
    fn write(e: &mut Edit, s: &str) { for c in s.chars() { let k = if c == '\n' { crate::Key { name: "enter".into(), ..Default::default() } } else { crate::Key { name: c.to_string(), text: c.to_string(), ..Default::default() } }; e.key(&k); } }
    #[test] fn a_few_letters_stand_for_more() {
        habits(Habits { list: vec![("omw".into(), "On my way!".into()), ("(c)".into(), "©".into()), ("...".into(), "…".into()), ("mw".into(), "no".into())], dots: true, caps: true });
        let mut e = Edit::new("", true, ""); write(&mut e, "omw, (c) astra. a  b"); assert_eq!(e.s, "On my way!, © astra. A. B"); let mut e = Edit::new("", true, ""); write(&mut e, "tomw omwx omw\nciao"); assert_eq!(e.s, "Tomw omwx On my way!\nCiao"); let mut e = Edit::new("", true, ""); write(&mut e, "so... e"); assert_eq!(e.s, "So… e");
        let mut e = Edit::new("", true, "lyra"); write(&mut e, "omw  x"); assert_eq!(e.s, "omw  x"); let mut e = Edit::new("", false, ""); write(&mut e, "omw  x"); assert_eq!(e.s, "omw  x");
        let mut e = Edit::new("", true, ""); write(&mut e, "Yes omw "); e.key(&crate::Key { name: "z".into(), cmd: true, ..Default::default() }); assert_eq!(e.s, "Yes omw "); habits(Habits::default());
    }
}
