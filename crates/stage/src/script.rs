//! Without a screen: the windows follow a script, and pictures of them are
//! written to files (ASTRA_SCRIPT, ASTRA_OUT, ASTRA_SCALE).
use crate::stage::{Said, Stage, Want};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use ui::{Key, Theme};

const STEP: f32 = 1.0 / 60.0;
fn key(n: &str) -> Key { let mut k = Key::default(); for p in n.split('+') { match p { "cmd" => k.cmd = true, "ctrl" => k.ctrl = true, "alt" => k.alt = true, "shift" => k.shift = true, p => k.name = p.into() } } if k.name.chars().count() == 1 && !k.cmd && !k.alt { k.text = k.name.clone(); } if k.name == "space" { k.text = " ".into(); } k }
struct Dry { s: Stage, rx: Receiver<Said>, scale: f32, clip: std::sync::Arc<std::sync::Mutex<String>>, over: Option<Option<String>>, spent: Vec<f32> }
impl Dry {
    fn go(&mut self, secs: f32) {
        for _ in 0..(secs / STEP).ceil() as usize {
            while let Ok(m) = self.rx.try_recv() { if let Said::End(e) = m { self.over = Some(e); continue; } self.s.said(m); } self.s.tick(STEP);
            for w in std::mem::take(&mut self.s.want) { match w { Want::Open(n) => { let k = self.scale; if let Some(f) = self.s.at(n) { let (w, h) = (f.spec.w, f.spec.h); f.size(w, h, k); f.dirty = true; } self.s.active(n, true); } Want::Size(n, w, h) => { let k = self.scale; self.s.size(n, w, h, k); } Want::Copy(t) => *self.clip.lock().unwrap() = t, Want::Paste(n) => self.s.paste(n), Want::Raise(n) => self.s.active(n, true), Want::Close(n) if self.s.at(n).is_some() => self.s.closing(n), w => println!("{w:?}") } }
            let l: Vec<u32> = self.s.frames.iter().filter(|f| f.asked).map(|f| f.n).collect(); for n in l { self.s.at(n).unwrap().asked = false; self.s.list(n); }
            for f in &mut self.s.frames { if f.ready && f.dirty { let t = Instant::now(); f.paint(); self.spent.push(t.elapsed().as_secs_f32() * 1000.0); } } std::thread::sleep(Duration::from_millis(4));
        }
    }
}
pub fn run(file: &str, path: PathBuf, files: Vec<String>, ours: bool, name: String) -> Result<(), String> {
    // (a program that is started from here follows a script of its own, or none)
    std::env::set_var("ASTRA_SCRIPT", std::env::var("ASTRA_CHILD_SCRIPT").unwrap_or("/dev/null".into()));
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?; let out = std::env::var("ASTRA_OUT").unwrap_or(".".into()); let scale = std::env::var("ASTRA_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0); let (tx, rx) = channel(); let clip = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let mut s = Stage::new(path, files, ours, name, Theme { dark: std::env::var_os("ASTRA_LIGHT").is_none(), ..Default::default() }, move |m| { let _ = tx.send(m); }); let c = clip.clone(); s.clip = Box::new(move || c.lock().unwrap().clone()); if std::env::var_os("ASTRA_BAR").is_some() { s.bar = true; } let mut d = Dry { s, rx, scale, clip, over: None, spent: vec![] };
    // (ASTRA_CARD: drawn by the graphics card as on a phone, with what only that can do)
    #[cfg(target_os = "macos")] if std::env::var_os("ASTRA_CARD").is_some() { println!("{}", gfx::gl::try_here()?); gfx::gl::tiles(true); }
    let mut at = [0.0f32; 2]; for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (c, r) = l.split_once(' ').unwrap_or((l, "")); let n: Vec<f32> = r.split_whitespace().filter_map(|v| v.parse().ok()).collect(); let front = d.s.front().map(|f| f.n).unwrap_or(0);
        match c {
            "wait" => d.go(n[0]), "until" => { let t = Instant::now(); while d.over.is_none() && t.elapsed().as_secs() < 15 && !d.s.frames.iter().any(|f| f.ready && f.spec.title.contains(r)) { d.go(0.05); } if !d.s.frames.iter().any(|f| f.ready && f.spec.title.contains(r)) { return Err(format!("no window “{r}”: {:?}", d.over)); } }
            "click" | "rclick" | "dclick" | "move" => { if let Some(f) = d.s.at(front) { f.moved(n[0], n[1]); } d.go(0.1); for _ in 0..match c { "move" => 0, "dclick" => 2, _ => 1 } { if let Some(f) = d.s.at(front) { f.down((c == "rclick") as u8, false); } d.go(0.05); if let Some(f) = d.s.at(front) { f.up(); } d.go(0.05); } }
            // (a finger: it is laid down, pulled to a place in so many seconds, and lifted)
            "press" => { at = [n[0], n[1]]; if let Some(f) = d.s.at(front) { f.moved(n[0], n[1]); f.down(0, false); } d.go(0.03); } "release" => { if let Some(f) = d.s.at(front) { f.up(); } }
            "pull" => { let k = (n[2] / STEP).ceil().max(1.0); let [x, y] = at; at = [n[0], n[1]]; for i in 1..=k as u32 { let q = i as f32 / k; if let Some(f) = d.s.at(front) { f.moved(x + (n[0] - x) * q, y + (n[1] - y) * q); } d.go(STEP); } }
            "key" => for k in r.split(' ') { d.s.key(front, &key(k)); d.go(0.08); }, "type" => { for ch in r.chars() { d.s.typed(front, &if ch == ' ' { " ".to_string() } else { ch.to_string() }); d.go(0.02); } } "wheel" => { for _ in 0..10 { if let Some(f) = d.s.at(front) { f.wheel(0.0, n[0] / 10.0, false); } d.go(STEP); } }
            "size" => { d.s.size(front, n[0], n[1], scale); d.go(0.1); } "dark" => { d.s.dark(r == "yes"); d.go(0.1); } "shot" => { d.go(0.05); let f = d.s.front().ok_or("no window")?; f.paint(); std::fs::write(format!("{out}/{r}.png"), f.img.png()).map_err(|e| e.to_string())?; }
            "film" => { let (name, secs) = r.split_once(' ').ok_or("film NAME SECONDS")?; let secs: f32 = secs.parse().map_err(|_| "seconds")?; for i in 0..(secs * 30.0) as u32 { d.go(STEP * 2.0); let f = d.s.front().ok_or("no window")?; f.paint(); std::fs::write(format!("{out}/{name}-{:04}.png", i + 1), f.img.png()).map_err(|e| e.to_string())?; } }
            "perf" => { let v = &mut d.spent; v.sort_by(|a, b| a.total_cmp(b)); if !v.is_empty() { println!("{}: {} pictures, median {:.2} ms, 95% {:.2} ms, worst {:.2} ms", r, v.len(), v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]); } v.clear(); }
            "wins" => println!("{:?}", d.s.frames.iter().map(|f| (f.n, f.spec.title.clone(), f.w, f.h)).collect::<Vec<_>>()), "quit" => { d.s.said(Said::Quit); let t = Instant::now(); while d.over.is_none() && t.elapsed().as_secs() < 5 { d.go(0.1); } println!("ended: {:?}", d.over); } _ => return Err(format!("unknown: {l}")),
        }
    } match d.over { Some(Some(e)) => Err(e), _ => Ok(()) }
}
/// The icon of the app that is brought along as a picture, with room around it: every system has its own measure.
pub fn icon(to: &str, size: i32, room: f32) { let Some(p) = crate::picture() else { return }; let i = gfx::Image::new(size, size); let mut c = gfx::Rec::new(size, size, 1.0); let b = room * size as f32; c.image(&p, None, gfx::rect(b, b, size as f32 - 2.0 * b, size as f32 - 2.0 * b), 0.0, None); gfx::Renderer::fast().draw(&c.list, &i, &[], true); if let Err(e) = std::fs::write(to, i.png()) { eprintln!("{to}: {e}"); } }
