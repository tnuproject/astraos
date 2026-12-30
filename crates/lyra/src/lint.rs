//! What a program does while a window is drawn. A window is drawn at once, so
//! nothing that waits (a file, the web, a question) has a place there: it is
//! done before, by an event or a task, and the window shows what it gave.
use crate::parse::{Args, Decl, Ex, Fault, Fun, Part, Pos, E, S, St};
use crate::vm::{Lib, V};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const WAIT: &[&str] = &["sleep", "alert", "confirm", "files.read", "files.write", "files.append", "files.list", "files.make", "files.move", "files.copy", "files.delete", "files.trash", "files.size", "files.find", "files.open", "files.pick", "files.ask", "files.save", "http.get", "http.post", "http.json", "http.save", "process.run", "clip.get", "emoji.pick", "emoji.type", "board.ask", "board.root", "board.due", "pictures.about", "pictures.edit", "sound.peaks", "media.about", "media.picture", "system.procs", "system.load", "code.check", "code.words", "code.pack", "code.maker", "code.versions", "code.keep", "code.changes", "code.back", "chess.think"];
/// What lists and maps do at once with a function.
const NOW: &[&str] = &["map", "filter", "find", "sorted", "sum", "any", "all", "each", "group", "count", "min", "max", "reduce", "flat", "index", "where", "first", "last"];

/// All that the reference tells about: some of it comes only with a running app.
fn words() -> &'static HashSet<String> { static W: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new(); W.get_or_init(|| crate::words().into_iter().map(|w| w.name).collect()) }
struct Look<'a> { lib: &'a Lib, funs: HashMap<String, (String, Rc<Fun>)>, own: HashMap<String, (String, Rc<Fun>)>, seen: HashSet<*const Fun>, file: String, win: String, way: Vec<String>, /// look everywhere, for names that are not there
    every: Option<HashSet<String>>, out: Vec<Fault> }
fn dotted(e: &Ex) -> String { match &e.e { E::Id(n) => n.clone(), E::Member(b, n, _) => match &b.e { E::Id(b) => format!("{b}.{n}"), _ => format!(".{n}") }, _ => String::new() } }
impl Look<'_> {
    fn found(&mut self, p: Pos, n: &str) { let what = format!("“{n}” waits, and this happens while {} is drawn{}: do it before, and keep what it gives", self.win, if self.way.is_empty() { String::new() } else { format!(" (by {})", self.way.join(", ")) }); let f = Fault { file: self.file.clone(), line: p.line, col: p.col, what }; if !self.out.iter().any(|o| (&o.file, o.line, o.col) == (&f.file, f.line, f.col)) { self.out.push(f); } }
    fn into(&mut self, f: Option<(String, Rc<Fun>)>) { let Some((file, f)) = f else { return }; if !self.seen.insert(Rc::as_ptr(&f)) { return; } let was = std::mem::replace(&mut self.file, file); self.way.push(f.name.clone()); self.all(&f.body); self.way.pop(); self.file = was; }
    fn all(&mut self, l: &[St]) { for s in l { self.st(s); } }
    fn st(&mut self, s: &St) { match &s.s {
        S::Let(_, e) | S::Ex(e) | S::Throw(e) | S::Return(Some(e)) => self.ex(e), S::Set(a, _, e) | S::SetNone(a, e) => { self.ex(a); self.ex(e); } S::For(_, e, b) | S::While(e, b) => { self.ex(e); self.all(b); } S::Try(a, _, b) => { self.all(a); self.all(b); }
        S::Fun(f) => { self.own.insert(f.name.clone(), (self.file.clone(), f.clone())); } S::Spawn(f) => if self.every.is_some() { self.all(&f.body); }, S::Return(None) | S::Break | S::Continue => {} } }
    fn ex(&mut self, x: &Ex) {
        if let (Some(own), E::Member(b, n, _)) = (&self.every, &x.e) { if let E::Id(b) = &b.e { if let (false, Some(V::Map(m))) = (own.contains(b), self.lib.get(b)) { if m.m.borrow().get(n.as_str()).is_none() && !words().contains(&format!("{b}.{n}")) && !include_str!("pick.lyra").contains(&format!("func {b}_{n}(")) { let what = format!("“{b}” has no “{n}”"); self.out.push(Fault { file: self.file.clone(), line: x.p.line, col: x.p.col, what }); } } } }
        match &x.e {
        E::Call(f, a) => self.call(f, a, x.p), E::Join(v) => for p in v { if let Part::E(e) = p { self.ex(e); } }, E::List(v) => for e in v { self.ex(e); }, E::Map(v) => for (a, b) in v { self.ex(a); self.ex(b); },
        E::Range(a, b, _) | E::Bin(_, a, b) | E::And(a, b) | E::Or(a, b) | E::Coal(a, b) | E::Index(a, b) => { self.ex(a); self.ex(b); } E::Not(a) | E::Neg(a) | E::Try(a) | E::Member(a, _, _) => self.ex(a), E::Pick(a, b, c) => { self.ex(a); self.ex(b); self.ex(c); }
        E::If(c, a, b) => { self.ex(c); self.all(a); self.all(b); } E::Match(e, v, o) => { self.ex(e); for (k, b) in v { for e in k { self.ex(e); } self.all(b); } self.all(o); } E::Fun(f) => if self.every.is_some() { self.all(&f.body); }, _ => {} } }
    fn call(&mut self, f: &Ex, a: &Args, p: Pos) {
        if self.every.is_some() { self.ex(f); for e in a.pos.iter().chain(a.named.iter().map(|n| &n.1)) { self.ex(e); } if let Some(b) = &a.block { self.all(&b.body); } return; }
        let n = dotted(f); let mine = self.own.contains_key(&n) || self.funs.contains_key(&n); let last = n.rsplit('.').next().unwrap_or("").to_string(); if WAIT.contains(&n.as_str()) && !mine || last == "wait" && n.contains('.') { self.found(p, &n); }
        if let E::Member(b, _, _) = &f.e { self.ex(b); if NOW.contains(&last.as_str()) { for e in a.pos.iter().chain(a.named.iter().map(|n| &n.1)) { if let E::Fun(f) = &e.e { self.all(&f.body); } } if let Some(b) = &a.block { self.all(&b.body); } } }
        for e in a.pos.iter().chain(a.named.iter().map(|n| &n.1)) { self.ex(e); }
        if mine { let f = self.own.get(&n).or_else(|| self.funs.get(&n)).cloned(); self.into(f); } else if let (Some(b), Some(V::Nat(i))) = (&a.block, self.lib.get(&n)) { if self.lib.nats[i].builds { let b = b.clone(); self.all(&b.body); } }
    }
}
/// Functions that take the name of something the language has: it cannot be
/// used any more, and who writes `check(…)` in a window gets their own.
pub fn doubled(files: &[(String, String)]) -> Vec<Fault> {
    let mut lib = Lib::default(); crate::kit::put(&mut lib); crate::view::lib(&mut lib); let mut o = vec![]; for (n, s) in files { for d in crate::parse::parse(n, s).map_or(vec![], |p| p.1) { if let Decl::Fun(f) = d { if lib.get(&f.name).is_some() { o.push(Fault { file: n.clone(), line: f.p.line, col: f.p.col, what: format!("“{}” is a word of the language already: give this another name", f.name) }); } } } } o
}
/// The places where something waits while a window or a menu is drawn.
pub fn drawn(files: &[(String, String)]) -> Vec<Fault> {
    let mut lib = Lib::default(); crate::kit::put(&mut lib); crate::view::lib(&mut lib); let mut l = Look { lib: &lib, funs: HashMap::new(), own: HashMap::new(), seen: HashSet::new(), file: String::new(), win: String::new(), way: vec![], every: None, out: vec![] };
    let all: Vec<(String, Vec<Decl>)> = files.iter().filter_map(|(n, s)| Some((n.clone(), crate::parse::parse(n, s).ok()?.1))).collect(); for (n, v) in &all { for d in v { if let Decl::Fun(f) = d { l.funs.insert(f.name.clone(), (n.clone(), f.clone())); } } }
    for (n, v) in &all { for d in v { let (what, body) = match d { Decl::Window { name, body, args, .. } => { l.file = n.clone(); l.win = format!("the window “{name}”"); for e in args.pos.iter().chain(args.named.iter().filter(|a| !a.0.starts_with("on")).map(|a| &a.1)) { l.ex(e); } (l.win.clone(), body) } Decl::Menu { body, .. } => ("a menu".to_string(), body), _ => continue }; l.file = n.clone(); l.win = what; l.own.clear(); l.seen.clear(); l.all(&body.body); } }
    l.out
}
/// Members of `files`, `board` and the like that do not exist: `files.lsit(…)`.
pub fn unknown(files: &[(String, String)]) -> Vec<Fault> {
    use crate::parse::Tok::*; let mut lib = Lib::default(); crate::kit::put(&mut lib); crate::view::lib(&mut lib); let mut own: HashSet<String> = HashSet::new();
    // (a name that is also made here may be something else: only the others are looked at)
    for (_, s) in files { let t: Vec<_> = crate::parse::lex(s, 1, 1).unwrap_or_default().into_iter().map(|t| t.0).collect(); for i in 0..t.len().saturating_sub(2) { match (&t[i], &t[i + 1]) {
        (Id(a), Id(b)) if a == "func" || a == "component" => { own.insert(b.clone()); let mut k = i + 2; while let Some(x) = t.get(k) { match x { Op(")") | Line | End => break, Id(p) if matches!(t[k - 1], Op("(" | ",")) => { own.insert(p.clone()); } _ => {} } k += 1; } }
        (Id(a), Id(b)) if matches!(a.as_str(), "let" | "var" | "state" | "save" | "catch") => { own.insert(b.clone()); } (Id(a), _) if a == "in" => { let mut k = i; while k > 0 { k -= 1; match &t[k] { Id(p) => { own.insert(p.clone()); } Op(",") => {} _ => break } } } _ => {} } } }
    let mut l = Look { lib: &lib, funs: HashMap::new(), own: HashMap::new(), seen: HashSet::new(), file: String::new(), win: String::new(), way: vec![], every: Some(own), out: vec![] };
    for (n, s) in files { l.file = n.clone(); for d in crate::parse::parse(n, s).map_or(vec![], |p| p.1) { match d { Decl::Fun(f) | Decl::Menu { body: f, .. } | Decl::On { body: f, .. } | Decl::Every { body: f, .. } | Decl::Window { body: f, .. } => l.all(&f.body), Decl::Do(s) => l.st(&s), Decl::Var { v: Some(e), .. } => l.ex(&e), Decl::Struct { funs, .. } => for f in funs { l.all(&f.body); }, _ => {} } } }
    l.out
}
