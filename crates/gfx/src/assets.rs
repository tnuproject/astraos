//! Where the files of the system are: letters, symbols, icons, pictures.
use crate::image::Image;
use crate::geom::Rect;
pub use crate::plate::Dress;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub fn dir() -> &'static Path {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        if let Some(d) = std::env::var_os("ASTRA_ASSETS") { return d.into(); }
        for d in ["/System/Library/Astra", concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")] { if Path::new(d).is_dir() { return d.into(); } }
        "assets".into()
    })
}
pub fn read(p: &str) -> Option<&'static [u8]> { std::fs::read(dir().join(p)).ok().map(|v| &*v.leak()) }

static P: OnceLock<Mutex<HashMap<String, Option<Arc<Image>>>>> = OnceLock::new();
/// From now on this picture stands for the name.
pub fn put(name: &str, i: Arc<Image>) { P.get_or_init(Default::default).lock().unwrap().insert(name.into(), Some(i)); }
/// These are not needed any more.
pub fn leave(from: &str) { P.get_or_init(Default::default).lock().unwrap().retain(|k, _| !k.starts_with(from)); }
/// An icon that gets the outline of ours: its own name, and whether in any case.
fn based(name: &str) -> Option<(&str, bool)> { name.strip_prefix("plate:").map(|n| (n, true)).or_else(|| name.strip_prefix("shape:").map(|n| (n, false))) }
/// A picture of the system or of an app, kept once loaded. A name without a
/// path is one of our icons.
pub fn picture(name: &str) -> Option<Arc<Image>> {
    // "dress:dark:music": this icon in these clothes, whatever the others wear
    if let Some((k, n)) = name.strip_prefix("dress:").and_then(|r| r.split_once(':')) { let d = clothes(k); return Some(cut(name, plain(n)?, d)); }
    let i = plain(name)?; Some(if name.contains('/') && based(name).is_none() || name.starts_with("logo") || name.starts_with("glow:") { i } else { dressed(name, i) }) }
/// What the icons of the apps wear, everywhere.
pub fn wear(kind: &str, accent: u32, day: bool) -> bool { ACCENT.store(accent, Relaxed); DAY.store(day, Relaxed); let d = clothes(kind); let mut g = DRESS.lock().unwrap(); let new = *g != d; *g = d; new }
static DRESS: Mutex<Dress> = Mutex::new(Dress::Own);
static ACCENT: AtomicU32 = AtomicU32::new(0xff0084);
static DAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn clothes(kind: &str) -> Dress { match kind { "dark" => Dress::Dark, "clear" => Dress::Clear(DAY.load(Relaxed)), "tint" => Dress::Tint(ACCENT.load(Relaxed)), _ => Dress::Own } }
/// These icons will be seen soon, about so large: they are read, scaled and dressed now and on a thread of their own, so
/// that nobody has to wait for them when the place opens that shows them all.
pub fn warm(names: Vec<String>, most: f32) {
    static N: AtomicU32 = AtomicU32::new(0); let n = N.fetch_add(1, Relaxed) + 1; if let Some(m) = B.get() { m.lock().unwrap().retain(|_, o| { o.3 = true; true }); }
    let _ = std::thread::Builder::new().name("icons".into()).spawn(move || { crate::shelf::gentle(); for i in names { for _ in 0..200 { if N.load(Relaxed) != n { return; } match fetch(&i, most) { Err(true) => std::thread::sleep(std::time::Duration::from_millis(15)), _ => break } } } });
}
/// Icons on their plates: whose they were made from, when they were last wanted, and whether the file may be another one by now.
type Plates = HashMap<String, (u64, Arc<Image>, u32, bool)>;
static B: OnceLock<Mutex<Plates>> = OnceLock::new();
static USE: AtomicU32 = AtomicU32::new(0);
/// Room for `n`: those that nobody wanted for longest go, never all at once.
fn thin<V>(g: &mut HashMap<String, V>, n: usize, used: impl Fn(&V) -> u32) { if g.len() < n { return; } let mut v: Vec<u32> = g.values().map(&used).collect(); v.sort_unstable(); let at = v[v.len() / 3]; g.retain(|_, x| used(x) > at); }
fn dressed(name: &str, i: Arc<Image>) -> Arc<Image> { let d = *DRESS.lock().unwrap(); cut(name, i, d) }
fn cut(name: &str, i: Arc<Image>, d: Dress) -> Arc<Image> {
    if d == Dress::Own { return i; } type Kept = HashMap<String, (u64, Dress, Arc<Image>, u32)>; static M: OnceLock<Mutex<Kept>> = OnceLock::new(); let m = M.get_or_init(Default::default);
    let u = USE.fetch_add(1, Relaxed); if let Some(o) = m.lock().unwrap().get_mut(name) { if o.0 == i.id && o.1 == d { o.3 = u; return o.2.clone(); } } let n = crate::plate::dress(&i, d); let mut g = m.lock().unwrap(); thin(&mut g, 600, |x| x.3); g.insert(name.into(), (i.id, d, n.clone(), u)); n
}
/// As large as icons are seen: the files have 512 dots a side, four times as many as a screen shows of them.
const SMALL: i32 = 256;
/// One of our icons for a place that has `most` dots.
fn icon(name: &str, most: f32) -> Option<Arc<Image>> {
    if name.contains('/') || name.contains(':') || name.starts_with("logo") || most > SMALL as f32 * 1.1 { return picture(name); }
    let m = P.get_or_init(Default::default); let have = m.lock().unwrap().get(name).cloned(); if matches!(have, Some(None)) { return None; } type Kept = HashMap<String, (u64, Arc<Image>)>; static S: OnceLock<Mutex<Kept>> = OnceLock::new(); let s = S.get_or_init(Default::default);
    // (one that was put there, as the calendar is every day, counts before the file)
    let from = have.flatten(); if let Some(i) = &from { if i.w <= SMALL { return Some(dressed(name, i.clone())); } }
    let old = s.lock().unwrap().get(name).cloned(); let i = match (old, from) { (Some(o), None) => o.1, (Some(o), Some(f)) if o.0 == f.id || o.0 == 0 => o.1, (_, f) => { let id = f.as_ref().map_or(0, |f| f.id); let Some(f) = f.or_else(|| Image::load(&dir().join("icons/png").join(format!("{name}.png")))) else { m.lock().unwrap().insert(name.into(), None); return None }; let n = if f.w.max(f.h) > SMALL { let k = SMALL as f32 / f.w.max(f.h) as f32; f.cover((f.w as f32 * k) as i32, (f.h as f32 * k) as i32) } else { f }; s.lock().unwrap().insert(name.into(), (id, n.clone())); n } };
    Some(dressed(name, i))
}
fn plain(name: &str) -> Option<Arc<Image>> {
    let m = P.get_or_init(Default::default);
    if let Some(i) = m.lock().unwrap().get(name) { return i.clone(); }
    if let Some(n) = name.strip_prefix("glow:") { let i = plain(n).map(|i| crate::plate::glow(&i)); m.lock().unwrap().insert(name.into(), i.clone()); return i; }
    if let Some((n, always)) = based(name) { let i = plain(n).map(|i| crate::plate::plate(&i, always, 512)); m.lock().unwrap().insert(name.into(), i.clone()); return i; }
    let p = if name.starts_with('/') { PathBuf::from(name) } else if name.contains('/') { dir().join(name) } else { dir().join("icons/png").join(format!("{name}.png")) };
    let i = Image::load(&p).or_else(|| if name.starts_with("wallpapers/") { crate::art::load(&p, 2560) } else { None }); let mut g = m.lock().unwrap();
    if g.len() > 400 { g.retain(|k, _| !k.starts_with('/')); }
    g.insert(name.into(), i.clone()); i
}

/// What another program draws, shown inside a window of ours: a film, the
/// camera. The name in a view is "live:NAME".
pub struct Live { pub w: f32, pub h: f32, pub layers: Vec<(Arc<Image>, Rect, Rect)> }
static LIVE: Mutex<Vec<(String, Arc<Live>, u64)>> = Mutex::new(vec![]);
static FILMS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn set_live(name: &str, l: Option<Live>) { let mut g = LIVE.lock().unwrap(); g.retain(|x| x.0 != name); if let Some(l) = l { g.push((name.into(), l.into(), FILMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1)); } }
/// The pictures of films that have changed since `seen`: they are drawn over in place, so their names alone do not tell.
pub fn films(seen: &mut u64) -> Vec<(u64, crate::geom::Region)> { let g = LIVE.lock().unwrap(); let was = *seen; let mut o = vec![]; for x in g.iter().filter(|x| x.2 > was) { *seen = (*seen).max(x.2); for l in &x.1.layers { let mut r = crate::geom::Region::default(); r.add(l.0.rect()); o.push((l.0.tag(), r)); } } o }
pub fn live(name: &str) -> Option<Arc<Live>> { LIVE.lock().unwrap().iter().find(|x| x.0 == name).map(|x| x.1.clone()) }

/// A picture that may take a while: it is read on another thread, and made
/// about as small as it is needed. `Err(true)`: not here yet. What stands
/// after a "?" only tells one state of the same file from another.
pub fn fetch(name: &str, most: f32) -> Result<Arc<Image>, bool> {
    if name.is_empty() { return Err(false); }
    if let Some((n, always)) = based(name) {
        // (made once for each picture, and again when the file is another one)
        let small = most <= SMALL as f32 * 1.1; let size = if small { SMALL } else { 512 }; let m = B.get_or_init(Default::default); let key = if small { name.to_string() } else { format!("{name}@") }; let u = USE.fetch_add(1, Relaxed);
        if let Some(o) = m.lock().unwrap().get_mut(&key) { o.2 = u; if !o.3 { let p = o.1.clone(); return Ok(dressed(name, p)); } }
        let old = |m: &Mutex<Plates>| m.lock().unwrap().get(&key).map(|o| (o.0, o.1.clone())); let i = match fetch(n, size as f32) { Ok(i) => i, Err(w) => return old(m).map(|o| dressed(name, o.1)).ok_or(w) };
        if let Some(o) = old(m).filter(|o| o.0 == i.id) { if let Some(x) = m.lock().unwrap().get_mut(&key) { x.3 = false; } return Ok(dressed(name, o.1)); }
        let p = crate::plate::plate(&i, always, size); let mut g = m.lock().unwrap(); thin(&mut g, 500, |x| x.2); g.insert(key, (i.id, p.clone(), u, false)); drop(g); return Ok(dressed(name, p));
    }
    if name.starts_with("wallpapers/") { return fetch(&path(name), most); }
    if !name.starts_with('/') { return icon(name, most).ok_or(false); }
    let (i, waits) = shelf::look(name, most, false); i.ok_or(waits)
}
/// The same for a place that the picture is to `cover`: the best there is by now, and whether a better one is on its way.
pub fn view(name: &str, most: f32, cover: bool) -> (Option<Arc<Image>>, bool) { let n = path(name); if n.starts_with('/') { return shelf::look(&n, most, cover); } match fetch(name, most) { Ok(i) => (Some(i), false), Err(w) => (None, w) } }
/// How large a picture is, without opening it. (None: not known yet, or there is none.)
pub fn size(name: &str, most: f32) -> Option<(f32, f32)> { if name.is_empty() { return None; } let n = path(name); if n.starts_with('/') { return shelf::size(&n); } fetch(name, most).ok().map(|i| i.size()) }
/// Wallpapers are large: they are read like files.
fn path(name: &str) -> std::borrow::Cow<'_, str> { if name.starts_with("wallpapers/") { dir().join(name).to_string_lossy().into_owned().into() } else { name.into() } }
use crate::shelf;
pub use crate::shelf::{arrived, bell, missed};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
