//! The machine that runs Lyra. A task (`Fiber`) can wait for the network or
//! for a file and go on later, while the app goes on being alive: the one who
//! writes an app sees nothing of that.
use crate::comp::{Code, Op, Proto, Type};
use crate::parse::{Bin, Pos};
use indexmap::IndexMap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wire::Value;

#[derive(Clone, Default)]
pub enum V { #[default] None, /// not given
    Miss, Bool(bool), Num(f64), Str(Rc<str>), Color(u32), List(Rc<RefCell<Vec<V>>>), Map(Rc<Obj>), Fun(Rc<Clo>), Nat(usize), Meth(Rc<(V, Rc<str>)>), View(Rc<ui::View>), Views(Rc<Vec<V>>), Item(Rc<ui::Item>), Bind(Rc<Bind>), It(Rc<RefCell<It>>), Cell(Rc<RefCell<V>>), Thing(Rc<dyn Thing>), Fill(Rc<ui::Fill>), Draw(Rc<ui::Draw>) }
#[derive(Default)]
pub struct Obj { pub kind: Option<Rc<Type>>, pub m: RefCell<IndexMap<Rc<str>, V>> }
pub struct Clo { pub p: Rc<Proto>, pub ups: Vec<Rc<RefCell<V>>> }
pub enum Bind { Cell(Rc<RefCell<V>>), Glob(u16), Field(V, Rc<str>), At(V, V) }
pub enum It { List(Rc<RefCell<Vec<V>>>, usize), Keys(Vec<(V, V)>, usize), Nums(f64, f64, usize) }
/// Something of the system: a program that runs, sound that plays.
pub trait Thing { fn kind(&self) -> &'static str; fn call(&self, vm: &mut Vm, name: &str, a: &mut A) -> Res; fn get(&self, _vm: &mut Vm, _name: &str) -> Option<V> { None } /// for those who know what it is
    fn any(&self) -> Option<&dyn std::any::Any> { None } /// bytes that came for it
    fn eat(&self, _vm: &mut Vm, _b: &[u8]) {} }

/// What a function gets.
#[derive(Default, Clone)]
pub struct A { pub pos: Vec<V>, pub named: Vec<(Rc<str>, V)>, pub block: Option<V>, pub kids: Vec<V> }
pub enum D { J(Value), B(Vec<u8>) }
pub enum Wait { Job(Box<dyn FnOnce() -> Result<D, String> + Send>), Ask(String, Value), Sleep(f64), /// until somebody opens the gate with this number
    Gate(u64) }
pub enum Stop { Err(V), Wait(Wait) }
pub type Res = Result<V, Stop>;
impl From<String> for Stop { fn from(s: String) -> Stop { Stop::Err(V::from(s)) } }
impl From<&str> for Stop { fn from(s: &str) -> Stop { Stop::Err(V::from(s)) } }

impl From<&str> for V { fn from(s: &str) -> V { V::Str(s.into()) } } impl From<String> for V { fn from(s: String) -> V { V::Str(s.into()) } } impl From<f64> for V { fn from(n: f64) -> V { V::Num(n) } } impl From<usize> for V { fn from(n: usize) -> V { V::Num(n as f64) } } impl From<bool> for V { fn from(n: bool) -> V { V::Bool(n) } } impl From<ui::View> for V { fn from(v: ui::View) -> V { V::View(v.into()) } }
impl From<Vec<V>> for V { fn from(v: Vec<V>) -> V { V::List(Rc::new(RefCell::new(v))) } } impl<T: Into<V>> From<Option<T>> for V { fn from(v: Option<T>) -> V { v.map_or(V::None, Into::into) } }
pub fn num(n: f64) -> String { if n.is_nan() { return "?".into(); } if n.is_infinite() { return if n > 0.0 { "∞" } else { "-∞" }.into(); } if n.fract() == 0.0 && n.abs() < 1e15 { return format!("{}", n as i64); } let r: f64 = format!("{n:.11e}").parse().unwrap_or(n); format!("{r}") }

impl V {
    pub fn map(v: impl IntoIterator<Item = (&'static str, V)>) -> V { V::Map(Rc::new(Obj { kind: None, m: RefCell::new(v.into_iter().map(|(k, v)| (k.into(), v)).collect()) })) }
    pub fn yes(&self) -> bool { match self { V::None | V::Miss | V::Bool(false) => false, V::Num(n) => *n != 0.0, V::Str(s) => !s.is_empty(), V::List(l) => !l.borrow().is_empty(), _ => true } }
    pub fn kind(&self) -> &str { match self { V::None | V::Miss => "none", V::Bool(_) => "bool", V::Num(_) => "number", V::Str(_) => "text", V::Color(_) => "colour", V::List(_) => "list", V::Map(o) => o.kind.as_ref().map_or("table", |k| &k.name), V::Fun(_) | V::Nat(_) | V::Meth(_) => "function", V::View(_) | V::Views(_) => "view", V::Item(_) => "command", V::Bind(_) => "binding", V::It(_) | V::Cell(_) => "inner", V::Fill(_) => "colour", V::Draw(_) => "drawing", V::Thing(t) => t.kind() } }
    pub fn text(&self) -> String { match self { V::None | V::Miss => String::new(), V::Bool(b) => b.to_string(), V::Num(n) => num(*n), V::Str(s) => s.to_string(), V::Color(c) => format!("#{c:08x}"), V::List(l) => format!("[{}]", l.borrow().iter().map(|v| v.quoted()).collect::<Vec<_>>().join(", ")), V::Map(o) => { let m = o.m.borrow(); if m.is_empty() { return "[:]".into(); } let t = m.iter().map(|(k, v)| format!("{k}: {}", v.quoted())).collect::<Vec<_>>().join(", "); if let Some(k) = &o.kind { format!("{}({t})", k.name) } else { format!("[{t}]") } } v => format!("({})", v.kind()) } }
    fn quoted(&self) -> String { match self { V::Str(s) => format!("\"{s}\""), V::Map(o) if o.kind.is_some() => format!("{}(…)", o.kind.as_ref().unwrap().name), v => v.text() } }
    pub fn num(&self) -> Option<f64> { match self { V::Num(n) => Some(*n), V::Bool(b) => Some(*b as u8 as f64), V::Str(s) => s.trim().replace(',', ".").parse().ok(), _ => None } }
    pub fn str(&self) -> Option<Rc<str>> { if let V::Str(s) = self { Some(s.clone()) } else { None } }
    pub fn json(&self) -> Value { match self { V::Bool(b) => (*b).into(), V::Num(n) => if n.fract() == 0.0 && n.abs() < 9e15 { (*n as i64).into() } else { (*n).into() }, V::Str(s) => s.to_string().into(), V::Color(c) => format!("#{c:08x}").into(), V::List(l) => l.borrow().iter().map(|v| v.json()).collect::<Vec<_>>().into(), V::Map(o) => { let mut m = wire::json!({}); if let Some(k) = &o.kind { m["$"] = k.name.to_string().into(); } for (k, v) in o.m.borrow().iter() { m[&**k] = v.json(); } m } _ => Value::Null } }
    /// Things of a kind the app knows come back as such.
    pub fn of(j: &Value, types: &[Rc<Type>]) -> V { match j { Value::Null => V::None, Value::Bool(b) => V::Bool(*b), Value::Number(n) => V::Num(n.as_f64().unwrap_or(0.0)), Value::String(s) => s.as_str().into(), Value::Array(v) => v.iter().map(|v| V::of(v, types)).collect::<Vec<_>>().into(), Value::Object(m) => { let kind = m.get("$").and_then(|k| k.as_str()).and_then(|k| types.iter().rev().find(|t| &*t.name == k)).cloned(); let mut o: IndexMap<Rc<str>, V> = IndexMap::new(); if let Some(k) = &kind { for f in &k.fields { o.insert(f.clone(), V::None); } } for (k, v) in m { if k != "$" { o.insert(k.as_str().into(), V::of(v, types)); } } V::Map(Rc::new(Obj { kind, m: RefCell::new(o) })) } } }
    pub fn same(&self, o: &V) -> bool { match (self, o) { (V::None | V::Miss, V::None | V::Miss) => true, (V::Bool(a), V::Bool(b)) => a == b, (V::Num(a), V::Num(b)) => a == b, (V::Str(a), V::Str(b)) => a == b, (V::Color(a), V::Color(b)) => a == b, (V::List(a), V::List(b)) => Rc::ptr_eq(a, b) || { let (a, b) = (a.borrow(), b.borrow()); a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| a.same(b)) }, (V::Map(a), V::Map(b)) => Rc::ptr_eq(a, b) || a.kind.is_none() && b.kind.is_none() && { let (a, b) = (a.m.borrow(), b.m.borrow()); a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| v.same(w))) }, (V::Fun(a), V::Fun(b)) => Rc::ptr_eq(a, b), (V::Nat(a), V::Nat(b)) => a == b, (V::Thing(a), V::Thing(b)) => std::ptr::addr_eq(Rc::as_ptr(a), Rc::as_ptr(b)), _ => false } }
    pub fn order(&self, o: &V) -> std::cmp::Ordering { use std::cmp::Ordering::*; match (self, o) { (V::Num(a), V::Num(b)) => a.partial_cmp(b).unwrap_or(Equal), (V::Str(a), V::Str(b)) => { let k = |s: &str| s.chars().flat_map(|c| c.to_lowercase()).map(plain).collect::<String>(); k(a).cmp(&k(b)).then_with(|| a.cmp(b)) } (V::Bool(a), V::Bool(b)) => a.cmp(b), (V::List(a), V::List(b)) => { let (a, b) = (a.borrow(), b.borrow()); for (x, y) in a.iter().zip(b.iter()) { let c = x.order(y); if c != Equal { return c; } } a.len().cmp(&b.len()) } (V::None, V::None) => Equal, (V::None, _) => Less, (_, V::None) => Greater, _ => Equal } }
    fn shown(&self) -> bool { matches!(self, V::View(_) | V::Views(_) | V::Item(_) | V::Draw(_)) }
}
/// Without its accent, to sort and to search.
pub fn plain(c: char) -> char { match c { 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c } }

impl A {
    /// By its name, or by its place.
    pub fn take(&mut self, name: &str, at: usize) -> Option<V> { if let Some(i) = self.named.iter().position(|n| &*n.0 == name) { return Some(self.named.remove(i).1).filter(|v| !matches!(v, V::None)); } self.pos.get(at).cloned().filter(|v| !matches!(v, V::None)) }
    pub fn n(&mut self, name: &str, at: usize, or: f64) -> f64 { self.take(name, at).and_then(|v| v.num()).unwrap_or(or) }
    pub fn s(&mut self, name: &str, at: usize) -> String { self.take(name, at).map(|v| v.text()).unwrap_or_default() }
    pub fn b(&mut self, name: &str, at: usize, or: bool) -> bool { self.take(name, at).map_or(or, |v| v.yes()) }
    pub fn at(&self, i: usize) -> V { self.pos.get(i).cloned().unwrap_or_default() }
    /// The block, or a function by this name.
    pub fn act(&mut self, name: &str) -> Option<V> { self.take(name, usize::MAX).or_else(|| self.block.take()) }
}

/// The functions that every app has.
#[derive(Default)]
pub struct Lib { names: HashMap<String, V>, pub nats: Vec<Nat>, pub ext: HashMap<(&'static str, String), V> }
#[derive(Clone, Copy)]
pub struct Nat { pub name: &'static str, pub f: fn(&mut Vm, &mut A) -> Res, /// its block says what is in it
    pub builds: bool, /// what it is given is read by people
    pub shows: bool }
impl Lib {
    pub fn get(&self, n: &str) -> Option<V> { self.names.get(n).cloned() }
    pub fn names(&self) -> impl Iterator<Item = &str> { self.names.keys().map(|k| k.as_str()) }
    pub fn put(&mut self, n: &str, v: V) { self.names.insert(n.into(), v); }
    pub fn hide(&mut self, n: &str) { self.names.remove(n); }
    /// "files.read" goes into the table `files`.
    pub fn add(&mut self, l: &[(&'static str, fn(&mut Vm, &mut A) -> Res)], builds: bool) { for (n, f) in l { self.nats.push(Nat { name: n, f: *f, builds, shows: false }); let v = V::Nat(self.nats.len() - 1); if let Some((a, b)) = n.split_once('.') { let t = self.names.entry(a.into()).or_insert_with(|| V::map([])); if let V::Map(o) = t { o.m.borrow_mut().insert(b.into(), v); } } else { self.names.insert(n.to_string(), v); } } }
}

/// Does somebody want to know what an app does wrong?
fn told() -> bool { static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *T.get_or_init(|| std::env::var_os("ASTRA_TOLD").is_some()) }
enum Then { Push, Build(usize, A), Modify(V, Rc<str>, A) }
struct Frame { clo: Rc<Clo>, ip: usize, base: usize, got: Vec<V>, last: V, then: Then, tries: Vec<(u32, usize)> }
#[derive(Default)]
pub struct Fiber { stack: Vec<V>, frames: Vec<Frame>, pub win: u32 }
pub struct Vm {
    pub code: Code, pub lib: Rc<Lib>, pub globals: Vec<V>, pub dirty: bool, /// where the last fault happened
    pub place: (String, Pos), pub words: HashMap<String, String>, /// what is done with what is being shown
    pub acts: Vec<crate::view::Act>, pub ready: Vec<(Fiber, Result<V, V>)>, pub host: crate::run::Host, pub written: RefCell<Written>, /// where a window waited while it was drawn (told once)
    pub waited: std::collections::HashSet<(String, u32)>,
}
/// Where the strings of the code lie.
#[derive(Default)]
pub struct Written { n: usize, at: std::collections::HashSet<usize> }
impl Written { fn has(&mut self, c: &Code, s: &Rc<str>) -> bool { while self.n < c.consts.len() { if let V::Str(s) = &c.consts[self.n] { self.at.insert(s.as_ptr() as usize); } self.n += 1; } self.at.contains(&(s.as_ptr() as usize)) } }

impl Vm {
    pub fn t(&self, s: &str) -> Option<&String> { self.words.get(s) }
    /// Words that are written in the code are said in the language of the person
    /// wherever they came from there: out of a table, a function, a variable.
    /// (What somebody typed or a file says is never the same piece of memory.)
    pub fn shown(&self, v: &V) -> Option<V> { let V::Str(s) = v else { return None }; if self.words.is_empty() { return None; } let t = self.words.get(&**s)?; if !self.written.borrow_mut().has(&self.code, s) { return None; } Some(t.as_str().into()) }
    fn look(&self, n: &Nat, a: &mut A) { if !n.shows || self.words.is_empty() { return; } for v in &mut a.pos { if let Some(t) = self.shown(v) { *v = t; } } for (k, v) in &mut a.named { if !matches!(&**k, "key" | "symbol" | "to" | "id") { if let Some(t) = self.shown(v) { *v = t; } } } }
    pub fn text(&self, s: &str) -> String { self.words.get(s).cloned().unwrap_or_else(|| s.into()) }
    pub fn data(&self, d: D) -> V { match d { D::J(j) => self.of(&j), D::B(b) => String::from_utf8_lossy(&b).to_string().into() } }
    pub fn of(&self, j: &Value) -> V { V::of(j, &self.code.types) }
    pub fn clo(&self, k: u32) -> V { V::Fun(Rc::new(Clo { p: self.code.protos[k as usize].clone(), ups: vec![] })) }

    /// Calls it soon, as a task of its own.
    pub fn later(&mut self, f: &V, mut v: Vec<V>) { if let V::Fun(c) = f { v.truncate(c.p.params.len()); } let w = self.host.win; if let Ok(mut b) = self.fiber(f, A { pos: v, ..Default::default() }) { b.win = w; self.ready.push((b, Ok(V::Miss))); } }
    pub fn fiber(&mut self, f: &V, a: A) -> Result<Fiber, V> { let mut b = Fiber { win: self.host.win, ..Default::default() }; self.call(&mut b, f.clone(), a, Then::Push).map_err(|e| match e { Stop::Err(v) => v, _ => "cannot wait here".into() })?; Ok(b) }
    /// Runs it now, from the start to the end: a window is drawn. Something that
    /// waits has no place there, but a file that is read at once spoils nothing.
    pub fn now(&mut self, f: &V, a: A) -> Result<V, V> {
        let mut b = self.fiber(f, a)?; let mut r = self.run(&mut b)?; let till = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let w = match r { Ok(v) => return Ok(v), Err(w) => w }; let no = || Err("this takes time and cannot happen while the window is drawn".into());
            self.tell(&b, "this waits while a window is drawn; do it before, and keep what it gives");
            let Wait::Job(f) = w else { return no() }; let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = tx.send(f()); });
            match rx.recv_timeout(till.saturating_duration_since(std::time::Instant::now())) { Ok(v) => { let v = match v { Ok(d) => Ok(self.data(d)), Err(e) => Err(V::from(e)) }; r = self.resume(&mut b, v)?; } Err(_) => return no() }
        }
    }
    /// Something for who makes the app, with the line where it is, once.
    fn tell(&mut self, b: &Fiber, what: &str) {
        let Some(f) = b.frames.last() else { return }; let i = f.ip.saturating_sub(1).min(f.clo.p.at.len().saturating_sub(1)); let line = f.clo.p.at.get(i).map_or(0, |a| a.line); if !self.waited.insert((format!("{} {what}", f.clo.p.file), line)) { return; }
        let l = format!("{}:{line}: {what}", f.clo.p.file); eprintln!("{l}"); if let Some(f) = std::env::var_os("ASTRA_TOLD") { use std::io::Write; let _ = std::fs::OpenOptions::new().create(true).append(true).open(f).and_then(|mut f| writeln!(f, "{} {l}", self.host.id)); }
    }
    /// Goes on until the end (its value) or until it has to wait.
    pub fn run(&mut self, b: &mut Fiber) -> Result<Result<V, Wait>, V> {
        loop {
            if b.frames.is_empty() { return Ok(Ok(b.stack.pop().unwrap_or_default())); }
            match self.steps(b) {
                Ok(()) => {} Err(Stop::Wait(w)) => return Ok(Err(w)),
                Err(Stop::Err(v)) => { if let Some(f) = b.frames.last() { let i = f.ip.saturating_sub(1).min(f.clo.p.at.len().saturating_sub(1)); self.place = (f.clo.p.file.to_string(), f.clo.p.at.get(i).copied().unwrap_or_default()); } self.throw(b, v)?; }
            }
        }
    }
    pub fn throw(&mut self, b: &mut Fiber, v: V) -> Result<(), V> { while let Some(f) = b.frames.last_mut() { if let Some((t, h)) = f.tries.pop() { b.stack.truncate(h); b.stack.push(v); f.ip = t as usize; return Ok(()); } b.stack.truncate(f.base); b.frames.pop(); } Err(v) }
    pub fn resume(&mut self, b: &mut Fiber, v: Result<V, V>) -> Result<Result<V, Wait>, V> { match v { Ok(v) => b.stack.push(v), Err(e) => { if let Some(f) = b.frames.last() { let i = f.ip.saturating_sub(1); self.place = (f.clo.p.file.to_string(), f.clo.p.at.get(i).copied().unwrap_or_default()); } self.throw(b, e)? } } self.run(b) }

    fn call(&mut self, b: &mut Fiber, f: V, mut a: A, then: Then) -> Result<(), Stop> {
        match f {
            V::Fun(c) => {
                if b.frames.len() > 4000 { return Err("this calls itself without end".into()); } let p = c.p.clone(); let base = b.stack.len(); let n = p.params.len(); b.stack.resize(base + p.slots.max(n), V::None);
                let given = a.pos.len(); if given > n && !p.free { return Err(format!("“{}” takes {n} things, not {given}", p.name).into()); }
                for i in given..n { b.stack[base + i] = V::Miss; } for (i, v) in a.pos.drain(..).take(n).enumerate() { b.stack[base + i] = v; }
                for (k, v) in a.named.drain(..) { if let Some(i) = p.params.iter().position(|q| *q == k) { b.stack[base + i] = v; } else { b.stack.truncate(base); return Err(format!("“{}” does not know “{k}”", p.name).into()); } }
                if let Some(v) = a.block.take() { let empty = |i: &usize| matches!(b.stack[base + i], V::Miss); if let Some(i) = (0..p.needs.min(n)).rev().find(empty).or_else(|| (0..n).rev().find(empty)) { b.stack[base + i] = v; } }
                for i in 0..p.needs.min(n) { if matches!(b.stack[base + i], V::Miss) { if p.free { b.stack[base + i] = V::None; } else { b.stack.truncate(base); return Err(format!("“{}” needs “{}”", p.name, p.params[i]).into()); } } } if p.free { for i in 0..n { if matches!(b.stack[base + i], V::Miss) && p.needs == 0 { b.stack[base + i] = V::None; } } }
                for i in &p.boxed { let i = base + *i as usize; let v = std::mem::take(&mut b.stack[i]); b.stack[i] = V::Cell(Rc::new(RefCell::new(v))); }
                b.frames.push(Frame { clo: c, ip: 0, base, got: vec![], last: V::None, then, tries: vec![] }); Ok(())
            }
            V::Nat(i) => { let n = self.lib.nats[i]; if n.builds { if let Some(k) = a.block.take() { return self.call(b, k, A::default(), Then::Build(i, a)); } } self.look(&n, &mut a); let v = (n.f)(self, &mut a)?; self.unused(b, n.name, &a); self.back(b, v, then) }
            V::Meth(m) => self.method(b, m.0.clone(), &m.1.clone(), a, then),
            V::None | V::Miss => Err("there is nothing here to call".into()), v => Err(format!("a {} is not a function", v.kind()).into()),
        }
    }
    /// Names in a call that the function does nothing with: told to who makes the app.
    fn unused(&mut self, b: &Fiber, n: &str, a: &A) { if a.named.is_empty() || !told() { return; } let l = a.named.iter().map(|n| format!("“{}:”", n.0)).collect::<Vec<_>>().join(", "); self.tell(b, &format!("“{n}” does nothing with {l}")); }
    fn method(&mut self, b: &mut Fiber, o: V, name: &Rc<str>, mut a: A, then: Then) -> Result<(), Stop> {
        if let V::Map(m) = &o { let f = m.m.borrow().get(name).cloned(); if let Some(f) = f { if !matches!(f, V::None) { return self.call(b, f, a, then); } } if let Some(k) = &m.kind { let f = k.funs.borrow().get(name).cloned(); if let Some(V::Num(p)) = f { let f = self.clo(p as u32); a.pos.insert(0, o.clone()); return self.call(b, f, a, then); } } }
        // (who gives a block to “sorted” means what “sortBy” does)
        let by; let name = if &**name == "sorted" && matches!(a.pos.first(), Some(V::Fun(_))) { by = Rc::<str>::from("sortBy"); &by } else { name };
        let kind = match &o { V::List(_) => "list", V::Map(_) => "map", V::Str(_) => "str", V::Num(_) => "num", _ => "" }; if !kind.is_empty() { if let Some(f) = self.lib.ext.get(&(kind, name.to_string())).cloned() { a.pos.insert(0, o); return self.call(b, f, a, then); } }
        if matches!(o, V::View(_) | V::Views(_)) { if crate::view::BUILDS.contains(&&**name) { if let Some(k) = a.block.take() { return self.call(b, k, A::default(), Then::Modify(o, name.clone(), a)); } } let v = crate::view::modify(self, o, name, &mut a)?; self.unused(b, name, &a); return self.back(b, v, then); }
        let v = if let V::Thing(t) = &o { t.clone().call(self, name, &mut a)? } else { crate::kit::method(self, &o, name, &mut a)? }; self.back(b, v, then)
    }
    fn back(&mut self, b: &mut Fiber, v: V, then: Then) -> Result<(), Stop> {
        match then { Then::Push => { b.stack.push(v); Ok(()) } Then::Build(i, mut a) => { a.kids = flat(v); let n = self.lib.nats[i]; self.look(&n, &mut a); let v = (n.f)(self, &mut a)?; self.unused(b, n.name, &a); b.stack.push(v); Ok(()) } Then::Modify(o, n, mut a) => { a.kids = flat(v); let v = crate::view::modify(self, o, &n, &mut a)?; self.unused(b, &n, &a); b.stack.push(v); Ok(()) } }
    }
    fn leave(&mut self, b: &mut Fiber, v: V) -> Result<(), Stop> { let f = b.frames.pop().unwrap(); b.stack.truncate(f.base); self.back(b, v, f.then) }

    fn steps(&mut self, b: &mut Fiber) -> Result<(), Stop> {
        let depth = b.frames.len(); let f = b.frames.last_mut().unwrap(); let clo = f.clo.clone(); let base = f.base; let code = &clo.p.code;
        macro_rules! pop { () => { b.stack.pop().unwrap_or_default() } } macro_rules! push { ($v:expr) => {{ let v = $v; b.stack.push(v) }} } macro_rules! fr { () => { b.frames.last_mut().unwrap() } }
        let mut ip = f.ip;
        macro_rules! may { ($e:expr) => { match $e { Ok(v) => v, Err(e) => { fr!().ip = ip; return Err(e.into()); } } } }
        loop {
            let op = code[ip]; ip += 1;
            match op {
                Op::K(i) => push!(self.code.consts[i as usize].clone()), Op::T(i) => { let v = self.code.consts[i as usize].clone(); push!(match &v { V::Str(s) => self.words.get(&**s).map_or(v.clone(), |t| t.as_str().into()), _ => v }) }
                Op::None => push!(V::None), Op::True => push!(V::Bool(true)), Op::False => push!(V::Bool(false)), Op::Pop => { pop!(); } Op::Dup => { let v = b.stack.last().cloned().unwrap_or_default(); push!(v) } Op::Dup2 => { let n = b.stack.len(); let (x, y) = (b.stack[n - 2].clone(), b.stack[n - 1].clone()); push!(x); push!(y); }
                Op::Emit => { let v = pop!(); let f = fr!(); if v.shown() { f.got.push(v); } else { f.last = v; } }
                Op::Get(i) => push!(b.stack[base + i as usize].clone()), Op::Set(i) | Op::New(i) => { let v = pop!(); b.stack[base + i as usize] = v; }
                Op::GetC(i) => { let v = match &b.stack[base + i as usize] { V::Cell(c) => c.borrow().clone(), v => v.clone() }; push!(v) } Op::SetC(i) => { let v = pop!(); if let V::Cell(c) = &b.stack[base + i as usize] { *c.borrow_mut() = v; self.dirty = true; } else { b.stack[base + i as usize] = V::Cell(Rc::new(RefCell::new(v))); } } Op::NewC(i) => { let v = pop!(); b.stack[base + i as usize] = V::Cell(Rc::new(RefCell::new(v))); }
                Op::Up(i) => push!(clo.ups[i as usize].borrow().clone()), Op::SetUp(i) => { let v = pop!(); *clo.ups[i as usize].borrow_mut() = v; self.dirty = true; }
                Op::Glob(i) => push!(self.globals[i as usize].clone()), Op::SetGlob(i) => { let v = pop!(); self.globals[i as usize] = v; self.dirty = true; }
                Op::Same(i) => { let n = self.code.globals[i as usize].clone(); if let Some(v) = self.host.kept.remove(&n) { let v = self.of(&v); pop!(); push!(v); } }
                Op::Member(n) => { let o = pop!(); let n = self.code.words[n as usize].clone(); let v = may!(self.member(&o, &n)); /* `app.dark` is what it says, with or without () */ let v = match &v { V::Nat(i) if matches!(self.lib.nats[*i].name, "app.dark" | "app.phone" | "app.system" | "app.lang" | "app.page" | "app.top" | "app.bottom" | "app.user" | "app.name" | "app.id" | "app.version" | "app.accent") => { let f = self.lib.nats[*i].f; may!(f(self, &mut A::default())) } _ => v }; push!(v) }
                Op::SetMember(n) => { let v = pop!(); let o = pop!(); let n = self.code.words[n as usize].clone(); may!(self.set_member(&o, &n, v)); }
                Op::Index => { let i = pop!(); let o = pop!(); let v = may!(self.index(&o, &i)); push!(v) } Op::SetIndex => { let v = pop!(); let i = pop!(); let o = pop!(); may!(self.set_index(&o, &i, v)); }
                Op::Call(s) => {
                    let (n, names, block, method) = { let s = &self.code.sites[s as usize]; (s.n, s.names.len(), s.block, s.method.clone()) }; let mut a = A::default(); if block { a.block = Some(pop!()); }
                    if names > 0 { let vs = b.stack.split_off(b.stack.len() - names); a.named = self.code.sites[s as usize].names.iter().cloned().zip(vs).collect(); } if n > 0 { a.pos = b.stack.split_off(b.stack.len() - n); } let f = pop!(); fr!().ip = ip;
                    if let Some(m) = method { self.method(b, f, &m, a, Then::Push)?; } else { self.call(b, f, a, Then::Push)?; } if b.frames.len() != depth { return Ok(()); }
                }
                Op::Jump(t) => { ip = t as usize; } Op::JumpNot(t) => { if !pop!().yes() { ip = t as usize; } } Op::AndJump(t) => { if b.stack.last().is_some_and(|v| v.yes()) { pop!(); } else { ip = t as usize; } } Op::OrJump(t) => { if b.stack.last().is_some_and(|v| v.yes()) { ip = t as usize; } else { pop!(); } }
                Op::SomeJump(t) => { if matches!(b.stack.last(), Some(V::None | V::Miss) | None) { pop!(); } else { ip = t as usize; } } Op::NoneJump(t) => { if matches!(b.stack.last(), Some(V::None)) { ip = t as usize; } }
                Op::Bin(o) => { let y = pop!(); let x = pop!(); let v = may!(bin(o, &x, &y)); push!(v) } Op::Not => { let v = pop!(); push!(V::Bool(!v.yes())) } Op::Neg => { let v = pop!(); let n = may!(v.num().ok_or_else(|| Stop::from(format!("a {} has no minus", v.kind())))); push!(V::Num(-n)) }
                Op::List(n) => { let v = b.stack.split_off(b.stack.len() - n as usize); push!(V::from(v)) }
                Op::Map(n) => { let v = b.stack.split_off(b.stack.len() - 2 * n as usize); let mut m = IndexMap::new(); let mut v = v.into_iter(); while let (Some(k), Some(x)) = (v.next(), v.next()) { m.insert(Rc::from(k.text()), x); } push!(V::Map(Rc::new(Obj { kind: None, m: RefCell::new(m) }))) }
                Op::Range(i) => { let z = pop!().num().unwrap_or(0.0); let a = pop!().num().unwrap_or(0.0); let mut v = vec![]; let mut x = a; if z - a > 5e6 { may!(Err::<(), _>("this range is too long")); } while x < z || i && x == z { v.push(V::Num(x)); x += 1.0; } push!(V::from(v)) }
                Op::Join(n, t) => { let v = b.stack.split_off(b.stack.len() - n as usize); let t = self.code.consts[t as usize].text(); let t = self.words.get(&t).cloned().unwrap_or(t); let mut o = String::new(); let mut v = v.iter(); let mut p = t.split("{}"); o.push_str(p.next().unwrap_or("")); for x in p { o.push_str(&v.next().map(|v| v.text()).unwrap_or_default()); o.push_str(x); } push!(V::from(o)) }
                Op::Clo(k) => { let p = self.code.protos[k as usize].clone(); let ups = p.ups.iter().map(|(here, i)| if *here { let s = &mut b.stack[base + *i as usize]; if let V::Cell(c) = s { c.clone() } else { let c = Rc::new(RefCell::new(std::mem::take(s))); *s = V::Cell(c.clone()); c } } else { clo.ups[*i as usize].clone() }).collect(); push!(V::Fun(Rc::new(Clo { p, ups }))) }
                Op::Ret => { let v = pop!(); fr!().ip = ip; self.leave(b, v)?; return Ok(()); }
                Op::End => { let f = fr!(); f.ip = ip; let v = match f.got.len() { 0 => std::mem::take(&mut f.last), 1 => f.got.pop().unwrap(), _ => V::Views(Rc::new(std::mem::take(&mut f.got))) }; self.leave(b, v)?; return Ok(()); }
                Op::Iter(s) => { let v = pop!(); let it = match &v { V::List(l) => It::List(l.clone(), 0), V::Map(m) => It::Keys(m.m.borrow().iter().map(|(k, v)| (V::Str(k.clone()), v.clone())).collect(), 0), V::Str(s) => It::Keys(s.chars().enumerate().map(|(i, c)| (V::from(i), V::from(c.to_string()))).collect(), 0), V::Num(n) => It::Nums(0.0, *n, 0), V::None => It::Nums(0.0, 0.0, 0), v => may!(Err(Stop::from(format!("one cannot go through a {}", v.kind())))) }; b.stack[base + s as usize] = V::It(Rc::new(RefCell::new(it))); }
                Op::Next(s, k, x, t) => {
                    let it = if let V::It(i) = &b.stack[base + s as usize] { i.clone() } else { return Err("lost its place".into()) };
                    let n = match &mut *it.borrow_mut() { It::List(l, i) => { let v = l.borrow().get(*i).cloned(); *i += 1; v.map(|v| (V::from(*i - 1), v)) } It::Keys(l, i) => { let v = l.get(*i).cloned(); *i += 1; v } It::Nums(a, z, i) => { if a < z { *a += 1.0; *i += 1; Some((V::from(*i - 1), V::Num(*a - 1.0))) } else { None } } };
                    match n { None => ip = t as usize, Some((a, v)) => { let caught = |s: u16, v: V, b: &mut Fiber| { let p = &mut b.stack[base + s as usize]; *p = if matches!(p, V::Cell(_)) { V::Cell(Rc::new(RefCell::new(v))) } else { v }; }; if k == u16::MAX { let v = if matches!(&*it.borrow(), It::Keys(l, _) if matches!(l.first(), Some((V::Str(_), _)))) { a } else { v }; caught(x, v, b); } else { caught(k, a, b); caught(x, v, b); } } }
                }
                Op::Throw => { let v = pop!(); fr!().ip = ip; return Err(Stop::Err(v)); } Op::TryIn(t) => { let h = b.stack.len(); fr!().tries.push((t, h)); } Op::TryOut => { fr!().tries.pop(); }
                Op::Spawn => { let f = pop!(); let mut n = may!(self.fiber(&f, A::default()).map_err(Stop::Err)); n.win = b.win; self.ready.push((n, Ok(V::Miss))); }
                Op::BindG(i) => push!(V::Bind(Rc::new(Bind::Glob(i)))), Op::BindL(i) => { let c = { let s = &mut b.stack[base + i as usize]; if let V::Cell(c) = s { c.clone() } else { let c = Rc::new(RefCell::new(std::mem::take(s))); *s = V::Cell(c.clone()); c } }; push!(V::Bind(Rc::new(Bind::Cell(c)))) } Op::BindUp(i) => push!(V::Bind(Rc::new(Bind::Cell(clo.ups[i as usize].clone())))), Op::BindM(n) => { let o = pop!(); push!(V::Bind(Rc::new(Bind::Field(o, self.code.words[n as usize].clone())))) } Op::BindI => { let i = pop!(); let o = pop!(); push!(V::Bind(Rc::new(Bind::At(o, i)))) }
                Op::Obj(t, n) => { let v = b.stack.split_off(b.stack.len() - n as usize); let t = self.code.types[t as usize].clone(); let m = t.fields.iter().cloned().zip(v).collect(); push!(V::Map(Rc::new(Obj { kind: Some(t), m: RefCell::new(m) }))) }
                Op::Missing(i, t) => { let v = &b.stack[base + i as usize]; let miss = match v { V::Miss => true, V::Cell(c) => matches!(&*c.borrow(), V::Miss), _ => false }; if !miss { ip = t as usize; } }
            }
        }
    }

    pub fn member(&mut self, o: &V, n: &Rc<str>) -> Res {
        Ok(match o {
            V::Map(m) => { if let Some(v) = m.m.borrow().get(n) { return Ok(v.clone()); } if let Some(k) = &m.kind { if k.funs.borrow().contains_key(n) { return Ok(V::Meth(Rc::new((o.clone(), n.clone())))); } if !k.fields.contains(n) { return Err(format!("a {} has no “{n}”", k.name).into()); } } match &**n { "count" => m.m.borrow().len().into(), "empty" if m.kind.is_none() => m.m.borrow().is_empty().into(), "keys" | "values" => return crate::kit::method(self, o, n, &mut A::default()), _ => V::None } }
            V::List(l) => { let l = l.borrow(); match &**n { "count" => l.len().into(), "first" => l.first().cloned().unwrap_or_default(), "last" => l.last().cloned().unwrap_or_default(), "empty" => l.is_empty().into(), _ => V::Meth(Rc::new((o.clone(), n.clone()))) } }
            V::Str(s) => match &**n { "count" => s.chars().count().into(), "empty" => s.is_empty().into(), "first" => s.chars().next().map(|c| c.to_string()).into(), "last" => s.chars().last().map(|c| c.to_string()).into(), "ext" | "stem" | "name" | "folder" => return crate::kit::method(self, o, n, &mut A::default()), _ => V::Meth(Rc::new((o.clone(), n.clone()))) },
            V::Bind(b) if &**n == "value" => self.read(b)?, V::Bind(b) => { let v = self.read(b)?; let _ = v.kind(); V::Bind(Rc::new(Bind::Field(v, n.clone()))) }
            V::Thing(t) => t.clone().get(self, n).unwrap_or_else(|| V::Meth(Rc::new((o.clone(), n.clone())))), V::None | V::Miss => return Err(format!("there is nothing here that has “{n}”").into()), _ => V::Meth(Rc::new((o.clone(), n.clone()))),
        })
    }
    pub fn set_member(&mut self, o: &V, n: &Rc<str>, v: V) -> Result<(), Stop> { match o { V::Map(m) => { if let Some(k) = &m.kind { if !k.fields.contains(n) { return Err(format!("a {} has no “{n}”", k.name).into()); } } m.m.borrow_mut().insert(n.clone(), v); self.dirty = true; Ok(()) } V::Bind(b) if &**n == "value" => self.write(b, v), V::None => Err(format!("there is nothing here that could keep “{n}”").into()), o => Err(format!("a {} keeps no “{n}”", o.kind()).into()) } }
    pub fn index(&mut self, o: &V, i: &V) -> Res { Ok(match (o, i) { (V::List(l), V::Num(n)) => { let l = l.borrow(); let k = if *n < 0.0 { l.len() as f64 + n } else { *n }; if k < 0.0 { V::None } else { l.get(k as usize).cloned().unwrap_or_default() } } (V::Map(m), k) => m.m.borrow().get(&*k.text()).cloned().unwrap_or_default(), (V::Str(s), V::Num(n)) => { let k = if *n < 0.0 { s.chars().count() as f64 + n } else { *n }; if k < 0.0 { V::None } else { s.chars().nth(k as usize).map(|c| c.to_string()).into() } } (V::None, _) => V::None, (o, i) => return Err(format!("a {} has no place “{}”", o.kind(), i.text()).into()) }) }
    pub fn set_index(&mut self, o: &V, i: &V, v: V) -> Result<(), Stop> { self.dirty = true; match (o, i) { (V::List(l), V::Num(n)) => { let mut l = l.borrow_mut(); let k = if *n < 0.0 { l.len() as f64 + n } else { *n }; if k < 0.0 || k as usize > l.len() { return Err(format!("the list has no place {}", num(*n)).into()); } if k as usize == l.len() { l.push(v); } else { l[k as usize] = v; } Ok(()) } (V::Map(m), k) => { m.m.borrow_mut().insert(k.text().into(), v); Ok(()) } (o, _) => Err(format!("one cannot put anything into a {}", o.kind()).into()) } }
    pub fn read(&mut self, b: &Bind) -> Res { match b { Bind::Cell(c) => Ok(c.borrow().clone()), Bind::Glob(i) => Ok(self.globals[*i as usize].clone()), Bind::Field(o, n) => self.member(o, n), Bind::At(o, i) => self.index(o, i) } }
    pub fn write(&mut self, b: &Bind, v: V) -> Result<(), Stop> { self.dirty = true; match b { Bind::Cell(c) => { *c.borrow_mut() = v; Ok(()) } Bind::Glob(i) => { self.globals[*i as usize] = v; Ok(()) } Bind::Field(o, n) => self.set_member(o, n, v), Bind::At(o, i) => self.set_index(o, i, v) } }
}
/// What a block has shown, as one list.
pub fn flat(v: V) -> Vec<V> { match v { V::Views(l) => l.iter().cloned().flat_map(flat).collect(), V::List(l) if l.borrow().iter().any(|v| v.shown()) => l.borrow().iter().cloned().flat_map(flat).collect(), v if v.shown() => vec![v], _ => vec![] } }
pub fn bin(o: Bin, x: &V, y: &V) -> Res {
    use std::cmp::Ordering::*; Ok(match o {
        Bin::Eq => V::Bool(x.same(y)), Bin::Ne => V::Bool(!x.same(y)), Bin::Add => match (x, y) { (V::Num(a), V::Num(b)) => V::Num(a + b), (V::Str(_), _) | (_, V::Str(_)) => V::from(x.text() + &y.text()), (V::List(a), V::List(b)) => a.borrow().iter().chain(b.borrow().iter()).cloned().collect::<Vec<_>>().into(), _ => return Err(format!("a {} and a {} cannot be added", x.kind(), y.kind()).into()) },
        Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge => { if x.kind() != y.kind() { return Err(format!("a {} and a {} cannot be compared", x.kind(), y.kind()).into()); } let c = x.order(y); V::Bool(match o { Bin::Lt => c == Less, Bin::Le => c != Greater, Bin::Gt => c == Greater, _ => c != Less }) }
        _ => { let (Some(a), Some(b)) = (if let V::Num(n) = x { Some(*n) } else { None }, if let V::Num(n) = y { Some(*n) } else { None }) else { return Err(format!("one cannot reckon with a {} and a {}", x.kind(), y.kind()).into()) }; V::Num(match o { Bin::Sub => a - b, Bin::Mul => a * b, Bin::Div => a / b, _ => a.rem_euclid(b) }) }
    })
}
