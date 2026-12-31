//! Pictures and sounds for Lyra: what they are, changes to them, and a player
//! (mpv, which is told what to do over a socket of its own).
use crate::vm::{Stop, Thing, Vm, A, V};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Res = Result<V, Stop>;
fn path(vm: &Vm, s: &str) -> Result<PathBuf, Stop> { crate::kit::reach(vm, s) }
pub const FUNS: &[(&str, fn(&mut Vm, &mut A) -> Res)] = &[
    ("pictures.about", |vm, a| { let p = path(vm, &a.s("", 0))?; crate::kit::js(move || Ok(gfx::edit::about(&p).map_or(Value::Null, |a| json!({ "w": a.w, "h": a.h, "taken": a.taken, "camera": a.camera, "place": a.place })))) }),
    ("pictures.edit", |vm, a| {
        let p = path(vm, &a.s("", 0))?; let to = path(vm, &a.s("to", 1))?; let n = |a: &mut A, k: &str| a.n(k, usize::MAX, 0.0) as f32;
        let crop = a.take("crop", usize::MAX).and_then(|v| if let V::List(l) = v { let l: Vec<f32> = l.borrow().iter().filter_map(|v| v.num()).map(|v| v as f32).collect(); <[f32; 4]>::try_from(l).ok() } else { None });
        let e = gfx::edit::Edit { turn: n(a, "turn") as i32, flip: a.b("flip", usize::MAX, false), angle: n(a, "angle"), crop, light: n(a, "light"), contrast: n(a, "contrast"), color: n(a, "color"), warm: n(a, "warm"), fade: n(a, "fade"), edge: n(a, "edge"), sharp: n(a, "sharp"), look: a.s("look", usize::MAX), most: n(a, "most") as u32 };
        crate::kit::js(move || { if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); } gfx::edit::edit(&p, &to, &e).map(|(w, h)| json!({ "w": w, "h": h })) })
    }),
    ("sound.peaks", |vm, a| { let p = path(vm, &a.s("", 0))?; let n = a.n("count", 1, 60.0).max(1.0) as usize; crate::kit::js(move || Ok(peaks(&p, n).into())) }),
    ("sound.level", |vm, a| { let p = path(vm, &a.s("", 0))?; Ok(level(&p).into()) }),
    ("sound.record", |vm, a| {
        if !vm.host.may("microphone") { return Err("this app may not listen (allow: \"microphone\")".into()); } let p = path(vm, &a.s("", 0))?; if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        if crate::bridge::there() { return Ok(crate::bridge::hand(vm, "recording", V::None, json!({ "path": p }))); } record(&p)
    }),
    ("media.engine", |vm, a| { if !crate::bridge::there() { return engine(vm, a); } let pic = a.s("picture", usize::MAX); let Some(line) = a.act("onEvent") else { return Err("“media.engine” needs a block for what happens".into()) }; Ok(crate::bridge::hand(vm, "player", line, json!({ "picture": pic.strip_prefix("live:").unwrap_or("") }))) }),
    // what a song or a film says of itself: [len, w, h, title, artist, album, no, year, picture]
    ("media.about", |vm, a| { let p = path(vm, &a.s("", 0))?; crate::kit::js(move || if crate::bridge::there() { crate::bridge::ask("about", json!(p)) } else { about(&p) }) }),
    // the picture of a song, or one out of a film, as a file. true: there is one
    ("media.picture", |vm, a| { let p = path(vm, &a.s("", 0))?; let to = path(vm, &a.s("to", 1))?; let (at, wide) = (a.n("at", 2, 0.0), a.n("wide", usize::MAX, 600.0).clamp(16.0, 4096.0) as u32); crate::kit::js(move || { if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); } if crate::bridge::there() { return crate::bridge::ask("picture", json!({ "path": p, "to": to, "at": at, "wide": wide })); } let mut c = std::process::Command::new("ffmpeg"); c.args(["-v", "quiet", "-y"]); if at > 0.0 { c.args(["-ss", &at.to_string()]); } c.arg("-i").arg(&p).args(["-an", "-vf", &format!("scale={wide}:-1"), "-frames:v", "1"]).arg(&to).stdin(std::process::Stdio::null()); crate::kit::quiet(&mut c); let _ = c.status(); Ok(to.is_file().into()) }) }),
];
fn about(p: &std::path::Path) -> Result<Value, String> {
    let mut c = std::process::Command::new("ffprobe"); c.args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"]).arg(p).stdin(std::process::Stdio::null()); crate::kit::quiet(&mut c); let o = c.output().map_err(|e| e.to_string())?; let j: Value = serde_json::from_slice(&o.stdout).unwrap_or_default(); Ok(facts(&j))
}
/// What ffprobe has said, in our words.
fn facts(j: &Value) -> Value {
    let none = vec![]; let st = j["streams"].as_array().unwrap_or(&none); let mut t = std::collections::HashMap::<String, String>::new(); for m in std::iter::once(&j["format"]["tags"]).chain(st.iter().map(|s| &s["tags"])) { for (k, v) in m.as_object().into_iter().flatten() { t.entry(k.to_lowercase()).or_insert_with(|| v.as_str().map_or(v.to_string(), Into::into)); } }
    let g = |l: &[&str]| l.iter().find_map(|k| t.get(*k)).cloned().unwrap_or_default(); let v = st.iter().find(|s| s["codec_type"] == "video"); let year: String = g(&["date", "year"]).chars().take(4).collect();
    json!({ "len": j["format"]["duration"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0), "w": v.and_then(|v| v["width"].as_u64()).unwrap_or(0), "h": v.and_then(|v| v["height"].as_u64()).unwrap_or(0), "title": g(&["title"]), "artist": g(&["artist", "album_artist"]), "album": g(&["album"]), "no": g(&["track"]).split('/').next().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0), "year": year, "picture": v.is_some() })
}
/// Of a sound file as pw-record writes them: 16 bits, one channel.
fn body(p: &std::path::Path) -> Option<(std::fs::File, u64, u64)> { use std::io::Read; let mut f = std::fs::File::open(p).ok()?; let mut h = [0u8; 4096]; let n = f.read(&mut h).ok()?; if n < 44 || &h[..4] != b"RIFF" { return None; } let i = h[..n].windows(4).position(|w| w == b"data")? as u64 + 8; let l = f.metadata().ok()?.len(); Some((f, i, l.saturating_sub(i) & !1)) }
fn level(p: &std::path::Path) -> f64 { use std::io::{Read, Seek, SeekFrom}; let Some((mut f, at, l)) = body(p) else { return 0.0 }; let n = l.min(6400); if n == 0 || f.seek(SeekFrom::Start(at + l - n)).is_err() { return 0.0; } let mut b = vec![0u8; n as usize]; if f.read_exact(&mut b).is_err() { return 0.0; } let s = b.chunks_exact(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0).powi(2)).sum::<f64>() / (n / 2) as f64; (s.sqrt() * 5.0).min(1.0) }
fn peaks(p: &std::path::Path, n: usize) -> Vec<Value> { use std::io::{Read, Seek, SeekFrom}; let Some((mut f, at, l)) = body(p) else { return vec![] }; let step = (l / 2 / n as u64).max(1); (0..n as u64).map(|i| { let mut b = [0u8; 8192]; let _ = f.seek(SeekFrom::Start(at + i * step * 2)); let k = f.read(&mut b).unwrap_or(0).min(step as usize * 2) & !1; let m = b[..k].chunks_exact(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f64).abs()).fold(0.0, f64::max); ((m / 32768.0).powf(0.7)).into() }).collect() }
/// What belongs to one system: there is a recorder and a player on astraOS.
#[cfg(not(unix))]
fn record(_: &std::path::Path) -> Res { Err("This computer cannot record".into()) }
#[cfg(not(unix))]
fn engine(_: &mut Vm, _: &mut A) -> Res { Err("The player is not installed".into()) }
#[cfg(unix)]
pub use here::asked;
#[cfg(not(unix))]
pub fn asked(_: &Vm, _: &mut Vec<Value>) -> Result<(), Stop> { Ok(()) }
#[cfg(unix)]
use here::{engine, record};
#[cfg(unix)]
mod here {
use super::*;
pub fn record(p: &std::path::Path) -> Res { let c = std::process::Command::new("pw-record").args(["--rate", "48000", "--channels", "1", "--format", "s16"]).arg(p).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|_| Stop::from("This computer cannot record"))?; Ok(V::Thing(Rc::new(Rec(RefCell::new(c))))) }
struct Rec(RefCell<std::process::Child>);
impl Rec { fn end(&self) { let mut c = self.0.borrow_mut(); unsafe { libc::kill(c.id() as i32, libc::SIGINT); } let _ = c.wait(); } }
impl Thing for Rec { fn kind(&self) -> &'static str { "recording" } fn call(&self, _: &mut Vm, n: &str, a: &mut A) -> Res { let id = self.0.borrow().id() as i32; match n { "stop" => { unsafe { libc::kill(id, libc::SIGCONT); } self.end(); Ok(V::None) } "pause" => { unsafe { libc::kill(id, if a.pos.is_empty() || a.at(0).yes() { libc::SIGSTOP } else { libc::SIGCONT }); } Ok(V::None) } _ => Err(format!("a recording has no “{n}”").into()) } } }
impl Drop for Rec { fn drop(&mut self) { if let Ok(None) = self.0.get_mut().try_wait() { unsafe { libc::kill(self.0.get_mut().id() as i32, libc::SIGCONT); } self.end(); } } }

/// What an app may ask of the player: nothing that starts programs or reads elsewhere.
pub fn asked(vm: &Vm, c: &mut Vec<Value>) -> Result<(), Stop> {
    let t = |i: usize| c.get(i).and_then(|v| v.as_str()).unwrap_or("").to_string(); let no = || Err(Stop::from(format!("the player does not know “{} {}”", t(0), t(1)))); let cam = vm.host.may("camera");
    match t(0).as_str() {
        "observe_property" | "stop" | "seek" | "frame-step" | "frame-back-step" => Ok(()), "loadfile" => { let p = t(1); if p.starts_with("av://v4l2:/dev/video") || p.starts_with("camera:") && crate::bridge::there() { if !cam { return Err("this app may not see (allow: \"camera\")".into()); } } else if p.starts_with("https://") || p.starts_with("http://") { if !vm.host.may("network") { return Err("this app may not use the network (allow: \"network\")".into()); } } else { if !p.starts_with('/') { return no(); } path(vm, &p)?; } c.truncate(3); Ok(()) }
        "screenshot-to-file" => { path(vm, &t(1))?; Ok(()) } "sub-add" if t(1).starts_with('/') => { path(vm, &t(1))?; c.truncate(3); Ok(()) }
        "set_property" => match t(1).as_str() { "pause" | "volume" | "mute" | "speed" | "sid" | "aid" | "vid" | "start" | "loop-file" | "video-rotate" | "sub-delay" | "audio-delay" | "sub-scale" | "video-zoom" | "brightness" | "contrast" | "saturation" | "gamma" => Ok(()), "vf" if matches!(t(2).as_str(), "" | "hflip") => Ok(()), "stream-record" if cam => { if !t(2).is_empty() { path(vm, &t(2))?; } Ok(()) } "lamp" | "tint" if cam => Ok(()), _ => no() }, _ => no(),
    }
}
struct Mpv { s: RefCell<std::os::unix::net::UnixStream>, c: RefCell<std::process::Child>, line: V, rest: RefCell<Vec<u8>> }
impl Thing for Mpv {
    fn kind(&self) -> &'static str { "player" }
    fn call(&self, vm: &mut Vm, n: &str, a: &mut A) -> Res { use std::io::Write; match n { "do" => { let mut c: Vec<Value> = a.pos.iter().map(|v| v.json()).collect(); asked(vm, &mut c)?; let _ = writeln!(self.s.borrow_mut(), "{}", json!({ "command": c })); Ok(V::None) } "close" => { let _ = self.c.borrow_mut().kill(); let _ = self.c.borrow_mut().wait(); Ok(V::None) } _ => Err(format!("a player has no “{n}”").into()) } }
    fn eat(&self, vm: &mut Vm, b: &[u8]) {
        if b.is_empty() { vm.later(&self.line, vec![V::map([("event", "gone".into())])]); return; }
        let mut r = self.rest.borrow_mut(); r.extend(b);
        while let Some(i) = r.iter().position(|c| *c == b'\n') { let l: Vec<u8> = r.drain(..=i).collect(); if let Ok(v) = serde_json::from_slice::<Value>(&l) { if v.get("event").is_some() { let v = vm.of(&v); vm.later(&self.line, vec![v]); } } }
    }
}
impl Drop for Mpv { fn drop(&mut self) { let _ = self.c.get_mut().kill(); let _ = self.c.get_mut().wait(); } }
/// Whether there is a graphics card that draws. Without one a film goes to the desktop as it is: drawing it first would take seconds for each picture.
fn card() -> bool { std::fs::read_dir("/dev/dri").is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("renderD"))) }
/// A film that is being made while it is seen: each picture at once, none is kept.
const LIVE: &[&str] = &["--profile=low-latency", "--untimed", "--cache=no", "--correct-pts=no", "--audio=no", "--demuxer=lavf", "--demuxer-lavf-format=h264", "--demuxer-lavf-probe-info=no", "--demuxer-lavf-probesize=32", "--demuxer-lavf-o=fflags=+nobuffer", "--vd-lavc-threads=1", "--keep-open=no"];
/// `media.engine(picture: "live:NAME") { event in }`; `with: ["live"]` for a film that is just being made
pub fn engine(vm: &mut Vm, a: &mut A) -> Res {
    use std::os::fd::AsRawFd; use std::os::unix::process::CommandExt;
    let pic = a.s("picture", usize::MAX); let extra: Vec<String> = match a.take("with", usize::MAX) { Some(V::List(l)) => l.borrow().iter().map(|v| v.text()).filter(|s| s.starts_with("--profile=") || s.starts_with("--cache") || s == "live").flat_map(|s| if s == "live" { LIVE.iter().map(|s| s.to_string()).collect() } else { vec![s] }).collect(), _ => vec![] }; let Some(line) = a.act("onEvent") else { return Err("“media.engine” needs a block for what happens".into()) };
    let (us, them) = std::os::unix::net::UnixStream::pair().map_err(|e| Stop::from(e.to_string()))?; let fd = them.as_raw_fd();
    let mut c = std::process::Command::new("mpv"); c.args(["--no-config", "--idle=yes", "--no-terminal", "--input-ipc-client=fd://3", "--no-osc", "--no-osd-bar", "--osd-level=0", "--no-input-default-bindings", "--no-input-cursor", "--cursor-autohide=no", "--keep-open=yes", "--audio-client-name=astra", "--ytdl=no", "--force-window=no"]).args(extra);
    if let Some(n) = pic.strip_prefix("live:") { c.args([&format!("--wayland-app-id=astra.live.{n}"), "--force-window=immediate", "--no-border", "--no-keepaspect-window", /* (its place says how large it is, not the film) */ "--auto-window-resize=no", "--sub-auto=fuzzy", "--background-color=#000000", "--zimg-fast=yes", "--zimg-scaler=bilinear"]); c.env_remove("DISPLAY"); /* (it looks for itself whether the card really draws: one that is only imitated by the processor is slow, and draws stripes) */ /* (films with HDR go to a screen that shows it as they are; only Vulkan can say so) */ let hdr = std::env::var("ASTRA_HDR").is_ok_and(|v| v == "on"); c.args(if card() && hdr { ["--vo=gpu-next,gpu,wlshm", "--gpu-api=vulkan,opengl", "--target-colorspace-hint=yes", "--hwdec=auto-safe"].as_slice() } else if card() { ["--gpu-api=opengl", "--vo=gpu,wlshm", "--hwdec=auto-safe"].as_slice() } else { &["--vo=wlshm,gpu", "--hwdec=no"] }); } else { c.args(["--vid=no"]); }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()); unsafe { c.pre_exec(move || { if fd != 3 { if libc::dup2(fd, 3) < 0 { return Err(std::io::Error::last_os_error()); } } else { libc::fcntl(3, libc::F_SETFD, 0); } Ok(()) }); }
    let c = c.spawn().map_err(|_| Stop::from("The player is not installed"))?; drop(them); let mut r = us.try_clone().map_err(|e| Stop::from(e.to_string()))?;
    let t: Rc<dyn Thing> = Rc::new(Mpv { s: RefCell::new(us), c: RefCell::new(c), line, rest: Default::default() }); let id = vm.host.watch(Rc::downgrade(&t)); let tx = vm.host.tx.0.clone(); std::thread::spawn(move || { use std::io::Read; let mut b = [0u8; 8192]; loop { let n = r.read(&mut b).unwrap_or(0); if tx.send(crate::run::Msg::Feed(id, b[..n].to_vec())).is_err() || n == 0 { return; } } }); Ok(V::Thing(t))
}
}
