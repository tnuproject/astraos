//! What every app can do with texts, lists, numbers, days, files, the network
//! and other programs.
use crate::vm::{plain, A, D, Lib, Obj, Res, Stop, Thing, V, Vm, Wait};
use std::cell::RefCell;
use std::rc::Rc;
use wire::{json, Value};

fn job(f: impl FnOnce() -> Result<D, String> + Send + 'static) -> Res { Err(Stop::Wait(Wait::Job(Box::new(f)))) }
pub fn js(f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Res { job(move || f().map(D::J)) }
pub fn ask(what: &str, with: Value) -> Res { Err(Stop::Wait(Wait::Ask(what.into(), with))) }
fn list(v: &V) -> Result<Rc<RefCell<Vec<V>>>, Stop> { if let V::List(l) = v { Ok(l.clone()) } else { Err(format!("a list is needed, not a {}", v.kind()).into()) } }
fn slice(n: usize, a: f64, b: f64) -> (usize, usize) { let k = |x: f64| (if x < 0.0 { n as f64 + x } else { x }).clamp(0.0, n as f64) as usize; let (a, b) = (k(a), k(b)); (a, b.max(a)) }
pub fn fold(s: &str) -> String { s.chars().flat_map(|c| c.to_lowercase()).map(plain).collect() }
/// 1234567.5 as "1.234.567,50" or "1,234,567.50", as the language wants it.
pub fn figure(n: f64, dec: Option<usize>, group: bool) -> String {
    let s = match dec { Some(d) => format!("{n:.d$}"), None => crate::vm::num(n) }; let (neg, s) = s.strip_prefix('-').map_or((false, s.as_str()), |r| (true, r)); let (a, b) = s.split_once('.').unwrap_or((s, "")); let l = tongue::which(); let (g, p) = match l.as_str() { "en" => (',', '.'), "fr" => ('\u{202f}', ','), _ => ('.', ',') }; let mut o = String::new(); if neg { o.push('-'); }
    if group && a.len() > if l == "en" { 3 } else { 4 } - (l != "en" && a.len() > 4) as usize && a.chars().all(|c| c.is_ascii_digit()) { for (i, c) in a.chars().enumerate() { if i > 0 && (a.len() - i) % 3 == 0 { o.push(g); } o.push(c); } } else { o.push_str(a); } if !b.is_empty() { o.push(p); o.push_str(b); } o
}
pub fn bytes(n: f64) -> String { let mut n = n; let mut i = 0; let u = ["byte", "kB", "MB", "GB", "TB"]; while n >= 1000.0 && i < 4 { n /= 1000.0; i += 1; } format!("{} {}", figure(n, if i == 0 { Some(0) } else if n < 10.0 { Some(2) } else if n < 100.0 { Some(1) } else { Some(0) }, false), u[i]) }

pub fn method(vm: &mut Vm, o: &V, n: &str, a: &mut A) -> Res {
    match o {
        V::Str(s) => text(vm, s, n, a), V::List(l) => lists(vm, l, n, a), V::Map(m) => tables(vm, m, n, a),
        V::Num(x) => { let x = *x; Ok(match n { "round" => { let d = a.n("to", 0, 0.0); let k = 10f64.powf(d); ((x * k).round() / k).into() } "floor" => x.floor().into(), "ceil" => x.ceil().into(), "abs" => x.abs().into(), "clamp" => x.clamp(a.n("from", 0, 0.0), a.n("to", 1, 1.0)).into(), "text" => { let d = a.take("decimals", 0).and_then(|v| v.num()).map(|d| d.clamp(0.0, 12.0) as usize); let g = a.b("group", 1, true); figure(x, d, g).into() } "bytes" => bytes(x).into(), "pad" => format!("{:0>1$}", crate::vm::num(x), a.n("", 0, 2.0) as usize).into(), "hex" => format!("{:x}", x as i64).into(), "within" => { let l = list(&a.at(0))?; let l = l.borrow(); V::Bool(l.first().and_then(|v| v.num()).is_some_and(|f| x >= f) && l.last().and_then(|v| v.num()).is_some_and(|f| x <= f)) } _ => return Err(format!("a number has no “{n}”").into()) }) }
        V::Color(_) if n == "color" => Ok(o.clone()),
        V::Color(c) => { let g = gfx::hex(*c >> 8).fade((c & 255) as f32 / 255.0); let g = match n { "fade" => g.fade(a.n("", 0, 0.5) as f32), "lighter" => g.lighter(a.n("", 0, 0.15) as f32), "darker" => g.darker(a.n("", 0, 0.15) as f32), "mix" => { let V::Color(o) = a.at(0) else { return Err("a colour is needed".into()) }; let o = gfx::hex(o >> 8).fade((o & 255) as f32 / 255.0); g.mix(o, a.n("", 1, 0.5) as f32) } "hex" => return Ok(format!("#{:06x}", c >> 8).into()), "red" => return Ok(((c >> 24) as f64).into()), "green" => return Ok(((c >> 16 & 255) as f64).into()), "blue" => return Ok(((c >> 8 & 255) as f64).into()), _ => return Err(format!("a colour has no “{n}”").into()) }; Ok(V::Color(color_u32(g))) }
        V::Bind(b) => match n { "set" => { let v = a.at(0); vm.write(b, v)?; Ok(V::None) } "get" => vm.read(b), _ => { let v = vm.read(b)?; method(vm, &v, n, a) } },
        V::None | V::Miss => Err(format!("there is nothing here that could “{n}”").into()), o => Err(format!("a {} has no “{n}”", o.kind()).into()),
    }
}
/// `max(1, 2)` and `max([1, 2])` are the same.
fn all_of(a: &A) -> Vec<V> { if let [V::List(l)] = &a.pos[..] { l.borrow().clone() } else { a.pos.clone() } }
pub fn color_u32(c: gfx::Color) -> u32 { let k = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32; let s = c.0; k(s[0]) << 24 | k(s[1]) << 16 | k(s[2]) << 8 | k(s[3]) }
fn text(_vm: &mut Vm, s: &Rc<str>, n: &str, a: &mut A) -> Res {
    let x = a.at(0); let t = x.text();
    Ok(match n {
        "upper" => s.to_uppercase().into(), "lower" => s.to_lowercase().into(), "trim" => s.trim().into(), "has" => V::Bool(s.contains(&t)), "starts" => V::Bool(s.starts_with(&t)), "ends" => V::Bool(s.ends_with(&t)), "like" => V::Bool(fold(s).contains(&fold(&t))), "split" => if t.is_empty() { s.split_whitespace().map(V::from).collect::<Vec<_>>().into() } else { s.split(&t).map(V::from).collect::<Vec<_>>().into() }, "lines" => s.lines().map(V::from).collect::<Vec<_>>().into(), "words" => s.split_whitespace().map(V::from).collect::<Vec<_>>().into(), "letters" => s.chars().map(|c| V::from(c.to_string())).collect::<Vec<_>>().into(),
        "replace" => s.replace(&t, &a.at(1).text()).into(), "from" => s.chars().skip(slice(s.chars().count(), x.num().unwrap_or(0.0), f64::MAX).0).collect::<String>().into(), "slice" => { let c: Vec<char> = s.chars().collect(); let (f, u) = slice(c.len(), x.num().unwrap_or(0.0), a.n("", 1, f64::MAX)); c[f..u].iter().collect::<String>().into() } "index" => s.find(&t).map(|i| s[..i].chars().count()).into(), "lastIndex" => s.rfind(&t).map(|i| s[..i].chars().count()).into(), "after" => s.split_once(&t).map_or("", |p| p.1).into(), "before" => s.split_once(&t).map_or(&**s, |p| p.0).into(), "afterLast" => s.rsplit_once(&t).map_or("", |p| p.1).into(), "beforeLast" => s.rsplit_once(&t).map_or(&**s, |p| p.0).into(),
        "repeat" => s.repeat(x.num().unwrap_or(0.0).clamp(0.0, 1e6) as usize).into(), "pad" => { let w = x.num().unwrap_or(0.0) as usize; let c = a.take("with", 1).map_or(" ".into(), |v| v.text()); let k = w.saturating_sub(s.chars().count()); format!("{}{s}", c.repeat(k)).into() } "cap" => tongue::cap(s).into(), "reversed" => s.chars().rev().collect::<String>().into(), "number" => V::from(V::Str(s.clone()).num()), "fade" => format!("{s}/{}", a.n("", 0, 0.5)).into(), "code" => s.chars().next().map(|c| c as u32 as f64).into(), "name" => s.trim_end_matches('/').rsplit('/').next().unwrap_or("").into(), "folder" => s.trim_end_matches('/').rsplit_once('/').map_or("", |p| if p.0.is_empty() { "/" } else { p.0 }).into(), "ext" => { let f = s.rsplit('/').next().unwrap_or(""); f.rsplit_once('.').filter(|p| !p.0.is_empty()).map_or(String::new(), |p| p.1.to_lowercase()).into() } "stem" => { let f = s.rsplit('/').next().unwrap_or(""); f.rsplit_once('.').filter(|p| !p.0.is_empty()).map_or(f, |p| p.0).into() }
        "url" => percent(s).into(), "unurl" => unpercent(s).into(), "base64" => b64(s.as_bytes()).into(), "color" => { let h = s.trim_start_matches('#'); u32::from_str_radix(h, 16).ok().map(|v| if h.len() == 8 { V::Color(v) } else { V::Color(v << 8 | 0xff) }).unwrap_or_default() } "t" => _vm.text(s).into(), "plain" => fold(s).into(), "json" => { let j: Value = serde_json::from_str(s).map_err(|e| Stop::from(format!("this is not JSON: {e}")))?; _vm.of(&j) }
        _ => return Err(format!("a text has no “{n}”").into()),
    })
}
pub fn percent(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn unpercent(s: &str) -> String { let b = s.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { o.push(v); i += 3; continue; } } o.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; } String::from_utf8_lossy(&o).into() }
pub fn b64(b: &[u8]) -> String { const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; let mut o = String::new(); for c in b.chunks(3) { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..4 { o.push(if i <= c.len() { T[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); } } o }
pub fn unb64(s: &str) -> Vec<u8> { let mut o = vec![]; let (mut v, mut n) = (0u32, 0); for c in s.bytes() { let k = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue }; v = v << 6 | k as u32; n += 6; if n >= 8 { n -= 8; o.push((v >> n) as u8); } } o }
fn lists(vm: &mut Vm, l: &Rc<RefCell<Vec<V>>>, n: &str, a: &mut A) -> Res {
    let x = a.at(0); let me = V::List(l.clone()); let change = ["add", "insert", "remove", "removeAt", "pop", "shift", "clear", "addAll", "move", "swap", "fill"].contains(&n); if change { vm.dirty = true; }
    Ok(match n {
        "add" | "push" => { l.borrow_mut().push(x); me } "insert" => { let (at, x) = match a.take("at", usize::MAX) { Some(v) => (v, x), None => (x, a.at(1)) }; let at = at.num().ok_or("insert wants the place first, then what: .insert(0, x)")?; let mut v = l.borrow_mut(); let k = slice(v.len(), at, at).0; v.insert(k, x); drop(v); me } "addAll" => { let o = list(&x)?.borrow().clone(); l.borrow_mut().extend(o); me } "remove" => { let i = l.borrow().iter().position(|v| v.same(&x)); if let Some(i) = i { l.borrow_mut().remove(i); } V::Bool(i.is_some()) } "removeAt" => { let i = x.num().unwrap_or(-1.0); let mut v = l.borrow_mut(); if i >= 0.0 && (i as usize) < v.len() { v.remove(i as usize) } else { V::None } } "pop" => l.borrow_mut().pop().unwrap_or_default(), "shift" => { let mut v = l.borrow_mut(); if v.is_empty() { V::None } else { v.remove(0) } } "clear" => { l.borrow_mut().clear(); me }
        "move" => { let (f, t) = (x.num().unwrap_or(0.0) as usize, a.n("to", 1, 0.0) as usize); let mut v = l.borrow_mut(); if f < v.len() { let x = v.remove(f); let t = t.min(v.len()); v.insert(t, x); } drop(v); me } "swap" => { let (f, t) = (x.num().unwrap_or(0.0) as usize, a.n("", 1, 0.0) as usize); let mut v = l.borrow_mut(); if f < v.len() && t < v.len() { v.swap(f, t); } drop(v); me }
        "has" => V::Bool(l.borrow().iter().any(|v| v.same(&x))), "index" => l.borrow().iter().position(|v| v.same(&x)).into(), "join" => { let s = if a.pos.is_empty() { String::new() } else { x.text() }; l.borrow().iter().map(|v| v.text()).collect::<Vec<_>>().join(&s).into() } "slice" => { let v = l.borrow(); let (f, u) = slice(v.len(), x.num().unwrap_or(0.0), a.n("", 1, f64::MAX)); v[f..u].to_vec().into() } "take" => l.borrow().iter().take(x.num().unwrap_or(0.0).max(0.0) as usize).cloned().collect::<Vec<_>>().into(), "drop" => l.borrow().iter().skip(x.num().unwrap_or(0.0).max(0.0) as usize).cloned().collect::<Vec<_>>().into(), "reversed" => l.borrow().iter().rev().cloned().collect::<Vec<_>>().into(), "copy" => l.borrow().clone().into(),
        "sorted" => { let mut v = l.borrow().clone(); let down = a.b("down", usize::MAX, false); if let Some(k) = a.take("by", 0).and_then(|v| v.str()) { let mut w = vec![]; for x in v { w.push((vm.member(&x, &k)?, x)); } w.sort_by(|a, b| a.0.order(&b.0)); v = w.into_iter().map(|x| x.1).collect(); } else { v.sort_by(|a, b| a.order(b)); } if down { v.reverse(); } v.into() }
        "sortedWith" => { let k = list(&x)?.borrow().clone(); let down = a.b("down", 1, false); let mut w: Vec<(V, V)> = k.into_iter().zip(l.borrow().iter().cloned()).collect(); w.sort_by(|a, b| a.0.order(&b.0)); if down { w.reverse(); } w.into_iter().map(|x| x.1).collect::<Vec<_>>().into() }
        "sum" => l.borrow().iter().filter_map(|v| v.num()).sum::<f64>().into(), "max" => l.borrow().iter().cloned().max_by(|a, b| a.order(b)).unwrap_or_default(), "min" => l.borrow().iter().cloned().min_by(|a, b| a.order(b)).unwrap_or_default(), "unique" => { let mut o: Vec<V> = vec![]; for v in l.borrow().iter() { if !o.iter().any(|x| x.same(v)) { o.push(v.clone()); } } o.into() } "shuffled" => { let mut v = l.borrow().clone(); for i in (1..v.len()).rev() { let j = (rand() * (i + 1) as f64) as usize; v.swap(i, j); } v.into() } "any" if a.pos.is_empty() => V::Bool(l.borrow().iter().any(|v| v.yes())), "json" => serde_json::to_string(&me.json()).unwrap_or_default().into(), "random" => { let v = l.borrow(); if v.is_empty() { V::None } else { v[(rand() * v.len() as f64) as usize].clone() } }
        "chunks" => l.borrow().chunks((x.num().unwrap_or(1.0) as usize).max(1)).map(|c| V::from(c.to_vec())).collect::<Vec<_>>().into(), "within" => { V::Bool(l.borrow().iter().any(|v| v.same(&x))) }
        _ => return Err(format!("a list has no “{n}”").into()),
    })
}
fn tables(vm: &mut Vm, m: &Rc<Obj>, n: &str, a: &mut A) -> Res {
    let k = a.at(0).text(); if ["remove", "clear", "merge"].contains(&n) { vm.dirty = true; }
    Ok(match n { "keys" => m.m.borrow().keys().map(|k| V::Str(k.clone())).collect::<Vec<_>>().into(), "values" => m.m.borrow().values().cloned().collect::<Vec<_>>().into(), "has" => V::Bool(m.m.borrow().contains_key(&*k)), "get" => m.m.borrow().get(&*k).cloned().filter(|v| !matches!(v, V::None)).unwrap_or_else(|| a.at(1)), "remove" => m.m.borrow_mut().shift_remove(&*k).unwrap_or_default(), "clear" => { m.m.borrow_mut().clear(); V::None } "copy" => V::Map(Rc::new(Obj { kind: m.kind.clone(), m: RefCell::new(m.m.borrow().clone()) })), "merge" => { if let V::Map(o) = a.at(0) { let o = o.m.borrow().clone(); m.m.borrow_mut().extend(o); } V::Map(m.clone()) } "json" => serde_json::to_string_pretty(&V::Map(m.clone()).json()).unwrap_or_default().into(), _ => return Err(format!("a {} has no “{n}”", m.kind.as_ref().map_or("table", |k| &k.name)).into()) })
}
pub fn rand() -> f64 { thread_local!(static S: std::cell::Cell<u64> = std::cell::Cell::new(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) ^ 0x9e37_79b9_7f4a_7c15)); S.with(|s| { let mut x = s.get() | 1; x ^= x << 13; x ^= x >> 7; x ^= x << 17; s.set(x); (x >> 11) as f64 / (1u64 << 53) as f64 }) }
pub fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
fn moment(t: f64) -> V { let d = tongue::at(t); V::map([("year", (d.y as f64).into()), ("month", (d.mon as f64 + 1.0).into()), ("day", (d.day as f64).into()), ("hour", (d.h as f64).into()), ("minute", (d.m as f64).into()), ("second", (d.s as f64).into()), ("weekday", ((d.wday + 6) % 7).into()), ("time", t.into())]) }
fn when(vm: &Vm, t: f64) -> String { let (d, n) = (tongue::at(t), tongue::at(now())); let day = |t: &tongue::Time| tongue::secs(t.y, t.mon as i32, t.day as i32, 12, 0, 0); let k = ((day(&n) - day(&d)) / 86400.0).round(); if k == 0.0 { tongue::fmt(&d, "HH:mm") } else if k == 1.0 { vm.text("Yesterday") } else if k > 1.0 && k < 7.0 { tongue::cap(tongue::day(d.wday)) } else if d.y == n.y { tongue::fmt(&d, "d MMM") } else { tongue::fmt(&d, "d MMM yyyy") } }

/// What this app may throw away and make again.
pub fn cache(vm: &Vm) -> std::path::PathBuf { std::path::Path::new(&home()).join(".cache/astra/apps").join(&vm.host.id) }
pub fn seed() -> u64 { (rand() * 9e15) as u64 }
/// Where the files of the person are. On a phone that is not the place where an app keeps its own.
pub fn files_at() -> String { std::env::var("ASTRA_FILES").ok().filter(|s| !s.is_empty()).unwrap_or_else(home) }
pub fn home() -> String { std::env::var("HOME").unwrap_or("/".into()) }
/// A path as apps know it: its parts stand between "/", wherever this runs.
pub trait Says { fn says(&self) -> String; }
impl Says for std::path::Path { fn says(&self) -> String { let s = self.display().to_string(); if cfg!(windows) { s.replace('\\', "/") } else { s } } }
/// From the root on: "/home/…", or "C:/Users/…".
pub fn rooted(s: &str) -> bool { s.starts_with('/') || cfg!(windows) && s.as_bytes().get(1) == Some(&b':') }
/// A folder that only this person may look into.
pub fn mine(d: &std::path::Path) -> std::io::Result<()> { #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)) } #[cfg(not(unix))] { let _ = d; Ok(()) } }
/// When it was changed, who may do what with it, and whose it is.
#[cfg(unix)]
fn marks(m: &std::fs::Metadata) -> (i64, u32, u32) { use std::os::unix::fs::{MetadataExt, PermissionsExt}; (m.mtime(), m.permissions().mode() & 0o777, m.uid()) }
#[cfg(not(unix))]
fn marks(m: &std::fs::Metadata) -> (i64, u32, u32) { (m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64), if m.permissions().readonly() { 0o444 } else { 0o644 }, 0) }
#[cfg(unix)]
fn link(to: &std::path::Path, at: &std::path::Path) -> std::io::Result<()> { std::os::unix::fs::symlink(to, at) }
#[cfg(windows)]
fn link(to: &std::path::Path, at: &std::path::Path) -> std::io::Result<()> { if to.is_dir() { std::os::windows::fs::symlink_dir(to, at) } else { std::os::windows::fs::symlink_file(to, at) } }
/// "~/x" and "app:x" (the app's own folder of data) are paths too.
fn whole(data: &std::path::Path, s: &str) -> std::path::PathBuf { if let Some(r) = s.strip_prefix("app:") { return data.join(r); } if s == "~" { return files_at().into(); } if let Some(r) = s.strip_prefix("~/") { return std::path::Path::new(&if [".local/share/astra", ".config", ".cache"].iter().any(|d| r.starts_with(d)) { home() } else { files_at() }).join(r); } s.into() }
pub fn path(vm: &Vm, s: &str) -> std::path::PathBuf { whole(&vm.host.data, s) }
/// Where a path really leads, also when its end is not there yet.
fn real(p: &std::path::Path) -> std::path::PathBuf { let mut o = std::path::PathBuf::new(); for c in p.components() { match c { std::path::Component::ParentDir => { o.pop(); } std::path::Component::CurDir => {} c => o.push(c) } } let (mut top, mut rest) = (o.clone(), vec![]); loop { if let Ok(r) = top.canonicalize() { return rest.iter().rev().fold(r, |a, n: &std::ffi::OsString| a.join(n)); } match (top.file_name().map(|n| n.to_os_string()), top.parent().map(|d| d.to_path_buf())) { (Some(n), Some(d)) => { rest.push(n); top = d; } _ => return o } } }
/// Places where the keys and the notes of others are kept: also an app that may use files has no business there.
const PRIVATE: &[&str] = &[".local/share/astra", ".config", ".ssh", ".gnupg", ".pki", ".mozilla", ".local/share/keyrings", ".cache/astra"];
/// Moves a file or a folder. Over a file that is there only when asked for (`over`), never over a folder.
pub fn put_at(f: &std::path::Path, t: &std::path::Path, over: bool) -> Result<(), String> { if let Ok(m) = std::fs::symlink_metadata(t) { if !over || m.is_dir() { return Err("An item with this name already exists".into()); } } if t.starts_with(f) && t != f { return Err("A folder cannot be moved into itself".into()); } if std::fs::rename(f, t).is_err() { if over { let n = t.with_file_name(format!(".{}.new", t.file_name().unwrap_or_default().to_string_lossy())); copy(f, &n).map_err(oops)?; std::fs::rename(&n, t).map_err(oops)?; } else { copy(f, t).map_err(oops)?; } if f.is_dir() && !f.is_symlink() { std::fs::remove_dir_all(f) } else { std::fs::remove_file(f) }.map_err(oops)?; } Ok(()) }
/// The place meant, if this app may go there: its own, the ones the person has chosen, or all of them (allow: "files").
pub fn reach(vm: &Vm, s: &str) -> Result<std::path::PathBuf, Stop> { within(&vm.host, s) }
/// For the tests: whether an app with these rights could go there.
pub fn allowed(data: &std::path::Path, allow: &[&str], ours: bool, s: &str) -> bool { let mut h = crate::run::Host::default(); h.id = "x".into(); h.data = data.into(); h.ours = ours; h.allow = allow.iter().map(|s| s.to_string()).collect(); within(&h, s).is_ok() }
fn within(h: &crate::run::Host, s: &str) -> Result<std::path::PathBuf, Stop> {
    let p = whole(&h.data, s); if h.ours && h.may("files") { return Ok(p); } let r = real(&p); let home = real(std::path::Path::new(&home()));
    let own = [h.data.clone(), crate::run::cache().join("apps").join(&h.id), format!("/tmp/astra-{}", h.id).into()]; if own.iter().any(|d| r.starts_with(real(d))) || h.given.borrow().iter().any(|g| r.starts_with(g)) { return Ok(p); }
    if h.may("files") && !PRIVATE.iter().any(|d| r.starts_with(home.join(d))) { return Ok(p); }
    Err(if h.may("files") { "this place belongs to other apps".into() } else { "this app may not use your files (allow: \"files\")".into() })
}
/// The person has chosen this one.
pub fn give(vm: &Vm, s: &str) { if !s.is_empty() { let p = real(&path(vm, s)); vm.host.given.borrow_mut().insert(p); } }
fn net(vm: &Vm) -> Result<(), Stop> { if vm.host.may("network") { Ok(()) } else { Err("this app may not use the network (allow: \"network\")".into()) } }
fn listing(p: std::path::PathBuf, h: bool) -> Res { js(move || { let mut v = vec![]; for e in std::fs::read_dir(&p).map_err(oops)?.flatten() { if let Some(i) = info(&e.path()) { if h || !i["hidden"].as_bool().unwrap_or(false) { v.push(i); } } } v.sort_by_cached_key(|i| (!i["dir"].as_bool().unwrap_or(false), fold(i["name"].as_str().unwrap_or("")))); Ok(v.into()) }) }
fn make(p: std::path::PathBuf) -> Res { std::fs::create_dir_all(&p).map_err(|e| Stop::from(oops(e)))?; Ok(p.says().into()) }
fn board(a: &mut A) -> Result<chess::Board, Stop> { chess::Board::read(&a.s("", 0)).ok_or_else(|| "this is not a position of chess".into()) }
/// The rules of chess and someone to play against; a position is a text (FEN).
const CHESS: &[(&str, fn(&mut Vm, &mut A) -> Res)] = &[
    ("chess.start", |_, _| Ok(chess::Board::start().fen().into())), ("chess.play", |_, a| { let b = board(a)?; let m = a.s("move", 1); Ok(b.find(&m).map_or(V::None, |m| b.after(m).fen().into())) }),
    ("chess.look", |vm, a| { let b = board(a)?; let l = b.moves(); let c = b.check(); let sq: Vec<String> = b.sq.iter().map(|p| if *p == 0 { String::new() } else { format!("{}{}", if *p > 0 { "w" } else { "b" }, b"pnbrqk"[(p.abs() - 1) as usize] as char) }).collect(); let v = json!({ "squares": sq, "white": b.white, "check": c, "turn": b.full, "over": if l.is_empty() { if c { "mate" } else { "stale" } } else if b.bare() { "bare" } else if b.half >= 100 { "fifty" } else { "" }, "moves": l.iter().map(|m| json!({ "from": m.from, "to": m.to, "into": m.into, "text": m.text(), "say": b.say(*m) })).collect::<Vec<_>>() }); Ok(vm.of(&v)) }),
    ("chess.think", |_, a| { let b = board(a)?; let l = a.n("level", 1, 5.0) as u32; let old: Vec<u64> = match a.take("before", 2) { Some(V::List(l)) => l.borrow().iter().filter_map(|v| chess::Board::read(&v.text()).map(|b| b.key())).collect(), _ => vec![] }; let seed = (now() * 1000.0) as u64; js(move || Ok(chess::think(&b, &old, l, seed).map_or(Value::Null, |(m, v)| json!({ "text": m.text(), "worth": v })))) }),
];
/// For the window in which files are chosen, and for no app.
pub const DISK: &[(&str, fn(&mut Vm, &mut A) -> Res)] = &[
    ("_disk.list", |vm, a| { let p = path(vm, &a.s("", 0)); listing(p, a.b("hidden", 1, false)) }), ("_disk.info", |vm, a| { let p = path(vm, &a.s("", 0)); let v = info(&p).unwrap_or(Value::Null); Ok(vm.of(&v)) }),
    ("_disk.icon", |vm, a| { let p = path(vm, &a.s("", 0)); Ok(apkg::picture(&p).into()) }),
    ("_disk.exists", |vm, a| Ok(path(vm, &a.s("", 0)).exists().into())), ("_disk.make", |vm, a| { let p = path(vm, &a.s("", 0)); make(p) }), ("_disk.give", |vm, a| { let s = a.s("", 0); give(vm, &s); Ok(s.into()) }),
];
fn oops(e: std::io::Error) -> String { match e.kind() { std::io::ErrorKind::NotFound => "It is not there".into(), std::io::ErrorKind::PermissionDenied => "It is not allowed".into(), std::io::ErrorKind::AlreadyExists => "An item with this name already exists".into(), std::io::ErrorKind::StorageFull => "The disk is full".into(), _ => e.to_string() } }
pub fn info(p: &std::path::Path) -> Option<Value> { let l = std::fs::symlink_metadata(p).ok()?; let m = std::fs::metadata(p).unwrap_or(l.clone()); let name = p.file_name().map_or("/".into(), |n| n.to_string_lossy().to_string()); let ext = if m.is_dir() { String::new() } else { name.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or(String::new(), |x| x.1.to_lowercase()) }; let (time, mode, owner) = marks(&m); Some(json!({ "name": name, "path": p.says(), "dir": m.is_dir(), "size": if m.is_dir() { 0 } else { m.len() }, "time": time, "ext": ext, "link": l.is_symlink(), "hidden": name.starts_with('.'), "mode": mode, "owner": owner })) }
fn copy(a: &std::path::Path, b: &std::path::Path) -> std::io::Result<()> { let m = std::fs::symlink_metadata(a)?; if m.is_symlink() { return link(&std::fs::read_link(a)?, b); } if m.is_dir() { if b.starts_with(a) { return Err(std::io::Error::other("A folder cannot be moved into itself")); } std::fs::create_dir_all(b)?; for e in std::fs::read_dir(a)? { let e = e?; copy(&e.path(), &b.join(e.file_name()))?; } Ok(()) } else { std::fs::copy(a, b).map(|_| ()) } }
/// A name that is still free: "Letter 2.txt".
fn free(p: &std::path::Path) -> std::path::PathBuf { if std::fs::symlink_metadata(p).is_err() { return p.into(); } let s = p.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()); let e = p.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())); (2..).map(|i| p.with_file_name(format!("{s} {i}{e}"))).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap() }
fn weigh(p: &std::path::Path) -> u64 { let Ok(m) = std::fs::symlink_metadata(p) else { return 0 }; if m.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| weigh(&e.path())).sum() } else { m.len() } }
fn seek(d: &std::path::Path, q: &str, o: &mut Vec<Value>, deep: u8, end: std::time::Instant) { if o.len() >= 400 || deep > 12 || std::time::Instant::now() > end { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with('.') { continue; } if fold(&n).contains(q) { if let Some(i) = info(&e.path()) { o.push(i); } } if e.file_type().is_ok_and(|t| t.is_dir()) { seek(&e.path(), q, o, deep + 1, end); } } }

/// What an app asks of the web. On a computer curl does it; on a phone the phone (`Net.kt`), with its certificates, its proxy and its VPN.
struct Web { url: String, agent: String, headers: Vec<(String, String)>, how: Option<String>, body: Option<String>, form: Option<Vec<(String, String)>>, wait: f64 }
fn web(vm: &Vm, a: &mut A, sends: bool) -> Web {
    let mut w = Web { url: a.s("", 0), agent: format!("astraOS/27 ({})", vm.host.id), headers: vec![], how: None, body: None, form: None, wait: a.n("wait", usize::MAX, 30.0) };
    if let Some(V::Map(h)) = a.take("headers", usize::MAX) { for (k, v) in h.m.borrow().iter() { w.headers.push((k.to_string(), v.text().replace(['\r', '\n'], ""))); } } if let Some(m) = a.take("method", usize::MAX) { w.how = Some(m.text()); }
    if sends { let b = a.take("body", 1).unwrap_or_default(); let (t, b) = match &b { V::Map(_) | V::List(_) => ("application/json", serde_json::to_string(&b.json()).unwrap_or_default()), v => ("text/plain; charset=utf-8", v.text()) }; if let Some(f) = a.take("form", usize::MAX) { if let V::Map(m) = f { w.form = Some(m.m.borrow().iter().map(|(k, v)| (k.to_string(), v.text())).collect()); } } else { w.headers.push(("Content-Type".into(), t.into())); w.body = Some(b); } } w
}
/// As an address, or a form, wants its words.
fn coded(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
impl Web {
    fn curl(&self) -> Vec<String> {
        let mut c: Vec<String> = ["-sSL", "--compressed", "--proto", "=https,http", "-A", &self.agent, "-w", "\n%{http_code} %{url_effective} %{content_type}", "-m", &self.wait.to_string()].iter().map(|s| s.to_string()).collect(); let mut put = |k: &str, v: String| c.extend([k.to_string(), v]);
        for (k, v) in &self.headers { put("-H", format!("{k}: {v}")); } if let Some(m) = &self.how { put("-X", m.clone()); }
        // (without a word in it curl would ask with GET)
        if let Some(f) = &self.form { if f.is_empty() { put("--data-raw", String::new()); } for (k, v) in f { put("--data-urlencode", format!("{k}={v}")); } } if let Some(b) = &self.body { put("--data-binary", b.clone()); } c.extend(["--".to_string(), self.url.clone()]); c
    }
    /// The same for a phone.
    fn told(&self) -> Value {
        let mut h = vec![json!(["User-Agent", self.agent])]; h.extend(self.headers.iter().map(|(k, v)| json!([k, v]))); if self.form.is_some() { h.push(json!(["Content-Type", "application/x-www-form-urlencoded"])); }
        let b = self.body.clone().or_else(|| self.form.as_ref().map(|f| f.iter().map(|(k, v)| format!("{}={}", coded(k), coded(v))).collect::<Vec<_>>().join("&"))); let mut o = json!({ "url": self.url, "headers": h, "wait": self.wait }); if let Some(b) = b { o["body"] = b.into(); } if let Some(m) = &self.how { o["how"] = m.as_str().into(); } o
    }
}
fn on_web(u: &str) -> bool { u.starts_with("http://") || u.starts_with("https://") }
fn fetch(w: Web) -> Result<Value, String> {
    if !on_web(&w.url) { return Err("This is not a valid web address".into()); } if crate::bridge::there() { return crate::bridge::ask_for("net", w.told(), w.wait + 20.0); }
    let o = quiet(&mut std::process::Command::new("curl")).args(w.curl()).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?; if !o.status.success() { return Err(match o.status.code() { Some(6 | 7) => "There is no connection to the internet".into(), Some(28) => "The answer took too long".into(), _ => String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("curl: ").to_string() }); }
    let t = String::from_utf8_lossy(&o.stdout).to_string(); let (b, l) = t.rsplit_once('\n').unwrap_or(("", &t)); let (s, k) = l.split_once(' ').unwrap_or((l, "")); let (u, k) = k.split_once(' ').unwrap_or((k, "")); let s: u32 = s.parse().unwrap_or(0); Ok(json!({ "status": s, "ok": (200..300).contains(&s), "type": k, "url": u, "text": b }))
}
/// A phone brings the file; meanwhile we look how much of it is there. `most`: no larger than that, or it is not kept.
pub(crate) fn bring(url: &str, part: &std::path::Path, most: u64, wait: f64, far: impl Fn(f64) + Send + Sync) -> Result<(), String> {
    let all = std::path::PathBuf::from(format!("{}.all", part.display())); let over = std::sync::atomic::AtomicBool::new(false); let r = std::thread::scope(|s| {
        s.spawn(|| { while !over.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(300)); let n = std::fs::read_to_string(&all).ok().and_then(|t| t.trim().parse::<f64>().ok()).unwrap_or(0.0); if n > 0.0 { if let Ok(m) = std::fs::metadata(part) { far((m.len() as f64 / n).min(1.0)); } } } });
        let r = crate::bridge::ask_for("net", json!({ "url": url, "headers": [["User-Agent", "astraOS/27"]], "wait": wait, "to": part.says(), "most": most }), 6.0 * 3600.0); over.store(true, std::sync::atomic::Ordering::Relaxed); r }); let _ = std::fs::remove_file(&all); r.map(|_| ())
}

/// Ends a program, and those that it has started.
#[cfg(unix)]
fn end(pid: i32) { unsafe { libc::kill(-pid, libc::SIGTERM); } }
#[cfg(windows)]
fn end(pid: i32) { let _ = quiet(&mut std::process::Command::new("taskkill")).args(["/T", "/F", "/PID", &pid.to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }
/// It gets no window of its own to write in.
#[cfg(windows)]
pub fn quiet(c: &mut std::process::Command) -> &mut std::process::Command { std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000) }
#[cfg(not(windows))]
pub fn quiet(c: &mut std::process::Command) -> &mut std::process::Command { c }
/// A program that runs beside the app.
struct Proc { pid: i32, tx: RefCell<Option<std::process::ChildStdin>> }
impl Thing for Proc { fn kind(&self) -> &'static str { "program" } fn call(&self, _vm: &mut Vm, n: &str, a: &mut A) -> Res { use std::io::Write; match n { "stop" => { end(self.pid); Ok(V::None) } "write" => { if let Some(t) = self.tx.borrow_mut().as_mut() { let _ = t.write_all(a.at(0).text().as_bytes()); let _ = t.flush(); } Ok(V::None) } "end" => { self.tx.borrow_mut().take(); Ok(V::None) } _ => Err(format!("a program has no “{n}”").into()) } } }
/// A line to a program of the system: what it says comes line by line.
#[cfg(unix)]
struct Sock { s: RefCell<std::os::unix::net::UnixStream>, line: V, end: Option<V>, rest: RefCell<Vec<u8>> }
#[cfg(unix)]
impl Thing for Sock {
    fn kind(&self) -> &'static str { "socket" }
    fn call(&self, _vm: &mut Vm, n: &str, a: &mut A) -> Res { use std::io::Write; match n { "write" => { let ok = self.s.borrow_mut().write_all(a.at(0).text().as_bytes()).is_ok(); Ok(ok.into()) } "close" => { let _ = self.s.borrow().shutdown(std::net::Shutdown::Both); Ok(V::None) } _ => Err(format!("a socket has no “{n}”").into()) } }
    fn eat(&self, vm: &mut Vm, b: &[u8]) { if b.is_empty() { if let Some(f) = &self.end { vm.later(f, vec![]); } return; } let mut r = self.rest.borrow_mut(); r.extend(b); while let Some(i) = r.iter().position(|c| *c == b'\n') { let l: Vec<u8> = r.drain(..=i).collect(); vm.later(&self.line, vec![String::from_utf8_lossy(&l[..i]).to_string().into()]); } }
}
#[cfg(not(unix))]
fn socket(_: &mut Vm, _: &mut A) -> Res { Err("This connection does not exist on this computer".into()) }
#[cfg(unix)]
fn socket(vm: &mut Vm, a: &mut A) -> Res { if !vm.host.may("programs") { return Err("this app may not talk to other programs (allow: \"programs\")".into()); } let p = path(vm, &a.s("", 0)); let end = a.take("onEnd", usize::MAX); let Some(line) = a.act("onLine") else { return Err("“socket” needs a block for what comes".into()) }; let s = std::os::unix::net::UnixStream::connect(&p).map_err(|e| Stop::from(oops(e)))?; let mut r = s.try_clone().map_err(|e| Stop::from(oops(e)))?; let t: Rc<dyn Thing> = Rc::new(Sock { s: RefCell::new(s), line, end, rest: Default::default() }); let id = vm.host.watch(Rc::downgrade(&t)); let tx = vm.host.tx.0.clone(); std::thread::spawn(move || { use std::io::Read; let mut b = [0u8; 8192]; loop { let n = r.read(&mut b).unwrap_or(0); if tx.send(crate::run::Msg::Feed(id, b[..n].to_vec())).is_err() || n == 0 { return; } } }); Ok(V::Thing(t)) }
#[cfg(unix)]
fn space(p: &std::path::Path) -> Option<(f64, f64)> { let c = std::ffi::CString::new(p.display().to_string()).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return None; } let k = s.f_frsize as f64; Some((s.f_blocks as f64 * k, s.f_bavail as f64 * k)) }
#[cfg(not(unix))]
fn space(_: &std::path::Path) -> Option<(f64, f64)> { None }
fn words(v: &V) -> Vec<String> { match v { V::List(l) => l.borrow().iter().map(|v| v.text()).collect(), v => v.text().split_whitespace().map(Into::into).collect() } }
/// Which programs an app may start: on phones those that it brings, and others nowhere.
fn starts(vm: &Vm, w: &[String]) -> Result<(), Stop> { if vm.host.may("programs") || cfg!(target_os = "android") && w.first().is_some_and(|p| own(p)) { Ok(()) } else { Err("this app may not start programs (allow: \"programs\")".into()) } }
fn own(p: &str) -> bool { std::env::var("ASTRA_APK").is_ok_and(|a| p.strip_prefix(&a).is_some_and(|r| r.starts_with("!/lib/"))) }
/// (a program that lies in an .apk is not unpacked: the linker of Android opens it there)
fn program(p: &str) -> std::process::Command { if cfg!(target_os = "android") && own(p) { let mut c = std::process::Command::new("/system/bin/linker64"); c.arg(p); c } else { std::process::Command::new(p) } }
fn start(vm: &mut Vm, a: &mut A) -> Res {
    let w = words(&a.at(0)); starts(vm, &w)?; let (Some(line), end) = (a.act("onLine"), a.take("onEnd", usize::MAX)) else { return Err("“process.start” needs a block for what the program says".into()) }; let Some((p, r)) = w.split_first() else { return Err("no program is named".into()) }; let mut c = program(p); c.args(r).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()); quiet(&mut c); #[cfg(unix)] std::os::unix::process::CommandExt::process_group(&mut c, 0); if let Some(d) = a.take("in", usize::MAX) { c.current_dir(path(vm, &d.text())); }
    let mut k = c.spawn().map_err(|e| Stop::from(format!("{p}: {}", oops(e))))?; let (o, e, i) = (k.stdout.take(), k.stderr.take(), k.stdin.take()); let id = vm.host.keep(line); let fin = end.map(|f| vm.host.keep(f)); let pid = k.id() as i32; let tx = vm.host.tx.0.clone(); let tx2 = tx.clone();
    let say = move |r: Box<dyn std::io::Read + Send>, tx: std::sync::mpsc::Sender<crate::run::Msg>| { use std::io::BufRead; for l in std::io::BufReader::new(r).split(b'\n').map_while(Result::ok) { for l in String::from_utf8_lossy(&l).split('\r').filter(|l| !l.is_empty() || true) { let _ = tx.send(crate::run::Msg::Call(id, D::J(l.into()))); } } };
    let say2 = say; let h = std::thread::spawn(move || if let Some(e) = e { say2(Box::new(e), tx2) }); std::thread::spawn(move || { if let Some(o) = o { say(Box::new(o), tx.clone()); } let _ = h.join(); let c = k.wait().ok().and_then(|s| s.code()).unwrap_or(-1); if let Some(f) = fin { let _ = tx.send(crate::run::Msg::Call(f, D::J(c.into()))); } });
    Ok(V::Thing(Rc::new(Proc { pid, tx: RefCell::new(i) })))
}

pub fn put(l: &mut Lib) {
    l.put("pi", std::f64::consts::PI.into());
    l.add(crate::system::FUNS, false); l.add(crate::media::FUNS, false); l.add(CHESS, false); l.add(crate::letters::FUNS, false); l.add(crate::maker::FUNS, false); l.add(DISK, false); l.add(&[
        ("print", |vm, a| { let s = a.pos.iter().map(|v| v.text()).collect::<Vec<_>>().join(" "); vm.host.say(&s); Ok(V::None) }), ("str", |_, a| Ok(a.at(0).text().into())), ("num", |_, a| Ok(a.at(0).num().into())), ("kind", |_, a| Ok(a.at(0).kind().into())), ("t", |vm, a| { /* "{} of {}", with what goes there */ let mut s = String::new(); let w = vm.text(&a.at(0).text()); for (i, p) in w.split("{}").enumerate() { if i > 0 { match a.pos.get(i) { Some(v) => s += &v.text(), None => s += "{}" } } s += p; } Ok(s.into()) }),
        ("min", |_, a| Ok(all_of(a).into_iter().min_by(|a, b| a.order(b)).unwrap_or_default())), ("max", |_, a| Ok(all_of(a).into_iter().max_by(|a, b| a.order(b)).unwrap_or_default())), ("abs", |_, a| Ok(a.n("", 0, 0.0).abs().into())), ("floor", |_, a| Ok(a.n("", 0, 0.0).floor().into())), ("ceil", |_, a| Ok(a.n("", 0, 0.0).ceil().into())), ("round", |_, a| { let k = 10f64.powf(a.n("to", 1, 0.0)); Ok(((a.n("", 0, 0.0) * k).round() / k).into()) }), ("sqrt", |_, a| Ok(a.n("", 0, 0.0).sqrt().into())), ("pow", |_, a| Ok(a.n("", 0, 0.0).powf(a.n("", 1, 2.0)).into())),
        ("sin", |_, a| Ok(a.n("", 0, 0.0).sin().into())), ("cos", |_, a| Ok(a.n("", 0, 0.0).cos().into())), ("tan", |_, a| Ok(a.n("", 0, 0.0).tan().into())), ("asin", |_, a| Ok(a.n("", 0, 0.0).asin().into())), ("acos", |_, a| Ok(a.n("", 0, 0.0).acos().into())), ("atan", |_, a| Ok(a.n("", 0, 0.0).atan().into())), ("atan2", |_, a| Ok(a.n("", 0, 0.0).atan2(a.n("", 1, 1.0)).into())), ("sinh", |_, a| Ok(a.n("", 0, 0.0).sinh().into())), ("cosh", |_, a| Ok(a.n("", 0, 0.0).cosh().into())), ("tanh", |_, a| Ok(a.n("", 0, 0.0).tanh().into())), ("exp", |_, a| Ok(a.n("", 0, 0.0).exp().into())), ("ln", |_, a| Ok(a.n("", 0, 0.0).ln().into())), ("log10", |_, a| Ok(a.n("", 0, 0.0).log10().into())), ("log2", |_, a| Ok(a.n("", 0, 0.0).log2().into())),
        ("random", |_, a| { let (f, u) = if a.pos.len() > 1 { (a.n("", 0, 0.0), a.n("", 1, 1.0)) } else if a.pos.is_empty() { return Ok(rand().into()) } else { (0.0, a.n("", 0, 1.0) - 1.0) }; Ok((f + (rand() * (u - f + 1.0)).floor()).into()) }), ("uuid", |_, _| Ok(format!("{:012x}{:08x}", (rand() * (1u64 << 48) as f64) as u64, (rand() * (1u64 << 32) as f64) as u64).into())),
        ("now", |_, _| Ok(now().into())), ("date", |_, a| Ok(moment(a.n("", 0, now())))), ("when", |vm, a| { let t = a.n("", 0, now()); Ok(match a.take("as", 1) { Some(p) => { let p = p.text(); tongue::fmt(&tongue::at(t), match &*p { "time" => "HH:mm", "date" => "d MMMM yyyy", "short" => "d MMM", "full" => "EEE d MMMM yyyy, HH:mm", p => p }).into() }, None => when(vm, t).into() }) }), ("time", |_, a| { let n = tongue::at(now()); let g = |a: &mut A, k: &str, i, d: i32| a.n(k, i, d as f64) as i32; let (y, m, d) = (g(a, "year", 0, n.y), g(a, "month", 1, n.mon as i32 + 1), g(a, "day", 2, n.day as i32)); Ok(tongue::secs(y, m - 1, d, g(a, "hour", 3, 0), g(a, "minute", 4, 0), g(a, "second", 5, 0)).into()) }), ("monthDays", |_, a| Ok((tongue::month_len(a.n("", 0, 2026.0) as i32, a.n("", 1, 1.0) as usize - 1) as f64).into())), ("dayName", |_, a| Ok(tongue::day((a.n("", 0, 0.0) as usize + 1) % 7).into())), ("monthName", |_, a| Ok(tongue::month(a.n("", 0, 1.0) as usize + 11).into())),
        ("sleep", |_, a| Err(Stop::Wait(Wait::Sleep(a.n("", 0, 1.0))))), ("json", |_, a| { let j = a.at(0).json(); Ok(if a.b("line", 1, false) { j.to_string() } else { serde_json::to_string_pretty(&j).unwrap_or_default() }.into()) }), ("rgb", |_, a| { let k = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32; Ok(V::Color(k(a.n("", 0, 0.0)) << 24 | k(a.n("", 1, 0.0)) << 16 | k(a.n("", 2, 0.0)) << 8 | k(a.n("", 3, 1.0)))) }), ("hsv", |_, a| { let (h, s, v) = (a.n("", 0, 0.0).rem_euclid(1.0) * 6.0, a.n("", 1, 1.0), a.n("", 2, 1.0)); let f = |n: f64| { let k = (n + h) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; let k = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32; Ok(V::Color(k(f(5.0)) << 24 | k(f(3.0)) << 16 | k(f(1.0)) << 8 | 255)) }),
        // (what the desktop is to say, and when)
        ("board.due", |vm, a| { let v = a.at(0).json(); let d = std::path::Path::new(&home()).join(".local/share/astra/due"); let f = d.join(format!("{}.json", vm.host.id)); js(move || { crate::bridge::tell("due", v.clone()); home::files::keep(&f, v.to_string().as_bytes()).map_err(oops).map(|_| Value::Null) }) }),
        // (the seconds that the clock here is ahead of Greenwich, at that time)
        ("ahead", |_, a| { Ok(tongue::ahead(a.n("", 0, now())).into()) }),
        // (the person's folder for something: it may have a name in their language)
        ("files.folder", |_, a| { let n = a.s("", 0); if crate::bridge::there() { return Ok(format!("{}/{}", files_at(), match n.as_str() { "Videos" => "Movies", "Downloads" => "Download", n => n }).into()); } let h = home(); let k = match n.as_str() { "Pictures" => "PICTURES", "Music" => "MUSIC", "Videos" => "VIDEOS", "Documents" => "DOCUMENTS", "Downloads" => "DOWNLOAD", "Desktop" => "DESKTOP", _ => "" }; let t = std::fs::read_to_string(format!("{h}/.config/user-dirs.dirs")).unwrap_or_default(); let p = t.lines().find_map(|l| Some(l.trim().strip_prefix(&format!("XDG_{k}_DIR="))?.trim_matches('"').replace("$HOME", &h))).filter(|p| p.trim_end_matches('/') != h && std::path::Path::new(p).is_dir()); Ok(p.unwrap_or(format!("{h}/{n}")).into()) }),
        ("files.read", |vm, a| { let p = reach(vm, &a.s("", 0))?; js(move || std::fs::read(&p).map(|b| String::from_utf8_lossy(&b).to_string().into()).map_err(oops)) }), ("files.write", |vm, a| { let p = reach(vm, &a.s("", 0))?; let t = a.s("", 1); js(move || { if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let q = p.with_file_name(format!(".{}.new", p.file_name().map_or("x".into(), |n| n.to_string_lossy().to_string()))); std::fs::File::create(&q).and_then(|mut f| { std::io::Write::write_all(&mut f, t.as_bytes())?; f.sync_all() }).map_err(oops)?; if let Ok(m) = std::fs::metadata(&p) { let _ = std::fs::set_permissions(&q, m.permissions()); } home::files::swap(&q, &p).map_err(oops).map(|_| Value::Null) }) }), ("files.append", |vm, a| { let p = reach(vm, &a.s("", 0))?; let t = a.s("", 1); js(move || { use std::io::Write; std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| f.write_all(t.as_bytes())).map_err(oops).map(|_| Value::Null) }) }),
        ("files.list", |vm, a| { let p = reach(vm, &a.s("", 0))?; listing(p, a.b("hidden", 1, false)) }), ("files.info", |vm, a| { let p = reach(vm, &a.s("", 0))?; let v = info(&p).unwrap_or(Value::Null); Ok(vm.of(&v)) }), ("files.exists", |vm, a| Ok(reach(vm, &a.s("", 0)).is_ok_and(|p| p.exists()).into())), ("files.path", |vm, a| Ok(path(vm, &a.s("", 0)).says().into())), ("files.free", |vm, a| Ok(free(&reach(vm, &a.s("", 0))?).says().into())),
        ("files.make", |vm, a| { let p = reach(vm, &a.s("", 0))?; make(p) }), ("files.move", |vm, a| { let (f, t) = (reach(vm, &a.s("", 0))?, reach(vm, &a.s("to", 1))?); let over = a.b("replace", 2, false); js(move || { put_at(&f, &t, over)?; Ok(t.says().into()) }) }), ("files.copy", |vm, a| { let (f, t) = (reach(vm, &a.s("", 0))?, reach(vm, &a.s("to", 1))?); js(move || { let t = free(&t); copy(&f, &t).map_err(oops)?; Ok(t.says().into()) }) }),
        ("files.delete", |vm, a| { let p = reach(vm, &a.s("", 0))?; if !(p.starts_with(&vm.host.data) || p.starts_with("/tmp") || p.starts_with(std::path::Path::new(&home()).join(".cache")) || p.starts_with(std::path::Path::new(&files_at()).join(".local/share/Trash")) || vm.host.may("system")) { return Err("only files of the app itself can be deleted for good: use files.trash".into()); } js(move || { let m = std::fs::symlink_metadata(&p).map_err(oops)?; if m.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) }.map_err(oops).map(|_| Value::Null) }) }), ("files.trash", |vm, a| ask("trash", reach(vm, &a.s("", 0))?.says().into())), ("files.size", |vm, a| { let p = reach(vm, &a.s("", 0))?; js(move || Ok(weigh(&p).into())) }), ("files.find", |vm, a| { let p = reach(vm, &a.s("in", 1))?; let q = fold(&a.s("", 0)); js(move || { let mut o = vec![]; seek(&p, &q, &mut o, 0, std::time::Instant::now() + std::time::Duration::from_secs(8)); Ok(o.into()) }) }),
        ("files.space", |vm, a| { let p = reach(vm, &a.s("", 0))?; Ok(space(&p).map_or(V::None, |(t, f)| V::map([("total", t.into()), ("free", f.into())]))) }), ("files.open", |vm, a| ask("open", reach(vm, &a.s("", 0))?.says().into())), ("files.own", |vm, a| Ok(vm.host.file(&a.s("", 0)).map_or(V::None, |b| String::from_utf8_lossy(&b).to_string().into()))),
        ("http.get", |vm, a| { net(vm)?; let w = web(vm, a, false); js(move || fetch(w)) }), ("http.post", |vm, a| { net(vm)?; let w = web(vm, a, true); js(move || fetch(w)) }), ("http.json", |vm, a| { net(vm)?; let sends = a.named.iter().any(|n| matches!(&*n.0, "body" | "form")); let w = web(vm, a, sends); js(move || { let r = fetch(w)?; if r["ok"] != true { return Err(format!("The server answers {}", r["status"])); } serde_json::from_str(r["text"].as_str().unwrap_or("")).map_err(|_| "The response could not be read".to_string()) }) }),
        ("http.save", |vm, a| {
            net(vm)?; let u = a.s("", 0); let p = reach(vm, &a.s("to", 1))?; let f = a.act("onProgress").map(|f| vm.host.keep(f)); let tx = vm.host.tx.clone(); js(move || { if !on_web(&u) { return Err("This is not a valid web address".into()); } if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let part = std::path::PathBuf::from(format!("{}.part", p.display()));
                if crate::bridge::there() { bring(&u, &part, 0, 60.0, |v| if let Some(f) = f { let _ = tx.send(crate::run::Msg::Call(f, D::J(v.into()))); }).map_err(|_| "The download failed".to_string())?; std::fs::rename(&part, &p).map_err(oops)?; return Ok(p.says().into()); }
                let mut c = quiet(&mut std::process::Command::new("curl")).args(["-fL", "--proto", "=https,http", "-#", "-A", "astraOS/27", "-C", "-", "-o"]).arg(&part).args(["--", &u]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?; let mut e = c.stderr.take().unwrap(); let mut b = [0u8; 256]; let mut l = String::new(); while let Ok(n) = std::io::Read::read(&mut e, &mut b) { if n == 0 { break; } l.push_str(&String::from_utf8_lossy(&b[..n])); if let Some(i) = l.rfind('%') { if let Some(v) = l[..i].rsplit([' ', '\r', '#']).next().and_then(|s| s.trim().parse::<f64>().ok()) { if let Some(f) = f { let _ = tx.send(crate::run::Msg::Call(f, D::J((v / 100.0).into()))); } } l = l[i + 1..].to_string(); } }
                if !c.wait().is_ok_and(|s| s.success()) { return Err("The download failed".into()); } std::fs::rename(&part, &p).map_err(oops)?; Ok(p.says().into()) })
        }),
        ("process.run", |vm, a| { let w = words(&a.at(0)); starts(vm, &w)?; let i = a.take("input", usize::MAX).map(|v| v.text()); let d = a.take("in", usize::MAX).map(|d| path(vm, &d.text())); js(move || { use std::io::Write; let Some((p, r)) = w.split_first() else { return Err("no program is named".into()) }; let mut c = program(p); quiet(&mut c).args(r).stdin(if i.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() }).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()); if let Some(d) = d { c.current_dir(d); } let mut k = c.spawn().map_err(|e| format!("{p}: {}", oops(e)))?; if let (Some(i), Some(mut s)) = (i, k.stdin.take()) { std::thread::spawn(move || { let _ = s.write_all(i.as_bytes()); }); } let o = k.wait_with_output().map_err(|e| e.to_string())?; Ok(json!({ "ok": o.status.success(), "code": o.status.code(), "text": String::from_utf8_lossy(&o.stdout), "error": String::from_utf8_lossy(&o.stderr) })) }) }), ("process.start", start), ("socket", socket), ("process.terminal", crate::term::start), ("process.has", |_, a| { let n = a.s("", 0); Ok(V::Bool(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join(&n).exists() || cfg!(windows) && d.join(format!("{n}.exe")).exists()))) }),
        ("clip.get", |_, _| ask("clip", Value::Null)), ("clip.set", |vm, a| { let t = a.s("", 0); vm.host.send(wire::ToBoard::Copy(t)); Ok(V::None) }), ("board.ask", |_, a| ask(&a.s("", 0), a.at(1).json())), ("emoji.pick", |_, _| ask("sign", true.into())), ("emoji.type", |_, _| ask("sign", false.into())), ("board.root", |_, a| ask("root", json!({ "do": a.s("", 0), "with": a.at(1).json() }))), ("board.launch", |vm, a| { let f = words(&a.at(1)); vm.host.send(wire::ToBoard::Launch { app: a.s("", 0), files: if a.pos.len() > 1 { if let V::Str(s) = a.at(1) { vec![s.to_string()] } else { f } } else { vec![] } }); Ok(V::None) }), ("board.badge", |vm, a| { vm.host.send(wire::ToBoard::Badge(a.s("", 0))); Ok(V::None) }),
        ("app.quit", |vm, _| { vm.host.quit = true; Ok(V::None) }), ("app.type", |vm, a| { let t = a.s("", 0); let win = vm.host.win; vm.host.send(wire::ToBoard::Type { win, text: t }); Ok(V::None) }), ("app.program", |vm, a| { let n = a.s("", 0); vm.host.program(&n).map(|p| p.says().into()).ok_or_else(|| format!("there is no program “{n}” for this computer in the app").into()) }), ("app.id", |vm, _| Ok(vm.host.id.as_str().into())), ("app.version", |vm, _| Ok(vm.host.version.as_str().into())), ("app.lang", |_, _| Ok(tongue::which().into())), ("app.dark", |vm, _| Ok(vm.host.dark.into())), ("app.accent", |vm, _| { let a = vm.host.accent.trim_start_matches('#').to_string(); Ok(V::Color(u32::from_str_radix(&a, 16).unwrap_or(0xff0084) << 8 | 255)) }), ("app.env", |_, a| Ok(std::env::var(a.s("", 0)).ok().into())), ("app.user", |_, _| Ok(std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default().into())),
        // (where this runs: "astraos", or "macos", "windows", "linux" when Astra Code shows it there)
        ("app.site", |_, a| { let p = a.s("", 0); Ok((if p.is_empty() { home::site() } else { home::sub(&p) }).as_str().into()) }), ("app.fits", |_, a| Ok(V::Bool(apkg::fits(&apkg::level(&a.s("", 0)))))), ("app.system", |_, _| Ok(crate::run::system().into())), ("app.phone", |_, _| Ok(V::Bool(crate::phone::on()))), ("app.go", |vm, a| { let n = a.take("", 0).and_then(|v| v.num()).map(|n| n.max(0.0) as usize); if crate::phone::on() { vm.host.go(n); vm.dirty = true; } Ok(V::None) }),
        // (said while a page is drawn: what the way back does there)
        ("app.back", |vm, a| { let f = a.act("do"); let n = a.s("", 0); let n = vm.shown(&V::from(n.clone())).map_or(n, |t| t.text()); if crate::phone::on() { vm.host.stand(|s, b| { s.over = n; *b = f; }); } Ok(V::None) }),
        ("app.page", |vm, _| { let mut n = 0; vm.host.stand(|s, _| n = s.level); Ok(n.into()) }),
        ("app.top", |_, _| Ok((crate::phone::free()[1] as f64).into())), ("app.bottom", |_, _| Ok((crate::phone::free()[3] as f64).into())),
    ], false);
}
pub const PRELUDE: &str = r##"
func list_map(l, f) { let o = []; for i, x in l { o.add(f(x, i)) }; return o }
func list_flatMap(l, f) { let o = []; for x in l { o.addAll(f(x)) }; return o }
func list_filter(l, f) { let o = []; for x in l { if f(x) { o.add(x) } }; return o }
func list_find(l, f) { for x in l { if f(x) { return x } }; return none }
func list_findIndex(l, f) { for i, x in l { if f(x) { return i } }; return none }
func list_all(l, f) { for x in l { if not f(x) { return false } }; return true }
func list_some(l, f) { for x in l { if f(x) { return true } }; return false }
func list_any(l, f) { for x in l { if f(x) { return true } }; return false }
func list_each(l, f) { for i, x in l { f(x, i) }; return none }
func list_tally(l, f) { let n = 0; for x in l { if f(x) { n += 1 } }; return n }
func list_total(l, f) { let n = 0; for x in l { n += f(x) }; return n }
func list_reduce(l, start, f) { let a = start; for x in l { a = f(a, x) }; return a }
func list_sortBy(l, f, down = false) { return l.sortedWith(l.map { f(it) }, down) }
func list_removeWhere(l, f) { let k = l.filter { not f(it) }; l.clear(); l.addAll(k); return l }
func list_group(l, f) { let o = [:]; for x in l { let k = str(f(x)); if not o.has(k) { o[k] = [] }; o[k].add(x) }; return o }
func map_map(m, f) { let o = []; for k, v in m { o.add(f(k, v)) }; return o }
func map_each(m, f) { for k, v in m { f(k, v) }; return none }
func map_filter(m, f) { let o = [:]; for k, v in m { if f(k, v) { o[k] = v } }; return o }
"##;
